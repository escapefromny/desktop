//! Small malformed inputs that cost a naive reader far more than their
//! size (the H1 review's probes), for the harvester's bound tests.

use super::gvdb_writer::put;

/// A GVDB file with one table at 24: no bloom words, one bucket, and the
/// given 24-byte items followed by `tail` (keys and values). Item pointers
/// are absolute offsets; `tail` starts at [`table_tail`]`(items.len())`.
pub fn gvdb_with(items: &[[u8; 24]], tail: &[u8]) -> Vec<u8> {
    let table_end = table_tail(items.len());
    let mut d = vec![0u8; table_end];
    d[..8].copy_from_slice(b"GVariant");
    put(&mut d, 16, 24);
    put(&mut d, 20, (36 + items.len() * 24) as u32);
    put(&mut d, 28, 1);
    for (i, it) in items.iter().enumerate() {
        d[36 + i * 24..60 + i * 24].copy_from_slice(it);
    }
    d.extend_from_slice(tail);
    d
}

/// Where the bytes after `n` items start (8-aligned).
pub fn table_tail(n: usize) -> usize {
    (36 + n * 24).next_multiple_of(8)
}

/// One raw item.
pub fn item(parent: u32, key: (u32, u16), kind: u8, value: (u32, u32)) -> [u8; 24] {
    let mut it = [0u8; 24];
    put(&mut it, 4, parent);
    put(&mut it, 8, key.0);
    it[12..14].copy_from_slice(&key.1.to_le_bytes());
    it[14] = kind;
    put(&mut it, 16, value.0);
    put(&mut it, 20, value.1);
    it
}

/// Probe 1: `n` value items in one parent chain, all sharing one key of
/// `key_len` bytes ending in `.ui`. Naively the full keys take n²/2 × key_len.
pub fn parent_chain(n: usize, key_len: usize) -> Vec<u8> {
    let key_at = table_tail(n) as u32;
    let items: Vec<[u8; 24]> =
        (0..n).map(|i| item(if i == 0 { u32::MAX } else { i as u32 - 1 }, (key_at, key_len as u16), b'v', (0, 0))).collect();
    let mut key = vec![b'k'; key_len - 3];
    key.extend_from_slice(b".ui");
    gvdb_with(&items, &key)
}

/// A serialized GResource value: `(uuay)` holding `data` zlib-compressed.
pub fn compressed_value(data: &[u8]) -> Vec<u8> {
    let mut v = (data.len() as u32).to_le_bytes().to_vec();
    v.extend_from_slice(&1u32.to_le_bytes());
    v.extend_from_slice(&miniz_oxide::deflate::compress_to_vec_zlib(data, 9));
    v.push(0);
    v.extend_from_slice(b"(uuay)");
    v
}

/// Probe 2: `n` `.ui` entries (`/0.ui`, `/1.ui`, ...) all pointing at one
/// compressed value of `size` spaces.
pub fn shared_value(n: usize, size: usize) -> Vec<u8> {
    let mut keys = Vec::new();
    let mut key_pos = Vec::new();
    for i in 0..n {
        let k = format!("/{i}.ui");
        key_pos.push((keys.len(), k.len()));
        keys.extend_from_slice(k.as_bytes());
    }
    let base = table_tail(n);
    while !(base + keys.len()).is_multiple_of(8) {
        keys.push(0);
    }
    let value_at = (base + keys.len()) as u32;
    let value = compressed_value(&vec![b' '; size]);
    let value_end = value_at + value.len() as u32;
    let items: Vec<[u8; 24]> = key_pos
        .iter()
        .map(|(off, len)| item(u32::MAX, ((base + off) as u32, *len as u16), b'v', (value_at, value_end)))
        .collect();
    keys.extend_from_slice(&value);
    gvdb_with(&items, &keys)
}

/// Probe 4: `n` list items all sharing one list of `list_len` entries.
pub fn shared_list(n: usize, list_len: usize) -> Vec<u8> {
    let list_at = table_tail(n) as u32;
    let items: Vec<[u8; 24]> = (0..n).map(|_| item(u32::MAX, (0, 0), b'L', (list_at, list_at + 4 * list_len as u32))).collect();
    gvdb_with(&items, &vec![0u8; 4 * list_len])
}

