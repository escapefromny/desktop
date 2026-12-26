//! Just enough ELF64 (little-endian) to find `.gresource*` sections, the
//! GNU build-id and the `DT_NEEDED` libraries. Reads go through
//! [`ByteSource`], so a library can be inspected without reading it whole.

use std::borrow::Cow;
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::Path;

pub const ELF_MAGIC: &[u8; 4] = b"\x7fELF";
const SHT_DYNAMIC: u32 = 6;
const SHT_NOTE: u32 = 7;
const SHT_NOBITS: u32 = 8;
const NT_GNU_BUILD_ID: u32 = 3;
const DT_NEEDED: u64 = 1;
const DT_RPATH: u64 = 15;
const DT_RUNPATH: u64 = 29;
/// Bound on what one section read may allocate (a `.ui` bundle is ~1 MB).
const MAX_SECTION: u64 = 64 * 1024 * 1024;
/// Most section headers read (linked binaries have 30 to 60).
pub const MAX_SECTIONS: u64 = 4096;
/// Longest section name kept; longer names read as empty.
pub const MAX_SECTION_NAME: usize = 256;
/// Most of the section name table read (Settings': under 1 KiB).
const MAX_NAME_TABLE: u64 = 256 * 1024;
/// Longest `DT_NEEDED` or runpath string kept; longer ones are skipped.
pub const MAX_DYN_STRING: usize = 4096;
/// Most `DT_NEEDED` entries and runpath directories kept (Settings: 48).
pub const MAX_NEEDED: usize = 256;
pub const MAX_RUNPATHS: usize = 64;
/// Most of the dynamic section read (Settings': 1280 bytes).
const MAX_DYNAMIC: u64 = 64 * 1024;
/// Note sections looked at for the build-id, and the bytes read of each.
const MAX_NOTE_SECTIONS: usize = 16;
const MAX_NOTE: u64 = 64 * 1024;

/// Random access to bytes: an in-memory buffer or an open file.
pub trait ByteSource {
    fn read_at(&self, off: u64, len: usize) -> Option<Cow<'_, [u8]>>;
}

impl ByteSource for &[u8] {
    fn read_at(&self, off: u64, len: usize) -> Option<Cow<'_, [u8]>> {
        let start = usize::try_from(off).ok()?;
        self.get(start..start.checked_add(len)?).map(Cow::Borrowed)
    }
}

pub struct FileSource {
    file: File,
    size: u64,
}

impl FileSource {
    pub fn open(path: &Path) -> std::io::Result<Self> {
        let file = File::open(path)?;
        let size = file.metadata()?.len();
        Ok(FileSource { file, size })
    }
}

impl ByteSource for FileSource {
    fn read_at(&self, off: u64, len: usize) -> Option<Cow<'_, [u8]>> {
        if off.checked_add(len as u64)? > self.size {
            return None;
        }
        let mut buf = vec![0u8; len];
        self.file.read_exact_at(&mut buf, off).ok()?;
        Some(Cow::Owned(buf))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub kind: u32,
    pub offset: u64,
    pub size: u64,
    pub link: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElfError(pub &'static str);

fn u16_le(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32_le(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn u64_le(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}

pub fn is_elf(head: &[u8]) -> bool {
    head.starts_with(ELF_MAGIC)
}

/// The section headers, with names. Fails for anything that is not a
/// well-formed little-endian ELF64 file.
pub fn sections(src: &dyn ByteSource) -> Result<Vec<Section>, ElfError> {
    let h = src.read_at(0, 64).ok_or(ElfError("file too short for an ELF header"))?;
    if !is_elf(&h) {
        return Err(ElfError("not an ELF file"));
    }
    if h[4] != 2 || h[5] != 1 {
        return Err(ElfError("not little-endian ELF64"));
    }
    let shoff = u64_le(&h, 0x28);
    let shentsize = u16_le(&h, 0x3a) as u64;
    let mut shnum = u16_le(&h, 0x3c) as u64;
    let mut shstrndx = u16_le(&h, 0x3e) as u32;
    if shoff == 0 {
        return Ok(Vec::new());
    }
    if shentsize != 64 {
        return Err(ElfError("unexpected section header size"));
    }
    let first = src.read_at(shoff, 64).ok_or(ElfError("section headers out of range"))?;
    if shnum == 0 {
        shnum = u64_le(&first, 32); // extended numbering keeps the count in sh[0].sh_size
    }
    if shstrndx == 0xffff {
        shstrndx = u32_le(&first, 40);
    }
    if shnum > MAX_SECTIONS {
        return Err(ElfError("too many sections"));
    }
    let table = src.read_at(shoff, (shnum * 64) as usize).ok_or(ElfError("section headers out of range"))?;
    let mut out: Vec<Section> = (0..shnum as usize)
        .map(|i| {
            let o = i * 64;
            Section {
                name: u32_le(&table, o).to_string(), // name offset; resolved below
                kind: u32_le(&table, o + 4),
                offset: u64_le(&table, o + 24),
                size: u64_le(&table, o + 32),
                link: u32_le(&table, o + 40),
            }
        })
        .collect();
    let strtab = out.get(shstrndx as usize).and_then(|s| section_prefix(src, s, MAX_NAME_TABLE));
    for s in &mut out {
        let off: usize = s.name.parse().unwrap_or(usize::MAX);
        s.name = strtab.as_deref().and_then(|t| c_str(t, off, MAX_SECTION_NAME)).unwrap_or_default();
    }
    Ok(out)
}

/// The NUL-terminated string at `off`, if it is in range and its NUL
/// comes within `max` bytes.
pub fn c_str(table: &[u8], off: usize, max: usize) -> Option<String> {
    let rest = table.get(off..)?;
    let end = memchr::memchr(0, &rest[..rest.len().min(max.saturating_add(1))])?;
    Some(String::from_utf8_lossy(&rest[..end]).into_owned())
}

/// The first `max` bytes of a section (all of it when smaller).
fn section_prefix<'a>(src: &'a dyn ByteSource, s: &Section, max: u64) -> Option<Cow<'a, [u8]>> {
    if s.kind == SHT_NOBITS {
        return None;
    }
    src.read_at(s.offset, s.size.min(max) as usize)
}

/// The string at `off` in string-table section `s`, read on its own
/// (at most `max` bytes plus the NUL) rather than with the whole table.
fn str_at(src: &dyn ByteSource, s: &Section, off: u64, max: usize) -> Option<String> {
    if s.kind == SHT_NOBITS || off >= s.size {
        return None;
    }
    let len = (s.size - off).min(max as u64 + 1) as usize;
    let bytes = src.read_at(s.offset.checked_add(off)?, len)?;
    c_str(&bytes, 0, max)
}

/// The bytes of a section, or None for NOBITS, oversized or out-of-range ones.
pub fn section_data<'a>(src: &'a dyn ByteSource, s: &Section) -> Option<Cow<'a, [u8]>> {
    if s.kind == SHT_NOBITS || s.size > MAX_SECTION {
        return None;
    }
    src.read_at(s.offset, s.size as usize)
}

