//! .v4 mid-level save container: header, chunk stream, TLV fields.
//!
//! Clean-room translation of the container half of
//! src/Lawn/System/SaveGame.cpp:
//! - SaveFileHeaderV4 (12-byte magic "PVZP_SAVE4" NUL-padded + version +
//!   payload size + CRC32) and LawnSaveGame assembly (2793-2829),
//! - AppendChunk (113-118) and WriteChunkV4 (2014-2039): chunk =
//!   u32 type + u32 size + data; data = u32 version + exactly one TLV
//!   entry (u32 field_id = 1, u32 field_size, payload),
//! - ReadChunkV4 TLV field walk (2041-2080, field id 1 = body),
//! - WriteTLVBlob / ReadTLVBlob length-prefixing.
//!
//! All integers are little-endian. Chunk types 1-20 mirror SAVE4_CHUNK_*
//! (verified against scripts/pvzp-v4-converter.py CHUNK_TYPES).

/// ref: SAVE_FILE_MAGIC_V4 (SaveGame.cpp:53) — 12 bytes NUL-padded
pub const SAVE_MAGIC: [u8; 12] = *b"PVZP_SAVE4\0\0";
/// ref: SAVE_FILE_V4_VERSION
pub const SAVE_VERSION: u32 = 1;
/// ref: sizeof(SaveFileHeaderV4)
pub const HEADER_SIZE: usize = 24;
/// ref: SAVE4_CHUNK_VERSION
pub const CHUNK_VERSION: u32 = 1;
/// ref: the field-layout marker written after the chunk version
pub const FIELD_LAYOUT: u32 = 1;

/// ref: the SAVE4_CHUNK_* ids (chunk types 1..=20)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ChunkType {
    BoardBase = 1,
    Zombies = 2,
    Plants = 3,
    Projectiles = 4,
    Coins = 5,
    Mowers = 6,
    GridItems = 7,
    ParticleEmitters = 8,
    ParticleParticles = 9,
    ParticleSystems = 10,
    Reanimations = 11,
    Trails = 12,
    Attachments = 13,
    Cursor = 14,
    CursorPreview = 15,
    Advice = 16,
    SeedBank = 17,
    SeedPackets = 18,
    Challenge = 19,
    Music = 20,
}

impl ChunkType {
    /// Every chunk type, in id order — the write order of `LawnSaveGame`
    /// (SaveGame.cpp:2796-2815).
    pub const ALL: [ChunkType; 20] = {
        use ChunkType::*;
        [
            BoardBase,
            Zombies,
            Plants,
            Projectiles,
            Coins,
            Mowers,
            GridItems,
            ParticleEmitters,
            ParticleParticles,
            ParticleSystems,
            Reanimations,
            Trails,
            Attachments,
            Cursor,
            CursorPreview,
            Advice,
            SeedBank,
            SeedPackets,
            Challenge,
            Music,
        ]
    };

