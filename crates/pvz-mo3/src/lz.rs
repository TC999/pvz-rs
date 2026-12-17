//! The MO3 LZ decompressor.
//!
//! Faithful port of MO3FileReaderBuffer::InternalReadContinue
//! (Load_mo3.cpp:408-563). Control-bit stream:
//! - a 0 bit means literal: the next source byte is copied verbatim
//! - a 1 bit means a compressed run follows; length / offset use a
//!   variable-length control encoding with a relative back-reference
//!   (offset stored as ~x, so it is always negative).
//!
//! The C++ original is a lazily-filled unseekable buffer; here it is modelled
//! as an incremental filler over a Vec<u8>. The state machine fields
//! (data, str_len, str_offset) survive across fill() calls so a partial
//! string copy can be resumed.

use std::fmt;

/// A decoded run (back-reference) is only legal inside the already-produced
/// output window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LzDecodeError {
    /// Ran out of compressed source bytes before producing the target size.
    Eof,
    /// Corrupt control stream (invalid back-reference / overlong run).
    Corrupt,
}

impl fmt::Display for LzDecodeError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            LzDecodeError::Eof => write!(f, "unexpected end of MO3 LZ stream"),
            LzDecodeError::Corrupt => write!(f, "corrupt MO3 LZ stream"),
        }
    }
}

impl std::error::Error for LzDecodeError {}

/// Decompressed music-data buffer (equal to the target size on success).
pub type UnpackedBuffer = Vec<u8>;

/// Incremental MO3 LZ decompressor over a byte slice.
///
/// ref: class MO3FileReaderBuffer (Load_mo3.cpp:408-563)
pub struct Mo3Lz<'a> {
    source: &'a [u8],
    pos: usize,
    target_size: usize,
    suggested_reserve: usize,
    broken: bool,
    // state machine fields (persist across fill() calls)
    data: u16,
    str_len: i32,
    str_offset: i32,
    total_remain: usize,
    out: Vec<u8>,
}

impl<'a> Mo3Lz<'a> {
    /// target_size: total expected unpacked size. suggested_reserve: hint for
    /// the initial buffer capacity (kept for parity with the C++ original).
    pub fn new(source: &'a [u8], target_size: usize, suggested_reserve: usize) -> Self {
        Mo3Lz {
            source,
            pos: 0,
            target_size,
            suggested_reserve,
            broken: false,
            data: 0,
            str_len: 0,
            str_offset: 0,
            total_remain: target_size,
            out: Vec::new(),
        }
    }

    /// Read one source byte; None on underflow.
    fn read_source_byte(&mut self) -> Option<u8> {
        let b = *self.source.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }

    /// True once all target_size bytes were produced without error.
    /// ref: MO3FileReaderBuffer::UnpackedSuccessfully (Load_mo3.cpp:419-422)
    #[inline]
    pub fn complete(&self) -> bool {
        self.total_remain == 0 && !self.broken
    }

    #[inline]
    pub fn broken(&self) -> bool {
        self.broken
    }

    /// Absolute source position after decompression (needed for pre-v5 MO3 to
    /// locate the sample-data start).
    /// ref: MO3FileReaderBuffer::SourcePosition (Load_mo3.cpp:424-427)
    #[inline]
    pub fn source_position(&self) -> usize {
        self.pos
    }

    /// Bytes produced so far.
    #[inline]
    pub fn output(&self) -> &[u8] {
        &self.out
    }

    /// One control bit. 1 means compressed, 0 means literal.
    /// ref: READ_CTRL_BIT (Load_mo3.cpp:375-389)
    #[inline]
    fn read_ctrl_bit(&mut self, data: &mut u16, carry: &mut i8) -> Result<(), LzDecodeError> {
        *data <<= 1;
        *carry = if *data > 0xFF { 1 } else { 0 };
        *data &= 0xFF;
        if *data == 0 {
            let next = self.read_source_byte().ok_or(LzDecodeError::Eof)?;
            *data = ((next as u16) << 1) | 1;
            *carry = if *data > 0xFF { 1 } else { 0 };
            *data &= 0xFF;
        }
        Ok(())
    }