/// The GNU build-id as lowercase hex.
pub fn build_id(src: &dyn ByteSource, secs: &[Section]) -> Option<String> {
    for s in secs.iter().filter(|s| s.kind == SHT_NOTE).take(MAX_NOTE_SECTIONS) {
        let Some(data) = section_prefix(src, s, MAX_NOTE) else { continue };
        let mut o = 0usize;
        while o + 12 <= data.len() {
            let namesz = u32_le(&data, o) as usize;
            let descsz = u32_le(&data, o + 4) as usize;
            let ntype = u32_le(&data, o + 8);
            let name_at = o + 12;
            let desc_at = name_at.checked_add(namesz.checked_add(3)? & !3)?;
            let next = desc_at.checked_add(descsz.checked_add(3)? & !3)?;
            if desc_at + descsz > data.len() {
                break;
            }
            if ntype == NT_GNU_BUILD_ID && &data[name_at..name_at + namesz.min(4)] == b"GNU\0" && namesz == 4 {
                return Some(data[desc_at..desc_at + descsz].iter().map(|b| format!("{b:02x}")).collect());
            }
            o = next;
        }
    }
    None
}

/// `DT_NEEDED` names and `DT_RUNPATH`/`DT_RPATH` entries (split on ':'),
/// at most [`MAX_NEEDED`] and [`MAX_RUNPATHS`]. Each string is read on its
/// own, up to [`MAX_DYN_STRING`] bytes; longer ones are skipped.
pub fn dynamic_deps(src: &dyn ByteSource, secs: &[Section]) -> (Vec<String>, Vec<String>) {
    let (mut needed, mut paths) = (Vec::new(), Vec::new());
    let Some(dynsec) = secs.iter().find(|s| s.kind == SHT_DYNAMIC) else { return (needed, paths) };
    let Some(dynamic) = section_prefix(src, dynsec, MAX_DYNAMIC) else { return (needed, paths) };
    let Some(strtab) = secs.get(dynsec.link as usize) else { return (needed, paths) };
    for e in dynamic.as_chunks::<16>().0 {
        let tag = u64_le(e, 0);
        let val = u64_le(e, 8);
        match tag {
            0 => break,
            DT_NEEDED if needed.len() < MAX_NEEDED => needed.extend(str_at(src, strtab, val, MAX_DYN_STRING)),
            DT_RPATH | DT_RUNPATH => {
                let Some(rp) = str_at(src, strtab, val, MAX_DYN_STRING) else { continue };
                let room = MAX_RUNPATHS - paths.len();
                paths.extend(rp.split(':').filter(|p| !p.is_empty()).take(room).map(String::from))
            }
            _ => {}
        }
    }
    (needed, paths)
}