    pub fn from_u32(v: u32) -> Option<Self> {
        use ChunkType::*;
        Some(match v {
            1 => BoardBase,
            2 => Zombies,
            3 => Plants,
            4 => Projectiles,
            5 => Coins,
            6 => Mowers,
            7 => GridItems,
            8 => ParticleEmitters,
            9 => ParticleParticles,
            10 => ParticleSystems,
            11 => Reanimations,
            12 => Trails,
            13 => Attachments,
            14 => Cursor,
            15 => CursorPreview,
            16 => Advice,
            17 => SeedBank,
            18 => SeedPackets,
            19 => Challenge,
            20 => Music,
            _ => return None,
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("file too small ({0} bytes); not a PvZ-Portable v4 save")]
    TooSmall(usize),
    #[error("invalid magic; not a PvZ-Portable save file")]
    BadMagic,
    #[error("unsupported save format {0}; only PVZP_SAVE4 is supported")]
    UnsupportedFormat(String),
    #[error("unsupported v4 format version {0} (expected 1)")]
    BadVersion(u32),
    #[error("truncated save file")]
    Truncated,
    #[error("CRC mismatch; the save file is corrupt")]
    CrcMismatch,
    #[error("unsupported chunk version {0}")]
    BadChunkVersion(u32),
    #[error("unexpected field layout {0}")]
    BadFieldLayout(u32),
    #[error("truncated chunk data (need {need} bytes, have {have})")]
    TruncatedChunk { need: usize, have: usize },
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// One parsed chunk: type + version + layout + the TLV field list.
#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    pub chunk_type: u32,
    pub version: u32,
    /// (field_id, data) pairs in file order; later duplicates win on lookup
    pub fields: Vec<(u32, Vec<u8>)>,
}

impl Chunk {
    /// ref: parse_tlv_fields — later duplicates of a field id win
    pub fn field(&self, id: u32) -> Option<&[u8]> {
        self.fields
            .iter()
            .rev()
            .find(|(fid, _)| *fid == id)
            .map(|(_, data)| data.as_slice())
    }
}

/// A parsed .v4 save: ordered chunks (chunk order is part of the format).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SaveFile {
    pub chunks: Vec<Chunk>,
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    fn bytes(&mut self, n: usize) -> Result<&'a [u8], SaveError> {
        if self.pos + n > self.data.len() {
            return Err(SaveError::Truncated);
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    fn u32(&mut self) -> Result<u32, SaveError> {
        let b = self.bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
}

/// CRC-32/IEEE (zlib crc32) — table-driven, no external crate.
pub fn crc32(data: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, entry) in t.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
            *entry = c;
        }
        t
    });
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// Parse a full .v4 save file.
pub fn parse_save(data: &[u8]) -> Result<SaveFile, SaveError> {
    if data.len() < HEADER_SIZE {
        return Err(SaveError::TooSmall(data.len()));
    }
    let magic = &data[..12];
    if !magic.starts_with(b"PVZP_SAVE") {
        return Err(SaveError::BadMagic);
    }
    if magic != SAVE_MAGIC {
        let name: String = magic
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| b as char)
            .collect();
        return Err(SaveError::UnsupportedFormat(name));
    }
    let version = u32::from_le_bytes(data[12..16].try_into().unwrap());
    if version != SAVE_VERSION {
        return Err(SaveError::BadVersion(version));
    }
    let payload_size = u32::from_le_bytes(data[16..20].try_into().unwrap()) as usize;
    let stored_crc = u32::from_le_bytes(data[20..24].try_into().unwrap());
    if data.len() < HEADER_SIZE + payload_size {
        return Err(SaveError::Truncated);
    }
    let payload = &data[HEADER_SIZE..HEADER_SIZE + payload_size];
    if crc32(payload) != stored_crc {
        return Err(SaveError::CrcMismatch);
    }

    let mut reader = Reader {
        data: payload,
        pos: 0,
    };
    let mut chunks = Vec::new();
    while reader.remaining() >= 8 {
        let chunk_type = reader.u32()?;
        let chunk_size = reader.u32()? as usize;
        if reader.remaining() < chunk_size {
            return Err(SaveError::TruncatedChunk {
                need: chunk_size,
                have: reader.remaining(),
            });
        }
        let chunk_data = reader.bytes(chunk_size)?;
        chunks.push(parse_chunk(chunk_type, chunk_data)?);
    }
    Ok(SaveFile { chunks })
}

/// Parse one chunk body: version + layout + inner TLV stream.
/// ref: ReadChunkV4 (2041-2080)
fn parse_chunk(chunk_type: u32, data: &[u8]) -> Result<Chunk, SaveError> {
    // ref: ReadChunkV4 (2041-2077) — a sequential version u32, then a TLV
    // walk of (id, size, data) entries; id 1 carries the sync-field stream.
    let mut r = Reader { data, pos: 0 };
    if r.remaining() < 4 {
        return Err(SaveError::TruncatedChunk {
            need: 4,
            have: r.remaining(),
        });
    }
    let version = r.u32()?;
    if version != CHUNK_VERSION {
        return Err(SaveError::BadChunkVersion(version));
    }
    let mut fields = Vec::new();
    while r.remaining() >= 8 {
        let field_id = r.u32()?;
        let field_size = r.u32()? as usize;
        if r.remaining() < field_size {
            break;
        }
        let field_data = r.bytes(field_size)?;
        fields.push((field_id, field_data.to_vec()));
    }
    Ok(Chunk {
        chunk_type,
        version,
        fields,
    })
}

