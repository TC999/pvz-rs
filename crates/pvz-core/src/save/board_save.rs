//! Whole-save assembly: a `Board` plus the widget/music chunks, written as
//! one `.v4` file.
//!
//! Clean-room translation of the assembly half of `src/Lawn/System/SaveGame.cpp`:
//! - `LawnSaveGame` (2793-2829) — 20 chunks in fixed order, then the header,
//! - `WriteChunkV4` (2014-2039) — chunk body = `u32 version` + one TLV field
//!   (`id = 1`) holding the whole sync payload,
//! - `LawnLoadGameV4` (2244-2293) — header/magic/version/size/CRC gates, then
//!   a chunk walk that must see `SAVE4_CHUNK_BOARD_BASE` at least once,
//! - `ReadChunkV4` (2041-2080) — per chunk: version gate, then apply field
//!   `1`; a chunk with no field-1 payload counts as unapplied.
//!
//! Chunks whose sync bodies are not translated yet (entities, particles,
//! reanimations, widgets) are carried through as opaque payloads: writing
//! preserves whatever came in, so a load/save round-trip never silently drops
//! data that a later milestone will own.

use crate::board::Board;
use crate::save::board_base::BoardBase;
use crate::save::datasync::{DataError, DataSync};
use crate::save::v4::{self, Chunk, ChunkType};

/// A loaded `.v4` save: the translated board base plus the chunks whose
/// bodies are still opaque.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BoardSave {
    /// ref: SAVE4_CHUNK_BOARD_BASE — the only chunk required to be present
    pub base: BoardBase,
    /// every other chunk, kept verbatim (type -> body of field 1)
    pub raw_chunks: Vec<(ChunkType, Vec<u8>)>,
}

impl BoardSave {
    pub fn new(base: BoardBase) -> Self {
        Self {
            base,
            raw_chunks: Vec::new(),
        }
    }

    /// ref: LawnSaveGame (2793-2829) — all 20 chunk types, in order.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut chunks = Vec::with_capacity(ChunkType::ALL.len());

        // `sync` takes `&mut` because the same body reads and writes; the
        // write path only observes, so a copy keeps `to_bytes` non-mutating.
        let mut base = self.base.clone();
        let mut base_body = Vec::new();
        {
            let mut sync = DataSync::writer(&mut base_body);
            base.sync(&mut sync)
                .expect("writing the board base cannot fail");
        }
        chunks.push(make_chunk(ChunkType::BoardBase, base_body));

        for chunk_type in ChunkType::ALL {
            if chunk_type == ChunkType::BoardBase {
                continue;
            }
            let body = self
                .raw_chunks
                .iter()
                .rev()
                .find(|(ty, _)| *ty == chunk_type)
                .map(|(_, body)| body.clone())
                .unwrap_or_default();
            chunks.push(make_chunk(chunk_type, body));
        }

        v4::write_save(&chunks)
    }

    /// ref: LawnLoadGameV4 (2244-2293)
    pub fn from_bytes(data: &[u8]) -> Result<Self, SaveError> {
        let parsed = v4::parse_save(data)?;
        let mut base = BoardBase::new();
        let mut raw_chunks = Vec::new();
        let mut base_loaded = false;

        for chunk in parsed.chunks {
            // ref: ReadChunkV4 returns true for unknown chunk types
            let Some(chunk_type) = ChunkType::from_u32(chunk.chunk_type) else {
                continue;
            };
            // ref: a chunk with no field-1 payload is not applied
            let Some(payload) = chunk.field(1) else {
                continue;
            };

            if chunk_type == ChunkType::BoardBase {
                let mut sync = DataSync::reader(payload);
                base.sync(&mut sync).map_err(SaveError::Data)?;
                base_loaded = true;
            } else if !payload.is_empty() {
                // an empty field-1 payload is the "no state for this chunk"
                // case the C++ writes for unpopulated systems; keeping it in
                // `raw_chunks` would just add noise (it is reproduced anyway)
                raw_chunks.push((chunk_type, payload.to_vec()));
            }
        }

        // ref: `if (!aBaseLoaded) return false;`
        if !base_loaded {
            return Err(SaveError::MissingBoardBase);
        }

        Ok(Self { base, raw_chunks })
    }

    /// ref: LawnLoadGameV4 — after a successful parse the board takes over the
    /// persisted base state.
    pub fn apply_to(&self, board: &mut Board) {
        board.base = self.base.clone();
        board.stage = crate::board::StageFlags::from_background(self.base.background);
    }

    /// ref: the inverse of `apply_to`
    pub fn capture_from(board: &Board) -> Self {
        Self::new(board.base.clone())
    }
}

