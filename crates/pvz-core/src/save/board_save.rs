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
use crate::save::entity::{self, GameObject};
use crate::save::tails::{
    ChallengeTail, CoinTail, CursorObjectTail, CursorPreviewTail, GridItemTail, LawnMowerTail,
    MessageWidgetTail, MusicTail, PlantTail, ProjectileTail, SeedBankTail, SeedPacketTail,
    ZombieTail,
};
use crate::save::v4::{self, Chunk, ChunkType};
/// The bookkeeping words every entity chunk starts with
/// (SaveGame.cpp:1407-1416).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ArrayHeader {
    pub free_list_head: u32,
    pub max_used_count: u32,
    pub size: u32,
    pub next_key: u32,
    pub max_size: u32,
}

/// One slot of an entity chunk, alive or dead.
///
/// Dead slots are kept because the C++ writes them too — `(raw_id, 0)` with no
/// payload (SaveGame.cpp:1453-1455) — and `raw_id` there is the free-list link.
/// Dropping them would shorten the chunk and corrupt the array state.
#[derive(Debug, Clone, PartialEq)]
pub struct EntitySlot<T> {
    /// ref: the raw `mItemIds[i]` word — dead slots carry a free-list link
    pub raw_id: u32,
    /// ref: field 1 — absent for entity types that do not derive from
    /// `GameObject` (GridItem), and `None` for dead slots
    pub game_object: Option<crate::save::entity::GameObject>,
    /// ref: field 100 — the entity tail; `None` for a dead slot
    pub tail: Option<T>,
}

impl<T> EntitySlot<T> {
    /// ref: the C++ liveness test, `(id & DATA_ARRAY_KEY_MASK) != 0`
    pub fn is_live(&self) -> bool {
        self.raw_id & crate::data_array::DATA_ARRAY_KEY_MASK != 0
    }
}

/// A parsed entity chunk: the array head plus every slot `0..max_used_count`.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityChunk<T> {
    pub header: ArrayHeader,
    /// exactly `header.max_used_count` entries, in index order
    pub slots: Vec<EntitySlot<T>>,
}

impl<T: Default> Default for EntityChunk<T> {
    fn default() -> Self {
        Self {
            header: ArrayHeader::default(),
            slots: Vec::new(),
        }
    }
}

/// A loaded `.v4` save. Entity chunks are decoded into typed slots; the six
/// particle/reanimation chunks stay opaque until their behaviour batches land.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BoardSave {
    /// ref: SAVE4_CHUNK_BOARD_BASE — the only chunk required to be present
    pub base: BoardBase,
    pub zombies: EntityChunk<ZombieTail>,
    pub plants: EntityChunk<PlantTail>,
    pub projectiles: EntityChunk<ProjectileTail>,
    pub coins: EntityChunk<CoinTail>,
    pub mowers: EntityChunk<LawnMowerTail>,
    pub grid_items: EntityChunk<GridItemTail>,
    /// ref: chunks 8-13 (particles, reanimations, trails, attachments) — still
    /// opaque, preserved verbatim so a round-trip loses nothing
    pub raw_chunks: Vec<(ChunkType, Vec<u8>)>,
    pub cursor: Option<(GameObject, CursorObjectTail)>,
    pub cursor_preview: Option<(GameObject, CursorPreviewTail)>,
    pub advice: Option<MessageWidgetTail>,
    pub seed_bank: Option<(GameObject, SeedBankTail)>,
    /// ref: chunk 18 — a fixed `SEEDBANK_MAX` array of (GameObject, tail)
    pub seed_packets: Vec<EntitySlot<SeedPacketTail>>,
    pub challenge: Option<ChallengeTail>,
    pub music: Option<MusicTail>,
}

/// ref: SEEDBANK_MAX (SeedBank.h) — the fixed packet count written by
/// `SyncSeedPacketsPortable` (SaveGame.cpp:1883-1926).
const SEEDBANK_MAX: usize = 10;