/// Serialize a save file back to bytes (header + chunk stream).
/// ref: LawnSaveGame assembly (2817-2828) + AppendChunk (113-118)
pub fn write_save(chunks: &[Chunk]) -> Vec<u8> {
    let mut payload = Vec::new();
    for chunk in chunks {
        payload.extend_from_slice(&chunk.chunk_type.to_le_bytes());
        // ref: WriteChunkV4 (2014-2039) — body = SAVE4_CHUNK_VERSION, then
        // exactly one TLV entry (id = 1, size, payload); ReadChunkV4 walks it
        // with the same TLV loop it uses for every nested stream
        let mut body = Vec::new();
        body.extend_from_slice(&chunk.version.to_le_bytes());
        for (id, data) in &chunk.fields {
            body.extend_from_slice(&id.to_le_bytes());
            body.extend_from_slice(&(data.len() as u32).to_le_bytes());
            body.extend_from_slice(data);
        }
        payload.extend_from_slice(&(body.len() as u32).to_le_bytes());
        payload.extend_from_slice(&body);
    }

    let mut out = Vec::with_capacity(HEADER_SIZE + payload.len());
    out.extend_from_slice(&SAVE_MAGIC);
    out.extend_from_slice(&SAVE_VERSION.to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&crc32(&payload).to_le_bytes());
    out.extend_from_slice(&payload);
    out
}

/// Build a chunk from a single body field (the common case: field id 1).
pub fn make_chunk(chunk_type: ChunkType, body: &[u8]) -> Chunk {
    Chunk {
        chunk_type: chunk_type as u32,
        version: CHUNK_VERSION,
        fields: vec![(1, body.to_vec())],
    }
}

/// TLV writer: append a field to a body buffer.
pub fn write_field(body: &mut Vec<u8>, field_id: u32, data: &[u8]) {
    body.extend_from_slice(&field_id.to_le_bytes());
    body.extend_from_slice(&(data.len() as u32).to_le_bytes());
    body.extend_from_slice(data);
}

pub fn write_u32_field(body: &mut Vec<u8>, field_id: u32, value: u32) {
    write_field(body, field_id, &value.to_le_bytes());
}

pub fn write_i32_field(body: &mut Vec<u8>, field_id: u32, value: i32) {
    write_field(body, field_id, &value.to_le_bytes());
}

pub fn write_f32_field(body: &mut Vec<u8>, field_id: u32, value: f32) {
    write_field(body, field_id, &value.to_le_bytes());
}

pub fn write_bool_field(body: &mut Vec<u8>, field_id: u32, value: bool) {
    write_field(body, field_id, &[value as u8]);
}

/// ref: WriteTLVBlob — length-prefix a nested TLV blob.
/// The sync functions write field id 1 as: [u32 blob_len][blob TLV stream].
pub fn write_tlv_blob(blob: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + blob.len());
    out.extend_from_slice(&(blob.len() as u32).to_le_bytes());
    out.extend_from_slice(blob);
    out
}

/// Walk a TLV stream and return the data of field `id` (later duplicates
/// win). // ref: parse_tlv_fields / the inner TLV loops
pub fn tlv_field(data: &[u8], id: u32) -> Option<&[u8]> {
    let mut r = Reader { data, pos: 0 };
    let mut found: Option<&[u8]> = None;
    while r.remaining() >= 8 {
        let fid = r.u32().ok()?;
        let size = r.u32().ok()? as usize;
        let d = r.bytes(size).ok()?;
        if fid == id {
            found = Some(d);
        }
    }
    found
}