    /// Variable-length length code; the most significant bit of each pair is 1.
    /// ref: DECODE_CTRL_BITS (Load_mo3.cpp:396-405)
    fn decode_ctrl_bits(
        &mut self,
        str_len: &mut i32,
        data: &mut u16,
        carry: &mut i8,
    ) -> Result<(), LzDecodeError> {
        *str_len = str_len.wrapping_add(1);
        loop {
            self.read_ctrl_bit(data, carry)?;
            *str_len = str_len.wrapping_shl(1) + *carry as i32;
            self.read_ctrl_bit(data, carry)?;
            if *carry == 0 {
                break;
            }
        }
        Ok(())
    }

    /// Append a back-reference copy of copy_len bytes starting at
    /// out.len() - copy_len + str_offset. Bytes are copied front-to-back so
    /// overlapping sources (e.g. offset -1) expand like RLE.
    /// ref: the two "Copy previous string" blocks (Load_mo3.cpp:528-540)
    fn append_backref(&mut self, copy_len: usize, str_offset: i32) {
        // C++: expand first, then src = cend() - copyLen + strOffset (which is
        // old_len + strOffset), dst = old_len. Copy front-to-back.
        let base = self.out.len();
        let src0 = base as i64 + str_offset as i64;
        self.out.resize(base + copy_len, 0u8);
        for i in 0..copy_len {
            let v = self.out[(src0 + i as i64) as usize];
            self.out[base + i] = v;
        }
    }

    /// Incrementally decompress up to suggested more bytes.
    /// ref: MO3FileReaderBuffer::InternalReadContinue (Load_mo3.cpp:435-548)
    pub fn fill(&mut self, suggested: usize) -> Result<(), LzDecodeError> {
        if suggested == 0 || self.target_size == 0 || self.broken {
            return Ok(());
        }
        let mut remain = self.total_remain.min(suggested);

        if self.out.is_empty() {
            // First byte is always read verbatim.
            self.out
                .reserve(self.target_size.min(self.suggested_reserve));
            let b = self.read_source_byte().ok_or(LzDecodeError::Eof)?;
            self.out.push(b);
            self.total_remain -= 1;
            remain -= 1;
        }

        let mut str_len = self.str_len;
        if str_len != 0 {
            // Previous string copy is still in progress.
            let copy_len = (str_len as usize).min(remain);
            self.total_remain -= copy_len;
            remain -= copy_len;
            str_len -= copy_len as i32;
            self.append_backref(copy_len, self.str_offset);
        }

        let mut data: u16 = self.data;
        let mut carry: i8 = 0; // x86 carry
        while remain > 0 {
            self.read_ctrl_bit(&mut data, &mut carry)?;
            if carry == 0 {
                // literal byte
                let b = self.read_source_byte().ok_or(LzDecodeError::Eof)?;
                self.out.push(b);
                self.total_remain -= 1;
                remain -= 1;
            } else {
                // compressed bytes follow
                let mut length_adjust: u8 = 0;
                self.decode_ctrl_bits(&mut str_len, &mut data, &mut carry)?;
                str_len -= 3;
                if str_len < 0 {
                    // reuse the same previous relative LZ pointer
                    str_len += 1;
                } else {
                    let b = self.read_source_byte().ok_or(LzDecodeError::Eof)?;
                    self.str_offset = str_len.wrapping_shl(8) | b as i32;
                    str_len = 0;
                    self.str_offset = !self.str_offset;
                    if self.str_offset < -1280 {
                        length_adjust += 1;
                    }
                    length_adjust += 1; // length is always at least 1
                    if self.str_offset < -32000 {
                        length_adjust += 1;
                    }
                }
                // A back-reference must point into already-produced output.
                if self.str_offset >= 0 || -(self.out.len() as i64) > self.str_offset as i64 {
                    self.broken = true;
                    return Ok(());
                }

                // next 2 bits are part of str_len
                self.read_ctrl_bit(&mut data, &mut carry)?;
                str_len = str_len.wrapping_shl(1) + carry as i32;
                self.read_ctrl_bit(&mut data, &mut carry)?;
                str_len = str_len.wrapping_shl(1) + carry as i32;
                if str_len == 0 {
                    self.decode_ctrl_bits(&mut str_len, &mut data, &mut carry)?;
                    str_len += 2;
                }
                str_len += length_adjust as i32;

                if str_len <= 0 || self.total_remain < str_len as usize {
                    self.broken = true;
                    return Ok(());
                }

                let copy_len = (str_len as usize).min(remain);
                self.total_remain -= copy_len;
                remain -= copy_len;
                str_len -= copy_len as i32;
                self.append_backref(copy_len, self.str_offset);
            }
        }

        self.data = data;
        self.str_len = str_len;
        // Premature EOF or corrupted stream?
        if remain != 0 {
            self.broken = true;
        }
        Ok(())
    }

