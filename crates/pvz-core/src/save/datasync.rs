//! `DataReader`/`DataWriter`/`DataSync` equivalents — the byte-level layer
//! every user-file record goes through.
//!
//! Clean-room translation of `src/Lawn/System/DataSync.{h,cpp}`:
//! - every scalar is little-endian (`ToLE32`/`FromLE32` are no-ops on LE
//!   hosts, byte swaps on BE hosts — the Rust port always writes LE),
//! - `ReadString`/`WriteString` = `u16` length prefix + that many raw bytes
//!   (DataSync.cpp:160-165, 394-399),
//! - `DataSync` is a single object that either reads or writes, so one
//!   `Sync*` function body serves both directions. That property is what
//!   makes the `user*.dat` format a single-source-of-truth layout, so the
//!   Rust port keeps it instead of splitting into reader/writer traits.
//!
//! Deviation (documented): the C++ `PortableSaveContext` swallows
//! `DataReaderException` and zero-fills; here reads return `DataError` and
//! the callers decide (see `player.rs` for the faithful per-block recovery).

/// Errors raised while walking a user-file record stream.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DataError {
    #[error("truncated save data (need {need} bytes, {have} available)")]
    Truncated { need: usize, have: usize },
    #[error("save string is not valid UTF-8")]
    InvalidUtf8,
    #[error("field {field} holds unknown enum value {value}")]
    BadEnum { field: &'static str, value: i32 },
    #[error("too many potted plants: {count} (max {max})")]
    TooManyPottedPlants { count: i32, max: i32 },
    #[error("too many zombatar heads: {count} (max {max})")]
    TooManyZombatarHeads { count: u32, max: u32 },
}

/// One sync cursor: reads from a byte slice or appends to a `Vec<u8>`.
/// ref: class DataSync (DataSync.h:92-152)
pub struct DataSync<'a> {
    reader: Option<&'a [u8]>,
    pos: usize,
    writer: Option<&'a mut Vec<u8>>,
    /// ref: `mVersion` — set by the record header (gUserVersion/gProfileVersion)
    version: i32,
}

impl<'a> DataSync<'a> {
    /// ref: DataSync(DataReader&)
    pub fn reader(data: &'a [u8]) -> Self {
        Self {
            reader: Some(data),
            pos: 0,
            writer: None,
            version: 0,
        }
    }

    /// ref: DataSync(DataWriter&)
    pub fn writer(out: &'a mut Vec<u8>) -> Self {
        Self {
            reader: None,
            pos: 0,
            writer: Some(out),
            version: 0,
        }
    }

    /// ref: GetReader() != nullptr
    pub fn is_reading(&self) -> bool {
        self.reader.is_some()
    }

    /// ref: SetVersion / GetVersion
    pub fn set_version(&mut self, version: i32) {
        self.version = version;
    }

    pub fn version(&self) -> i32 {
        self.version
    }

    /// Bytes consumed so far (reader) or written so far (writer).
    pub fn position(&self) -> usize {
        self.pos
    }

    /// Remaining bytes on the reader side (0 while writing).
    pub fn remaining(&self) -> usize {
        match self.reader {
            Some(data) => data.len().saturating_sub(self.pos),
            None => 0,
        }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], DataError> {
        let data = self.reader.expect("take() on a writer sync");
        if self.pos + n > data.len() {
            return Err(DataError::Truncated {
                need: n,
                have: data.len() - self.pos,
            });
        }
        let slice = &data[self.pos..self.pos + n];
        self.pos += n;
        Ok(slice)
    }

    fn put(&mut self, bytes: &[u8]) {
        let out = self.writer.as_mut().expect("put() on a reader sync");
        out.extend_from_slice(bytes);
        self.pos += bytes.len();
    }

    /// ref: SyncBytes(void*, uint32)
    pub fn sync_bytes(&mut self, dst: &mut [u8]) -> Result<(), DataError> {
        if self.is_reading() {
            dst.copy_from_slice(self.take(dst.len())?);
        } else {
            let src = dst.to_vec();
            self.put(&src);
        }
        Ok(())
    }

