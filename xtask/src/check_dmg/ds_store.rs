//! A small reader for Finder's `.DS_Store`: the "Bud1" buddy-allocator file whose "DSDB" entry
//! roots a B-tree of records (filename, 4-byte code, 4-byte type, value). It reads only what the
//! .dmg check needs: it walks every record, keeps blob values, and decodes `Iloc` icon places.

use anyhow::{bail, ensure, Result};

/// The value of a record: a blob's bytes, or any other type (read past, not kept).
#[derive(Debug, PartialEq, Eq)]
pub enum Value {
    Blob(Vec<u8>),
    Other,
}

/// One record of the tree.
#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    pub filename: String,
    pub code: [u8; 4],
    pub value: Value,
}

/// A parsed `.DS_Store`: all its records, in tree order.
#[derive(Debug)]
pub struct DsStore {
    entries: Vec<Entry>,
}

/// A position in a block's bytes, reading big-endian values.
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.at.checked_add(n).filter(|end| *end <= self.bytes.len());
        let Some(end) = end else { bail!("unable to read {n} bytes in block") };
        let out = &self.bytes[self.at..end];
        self.at = end;
        Ok(out)
    }

    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_be_bytes(self.take(4)?.try_into()?))
    }

    fn utf16(&mut self, units: usize) -> Result<String> {
        let raw = self.take(units.saturating_mul(2))?;
        let units: Vec<u16> = raw.chunks_exact(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect();
        Ok(String::from_utf16_lossy(&units))
    }
}

/// The buddy file: its bytes, the block offsets and the table of contents.
struct Buddy<'a> {
    data: &'a [u8],
    offsets: Vec<u32>,
    toc: Vec<(Vec<u8>, u32)>,
}

impl<'a> Buddy<'a> {
    /// The bytes at `offset` (the file keeps a fixed four-byte lead-in before every address).
    fn region(&self, offset: usize, size: usize) -> &'a [u8] {
        let start = offset.saturating_add(4).min(self.data.len());
        let end = start.saturating_add(size).min(self.data.len());
        &self.data[start..end]
    }

    fn open(data: &'a [u8]) -> Result<Self> {
        let mut head = Cursor { bytes: data, at: 0 };
        let magic1 = head.u32()?;
        let magic2 = head.take(4)?;
        let offset = head.u32()?;
        let size = head.u32()?;
        let offset2 = head.u32()?;
        ensure!(magic2 == b"Bud1" && magic1 == 1, "Not a buddy file");
        ensure!(offset == offset2, "Root addresses differ");
        let mut buddy = Buddy { data, offsets: Vec::new(), toc: Vec::new() };
        let mut root = Cursor { bytes: buddy.region(offset as usize, size as usize), at: 0 };
        let count = root.u32()? as usize;
        root.u32()?;
        for _ in 0..count.div_ceil(256) * 256 {
            buddy.offsets.push(root.u32()?);
        }
        buddy.offsets.truncate(count);
        for _ in 0..root.u32()? {
            let len = root.take(1)?[0] as usize;
            let name = root.take(len)?.to_vec();
            buddy.toc.push((name, root.u32()?));
        }
        Ok(buddy)
    }

    fn block(&self, number: u32) -> Result<Cursor<'a>> {
        let Some(addr) = self.offsets.get(number as usize) else { bail!("no block {number}") };
        let (offset, size) = ((addr & !0x1f) as usize, 1usize << (addr & 0x1f));
        Ok(Cursor { bytes: self.region(offset, size), at: 0 })
    }
}

/// Read one record at the cursor.
fn read_entry(block: &mut Cursor) -> Result<Entry> {
    let units = block.u32()? as usize;
    let filename = block.utf16(units)?;
    let code: [u8; 4] = block.take(4)?.try_into()?;
    let kind: [u8; 4] = block.take(4)?.try_into()?;
    let value = match &kind {
        b"bool" => {
            block.take(1)?;
            Value::Other
        }
        b"long" | b"shor" | b"type" => {
            block.take(4)?;
            Value::Other
        }
        b"comp" | b"dutc" => {
            block.take(8)?;
            Value::Other
        }
        b"blob" => {
            let len = block.u32()? as usize;
            Value::Blob(block.take(len)?.to_vec())
        }
        b"ustr" => {
            let units = block.u32()? as usize;
            block.utf16(units)?;
            Value::Other
        }
        other => bail!("Unknown type code \"{}\"", String::from_utf8_lossy(other)),
    };
    Ok(Entry { filename, code, value })
}

