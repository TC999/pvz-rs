//! Ogg Vorbis sample decoding (lewton).
//!
//! Decodes a raw Ogg stream (one MO3 sample chunk) to interleaved 16-bit PCM.
//! The decoder runs at load time, not on the audio thread, so decoded samples
//! are plain Vec<i16> handed to the playback layer.

/// Error decoding an Ogg Vorbis stream.
#[derive(Debug)]
pub struct OggError(pub String);

impl std::fmt::Display for OggError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "ogg decode error: {}", self.0)
    }
}
impl std::error::Error for OggError {}

impl From<lewton::VorbisError> for OggError {
    fn from(e: lewton::VorbisError) -> Self {
        OggError(format!("{e}"))
    }
}

/// Decode an Ogg Vorbis stream to interleaved i16 PCM.
/// `num_channels` is the MO3 sample's expected channel count; decoded frames
/// with a different channel count are dropped (ref: Load_mo3.cpp:1894).
pub fn decode_ogg_to_i16(data: &[u8], num_channels: usize) -> Result<Vec<i16>, OggError> {
    let reader = std::io::Cursor::new(data);
    let mut sr = lewton::inside_ogg::OggStreamReader::new(reader)?;
    let mut out: Vec<i16> = Vec::new();
    loop {
        match sr.read_dec_packet_generic::<Vec<Vec<f32>>>() {
            Ok(Some(pkt)) => {
                // pkt is planar: channels x frames.
                if pkt.len() != num_channels || pkt.is_empty() {
                    continue;
                }
                let frames = pkt[0].len();
                out.reserve(frames * pkt.len());
                for (f, _) in pkt[0].iter().enumerate() {
                    for chan in pkt.iter() {
                        let v = chan[f].clamp(-1.0, 1.0);
                        out.push((v * 32767.0) as i16);
                    }
                }
            }
            Ok(None) => break,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(out)
}
