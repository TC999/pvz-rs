//! MPEG (MP3) sample decoding.
//!
//! Faithful port of the MO3 MP3 path (Load_mo3.cpp:1989-2021): parse the first
//! MPEG frame with MPEGFrame, drop a leading LAME/Info frame when it counts
//! towards the encoder delay, decode with the `mp3` crate, then trim the
//! encoder delay (in bytes).
//! ref: MPEGFrame.cpp for the header tables.

/// Error decoding an MP3 stream.
#[derive(Debug)]
pub struct MpegError(pub String);
impl std::fmt::Display for MpegError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "mpeg decode error: {}", self.0)
    }
}
impl std::error::Error for MpegError {}

// Samples per frame - MPEG version and layer. ref: MPEGFrame.cpp:19-23
const SAMPLES_PER_FRAME: [[u16; 3]; 2] = [
    [384, 1152, 1152], // MPEG 1
    [384, 1152, 576],  // MPEG 2 / 2.5
];
// Bitrates. ref: MPEGFrame.cpp:25-39
const BIT_RATES: [[[u16; 15]; 3]; 2] = [
    [
        [
            0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448,
        ],
        [
            0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384,
        ],
        [
            0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
        ],
    ],
    [
        [
            0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256,
        ],
        [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
        [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
    ],
];
// Sampling rates. ref: MPEGFrame.cpp:41-47
const SAMPLING_RATES: [[u16; 3]; 4] = [
    [11025, 12000, 8000], // MPEG 2.5
    [0, 0, 0],
    [22050, 24000, 16000], // MPEG 2
    [44100, 48000, 32000], // MPEG 1
];
// Samples per frame / 8. ref: MPEGFrame.cpp:49-53
const MPEG_COEFF: [[u8; 3]; 2] = [
    [12, 144, 144], // MPEG 1
    [12, 144, 72],  // MPEG 2 / 2.5
];
// Side info size (offset where Xing/Info magic starts). ref: MPEGFrame.cpp:55-59
const SIDE_INFO_SIZE: [[u8; 2]; 2] = [
    [17, 32], // MPEG 1
    [9, 17],  // MPEG 2 / 2.5
];

fn is_mpeg_header(h: &[u8]) -> bool {
    h.len() >= 3
        && h[0] == 0xFF
        && (h[1] & 0xE0) == 0xE0
        && (h[1] & 0x18) != 0x08
        && (h[1] & 0x06) != 0x00
        && (h[2] & 0x0C) != 0x0C
        && (h[2] & 0xF0) != 0xF0
}

/// Parsed info of the first MPEG frame. ref: MPEGFrame::MPEGFrame
pub struct FirstFrame {
    pub frame_size: u16,
    pub num_samples: u16,
    pub is_lame: bool,
}

fn parse_first_frame(data: &[u8]) -> Option<FirstFrame> {
    let h = data.get(0..4)?;
    if !is_mpeg_header(h) {
        return None;
    }
    let version = (h[1] >> 3) & 0x3;
    let mpeg1 = if version == 3 { 0usize } else { 1usize };
    let layer = 3usize - (((h[1] >> 1) & 0x3) as usize);
    let bit_rate = ((h[2] >> 4) & 0xF) as usize;
    let sample_rate = ((h[2] >> 2) & 0x3) as usize;
    let padding = (h[2] >> 1) & 0x1;
    let stereo = ((h[3] >> 6) & 0x3) != 3;

    let mut frame_size = ((MPEG_COEFF[mpeg1][layer] as u32
        * (BIT_RATES[mpeg1][layer][bit_rate] as u32 * 1000)
        / SAMPLING_RATES[version as usize][sample_rate] as u32)
        + padding as u32)
        * if layer == 0 { 4 } else { 1 };
    let mut num_samples = SAMPLES_PER_FRAME[mpeg1][layer];
    if stereo {
        num_samples *= 2;
    }

    // Detect LAME/Info.
    let lame_offset = SIDE_INFO_SIZE[mpeg1][if stereo { 1 } else { 0 }] as usize;
    let is_lame = if frame_size as usize >= lame_offset + 8 {
        let frame = &data[lame_offset..lame_offset + 4];
        frame == b"Info" || frame == b"Xing"
    } else {
        false
    };
    let _ = &mut frame_size;
    Some(FirstFrame {
        frame_size: frame_size as u16,
        num_samples,
        is_lame,
    })
}

/// Decode an MP3 stream (a MO3 sample chunk) to interleaved i16 PCM, dropping
/// a LAME info frame and trimming the encoder delay.
pub fn decode_mp3_to_i16(data: &[u8], encoder_delay: u16) -> Result<Vec<i16>, MpegError> {
    let mut start = 0usize;
    if let Some(frame) = parse_first_frame(data) {
        let frame_delay = frame.num_samples as i32 * 2;
        if frame.is_lame && encoder_delay as i32 >= frame_delay {
            start = frame.frame_size as usize;
        }
    }

    let mut dec = minimp3::Decoder::new(std::io::Cursor::new(&data[start..]));
    let mut out: Vec<i16> = Vec::new();
    loop {
        match dec.next_frame() {
            Ok(frame) => out.extend_from_slice(&frame.data),
            Err(minimp3::Error::Eof) => break,
            Err(_) => break,
        }
    }

    // Trim the encoder delay (in bytes; 16-bit samples = 2 bytes each).
    let delay_samples = (encoder_delay as usize) / 2;
    if delay_samples > 0 && delay_samples < out.len() {
        out.drain(..delay_samples);
    }
    Ok(out)
}
