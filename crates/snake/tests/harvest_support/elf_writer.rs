//! A minimal ELF64 little-endian writer for tests: section headers only
//! (no program headers), with optional build-id note and dynamic section.

pub struct ElfBuilder {
    sections: Vec<(String, u32, Vec<u8>)>,
    build_id: Option<Vec<u8>>,
    needed: Vec<String>,
    runpath: Option<String>,
}

const SHT_PROGBITS: u32 = 1;
const SHT_STRTAB: u32 = 3;
const SHT_DYNAMIC: u32 = 6;
const SHT_NOTE: u32 = 7;
const SHT_NOBITS: u32 = 8;

impl Default for ElfBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl ElfBuilder {
    pub fn new() -> Self {
        ElfBuilder { sections: vec![], build_id: None, needed: vec![], runpath: None }
    }

    pub fn section(mut self, name: &str, data: &[u8]) -> Self {
        self.sections.push((name.into(), SHT_PROGBITS, data.to_vec()));
        self
    }

    /// A SHT_NOTE section with raw contents.
    pub fn note_section(mut self, name: &str, data: &[u8]) -> Self {
        self.sections.push((name.into(), SHT_NOTE, data.to_vec()));
        self
    }

    /// A NOBITS section (like `.bss`): a header with no file data.
    pub fn nobits(mut self, name: &str, size: usize) -> Self {
        self.sections.push((name.into(), SHT_NOBITS, vec![0; size]));
        self
    }

    pub fn build_id(mut self, id: &[u8]) -> Self {
        self.build_id = Some(id.to_vec());
        self
    }

    pub fn needed(mut self, lib: &str) -> Self {
        self.needed.push(lib.into());
        self
    }

    pub fn runpath(mut self, rp: &str) -> Self {
        self.runpath = Some(rp.into());
        self
    }

    pub fn build(self) -> Vec<u8> {
        let mut secs = self.sections;
        if let Some(id) = &self.build_id {
            let mut note = Vec::new();
            note.extend_from_slice(&4u32.to_le_bytes());
            note.extend_from_slice(&(id.len() as u32).to_le_bytes());
            note.extend_from_slice(&3u32.to_le_bytes());
            note.extend_from_slice(b"GNU\0");
            note.extend_from_slice(id);
            while !note.len().is_multiple_of(4) {
                note.push(0);
            }
            secs.push((".note.gnu.build-id".into(), SHT_NOTE, note));
        }
        let mut dynamic_link = None;
        if !self.needed.is_empty() || self.runpath.is_some() {
            let mut dynstr = vec![0u8];
            let mut dynamic = Vec::new();
            let mut add = |tag: u64, s: &str, dynstr: &mut Vec<u8>| {
                dynamic.extend_from_slice(&tag.to_le_bytes());
                dynamic.extend_from_slice(&(dynstr.len() as u64).to_le_bytes());
                dynstr.extend_from_slice(s.as_bytes());
                dynstr.push(0);
            };
            for n in &self.needed {
                add(1, n, &mut dynstr);
            }
            if let Some(rp) = &self.runpath {
                add(29, rp, &mut dynstr);
            }
            dynamic.extend_from_slice(&[0u8; 16]);
            secs.push((".dynstr".into(), SHT_STRTAB, dynstr));
            dynamic_link = Some(secs.len()); // header index of .dynstr (1-based by the null section)
            secs.push((".dynamic".into(), SHT_DYNAMIC, dynamic));
        }
        let mut shstrtab = vec![0u8];
        let mut name_offs = Vec::new();
        for (name, _, _) in secs.iter() {
            name_offs.push(shstrtab.len() as u32);
            shstrtab.extend_from_slice(name.as_bytes());
            shstrtab.push(0);
        }
        name_offs.push(shstrtab.len() as u32);
        shstrtab.extend_from_slice(b".shstrtab\0");
        secs.push((".shstrtab".into(), SHT_STRTAB, shstrtab));

        let mut out = vec![0u8; 64];
        let mut placed = Vec::new();
        for (_, kind, data) in &secs {
            while !out.len().is_multiple_of(8) {
                out.push(0);
            }
            placed.push(out.len() as u64);
            if *kind != SHT_NOBITS {
                out.extend_from_slice(data);
            }
        }
        while !out.len().is_multiple_of(8) {
            out.push(0);
        }
        let shoff = out.len() as u64;
        out.extend_from_slice(&[0u8; 64]); // the null section
        for (i, (_, kind, data)) in secs.iter().enumerate() {
            let mut sh = [0u8; 64];
            sh[0..4].copy_from_slice(&name_offs[i].to_le_bytes());
            sh[4..8].copy_from_slice(&kind.to_le_bytes());
            sh[24..32].copy_from_slice(&placed[i].to_le_bytes());
            sh[32..40].copy_from_slice(&(data.len() as u64).to_le_bytes());
            if *kind == SHT_DYNAMIC {
                sh[40..44].copy_from_slice(&(dynamic_link.unwrap() as u32).to_le_bytes());
            }
            out.extend_from_slice(&sh);
        }
        let shnum = secs.len() as u16 + 1;
        out[0..4].copy_from_slice(b"\x7fELF");
        out[4] = 2;
        out[5] = 1;
        out[6] = 1;
        out[16..18].copy_from_slice(&3u16.to_le_bytes());
        out[20..24].copy_from_slice(&1u32.to_le_bytes());
        out[0x28..0x30].copy_from_slice(&shoff.to_le_bytes());
        out[0x34..0x36].copy_from_slice(&64u16.to_le_bytes());
        out[0x3a..0x3c].copy_from_slice(&64u16.to_le_bytes());
        out[0x3c..0x3e].copy_from_slice(&shnum.to_le_bytes());
        out[0x3e..0x40].copy_from_slice(&(shnum - 1).to_le_bytes());
        out
    }
}
