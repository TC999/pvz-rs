// SPDX-License-Identifier: LGPL-3.0-or-later
//! Decoding of resource text buffers to UTF-8.
//!
//! Clean-room translation of `Buffer::ToUTF8String`
//! (`src/SexyAppFramework/misc/Buffer.cpp:181-213`): a UTF-8 BOM is stripped,
//! UTF-16LE/BE with a BOM is converted, valid UTF-8 passes through unchanged,
//! and anything else is interpreted as Windows-1252. The Chinese game data
//! stores `properties/LawnStrings.txt` as UTF-16LE, so the app's string table
//! and font descriptors both have to go through this instead of
//! `from_utf8_lossy`.

/// Windows-1252 bytes 0x80-0x9F to Unicode code points.
/// ref: Buffer.cpp:52-57 `WIN1252_TO_UNICODE`.
const WIN1252_TO_UNICODE: [u32; 32] = [
    0x20AC, 0x0081, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021,
    0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x008D, 0x017D, 0x008F,
    0x0090, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x009D, 0x017E, 0x0178,
];

/// Decode a resource buffer to UTF-8 text, mirroring `Buffer::ToUTF8String`.
/// Returns `None` when a UTF-16 buffer has an odd byte count or invalid
/// surrogate pairs, matching the C++ conversion failure.
pub fn decode_text(bytes: &[u8]) -> Option<String> {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        // ref: Buffer.cpp:186-190 -- UTF-8 BOM, strip it
        return Some(String::from_utf8_lossy(&bytes[3..]).into_owned());
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        // ref: Buffer.cpp:193-195 -- UTF-16LE
        if (bytes.len() - 2) % 2 != 0 {
            return None;
        }
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16(&units).ok();
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        // ref: Buffer.cpp:196-198 -- UTF-16BE
        if (bytes.len() - 2) % 2 != 0 {
            return None;
        }
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16(&units).ok();
    }
    if std::str::from_utf8(bytes).is_ok() {
        // ref: Buffer.cpp:199-201 -- valid UTF-8 passes through
        return Some(String::from_utf8_lossy(bytes).into_owned());
    }
    // ref: Buffer.cpp:202-204 + Win1252ToUTF8 (124-151)
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        let cp = match b {
            0x00..=0x7F => b as u32,
            0x80..=0x9F => WIN1252_TO_UNICODE[(b - 0x80) as usize],
            _ => b as u32,
        };
        out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_utf8_bom() {
        assert_eq!(decode_text(b"\xEF\xBB\xBFhi").as_deref(), Some("hi"));
    }

    #[test]
    fn decodes_utf16le_with_bom() {
        // "\u4e2d\u6587" little-endian
        let bytes = [0xFF, 0xFE, 0x2D, 0x4E, 0x87, 0x65];
        assert_eq!(decode_text(&bytes).as_deref(), Some("中文"));
    }

    #[test]
    fn decodes_utf16be_with_bom() {
        let bytes = [0xFE, 0xFF, 0x4E, 0x2D, 0x65, 0x87];
        assert_eq!(decode_text(&bytes).as_deref(), Some("中文"));
    }

    #[test]
    fn odd_utf16_is_rejected() {
        assert!(decode_text(&[0xFF, 0xFE, 0x41]).is_none());
    }

    #[test]
    fn invalid_utf8_falls_back_to_win1252() {
        // 0x80 = euro sign, 0xE9 = e-acute
        assert_eq!(decode_text(&[0x80, 0xE9]).as_deref(), Some("€é"));
    }
}