    /// Decompress the whole stream; fails if it never completes.
    pub fn read_all(mut self) -> Result<UnpackedBuffer, LzDecodeError> {
        loop {
            self.fill(self.target_size.saturating_sub(self.out.len()).max(1))?;
            if self.broken {
                return Err(LzDecodeError::Corrupt);
            }
            if self.complete() {
                return Ok(self.out);
            }
            if self.total_remain != 0 && self.pos >= self.source.len() {
                return Err(LzDecodeError::Eof);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(target_size: usize, bytes: &[u8]) -> Result<UnpackedBuffer, LzDecodeError> {
        Mo3Lz::new(bytes, target_size, 1024).read_all()
    }

    #[test]
    fn empty_target_produces_empty() {
        assert_eq!(decode(0, &[]).unwrap(), Vec::<u8>::new());
    }

    #[test]
    fn literal_only_stream() {
        // Output A,B,C. First byte is a verbatim literal; remaining control
        // bits are 0,0 packed into 0x00; then literal bytes B,C.
        let bytes = [0x41u8, 0x00, 0x42, 0x43];
        assert_eq!(decode(3, &bytes).unwrap(), b"ABC");
    }

    #[test]
    fn back_reference_stream() {
        // Output A,B,C,D then repeat the previous 4 bytes.
        // control bits: literal(0) literal(0) literal(0) compressed(1)
        //               DECODE_CTRL_BITS len=3 -> bits (1,0)
        //               offset low byte 0x03 (~3 == -4)
        //               2 bits len=3 -> bits (1,1)
        // total control bits = 00011011 = 0x1B
        let bytes = [0x41u8, 0x1B, 0x42, 0x43, 0x44, 0x03];
        assert_eq!(decode(8, &bytes).unwrap(), b"ABCDABCD");
    }

    #[test]
    fn eof_when_source_too_short() {
        let bytes = [0x41u8, 0x00, 0x42]; // claims 3 output bytes, no 3rd literal
        assert!(decode(3, &bytes).is_err());
    }

    #[test]
    fn invalid_back_reference_is_corrupt() {
        // Produce 1 literal byte, then a reference with offset ~2 = -3 and a
        // length that needs at least 3 bytes; only 1 byte exists -> corrupt.
        let bytes = [0x41u8, 0b1000_0000, 0x02];
        assert!(decode(4, &bytes).is_err());
    }

    #[test]
    fn cross_fill_resume_state() {
        let input: Vec<u8> = (0..64u8)
            .map(|i| i.wrapping_mul(7).wrapping_add(1))
            .collect();
        // First byte verbatim; then 63 literals. A zero control byte supplies
        // 8 zero control bits, so each 8-literal group interleaves a control
        // byte with 8 data bytes exactly as the decoder consumes them.
        let mut enc: Vec<u8> = Vec::new();
        enc.push(input[0]);
        let mut i = 0usize;
        while i < 63 {
            let group = (63 - i).min(8);
            enc.push(0x00);
            for _ in 0..group {
                enc.push(input[i + 1]);
                i += 1;
            }
        }

        let full = decode(64, &enc).unwrap();
        assert_eq!(full, input);

        let mut lz = Mo3Lz::new(&enc, 64, 1024);
        lz.fill(7).unwrap();
        assert_eq!(lz.output().len(), 7);
        lz.fill(64).unwrap();
        assert!(lz.complete());
        assert_eq!(lz.output(), input);
    }
}