/// Walk the node `number` and everything under it, in tree order. `depth` bounds a corrupt, cyclic tree.
fn walk(buddy: &Buddy, number: u32, depth: u32, out: &mut Vec<Entry>) -> Result<()> {
    ensure!(depth < 64, "the record tree is too deep");
    let mut block = buddy.block(number)?;
    let next = block.u32()?;
    let count = block.u32()?;
    for _ in 0..count {
        if next != 0 {
            let child = block.u32()?;
            walk(buddy, child, depth + 1, out)?;
        }
        out.push(read_entry(&mut block)?);
    }
    if next != 0 {
        walk(buddy, next, depth + 1, out)?;
    }
    Ok(())
}

impl DsStore {
    /// Parse the bytes of a `.DS_Store` file.
    pub fn parse(data: &[u8]) -> Result<Self> {
        let buddy = Buddy::open(data)?;
        let Some((_, superblock)) = buddy.toc.iter().find(|(name, _)| name == b"DSDB") else {
            bail!("no DSDB entry in the table of contents")
        };
        let mut sup = buddy.block(*superblock)?;
        let root = sup.u32()?;
        let mut entries = Vec::new();
        walk(&buddy, root, 0, &mut entries)?;
        Ok(DsStore { entries })
    }

    /// The first record of `filename` (compared case-insensitively) with this `code`.
    pub fn find(&self, filename: &str, code: &[u8; 4]) -> Option<&Entry> {
        let wanted = filename.to_lowercase();
        self.entries.iter().find(|e| e.filename.to_lowercase() == wanted && &e.code == code)
    }

    /// Where Finder put the icon of `filename`: `None` when it has no `Iloc` record, an error when
    /// the record is not a blob of at least two integers.
    pub fn icon_place(&self, filename: &str) -> Result<Option<(u32, u32)>> {
        let Some(entry) = self.find(filename, b"Iloc") else { return Ok(None) };
        let Value::Blob(bytes) = &entry.value else { bail!("the Iloc record of {filename} is not a blob") };
        ensure!(bytes.len() >= 8, "the Iloc record of {filename} is too short");
        let int = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        Ok(Some((int(0), int(4))))
    }
}

/// A writer for the same format, for tests: a leaf (or two-level) tree of the given records.
#[cfg(test)]
pub mod writer {
    /// An encoded record of the given type: `ustr`, `long`, or a blob.
    pub fn record(filename: &str, code: &[u8; 4], kind: &[u8; 4], value: &[u8]) -> Vec<u8> {
        let name: Vec<u16> = filename.encode_utf16().collect();
        let mut out = (name.len() as u32).to_be_bytes().to_vec();
        for unit in name {
            out.extend(unit.to_be_bytes());
        }
        out.extend(code);
        out.extend(kind);
        if kind == b"blob" {
            out.extend((value.len() as u32).to_be_bytes());
        }
        out.extend(value);
        out
    }

    /// An `Iloc` record placing `filename`'s icon at `(x, y)`, as Finder writes it.
    pub fn iloc(filename: &str, x: u32, y: u32) -> Vec<u8> {
        let mut blob = Vec::new();
        for n in [x, y, 0xffff_ffff, 0xffff_0000] {
            blob.extend(n.to_be_bytes());
        }
        record(filename, b"Iloc", b"blob", &blob)
    }

    /// A leaf node: `0, count`, then the records.
    pub fn leaf(records: &[Vec<u8>]) -> Vec<u8> {
        let mut out = vec![0, 0, 0, 0];
        out.extend((records.len() as u32).to_be_bytes());
        records.iter().for_each(|r| out.extend(r));
        out
    }

    /// An inner node: `next, count`, then `child, record` pairs.
    pub fn inner(next: u32, pairs: &[(u32, Vec<u8>)]) -> Vec<u8> {
        let mut out = next.to_be_bytes().to_vec();
        out.extend((pairs.len() as u32).to_be_bytes());
        for (child, record) in pairs {
            out.extend(child.to_be_bytes());
            out.extend(record);
        }
        out
    }