/// Probe 5: `headers` GVDB headers that all point at one table of `n`
/// empty values whose last item has an unknown type, so every walk fails
/// only at its end.
pub fn many_headers(headers: usize, n: usize) -> Vec<u8> {
    let table_at = headers * 24;
    let table_len = 12 + n * 24;
    let mut d = Vec::with_capacity(table_at + table_len);
    for h in 0..headers {
        let mut hd = [0u8; 24];
        hd[..8].copy_from_slice(b"GVariant");
        let rel = (table_at - h * 24) as u32;
        put(&mut hd, 16, rel);
        put(&mut hd, 20, rel + table_len as u32);
        d.extend_from_slice(&hd);
    }
    d.extend_from_slice(&[0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
    for i in 0..n {
        d.extend_from_slice(&item(u32::MAX, (0, 0), if i == n - 1 { b'?' } else { b'v' }, (0, 0)));
    }
    d
}

fn elf_header(shoff: u64, shnum: u16, shstrndx: u16) -> Vec<u8> {
    let mut h = vec![0u8; 64];
    h[..4].copy_from_slice(b"\x7fELF");
    h[4] = 2;
    h[5] = 1;
    h[6] = 1;
    h[0x28..0x30].copy_from_slice(&shoff.to_le_bytes());
    h[0x3a..0x3c].copy_from_slice(&64u16.to_le_bytes());
    h[0x3c..0x3e].copy_from_slice(&shnum.to_le_bytes());
    h[0x3e..0x40].copy_from_slice(&shstrndx.to_le_bytes());
    h
}

fn section_header(name: u32, kind: u32, offset: u64, size: u64, link: u32) -> [u8; 64] {
    let mut s = [0u8; 64];
    s[0..4].copy_from_slice(&name.to_le_bytes());
    s[4..8].copy_from_slice(&kind.to_le_bytes());
    s[24..32].copy_from_slice(&offset.to_le_bytes());
    s[32..40].copy_from_slice(&size.to_le_bytes());
    s[40..44].copy_from_slice(&link.to_le_bytes());
    s
}

/// Probes 6 and 7: an ELF whose string table (`strtab_len` bytes of 'a',
/// no NUL) names `sections` sections, plus a dynamic section with
/// `needed` `DT_NEEDED` entries into the same table.
pub fn long_names_elf(sections: usize, strtab_len: usize, needed: usize) -> Vec<u8> {
    let strtab_at = 64u64;
    let mut d = elf_header(0, 0, 0);
    d.extend(std::iter::repeat_n(b'a', strtab_len));
    while !d.len().is_multiple_of(8) {
        d.push(b'a');
    }
    let dyn_at = d.len() as u64;
    for _ in 0..needed {
        d.extend_from_slice(&1u64.to_le_bytes());
        d.extend_from_slice(&0u64.to_le_bytes());
    }
    d.extend_from_slice(&[0u8; 16]);
    let shoff = d.len() as u64;
    // 0: the strtab (also the section name table); 1: the dynamic section;
    // the rest: plain sections, all named at offset 0.
    d.extend_from_slice(&section_header(0, 3, strtab_at, strtab_len as u64, 0));
    d.extend_from_slice(&section_header(0, 6, dyn_at, 16 * (needed as u64 + 1), 0));
    for _ in 2..sections.max(2) {
        d.extend_from_slice(&section_header(0, 1, strtab_at, 0, 0));
    }
    let head = elf_header(shoff, sections.max(2) as u16, 0);
    d[..64].copy_from_slice(&head);
    d
}

/// `n` `.ui` entries over serialized values. Without `extend`, entry i
/// gets its own copy of `values[i % len]` at its own 8-aligned offset.
/// With `extend`, one copy of `values[0]` is followed by n copies of
/// "\0(uuay)" and entry k's range takes k of them: every range differs,
/// every start is one (H1-15's probe).
fn entries_over(n: usize, values: &[Vec<u8>], extend: bool) -> Vec<u8> {
    let mut tail = Vec::new();
    let mut key_pos = Vec::new();
    for i in 0..n {
        let k = format!("/{i}.ui");
        key_pos.push((tail.len(), k.len()));
        tail.extend_from_slice(k.as_bytes());
    }
    let base = table_tail(n);
    let mut ranges = Vec::new();
    for i in 0..n {
        while !(base + tail.len()).is_multiple_of(8) {
            tail.push(0);
        }
        let at = (base + tail.len()) as u32;
        if !extend {
            let v = &values[i % values.len()];
            tail.extend_from_slice(v);
            ranges.push((at, at + v.len() as u32));
        } else if i == 0 {
            tail.extend_from_slice(&values[0]);
            tail.extend(b"\0(uuay)".repeat(n));
            ranges = (0..n).map(|k| (at, at + (values[0].len() + 7 * k) as u32)).collect();
        }
    }
    let items: Vec<[u8; 24]> = key_pos
        .iter()
        .zip(&ranges)
        .map(|((off, len), r)| item(u32::MAX, ((base + off) as u32, *len as u16), b'v', *r))
        .collect();
    gvdb_with(&items, &tail)
}

/// `n` `.ui` entries, each with its own copy of one of `values`.
pub fn distinct_values(n: usize, values: &[Vec<u8>]) -> Vec<u8> {
    entries_over(n, values, false)
}

/// `n` `.ui` entries over one copy of `value`, entry k's range extended
/// by k copies of "\0(uuay)": every range differs, every start is one.
pub fn extended_ranges(n: usize, value: &[u8]) -> Vec<u8> {
    entries_over(n, &[value.to_vec()], true)
}

/// Set the offset and size of section header `index` in ELF `d`.
pub fn set_section(d: &mut [u8], index: usize, offset: u64, size: u64) {
    let h = u64::from_le_bytes(d[0x28..0x30].try_into().unwrap()) as usize + index * 64;
    d[h + 24..h + 32].copy_from_slice(&offset.to_le_bytes());
    d[h + 32..h + 40].copy_from_slice(&size.to_le_bytes());
}