/// ref: ReadTLVBlob — strip the length prefix from a field-1 payload.
pub fn read_tlv_blob(data: &[u8]) -> Result<&[u8], SaveError> {
    if data.len() < 4 {
        return Err(SaveError::Truncated);
    }
    let len = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
    if data.len() < 4 + len {
        return Err(SaveError::Truncated);
    }
    Ok(&data[4..4 + len])
}

/// Field readers over a TLV data slice.
pub struct FieldReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> FieldReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.pos + n > self.data.len() {
            return None;
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Some(s)
    }

    pub fn u32(&mut self) -> Option<u32> {
        self.bytes(4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn i32(&mut self) -> Option<i32> {
        self.u32().map(|v| v as i32)
    }

    pub fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }

    pub fn boolean(&mut self) -> Option<bool> {
        self.bytes(1).map(|b| b[0] != 0)
    }

    pub fn blob(&mut self, n: usize) -> Option<&'a [u8]> {
        self.bytes(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dump2() {
        let mut body = Vec::new();
        write_u32_field(&mut body, 1, 0xFFFF_FFFF);
        let chunk = make_chunk(ChunkType::Challenge, &write_tlv_blob(&body));
        let bytes = write_save(&[chunk]);
        println!("full bytes: {:02X?}", bytes);
        let parsed = parse_save(&bytes).unwrap();
        for c in &parsed.chunks {
            println!(
                "chunk type={} version={} fields={}",
                c.chunk_type,
                c.version,
                c.fields.len()
            );
            for (id, d) in &c.fields {
                println!("  field {} : {:02X?}", id, d);
            }
        }
    }

    #[test]
    fn crc32_matches_known_vectors() {
        assert_eq!(crc32(b""), 0x0000_0000);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(
            crc32(b"The quick brown fox jumps over the lazy dog"),
            0x414F_A339
        );
    }

    #[test]
    fn roundtrip_minimal_save() {
        let mut body = Vec::new();
        write_u32_field(&mut body, 10, 0xDEAD_BEEF);
        // ref: SyncBoardBasePortable — field 1 = WriteTLVBlob(fields stream)
        let chunk = make_chunk(ChunkType::BoardBase, &write_tlv_blob(&body));
        let bytes = write_save(&[chunk]);

        let parsed = parse_save(&bytes).unwrap();
        assert_eq!(parsed.chunks.len(), 1);
        assert_eq!(parsed.chunks[0].chunk_type, ChunkType::BoardBase as u32);
        // field 1 = WriteTLVBlob([len][inner TLV]); field 10 holds the u32
        let blob = read_tlv_blob(parsed.chunks[0].field(1).unwrap()).unwrap();
        let field_data = tlv_field(blob, 10).unwrap();
        let mut rd = FieldReader::new(field_data);
        assert_eq!(rd.u32().unwrap(), 0xDEAD_BEEF);
    }

    #[test]
    fn roundtrip_all_20_chunks_in_order() {
        let mut chunks = Vec::new();
        for i in 1..=20u32 {
            let mut body = Vec::new();
            write_u32_field(&mut body, 1, i * 1000);
            chunks.push(make_chunk(
                ChunkType::from_u32(i).unwrap(),
                &write_tlv_blob(&body),
            ));
        }
        let bytes = write_save(&chunks);
        let parsed = parse_save(&bytes).unwrap();
        assert_eq!(parsed.chunks.len(), 20);
        for (i, c) in parsed.chunks.iter().enumerate() {
            assert_eq!(c.chunk_type, (i + 1) as u32);
            let blob = read_tlv_blob(c.field(1).unwrap()).unwrap();
            let field_data = tlv_field(blob, 1).unwrap();
            let mut rd = FieldReader::new(field_data);
            assert_eq!(rd.u32().unwrap(), (i as u32 + 1) * 1000);
        }
    }

    #[test]
    fn all_scalar_field_types_roundtrip() {
        let mut body = Vec::new();
        write_u32_field(&mut body, 1, 0xFFFF_FFFF);
        write_i32_field(&mut body, 2, -123456);
        write_f32_field(&mut body, 3, 3.75);
        write_bool_field(&mut body, 4, true);
        write_bool_field(&mut body, 5, false);
        write_field(&mut body, 6, b"PVZP");
        let chunk = make_chunk(ChunkType::Challenge, &write_tlv_blob(&body));
        let bytes = write_save(&[chunk]);
        let parsed = parse_save(&bytes).unwrap();

        let blob = read_tlv_blob(parsed.chunks[0].field(1).unwrap()).unwrap();
        // walk the inner TLV stream in order; each entry's data holds one
        // scalar written by the sync field sequence
        let mut entries = Vec::new();
        {
            let mut r = Reader { data: blob, pos: 0 };
            while r.remaining() >= 8 {
                let id = r.u32().unwrap();
                let size = r.u32().unwrap() as usize;
                entries.push((id, r.bytes(size).unwrap().to_vec()));
            }
        }
        assert_eq!(entries.len(), 6);
        assert_eq!(entries[0], (1, 0xFFFF_FFFFu32.to_le_bytes().to_vec()));
        assert_eq!(entries[1], (2, (-123456i32).to_le_bytes().to_vec()));
        assert_eq!(entries[2], (3, 3.75f32.to_bits().to_le_bytes().to_vec()));
        assert_eq!(entries[3], (4, vec![1]));
        assert_eq!(entries[4], (5, vec![0]));
        assert_eq!(entries[5], (6, b"PVZP".to_vec()));
    }

    #[test]
    fn later_duplicate_field_wins() {
        let mut body = Vec::new();
        write_u32_field(&mut body, 7, 111);
        write_u32_field(&mut body, 7, 222);
        let chunk = make_chunk(ChunkType::Music, &write_tlv_blob(&body));
        let bytes = write_save(&[chunk]);
        let parsed = parse_save(&bytes).unwrap();
        // field(1) carries the body TLV stream; walking it twice hits both
        // duplicate field-7 entries and the later one wins
        let blob = read_tlv_blob(parsed.chunks[0].field(1).unwrap()).unwrap();
        // duplicate field-7 entries in the blob: later one wins on lookup
        assert_eq!(tlv_field(blob, 7).unwrap(), &222u32.to_le_bytes());
    }

    #[test]
    fn bad_magic_rejected() {
        let mut bytes = write_save(&[make_chunk(ChunkType::BoardBase, &[])]);
        bytes[0] = b'X';
        let err = parse_save(&bytes).unwrap_err();
        assert!(matches!(err, SaveError::BadMagic));
    }

    #[test]
    fn bad_version_rejected() {
        let mut bytes = write_save(&[make_chunk(ChunkType::BoardBase, &[])]);
        bytes[12] = 9;
        let err = parse_save(&bytes).unwrap_err();
        assert!(matches!(err, SaveError::BadVersion(9)));
    }

    #[test]
    fn crc_mismatch_rejected() {
        let mut bytes = write_save(&[make_chunk(ChunkType::BoardBase, &[])]);
        let last = bytes.len() - 1;
        bytes[last] ^= 0xFF;
        let err = parse_save(&bytes).unwrap_err();
        assert!(matches!(err, SaveError::CrcMismatch));
    }

    #[test]
    fn truncated_rejected() {
        let bytes = write_save(&[make_chunk(ChunkType::BoardBase, &[1, 2, 3])]);
        let err = parse_save(&bytes[..20]).unwrap_err();
        assert!(matches!(err, SaveError::TooSmall(20)));
    }

    #[test]
    fn unknown_chunk_types_preserved() {
        let unknown = Chunk {
            chunk_type: 99,
            version: CHUNK_VERSION,
            fields: vec![(1, vec![1, 2, 3, 4])],
        };
        let bytes = write_save(&[unknown]);
        let parsed = parse_save(&bytes).unwrap();
        assert_eq!(parsed.chunks[0].chunk_type, 99);
        assert_eq!(parsed.chunks[0].field(1).unwrap(), &[1, 2, 3, 4]);
    }
}
