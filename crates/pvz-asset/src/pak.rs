//! .pak virtual filesystem.
//!
//! Clean-room translation of `src/SexyAppFramework/paklib/PakInterface.{h,cpp}`
//! (behavior spec only; original is LGPL-3.0 AND LicenseRef-PopCap).
//!
//! File format (all integers little-endian):
//! - Whole file is XOR-encrypted with the single byte `0xF7`.
//! - `u32` magic `0xBAC04AC0`, `u32` version (must be 0).
//! - Directory: repeated entries until a byte with flag `0x80` set (or EOF):
//!   - `u8` flags (only bit 0x80 is meaningful, marks end),
//!   - `u8` name_width, then `name_width` bytes of file name (backslashes
//!     normalized to '/'),
//!   - `i32` data size, `i64` file time.
//! - Data region follows the directory; each entry's data is laid back to back
//!   in directory order. Lookup keys are upper-cased normalized paths.

use std::collections::HashMap;
use std::path::Path;

/// Magic at offset 0 of every .pak file. // ref: PakInterface.cpp AddPakFile
pub const PAK_MAGIC: u32 = 0xBAC0_4AC0;
/// Directory-entry flag marking the end of the directory. // ref: FILEFLAGS_END
pub const FILEFLAGS_END: u8 = 0x80;
/// Every byte of the on-disk pak is XORed with this value. // ref: AddPakFile read loop
pub const PAK_XOR_KEY: u8 = 0xF7;

#[derive(Debug, thiserror::Error)]
pub enum PakError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("not a pak file (bad magic 0x{0:08X}, expected 0x{PAK_MAGIC:08X})")]
    BadMagic(u32),
    #[error("unsupported pak version {0} (expected 0)")]
    BadVersion(u32),
    #[error("directory entry name truncated (claims {claimed} bytes at offset {offset})")]
    TruncatedName { claimed: usize, offset: u64 },
}

/// One resource file inside a pak. // ref: class PakRecord
#[derive(Debug, Clone)]
pub struct PakRecord {
    /// Normalized lookup key, e.g. `IMAGES/LAWN/SUN.PNG`.
    pub file_name: String,
    /// Offset of the entry data within the decrypted pak bytes.
    pub start_pos: u32,
    /// Size of the entry data in bytes.
    pub size: u32,
    /// Timestamp carried in the directory entry.
    pub file_time: i64,
}

/// Decrypted in-memory image of one .pak file.
/// // ref: class PakCollection (non-LOW_MEMORY variant: whole file in RAM)
pub struct PakCollection {
    /// Whole pak file, XOR-decoded.
    pub(super) data: Vec<u8>,
}

impl PakCollection {
    /// Load and decode a pak file from disk.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, PakError> {
        let raw = std::fs::read(path)?;
        Ok(Self::from_vec(raw))
    }

    /// Decode a pak from an in-memory buffer (also used by tests).
    pub fn from_vec(raw: Vec<u8>) -> Self {
        // ref: AddPakFile: "for (size_t i = 0; i < aFileSize; i++) *aDataPtr++ ^= 0xF7;"
        let data = raw.into_iter().map(|b| b ^ PAK_XOR_KEY).collect::<Vec<u8>>();
        Self { data }
    }
}

/// A loaded pak plus the records parsed out of it (kept together so record
/// offsets always reference their own collection).
/// // ref: PakCollectionList + per-collection records
pub struct PakCollectionParsed {
    pub collection: PakCollection,
    /// (normalized key, start_pos, size, file_time)
    pub entries: Vec<PakRecord>,
    /// Record for the pak file itself (whole decrypted image).
    pub self_record: PakRecord,
}