    pub fn sync_u8(&mut self, value: &mut u8) -> Result<(), DataError> {
        if self.is_reading() {
            *value = self.take(1)?[0];
        } else {
            self.put(&[*value]);
        }
        Ok(())
    }

    pub fn sync_u16(&mut self, value: &mut u16) -> Result<(), DataError> {
        if self.is_reading() {
            let b = self.take(2)?;
            *value = u16::from_le_bytes([b[0], b[1]]);
        } else {
            self.put(&value.to_le_bytes());
        }
        Ok(())
    }

    pub fn sync_u32(&mut self, value: &mut u32) -> Result<(), DataError> {
        if self.is_reading() {
            let b = self.take(4)?;
            *value = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        } else {
            self.put(&value.to_le_bytes());
        }
        Ok(())
    }

    /// ref: SyncUInt32(T&) over an integral type — the file always stores 32
    /// bits, the C++ template sign-extends on read via the cast.
    pub fn sync_i32(&mut self, value: &mut i32) -> Result<(), DataError> {
        let mut raw = *value as u32;
        self.sync_u32(&mut raw)?;
        if self.is_reading() {
            *value = raw as i32;
        }
        Ok(())
    }

    /// ref: SyncUInt64 — two sequential u32 halves (low first, DataSync.h/cpp
    /// sync order in PortableSaveContext::SyncUInt64), not a native u64 write.
    pub fn sync_u64(&mut self, value: &mut u64) -> Result<(), DataError> {
        let mut low = (*value & 0xFFFF_FFFF) as u32;
        let mut high = (*value >> 32) as u32;
        self.sync_u32(&mut low)?;
        self.sync_u32(&mut high)?;
        if self.is_reading() {
            *value = ((high as u64) << 32) | low as u64;
        }
        Ok(())
    }

    /// ref: SyncInt64
    pub fn sync_i64(&mut self, value: &mut i64) -> Result<(), DataError> {
        let mut raw = *value as u64;
        self.sync_u64(&mut raw)?;
        if self.is_reading() {
            *value = raw as i64;
        }
        Ok(())
    }

    pub fn sync_bool(&mut self, value: &mut bool) -> Result<(), DataError> {
        if self.is_reading() {
            *value = self.take(1)?[0] != 0;
        } else {
            self.put(&[*value as u8]);
        }
        Ok(())
    }

    pub fn sync_f32(&mut self, value: &mut f32) -> Result<(), DataError> {
        let mut raw = value.to_bits();
        self.sync_u32(&mut raw)?;
        if self.is_reading() {
            *value = f32::from_bits(raw);
        }
        Ok(())
    }

    pub fn sync_f64(&mut self, value: &mut f64) -> Result<(), DataError> {
        let mut raw = value.to_bits();
        self.sync_u64(&mut raw)?;
        if self.is_reading() {
            *value = f64::from_bits(raw);
        }
        Ok(())
    }

    /// ref: SyncString — u16 length + raw bytes (DataSync.cpp:160-165/394-399)
    pub fn sync_string(&mut self, value: &mut String) -> Result<(), DataError> {
        if self.is_reading() {
            let mut len = 0u16;
            self.sync_u16(&mut len)?;
            let bytes = self.take(len as usize)?;
            *value = String::from_utf8(bytes.to_vec()).map_err(|_| DataError::InvalidUtf8)?;
        } else {
            // ref: static_cast<uint16_t>(theStr.length()) — the length prefix
            // is truncated and exactly that many bytes are written
            let bytes = value.as_bytes();
            let len = bytes.len() as u16;
            let mut prefix = len;
            self.sync_u16(&mut prefix)?;
            self.put(&bytes[..len as usize]);
        }
        Ok(())
    }
}