    /// The file for `nodes`: block 1 is the superblock (its root is node block 2, the first node).
    /// Each node sits in its own 4096-byte block.
    pub fn file(nodes: &[Vec<u8>]) -> Vec<u8> {
        let root_at = 2048usize;
        let node_at = |i: usize| 8192 + i * 4096;
        let mut offsets = vec![0u32, 64 | 5];
        offsets.extend((0..nodes.len()).map(|i| node_at(i) as u32 | 12));
        let mut root = Vec::new();
        root.extend((offsets.len() as u32).to_be_bytes());
        root.extend(0u32.to_be_bytes());
        for slot in 0..256 {
            root.extend(offsets.get(slot).copied().unwrap_or(0).to_be_bytes());
        }
        root.extend(1u32.to_be_bytes());
        root.push(4);
        root.extend(b"DSDB");
        root.extend(1u32.to_be_bytes());
        root.extend([0u8; 32 * 4]);
        let mut file = Vec::new();
        file.extend(1u32.to_be_bytes());
        file.extend(b"Bud1");
        for n in [root_at as u32, root.len() as u32, root_at as u32] {
            file.extend(n.to_be_bytes());
        }
        file.extend([0u8; 16]);
        file.resize(node_at(nodes.len()) + 4 + 4096, 0);
        file[root_at + 4..root_at + 4 + root.len()].copy_from_slice(&root);
        let mut sup = Vec::new();
        for n in [2u32, 0, 0, nodes.len() as u32, 4096] {
            sup.extend(n.to_be_bytes());
        }
        file[68..68 + sup.len()].copy_from_slice(&sup);
        for (i, node) in nodes.iter().enumerate() {
            file[node_at(i) + 4..node_at(i) + 4 + node.len()].copy_from_slice(node);
        }
        file
    }
}

#[cfg(test)]
mod tests {
    use super::writer::{file, iloc, inner, leaf, record};
    use super::*;

    #[test]
    fn reads_icon_places_from_a_leaf() {
        let name = record("Flashboard.app", b"note", b"ustr", &[0, 0, 0, 1, 0, 65]);
        let long = record("Flashboard.app", b"lsvC", b"long", &[0, 0, 0, 9]);
        let bytes = file(&[leaf(&[iloc("Applications", 480, 190), long, name, iloc("Flashboard.app", 180, 190)])]);
        let store = DsStore::parse(&bytes).unwrap();
        assert_eq!(store.icon_place("Flashboard.app").unwrap(), Some((180, 190)));
        assert_eq!(store.icon_place("applications").unwrap(), Some((480, 190)));
        assert_eq!(store.icon_place("Other").unwrap(), None);
    }

    #[test]
    fn walks_a_two_level_tree_in_order() {
        let child_a = leaf(&[iloc("a", 1, 2)]);
        let child_b = leaf(&[iloc("c", 5, 6)]);
        let root = inner(4, &[(3, iloc("b", 3, 4))]);
        let store = DsStore::parse(&file(&[root, child_a, child_b])).unwrap();
        let names: Vec<_> = store.entries.iter().map(|e| e.filename.as_str()).collect();
        assert_eq!(names, ["a", "b", "c"]);
        assert_eq!(store.icon_place("c").unwrap(), Some((5, 6)));
    }

    #[test]
    fn reads_every_value_type() {
        let records = [
            record("x", b"bool", b"bool", &[1]),
            record("x", b"comp", b"comp", &[0; 8]),
            record("x", b"dutc", b"dutc", &[0; 8]),
            record("x", b"type", b"type", b"abcd"),
            record("x", b"shor", b"shor", &[0; 4]),
        ];
        let store = DsStore::parse(&file(&[leaf(&records)])).unwrap();
        assert_eq!(store.entries.len(), 5);
        assert_eq!(store.find("X", b"type").unwrap().value, Value::Other);
    }

    #[test]
    fn rejects_files_that_are_not_buddy_files() {
        assert!(DsStore::parse(b"nope").is_err());
        let mut bytes = file(&[leaf(&[])]);
        bytes[4..8].copy_from_slice(b"Bud2");
        assert!(DsStore::parse(&bytes).unwrap_err().to_string().contains("Not a buddy file"));
        let unknown = file(&[leaf(&[record("x", b"abcd", b"zzzz", &[])])]);
        assert!(DsStore::parse(&unknown).unwrap_err().to_string().contains("Unknown type code"));
    }

    #[test]
    fn an_iloc_that_is_not_a_blob_is_an_error() {
        let bytes = file(&[leaf(&[record("x", b"Iloc", b"long", &[0; 4])])]);
        assert!(DsStore::parse(&bytes).unwrap().icon_place("x").is_err());
    }
}