impl PakCollectionParsed {
    /// Parse the directory of a decoded collection.
    /// // ref: AddPakFile directory walk + anOffset fixup
    pub fn parse(collection: PakCollection) -> Result<Self, PakError> {
        let data = &collection.data;
        let file_size = data.len() as u32;
        let mut off = 0usize;

        // Header. // ref: magic/version checks
        if off + 8 > data.len() {
            return Err(PakError::BadMagic(0));
        }
        let magic = u32::from_le_bytes(data[off..off + 4].try_into().unwrap());
        off += 4;
        if magic != PAK_MAGIC {
            return Err(PakError::BadMagic(magic));
        }
        let version = u32::from_le_bytes(data[off..off + 4].try_into().unwrap());
        off += 4;
        if version != 0 {
            return Err(PakError::BadVersion(version));
        }

        // Directory walk. // ref: the "for (;;)" loop reading flags/name/size/time
        struct Entry {
            name: String,
            size: u32,
            file_time: i64,
        }
        let mut entries: Vec<Entry> = Vec::new();
        loop {
            if off >= data.len() {
                break; // aCount == 0: EOF also ends the directory
            }
            let flags = data[off];
            off += 1;
            if flags & FILEFLAGS_END != 0 {
                break;
            }
            if off >= data.len() {
                break;
            }
            let name_width = data[off] as usize;
            off += 1;
            if off + name_width + 12 > data.len() {
                return Err(PakError::TruncatedName {
                    claimed: name_width,
                    offset: off as u64,
                });
            }
            let name_bytes = &data[off..off + name_width];
            off += name_width;
            let name: Vec<u8> = name_bytes
                .iter()
                .map(|&b| if b == b'\\' { b'/' } else { b })
                .collect();
            let name = String::from_utf8_lossy(&name).into_owned();
            let size =
                u32::from_le_bytes(data[off..off + 4].try_into().unwrap());
            off += 4;
            let file_time = i64::from_le_bytes(data[off..off + 8].try_into().unwrap());
            off += 8;
            entries.push(Entry {
                name,
                size,
                file_time,
            });
        }

        // Data region starts right after the directory. // ref: anOffset = FTell()
        let data_offset = off as u32;
        let mut records = Vec::with_capacity(entries.len());
        let mut pos = data_offset;
        for e in entries {
            let key = normalize_pak_path(&e.name);
            records.push(PakRecord {
                file_name: key,
                start_pos: pos,
                size: e.size,
                file_time: e.file_time,
            });
            pos += e.size;
        }

        let self_record = PakRecord {
            file_name: String::new(), // filled in by PakInterface::add_pak_file
            start_pos: 0,
            size: file_size,
            file_time: 0,
        };
        Ok(Self {
            collection,
            entries: records,
            self_record,
        })
    }
}

/// Normalize a path for pak lookup: backslashes -> '/', drop leading "./",
/// uppercase ASCII. // ref: PakInterface::NormalizePakPath (the resource-folder
/// relativization happens before entries reach us: pak-internal names are
/// already relative).
pub fn normalize_pak_path(name: &str) -> String {
    name.replace('\\', "/")
        .trim_start_matches("./")
        .to_ascii_uppercase()
}

/// Registry of pak collections mapping normalized names to records.
/// // ref: class PakInterface (mPakCollectionList + mPakRecordMap)
#[derive(Debug, Default)]
pub struct PakInterface {
    collections: Vec<PakCollection>,
    /// Normalized resource file name -> (collection index, record).
    records: HashMap<String, (usize, PakRecord)>,
}

impl PakInterface {
    pub fn new() -> Self {
        Self::default()
    }

    /// Load a .pak file from disk and register all its entries.
    /// // ref: PakInterface::AddPakFile
    pub fn add_pak_file(&mut self, path: impl AsRef<Path>) -> Result<(), PakError> {
        let path = path.as_ref();
        let collection = PakCollection::load(path)?;
        self.add_pak_bytes(collection, &path.to_string_lossy())
    }

    /// Register a pak from an in-memory encrypted buffer, keyed by a display
    /// path (used by tests and by callers that stream the file themselves).
    pub fn add_pak_bytes(
        &mut self,
        encrypted: Vec<u8>,
        display_path: &str,
    ) -> Result<(), PakError> {
        let parsed = PakCollectionParsed::parse(PakCollection::from_vec(encrypted))?;
        let PakCollectionParsed {
            collection,
            entries,
            mut self_record,
        } = parsed;

        // ref: whole-pak record registered under the normalized pak path
        let pak_key = normalize_pak_path(display_path);
        self_record.file_name = pak_key.clone();
        let idx = self.collections.len();
        self.collections.push(collection);

        // C++ std::map::emplace keeps the FIRST record on duplicate keys.
        self.records
            .entry(pak_key)
            .or_insert((idx, self_record));
        for r in entries {
            let key = r.file_name.clone();
            self.records.entry(key).or_insert((idx, r));
        }
        Ok(())
    }

