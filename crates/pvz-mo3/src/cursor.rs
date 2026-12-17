//! Minimal little-endian read cursor over a byte slice.
//!
//! Mirrors the read surface of `FileReader` (common/FileReader.h) that the MO3
//! loader actually uses. Every read is bounds-checked and returns `None` (or
//! `false`) on underflow instead of panicking.

/// Bounds-checked little-endian read cursor over `&[u8]`.
#[derive(Debug, Clone)]
pub struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    /// Wrap an existing slice. `pos` clamps to `data.len()`.
    #[inline]
    pub fn new(data: &'a [u8]) -> Self {
        Cursor { data, pos: 0 }
    }

    #[inline]
    pub fn with_pos(data: &'a [u8], pos: usize) -> Self {
        Cursor {
            data,
            pos: pos.min(data.len()),
        }
    }

    #[inline]
    pub fn position(&self) -> usize {
        self.pos
    }

    #[inline]
    pub fn length(&self) -> usize {
        self.data.len()
    }

    #[inline]
    pub fn can_read(&self, n: usize) -> bool {
        self.data.len() - self.pos >= n
    }

    #[inline]
    pub fn seek(&mut self, pos: usize) -> bool {
        if pos <= self.data.len() {
            self.pos = pos;
            true
        } else {
            false
        }
    }

    #[inline]
    pub fn skip(&mut self, n: usize) -> bool {
        if self.data.len() - self.pos >= n {
            self.pos += n;
            true
        } else {
            false
        }
    }

    /// Bytes from the current position to the end.
    #[inline]
    pub fn remaining(&self) -> &'a [u8] {
        &self.data[self.pos..]
    }

    /// Read one byte.
    #[inline]
    pub fn read_u8(&mut self) -> Option<u8> {
        let b = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }

    /// Read `n` bytes into a heap buffer (borrowed, then copied on read).
    #[inline]
    pub fn read_bytes(&mut self, n: usize) -> Option<Vec<u8>> {
        let end = self.pos.checked_add(n)?;
        let out = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(out.to_vec())
    }

    /// Peek `n` bytes without advancing.
    #[inline]
    pub fn peek_bytes(&self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        self.data.get(self.pos..end)
    }

    #[inline]
    pub fn read_u16_le(&mut self) -> Option<u16> {
        let b = self.peek_bytes(2)?;
        self.pos += 2;
        Some(u16::from_le_bytes([b[0], b[1]]))
    }

    #[inline]
    pub fn read_u32_le(&mut self) -> Option<u32> {
        let b = self.peek_bytes(4)?;
        self.pos += 4;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    #[inline]
    pub fn read_i8(&mut self) -> Option<i8> {
        self.read_u8().map(|b| b as i8)
    }

    #[inline]
    pub fn read_i16_le(&mut self) -> Option<i16> {
        self.read_u16_le().map(|v| v as i16)
    }

    #[inline]
    pub fn read_i32_le(&mut self) -> Option<i32> {
        self.read_u32_le().map(|v| v as i32)
    }

    /// Read a null-terminated string (max `max_len` bytes); consumes the
    /// terminator. Mirrors `FileReader::ReadNullString`.
    pub fn read_null_string(&mut self, max_len: usize) -> Option<String> {
        let start = self.pos;
        let mut end = start;
        let data = self.data;
        while end < data.len() && data[end] != 0 && (end - start) < max_len {
            end += 1;
        }
        let slice = &data[start..end];
        // Consume up to and including the terminator if present.
        self.pos = if end < data.len() { end + 1 } else { end };
        Some(String::from_utf8_lossy(slice).into_owned())
    }
}
