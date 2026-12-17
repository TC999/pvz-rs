//! The 8-byte MO3 container header (file-level).
//! ref: struct MO3ContainerHeader (Load_mo3.cpp:792-799)

use crate::cursor::Cursor;
use crate::{MAX_MUSIC_SIZE, MO3_MAGIC};

/// 8-byte MO3 container header: magic + version + unpacked music-data size.
/// ref: struct MO3ContainerHeader (Load_mo3.cpp:792-799)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mo3ContainerHeader {
    pub magic: [u8; 3],  // must be b"MO3"
    pub version: u8,     // 0..=5
    pub music_size: u32, // unpacked size of the compressed music chunk
}

impl Mo3ContainerHeader {
    /// ref: MPT_BINARY_STRUCT(MO3ContainerHeader, 8)
    pub const SIZE: usize = 8;

    pub fn parse(cur: &mut Cursor) -> Option<Self> {
        let mut magic = [0u8; 3];
        magic.copy_from_slice(cur.peek_bytes(3)?);
        cur.skip(3);
        let version = cur.read_u8()?;
        let music_size = cur.read_u32_le()?;
        Some(Mo3ContainerHeader {
            magic,
            version,
            music_size,
        })
    }

    /// ref: ValidateHeader (Load_mo3.cpp:802-819)
    ///
    /// - magic must be `"MO3"`
    /// - music data size must be strictly larger than the module header and
    ///   below the 512 MB safeguard (the LZ window can otherwise blow up a few
    ///   dozen bytes into gigantic ranges)
    /// - version must be 0..=5
    pub fn validate(&self) -> bool {
        self.magic == MO3_MAGIC
            && self.music_size > crate::header::Mo3FileHeader::SIZE as u32
            && self.music_size < MAX_MUSIC_SIZE
            && self.version <= 5
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cursor::Cursor;

    #[test]
    fn parse_and_validate_ok() {
        let bytes = [
            b'M', b'O', b'3', 3u8, // version 3
            0x00, 0x10, 0x00, 0x00, // music_size = 4096
        ];
        let mut cur = Cursor::new(&bytes);
        let h = Mo3ContainerHeader::parse(&mut cur).expect("parse");
        assert!(h.validate());
        assert_eq!(h.version, 3);
        assert_eq!(h.music_size, 4096);
        assert_eq!(cur.position(), 8);
    }

    #[test]
    fn validate_rejects_bad_magic() {
        let bytes = [b'X', b'O', b'3', 3u8, 0x00, 0x10, 0x00, 0x00];
        let mut cur = Cursor::new(&bytes);
        let h = Mo3ContainerHeader::parse(&mut cur).expect("parse");
        assert!(!h.validate());
    }

    #[test]
    fn validate_rejects_bad_size() {
        // music_size == 422 (must be strictly larger than the module header)
        let bytes = [b'M', b'O', b'3', 3u8, 0xA6, 0x01, 0x00, 0x00];
        let mut cur = Cursor::new(&bytes);
        let h = Mo3ContainerHeader::parse(&mut cur).expect("parse");
        assert!(!h.validate());
    }

    #[test]
    fn validate_rejects_version_over_5() {
        let bytes = [b'M', b'O', b'3', 6u8, 0x00, 0x10, 0x00, 0x00];
        let mut cur = Cursor::new(&bytes);
        let h = Mo3ContainerHeader::parse(&mut cur).expect("parse");
        assert!(!h.validate());
    }
}