/// Read an entity chunk into its header plus typed slots.
/// // ref: SyncDataArrayPortableTLV read half (1418-1441)
fn read_entity_chunk<T, F>(
    payload: &[u8],
    mut tail_sync: F,
    _has_gameobject: bool,
) -> Result<EntityChunk<T>, DataError>
where
    T: Default,
    F: FnMut(&mut T, &mut DataSync<'_>) -> Result<(), DataError>,
{
    // ref: an empty field-1 payload means "no state for this chunk"; the
    // C++ never writes it for a DataArray, but treat it as an empty array
    // rather than failing the whole load.
    if payload.is_empty() {
        return Ok(EntityChunk::default());
    }
    let mut sync = DataSync::reader(payload);
    let mut header = ArrayHeader::default();
    sync.sync_u32(&mut header.free_list_head)?;
    sync.sync_u32(&mut header.max_used_count)?;
    sync.sync_u32(&mut header.size)?;
    sync.sync_u32(&mut header.next_key)?;
    sync.sync_u32(&mut header.max_size)?;

    let mut slots = Vec::with_capacity(header.max_used_count as usize);
    for _ in 0..header.max_used_count {
        let mut raw_id = 0u32;
        sync.sync_u32(&mut raw_id)?;
        let mut item_size = 0u32;
        sync.sync_u32(&mut item_size)?;
        let mut item = vec![0u8; item_size as usize];
        if item_size > 0 {
            sync.sync_bytes(&mut item)?;
        }

        // ref: a dead slot carries no payload (1453-1455), but it still owns
        // an entry in the stream — keep it so the chunk length is preserved
        if raw_id & crate::data_array::DATA_ARRAY_KEY_MASK == 0 {
            slots.push(EntitySlot {
                raw_id,
                game_object: None,
                tail: None,
            });
            continue;
        }

        let mut game_object = None;
        let mut tail = T::default();
        entity::walk_fields(&item, |entry| match entry.id {
            entity::GAMEOBJECT_FIELD => {
                let mut obj = GameObject::default();
                let mut s = DataSync::reader(entry.data);
                let _ = obj.sync(&mut s);
                game_object = Some(obj);
            }
            entity::PORTABLE_FIELD_TAIL => {
                let mut s = DataSync::reader(entry.data);
                let _ = tail_sync(&mut tail, &mut s);
            }
            _ => {}
        });
        slots.push(EntitySlot {
            raw_id,
            game_object,
            tail: Some(tail),
        });
    }
    Ok(EntityChunk { header, slots })
}

/// Write an entity chunk back out. Slots are re-emitted in index order, with
/// dead slots receiving `(raw_id, 0)` exactly as the C++ does.
/// // ref: SyncDataArrayPortableTLV write half (1407-1456)
fn write_entity_chunk<T, F>(
    chunk: &EntityChunk<T>,
    mut tail_sync: F,
    emit_game_object: bool,
) -> Vec<u8>
where
    T: Clone,
    F: FnMut(&T, &mut DataSync<'_>) -> Result<(), DataError>,
{
    let mut out = Vec::new();
    {
        let mut sync = DataSync::writer(&mut out);
        let mut h = chunk.header;
        sync.sync_u32(&mut h.free_list_head).unwrap();
        sync.sync_u32(&mut h.max_used_count).unwrap();
        sync.sync_u32(&mut h.size).unwrap();
        sync.sync_u32(&mut h.next_key).unwrap();
        sync.sync_u32(&mut h.max_size).unwrap();
    }
    for slot in &chunk.slots {
        out.extend_from_slice(&slot.raw_id.to_le_bytes());
        // ref: dead slots are written as (raw_id, 0) with no payload
        let Some(tail_value) = &slot.tail else {
            out.extend_from_slice(&0u32.to_le_bytes());
            continue;
        };
        let mut item = Vec::new();
        if emit_game_object {
            let mut obj = slot.game_object.unwrap_or_default();
            let mut base = Vec::new();
            {
                let mut s = DataSync::writer(&mut base);
                obj.sync(&mut s).unwrap();
            }
            entity::push_field(&mut item, entity::GAMEOBJECT_FIELD, &base);
        }
        let mut tail_bytes = Vec::new();
        {
            let mut s = DataSync::writer(&mut tail_bytes);
            tail_sync(tail_value, &mut s).unwrap();
        }
        entity::push_field(&mut item, entity::PORTABLE_FIELD_TAIL, &tail_bytes);
        out.extend_from_slice(&(item.len() as u32).to_le_bytes());
        out.extend_from_slice(&item);
    }
    out
}

/// Read a single-object chunk (field 1 = GameObject, field 100 = tail).
/// // ref: SyncSingleObjectTLV (1075-1115)
fn read_single_object<T, F>(
    payload: &[u8],
    mut tail_sync: F,
    _has_gameobject: bool,
) -> Result<Option<(GameObject, T)>, DataError>
where
    T: Default,
    F: FnMut(&mut T, &mut DataSync<'_>) -> Result<(), DataError>,
{
    if payload.is_empty() {
        return Ok(None);
    }
    let mut sync = DataSync::reader(payload);
    // the payload is a WriteTLVBlob: u32 length then the field stream
    let mut len = 0u32;
    sync.sync_u32(&mut len)?;
    if len == 0 {
        return Ok(None);
    }
    let mut fields = vec![0u8; len as usize];
    sync.sync_bytes(&mut fields)?;

    let mut value = T::default();
    let mut object = GameObject::default();
    let mut saw_tail = false;
    entity::walk_fields(&fields, |entry| match entry.id {
        entity::GAMEOBJECT_FIELD => {
            let mut s = DataSync::reader(entry.data);
            let _ = object.sync(&mut s);
        }
        entity::PORTABLE_FIELD_TAIL => {
            let mut s = DataSync::reader(entry.data);
            let _ = tail_sync(&mut value, &mut s);
            saw_tail = true;
        }
        _ => {}
    });
    if !saw_tail {
        return Ok(None);
    }
    Ok(Some((object, value)))
}

/// Write a single-object chunk.
fn write_single_object<T, F>(value: &T, object: Option<&GameObject>, mut tail_sync: F) -> Vec<u8>
where
    F: FnMut(&T, &mut DataSync<'_>) -> Result<(), DataError>,
{
    let mut fields = Vec::new();
    if let Some(obj) = object {
        let mut o = *obj;
        let mut base = Vec::new();
        {
            let mut s = DataSync::writer(&mut base);
            o.sync(&mut s).unwrap();
        }
        entity::push_field(&mut fields, entity::GAMEOBJECT_FIELD, &base);
    }
    let mut tail_bytes = Vec::new();
    {
        let mut s = DataSync::writer(&mut tail_bytes);
        tail_sync(value, &mut s).unwrap();
    }
    entity::push_field(&mut fields, entity::PORTABLE_FIELD_TAIL, &tail_bytes);

    let mut out = Vec::new();
    {
        let mut s = DataSync::writer(&mut out);
        let mut len = fields.len() as u32;
        s.sync_u32(&mut len).unwrap();
        s.sync_bytes(&mut fields).unwrap();
    }
    out
}

/// ref: SyncSeedPacketsPortable read half (1885-1914)
fn read_seed_packets(payload: &[u8]) -> Result<Vec<EntitySlot<SeedPacketTail>>, DataError> {
    if payload.is_empty() {
        return Ok(Vec::new());
    }
    let mut sync = DataSync::reader(payload);
    let mut count = 0i32;
    sync.sync_i32(&mut count)?;
    let mut out = Vec::new();
    for _ in 0..count.max(0) {
        let mut item_size = 0u32;
        sync.sync_u32(&mut item_size)?;
        let mut item = vec![0u8; item_size as usize];
        if item_size > 0 {
            sync.sync_bytes(&mut item)?;
        }
        let mut game_object = None;
        let mut tail = SeedPacketTail::default();
        entity::walk_fields(&item, |entry| match entry.id {
            entity::GAMEOBJECT_FIELD => {
                let mut obj = GameObject::default();
                let mut s = DataSync::reader(entry.data);
                let _ = obj.sync(&mut s);
                game_object = Some(obj);
            }
            entity::PORTABLE_FIELD_TAIL => {
                let mut s = DataSync::reader(entry.data);
                let _ = tail.sync(&mut s);
            }
            _ => {}
        });
        out.push(EntitySlot {
            raw_id: 0,
            game_object,
            tail: if item_size > 0 { Some(tail) } else { None },
        });
    }
    Ok(out)
}

impl BoardSave {
    pub fn new(base: BoardBase) -> Self {
        Self {
            base,
            ..Default::default()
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

        // entity DataArrays, in chunk order
        chunks.push(make_chunk(
            ChunkType::Zombies,
            write_entity_chunk(
                &self.zombies,
                |t: &ZombieTail, s| {
                    let mut c = *t;
                    c.sync(s)
                },
                true,
            ),
        ));
        chunks.push(make_chunk(
            ChunkType::Plants,
            write_entity_chunk(
                &self.plants,
                |t: &PlantTail, s| {
                    let mut c = *t;
                    c.sync(s)
                },
                true,
            ),
        ));
        chunks.push(make_chunk(
            ChunkType::Projectiles,
            write_entity_chunk(
                &self.projectiles,
                |t: &ProjectileTail, s| {
                    let mut c = *t;
                    c.sync(s)
                },
                true,
            ),
        ));
        chunks.push(make_chunk(
            ChunkType::Coins,
            write_entity_chunk(
                &self.coins,
                |t: &CoinTail, s| {
                    let mut c = *t;
                    c.sync(s)
                },
                true,
            ),
        ));
        // ref: LawnMower does not derive from GameObject (it stores its own
        // render order and row), so this chunk carries only field 100.
        chunks.push(make_chunk(
            ChunkType::Mowers,
            write_entity_chunk(
                &self.mowers,
                |t: &LawnMowerTail, s| {
                    let mut c = *t;
                    c.sync(s)
                },
                false,
            ),
        ));
        // ref: GridItem does not derive from GameObject, so no field 1
        chunks.push(make_chunk(
            ChunkType::GridItems,
            write_entity_chunk(
                &self.grid_items,
                |t: &GridItemTail, s| {
                    let mut c = *t;
                    c.sync(s)
                },
                false,
            ),
        ));

        // chunks 8-13: still opaque
        for chunk_type in [
            ChunkType::ParticleEmitters,
            ChunkType::ParticleParticles,
            ChunkType::ParticleSystems,
            ChunkType::Reanimations,
            ChunkType::Trails,
            ChunkType::Attachments,
        ] {
            let body = self
                .raw_chunks
                .iter()
                .rev()
                .find(|(ty, _)| *ty == chunk_type)
                .map(|(_, body)| body.clone())
                .unwrap_or_default();
            chunks.push(make_chunk(chunk_type, body));
        }

        chunks.push(make_chunk(
            ChunkType::Cursor,
            self.cursor
                .as_ref()
                .map(|(obj, c)| {
                    write_single_object(c, Some(obj), |t: &CursorObjectTail, s| {
                        let mut v = *t;
                        v.sync(s)
                    })
                })
                .unwrap_or_default(),
        ));
        chunks.push(make_chunk(
            ChunkType::CursorPreview,
            self.cursor_preview
                .as_ref()
                .map(|(obj, c)| {
                    write_single_object(c, Some(obj), |t: &CursorPreviewTail, s| {
                        let mut v = *t;
                        v.sync(s)
                    })
                })
                .unwrap_or_default(),
        ));
        chunks.push(make_chunk(
            ChunkType::Advice,
            self.advice
                .as_ref()
                .map(|c| {
                    write_single_object(c, None, |t: &MessageWidgetTail, s| {
                        let mut v = t.clone();
                        v.sync(s)
                    })
                })
                .unwrap_or_default(),
        ));
        chunks.push(make_chunk(
            ChunkType::SeedBank,
            self.seed_bank
                .as_ref()
                .map(|(obj, c)| {
                    write_single_object(c, Some(obj), |t: &SeedBankTail, s| {
                        let mut v = *t;
                        v.sync(s)
                    })
                })
                .unwrap_or_default(),
        ));
        chunks.push(make_chunk(
            ChunkType::SeedPackets,
            self.write_seed_packets(),
        ));
        chunks.push(make_chunk(
            ChunkType::Challenge,
            self.challenge
                .as_ref()
                .map(|c| {
                    write_single_object(c, None, |t: &ChallengeTail, s| {
                        let mut v = *t;
                        v.sync(s)
                    })
                })
                .unwrap_or_default(),
        ));
        chunks.push(make_chunk(
            ChunkType::Music,
            self.music
                .as_ref()
                .map(|c| {
                    write_single_object(c, None, |t: &MusicTail, s| {
                        let mut v = *t;
                        v.sync(s)
                    })
                })
                .unwrap_or_default(),
        ));

        v4::write_save(&chunks)
    }

    /// ref: LawnLoadGameV4 (2244-2293)
    pub fn from_bytes(data: &[u8]) -> Result<Self, SaveError> {
        let parsed = v4::parse_save(data)?;
        let mut base = BoardBase::new();
        let mut raw_chunks = Vec::new();
        let mut base_loaded = false;
        let mut zombies = EntityChunk::default();
        let mut plants = EntityChunk::default();
        let mut projectiles = EntityChunk::default();
        let mut coins = EntityChunk::default();
        let mut mowers = EntityChunk::default();
        let mut grid_items = EntityChunk::default();
        let mut cursor = None;
        let mut cursor_preview = None;
        let mut advice = None;
        let mut seed_bank = None;
        let mut seed_packets = Vec::new();
        let mut challenge = None;
        let mut music = None;

        for chunk in parsed.chunks {
            // ref: ReadChunkV4 returns true for unknown chunk types
            let Some(chunk_type) = ChunkType::from_u32(chunk.chunk_type) else {
                continue;
            };
            // ref: a chunk with no field-1 payload is not applied
            let Some(payload) = chunk.field(1) else {
                continue;
            };

            match chunk_type {
                ChunkType::BoardBase => {
                    let mut sync = DataSync::reader(payload);
                    base.sync(&mut sync).map_err(SaveError::Data)?;
                    base_loaded = true;
                }
                ChunkType::Zombies => {
                    zombies = read_entity_chunk(payload, |t: &mut ZombieTail, s| t.sync(s), true)?
                }
                ChunkType::Plants => {
                    plants = read_entity_chunk(payload, |t: &mut PlantTail, s| t.sync(s), true)?
                }
                ChunkType::Projectiles => {
                    projectiles =
                        read_entity_chunk(payload, |t: &mut ProjectileTail, s| t.sync(s), true)?
                }
                ChunkType::Coins => {
                    coins = read_entity_chunk(payload, |t: &mut CoinTail, s| t.sync(s), true)?
                }
                ChunkType::Mowers => {
                    mowers = read_entity_chunk(payload, |t: &mut LawnMowerTail, s| t.sync(s), true)?
                }
                ChunkType::GridItems => {
                    grid_items =
                        read_entity_chunk(payload, |t: &mut GridItemTail, s| t.sync(s), false)?
                }
                ChunkType::Cursor => {
                    cursor =
                        read_single_object(payload, |t: &mut CursorObjectTail, s| t.sync(s), true)?
                }
                ChunkType::CursorPreview => {
                    cursor_preview =
                        read_single_object(payload, |t: &mut CursorPreviewTail, s| t.sync(s), true)?
                }
                ChunkType::Advice => {
                    advice = read_single_object(
                        payload,
                        |t: &mut MessageWidgetTail, s| t.sync(s),
                        false,
                    )?
                    .map(|(_, v)| v)
                }
                ChunkType::SeedBank => {
                    seed_bank =
                        read_single_object(payload, |t: &mut SeedBankTail, s| t.sync(s), true)?
                }
                ChunkType::SeedPackets => {
                    seed_packets = read_seed_packets(payload)?;
                }
                ChunkType::Challenge => {
                    challenge =
                        read_single_object(payload, |t: &mut ChallengeTail, s| t.sync(s), false)?
                            .map(|(_, v)| v)
                }
                ChunkType::Music => {
                    music = read_single_object(payload, |t: &mut MusicTail, s| t.sync(s), false)?
                        .map(|(_, v)| v)
                }
                // chunks 8-13: preserved verbatim until their batches land
                _ if !payload.is_empty() => raw_chunks.push((chunk_type, payload.to_vec())),
                _ => {}
            }
        }

        // ref: `if (!aBaseLoaded) return false;`
        if !base_loaded {
            return Err(SaveError::MissingBoardBase);
        }

        Ok(Self {
            base,
            zombies,
            plants,
            projectiles,
            coins,
            mowers,
            grid_items,
            raw_chunks,
            cursor,
            cursor_preview,
            advice,
            seed_bank,
            seed_packets,
            challenge,
            music,
        })
    }

    /// ref: SyncSeedPacketsPortable (SaveGame.cpp:1883-1926) — a fixed
    /// `SEEDBANK_MAX` array of (GameObject, tail) records, count first.
    fn write_seed_packets(&self) -> Vec<u8> {
        // a save with no seed-bank state writes chunky field 1 as empty, which
        // the reader reports back as an empty vector — keep the two symmetric
        if self.seed_packets.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        {
            let mut sync = DataSync::writer(&mut out);
            let mut count = SEEDBANK_MAX as i32;
            sync.sync_i32(&mut count).unwrap();
        }
        for index in 0..SEEDBANK_MAX {
            let item = match self.seed_packets.get(index) {
                Some(slot) => {
                    let mut item = Vec::new();
                    let mut obj = slot.game_object.unwrap_or_default();
                    let mut base = Vec::new();
                    {
                        let mut s = DataSync::writer(&mut base);
                        obj.sync(&mut s).unwrap();
                    }
                    entity::push_field(&mut item, entity::GAMEOBJECT_FIELD, &base);
                    let mut tail_bytes = Vec::new();
                    {
                        let mut value = slot.tail.unwrap_or_default();
                        let mut s = DataSync::writer(&mut tail_bytes);
                        value.sync(&mut s).unwrap();
                    }
                    entity::push_field(&mut item, entity::PORTABLE_FIELD_TAIL, &tail_bytes);
                    item
                }
                None => Vec::new(),
            };
            out.extend_from_slice(&(item.len() as u32).to_le_bytes());
            out.extend_from_slice(&item);
        }
        out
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
        base.zombies_in_wave[3][2] = ZombieType::ZombieGargantuar as u32;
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
        // chunks 8-13 are still opaque; Music/Challenge are structured now
        let mut save = sample_save();
        save.raw_chunks
            .push((ChunkType::ParticleEmitters, vec![0xAA, 0xBB, 0xCC, 0xDD]));
        save.raw_chunks
            .push((ChunkType::Reanimations, vec![1, 2, 3, 4, 5]));

        let back = BoardSave::from_bytes(&save.to_bytes()).unwrap();
        assert_eq!(back.raw_chunks.len(), 2);
        assert!(back
            .raw_chunks
            .contains(&(ChunkType::ParticleEmitters, vec![0xAA, 0xBB, 0xCC, 0xDD])));
        assert!(back
            .raw_chunks
            .contains(&(ChunkType::Reanimations, vec![1, 2, 3, 4, 5])));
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
        assert!(
            matches!(err, SaveError::MissingBoardBase),
            "expected MissingBoardBase, got {err:?}"
        );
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