    /// Read a whole resource by any-case path. Returns None if unknown.
    /// // ref: FOpen(record path) + FRead to EOF
    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        let key = normalize_pak_path(name);
        let (idx, record) = self.records.get(&key)?;
        let col = &self.collections[*idx];
        let start = record.start_pos as usize;
        let end = start + record.size as usize;
        col.data.get(start..end).map(<[u8]>::to_vec)
    }

    /// Iterate all records as (normalized name, record) pairs.
    pub fn records(&self) -> impl Iterator<Item = (&String, &PakRecord)> {
        self.records.values().map(|(_, r)| (&r.file_name, r))
    }

    /// Case-insensitive lookup helper.
    pub fn lookup(&self, name: &str) -> Option<&PakRecord> {
        self.records.get(&normalize_pak_path(name)).map(|(_, r)| r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a pak in memory following the format spec.
    fn build_test_pak(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut plain: Vec<u8> = Vec::new();
        plain.extend_from_slice(&PAK_MAGIC.to_le_bytes());
        plain.extend_from_slice(&0u32.to_le_bytes());
        let mut data: Vec<u8> = Vec::new();
        for (name, bytes) in entries {
            plain.push(0); // flags
            plain.push(name.len() as u8);
            plain.extend_from_slice(name.as_bytes());
            plain.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            plain.extend_from_slice(&0i64.to_le_bytes());
            data.extend_from_slice(bytes);
        }
        plain.push(FILEFLAGS_END);
        plain.extend_from_slice(&data);
        plain.into_iter().map(|b| b ^ PAK_XOR_KEY).collect()
    }

    #[test]
    fn normalize_uppercases_and_slashes() {
        assert_eq!(
            normalize_pak_path("images\\lawn\\sun.png"),
            "IMAGES/LAWN/SUN.PNG"
        );
        assert_eq!(normalize_pak_path("./props/props.xml"), "PROPS/PROPS.XML");
    }

    #[test]
    fn roundtrip_entries() {
        let pak = build_test_pak(&[
            ("sounds/blank.ogg", b""),
            ("images/sun.png", &[1, 2, 3, 4, 5]),
            ("properties/lawnstrings.txt", b"hello\r\nworld"),
        ]);
        let mut pi = PakInterface::new();
        pi.add_pak_bytes(pak, "MAIN.PAK").unwrap();

        assert_eq!(pi.read("images/sun.png").unwrap(), vec![1, 2, 3, 4, 5]);
        assert_eq!(pi.read("IMAGES\\SUN.PNG").unwrap(), vec![1, 2, 3, 4, 5]);
        assert_eq!(pi.read("./properties/lawnstrings.txt").unwrap(), b"hello\r\nworld");
        assert_eq!(pi.read("sounds/blank.ogg").unwrap(), Vec::<u8>::new());
        assert!(pi.read("missing.png").is_none());
    }

    #[test]
    fn bad_magic_rejected() {
        let mut raw = build_test_pak(&[("a", b"b")]);
        raw[3] ^= 0xFF; // corrupt magic through the XOR layer
        let mut pi = PakInterface::new();
        assert!(matches!(
            pi.add_pak_bytes(raw, "BAD.PAK"),
            Err(PakError::BadMagic(_))
        ));
    }

    #[test]
    fn duplicate_key_keeps_first() {
        let pak = build_test_pak(&[("dupe.txt", b"first"), ("DUPE.TXT", b"second")]);
        let mut pi = PakInterface::new();
        pi.add_pak_bytes(pak, "D.PAK").unwrap();
        assert_eq!(pi.read("dupe.txt").unwrap(), b"first".to_vec());
    }
}