/// Read a record through `f`; the whole slice must be consumed by the caller
/// contract (trailing bytes are ignored, matching the C++ memory reader).
pub fn read_record<F>(data: &[u8], f: F) -> Result<(), DataError>
where
    F: FnOnce(&mut DataSync<'_>) -> Result<(), DataError>,
{
    let mut sync = DataSync::reader(data);
    f(&mut sync)
}

/// Write a record through `f` into a fresh buffer.
pub fn write_record<F>(f: F) -> Result<Vec<u8>, DataError>
where
    F: FnOnce(&mut DataSync<'_>) -> Result<(), DataError>,
{
    let mut out = Vec::new();
    let mut sync = DataSync::writer(&mut out);
    f(&mut sync)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalars_are_little_endian() {
        let bytes = write_record(|s| {
            let mut u8v = 0x12u8;
            let mut u16v = 0x3456u16;
            let mut u32v = 0x789A_BCDEu32;
            let mut i32v = -2i32;
            s.sync_u8(&mut u8v)?;
            s.sync_u16(&mut u16v)?;
            s.sync_u32(&mut u32v)?;
            s.sync_i32(&mut i32v)
        })
        .unwrap();
        assert_eq!(
            bytes,
            vec![0x12, 0x56, 0x34, 0xDE, 0xBC, 0x9A, 0x78, 0xFE, 0xFF, 0xFF, 0xFF]
        );
    }

    #[test]
    fn i64_is_low_half_first() {
        let bytes = write_record(|s| {
            let mut v = 0x1122_3344_5566_7788i64;
            s.sync_i64(&mut v)
        })
        .unwrap();
        assert_eq!(bytes, vec![0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11]);
    }

    #[test]
    fn bool_is_one_byte() {
        let bytes = write_record(|s| {
            let mut t = true;
            let mut f = false;
            s.sync_bool(&mut t)?;
            s.sync_bool(&mut f)
        })
        .unwrap();
        assert_eq!(bytes, vec![1, 0]);
        let mut t = false;
        let mut f = true;
        read_record(&bytes, |s| {
            s.sync_bool(&mut t)?;
            s.sync_bool(&mut f)
        })
        .unwrap();
        assert!(t);
        assert!(!f);
    }

    #[test]
    fn string_roundtrip_and_layout() {
        let bytes = write_record(|s| {
            let mut name = String::from("Crazy Dave");
            s.sync_string(&mut name)
        })
        .unwrap();
        // u16 length then raw bytes, no NUL terminator
        assert_eq!(&bytes[..2], &10u16.to_le_bytes());
        assert_eq!(&bytes[2..], b"Crazy Dave");

        let mut out = String::new();
        read_record(&bytes, |s| s.sync_string(&mut out)).unwrap();
        assert_eq!(out, "Crazy Dave");
    }

    #[test]
    fn empty_string_is_two_zero_bytes() {
        let bytes = write_record(|s| {
            let mut name = String::new();
            s.sync_string(&mut name)
        })
        .unwrap();
        assert_eq!(bytes, vec![0, 0]);
    }

    #[test]
    fn truncation_reports_need_and_have() {
        let err = read_record(&[1, 2, 3], |s| {
            let mut v = 0u32;
            s.sync_u32(&mut v)
        })
        .unwrap_err();
        assert_eq!(err, DataError::Truncated { need: 4, have: 3 });
    }

    #[test]
    fn invalid_utf8_string_is_rejected() {
        let err = read_record(&[1, 0, 0xFF], |s| {
            let mut v = String::new();
            s.sync_string(&mut v)
        })
        .unwrap_err();
        assert_eq!(err, DataError::InvalidUtf8);
    }

    #[test]
    fn version_roundtrips_through_the_sync() {
        let mut sync = DataSync::reader(&[]);
        sync.set_version(12);
        assert_eq!(sync.version(), 12);
        assert!(sync.is_reading());
        let mut out = Vec::new();
        let sync = DataSync::writer(&mut out);
        assert!(!sync.is_reading());
    }
}