/// ref: WriteChunkV4 — `version u32` + one `(id=1, payload)` TLV field.
fn make_chunk(chunk_type: ChunkType, body: Vec<u8>) -> Chunk {
    v4::make_chunk(chunk_type, &body)
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error(transparent)]
    Container(#[from] v4::SaveError),
    #[error(transparent)]
    Data(#[from] DataError),
    #[error("save file has no board-base chunk")]
    MissingBoardBase,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::{BackgroundType, PlantRowType, ZombieType};

    fn sample_save() -> BoardSave {
        let mut base = BoardBase::new();
        base.level = 12;
        base.sun_money = 150;
        base.background = BackgroundType::Background3Pool;
        base.plant_row[1] = PlantRowType::PlantrowPool;
        base.zombies_in_wave[3][2] = ZombieType::ZombieGargantuar;
        BoardSave::new(base)
    }

    #[test]
    fn roundtrip_through_the_container() {
        let save = sample_save();
        let bytes = save.to_bytes();
        let back = BoardSave::from_bytes(&bytes).unwrap();
        assert_eq!(back.base.level, 12);
        assert_eq!(back.base.sun_money, 150);
        assert_eq!(back.base.background, BackgroundType::Background3Pool);
        assert_eq!(back.base.plant_row[1], PlantRowType::PlantrowPool);
        // and the bytes are stable
        assert_eq!(back.to_bytes(), bytes);
    }

    #[test]
    fn writes_all_twenty_chunks_in_order() {
        let save = sample_save();
        let bytes = save.to_bytes();
        let parsed = v4::parse_save(&bytes).unwrap();
        assert_eq!(parsed.chunks.len(), 20);
        for (i, chunk) in parsed.chunks.iter().enumerate() {
            assert_eq!(chunk.chunk_type, (i + 1) as u32);
        }
    }

    #[test]
    fn opaque_chunks_survive_a_round_trip() {
        let mut save = sample_save();
        save.raw_chunks
            .push((ChunkType::Music, vec![0xAA, 0xBB, 0xCC, 0xDD]));
        save.raw_chunks
            .push((ChunkType::Challenge, vec![1, 2, 3, 4, 5]));

        let back = BoardSave::from_bytes(&save.to_bytes()).unwrap();
        assert_eq!(back.raw_chunks.len(), 2);
        assert!(back
            .raw_chunks
            .contains(&(ChunkType::Music, vec![0xAA, 0xBB, 0xCC, 0xDD])));
        assert!(back
            .raw_chunks
            .contains(&(ChunkType::Challenge, vec![1, 2, 3, 4, 5])));
    }

    #[test]
    fn missing_board_base_is_rejected() {
        // ref: `if (!aBaseLoaded) return false;` (SaveGame.cpp:2287-2288)
        let mut chunks = Vec::new();
        for chunk_type in ChunkType::ALL {
            if chunk_type == ChunkType::BoardBase {
                continue;
            }
            chunks.push(v4::make_chunk(chunk_type, &[]));
        }
        let bytes = v4::write_save(&chunks);
        let err = BoardSave::from_bytes(&bytes).unwrap_err();
        assert!(matches!(err, SaveError::MissingBoardBase));
    }

    #[test]
    fn board_apply_and_capture_are_inverse() {
        let mut board = Board::new(
            BackgroundType::Background2Night,
            crate::enums::GameMode::GamemodeAdventure,
        );
        board.base.level = 9;
        board.base.sun_money = 75;
        let captured = BoardSave::capture_from(&board);

        let mut other = Board::new(
            BackgroundType::Background1Day,
            crate::enums::GameMode::GamemodeAdventure,
        );
        captured.apply_to(&mut other);
        assert_eq!(other.base.level, 9);
        assert_eq!(other.base.sun_money, 75);
        // the derived stage flags follow the persisted background
        assert!(other.stage.is_night);
    }

    #[test]
    fn corrupt_container_is_rejected() {
        let mut bytes = sample_save().to_bytes();
        let last = bytes.len() - 1;
        bytes[last] ^= 0xFF;
        let err = BoardSave::from_bytes(&bytes).unwrap_err();
        assert!(matches!(
            err,
            SaveError::Container(v4::SaveError::CrcMismatch)
        ));
    }
}
