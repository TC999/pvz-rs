//! MO3 delta / delta-prediction sample unpacking.
//!
//! Faithful port of MO3Delta8BitParams / MO3Delta16BitParams and
//! UnpackMO3DeltaSample / UnpackMO3DeltaPredictionSample
//! (Load_mo3.cpp:566-713). These decode a sample's own bit stream (separate
//! from the container LZ stream).

use std::fmt;

/// Bit-reader over a sample chunk; mirrors READ_CTRL_BIT's stream semantics.
/// ref: READ_CTRL_BIT (Load_mo3.cpp:375-389)
struct SampleBitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bits: u16,
}

impl<'a> SampleBitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        SampleBitReader {
            data,
            pos: 0,
            bits: 0,
        }
    }

    fn read_bit(&mut self) -> Option<i8> {
        self.bits <<= 1;
        let carry = if self.bits > 0xFF { 1 } else { 0 };
        self.bits &= 0xFF;
        if self.bits == 0 {
            let b = *self.data.get(self.pos)?;
            self.pos += 1;
            self.bits = ((b as u16) << 1) | 1;
            let carry = if self.bits > 0xFF { 1 } else { 0 };
            self.bits &= 0xFF;
            Some(carry)
        } else {
            Some(carry)
        }
    }
}

/// Unpack failure: the sample's bit stream ended prematurely.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeltaDecodeError;
impl fmt::Display for DeltaDecodeError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "unexpected end of MO3 delta stream")
    }
}
impl std::error::Error for DeltaDecodeError {}

/// Signed integer sample type used as the decode accumulator's output.
trait IntSample: Copy + Default {
    fn from_masked(v: i64) -> Self;
    fn to_i64(self) -> i64;
    fn min() -> i64;
    fn max() -> i64;
}
impl IntSample for i8 {
    fn from_masked(v: i64) -> i8 {
        v as i8
    }
    fn to_i64(self) -> i64 {
        self as i64
    }
    fn min() -> i64 {
        i8::MIN as i64
    }
    fn max() -> i64 {
        i8::MAX as i64
    }
}
impl IntSample for i16 {
    fn from_masked(v: i64) -> i16 {
        v as i16
    }
    fn to_i64(self) -> i64 {
        self as i64
    }
    fn min() -> i64 {
        i16::MIN as i64
    }
    fn max() -> i64 {
        i16::MAX as i64
    }
}

/// Parameters describing one delta bit-width.
trait DeltaKind {
    const MASK: i64;
    const SHIFT: i64;
    const DH_INIT: i64;
    fn decode(reader: &mut SampleBitReader, dh: i64, val: &mut i64) -> Option<()>;
}

/// 8-bit delta parameters. ref: MO3Delta8BitParams (Load_mo3.cpp:566-582)
struct Delta8;
impl DeltaKind for Delta8 {
    const MASK: i64 = 0xFF;
    const SHIFT: i64 = 7;
    const DH_INIT: i64 = 4;
    fn decode(reader: &mut SampleBitReader, _dh: i64, val: &mut i64) -> Option<()> {
        loop {
            let a = reader.read_bit()?;
            *val = ((*val << 1) + a as i64) & Self::MASK;
            let b = reader.read_bit()?;
            if b == 0 {
                break;
            }
        }
        Some(())
    }
}

/// 16-bit delta parameters. ref: MO3Delta16BitParams (Load_mo3.cpp:584-613)
struct Delta16;
impl DeltaKind for Delta16 {
    const MASK: i64 = 0xFFFF;
    const SHIFT: i64 = 15;
    const DH_INIT: i64 = 8;
    fn decode(reader: &mut SampleBitReader, dh: i64, val: &mut i64) -> Option<()> {
        if dh < 5 {
            loop {
                let a = reader.read_bit()?;
                *val = ((*val << 1) + a as i64) & Self::MASK;
                let b = reader.read_bit()?;
                *val = ((*val << 1) + b as i64) & Self::MASK;
                let c = reader.read_bit()?;
                if c == 0 {
                    break;
                }
            }
        } else {
            loop {
                let a = reader.read_bit()?;
                *val = ((*val << 1) + a as i64) & Self::MASK;
                let b = reader.read_bit()?;
                if b == 0 {
                    break;
                }
            }
        }
        Some(())
    }
}

fn unpack_impl<K: DeltaKind, S: IntSample, const PREDICT: bool>(
    dst: &mut [S],
    source: &[u8],
    length: usize,
    num_channels: usize,
) -> Result<usize, DeltaDecodeError> {
    let mut reader = SampleBitReader::new(source);
    let mut dh = K::DH_INIT;
    let mut previous: S = S::default();
    let mut next: i64 = 0;

    for chn in 0..num_channels {
        let mut p = chn;
        let end = length.saturating_mul(num_channels);
        while p < end {
            let mut val: i64 = 0;
            K::decode(&mut reader, dh, &mut val).ok_or(DeltaDecodeError)?;
            let mut cl = dh;
            while cl > 0 {
                let b = reader.read_bit().ok_or(DeltaDecodeError)?;
                val = ((val << 1) + b as i64) & K::MASK;
                cl -= 1;
            }
            let mut cl = 1;
            if val >= 4 {
                cl = K::SHIFT;
                while (((1i64 << cl) & val) == 0) && cl > 1 {
                    cl -= 1;
                }
            }
            dh = (dh + cl) >> 1;
            let carry = val & 1;
            val >>= 1;
            if carry == 0 {
                val = !val & K::MASK;
            }
            if PREDICT {
                let delta = S::from_masked(val).to_i64();
                val = (val + next) & K::MASK;
                dst[p] = S::from_masked(val);
                let sval = S::from_masked(val).to_i64();
                next = (sval << 1) + (delta >> 1) - previous.to_i64();
                next = next.clamp(S::min(), S::max());
                previous = S::from_masked(sval);
            } else {
                val = (val + previous.to_i64()) & K::MASK;
                dst[p] = S::from_masked(val);
                previous = S::from_masked(val);
            }
            p += num_channels;
        }
    }
    Ok(reader.pos)
}

/// Unpack a delta-compressed 8-bit sample.
/// ref: UnpackMO3DeltaSample<MO3Delta8BitParams> (Load_mo3.cpp:1663-1665)
pub fn unpack_mo3_delta_8(
    dst: &mut [i8],
    source: &[u8],
    length: usize,
    num_channels: usize,
) -> Result<usize, DeltaDecodeError> {
    unpack_impl::<Delta8, i8, false>(dst, source, length, num_channels)
}

/// Unpack a delta-compressed 16-bit sample.
/// ref: UnpackMO3DeltaSample<MO3Delta16BitParams> (Load_mo3.cpp:1663-1665)
pub fn unpack_mo3_delta_16(
    dst: &mut [i16],
    source: &[u8],
    length: usize,
    num_channels: usize,
) -> Result<usize, DeltaDecodeError> {
    unpack_impl::<Delta16, i16, false>(dst, source, length, num_channels)
}

/// Unpack a delta-prediction-compressed 8-bit sample.
/// ref: UnpackMO3DeltaPredictionSample<MO3Delta8BitParams> (Load_mo3.cpp:1671-1674)
pub fn unpack_mo3_delta_prediction_8(
    dst: &mut [i8],
    source: &[u8],
    length: usize,
    num_channels: usize,
) -> Result<usize, DeltaDecodeError> {
    unpack_impl::<Delta8, i8, true>(dst, source, length, num_channels)
}

/// Unpack a delta-prediction-compressed 16-bit sample.
/// ref: UnpackMO3DeltaPredictionSample<MO3Delta16BitParams> (Load_mo3.cpp:1671-1674)
pub fn unpack_mo3_delta_prediction_16(
    dst: &mut [i16],
    source: &[u8],
    length: usize,
    num_channels: usize,
) -> Result<usize, DeltaDecodeError> {
    unpack_impl::<Delta16, i16, true>(dst, source, length, num_channels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncated_stream_is_error() {
        let mut out = [0i8; 4];
        assert!(unpack_mo3_delta_8(&mut out, &[], 4, 1).is_err());
        assert!(unpack_mo3_delta_16(&mut [0i16; 4], &[], 4, 1).is_err());
        assert!(unpack_mo3_delta_prediction_8(&mut out, &[], 4, 1).is_err());
        assert!(unpack_mo3_delta_prediction_16(&mut [0i16; 4], &[], 4, 1).is_err());
    }

    #[test]
    fn short_stream_is_error() {
        let mut out = [0i8; 4];
        assert!(unpack_mo3_delta_8(&mut out, &[0xFF], 4, 1).is_err());
    }
}
