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
use crate::coin::Coin;
use crate::data_array::DataArray;
use crate::enums::{
    CoinMotion, CoinType, CursorType, GridItemState, GridItemType, LawnMowerState, LawnMowerType,
    MowerHeight, ProjectileMotion, ProjectileType, SeedType, ZombieType,
};
use crate::grid_item::GridItem;
use crate::lawn_mower::LawnMower;
use crate::plant::Plant;
use crate::plant_table::plant_def;
use crate::projectile::Projectile;
use crate::save::board_base::BoardBase;
use crate::save::datasync::{DataError, DataSync};
use crate::save::entity::{self, GameObject};
use crate::save::tails::{
    ChallengeTail, CoinTail, CursorObjectTail, CursorPreviewTail, GridItemTail, LawnMowerTail,
    MessageWidgetTail, MusicTail, PlantTail, ProjectileTail, SeedBankTail, SeedPacketTail,
    ZombieTail,
};
use crate::save::v4::{self, Chunk, ChunkType};
use crate::zombie::Zombie;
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

    /// ref: LawnLoadGameV4 (SaveGame.cpp:2244-2293) -- after a successful
    /// parse the board takes over the persisted state: the base fields, the six
    /// entity arrays (their bookkeeping words included, so the next allocation
    /// continues the same generation sequence), the seed bank and the cursor.
    pub fn apply_to(&self, board: &mut Board) {
        board.base = self.base.clone();
        board.stage = crate::board::StageFlags::from_background(self.base.background);

        apply_entity_chunk(&self.zombies, &mut board.zombies, zombie_from_tail);
        apply_entity_chunk(&self.plants, &mut board.plants, plant_from_tail);
        apply_entity_chunk(
            &self.projectiles,
            &mut board.projectiles,
            projectile_from_tail,
        );
        apply_entity_chunk(&self.coins, &mut board.coins, coin_from_tail);
        apply_entity_chunk(&self.mowers, &mut board.lawn_mowers, |tail, _| {
            mower_from_tail(tail)
        });
        apply_entity_chunk(&self.grid_items, &mut board.grid_items, |tail, _| {
            grid_item_from_tail(tail)
        });

        if let Some((_, bank)) = &self.seed_bank {
            board.seed_bank.num_packets = bank.num_packets;
            board.seed_bank.cut_scene_darken = bank.cut_scene_darken;
            board.seed_bank.conveyor_belt_counter = bank.conveyor_belt_counter;
        }
        for (index, slot) in self.seed_packets.iter().enumerate().take(SEEDBANK_MAX) {
            let Some(tail) = &slot.tail else { continue };
            let packet = &mut board.seed_packets[index];
            packet.refresh_counter = tail.refresh_counter;
            packet.refresh_time = tail.refresh_time;
            packet.offset_x = tail.offset_x;
            packet.packet_type = SeedType::try_from(tail.packet_type).unwrap_or(SeedType::SeedNone);
            packet.imitater_type =
                SeedType::try_from(tail.imitater_type).unwrap_or(SeedType::SeedNone);
            packet.active = tail.active;
            packet.refreshing = tail.refreshing;
            packet.times_used = tail.times_used;
            packet.slot_machine_countdown = tail.slot_machine_countdown;
            packet.slot_machining_next_seed =
                SeedType::try_from(tail.slot_machining_next_seed).unwrap_or(SeedType::SeedNone);
            packet.slot_machining_position = tail.slot_machining_position;
            if let Some(object) = slot.game_object {
                packet.x = object.x;
                packet.y = object.y;
            }
        }

        // ref: chunk 19 -- the challenge record comes back with the board
        if let Some(tail) = &self.challenge {
            board.challenge = challenge_from_tail(tail);
        }

        board.cursor_plant = self.cursor.as_ref().and_then(|(_, tail)| {
            let seed = SeedType::try_from(tail.cursor_type_holder).ok()?;
            if seed == SeedType::SeedNone {
                return None;
            }
            Some(crate::board::CursorPlant {
                seed_type: seed,
                imitater_type: SeedType::try_from(tail.imitater_type).unwrap_or(SeedType::SeedNone),
                seed_bank_index: tail.seed_bank_index,
            })
        });
        board.cursor_usable_coin = self.cursor.as_ref().and_then(|(_, tail)| {
            if tail.cursor_type == CursorType::CursorTypePlantFromUsableCoin as i32
                && tail.coin_id > 0
            {
                Some(tail.coin_id - 1)
            } else {
                None
            }
        });
    }

    /// ref: the write half of LawnSaveGame (2793-2815): every chunk the port
    /// models is captured from the live board, not just the base.
    ///
    /// The C++ writes all twenty chunks; the port fills the ones whose state
    /// lives on `Board` today:
    ///
    /// * chunk 1 -- the board-base fields,
    /// * chunks 2-7 -- the six entity DataArrays (zombies, plants,
    ///   projectiles, coins, mowers, grid items) with their bookkeeping words,
    /// * chunk 14 -- the cursor object (the seed in hand),
    /// * chunks 17/18 -- the seed bank and its ten packets.
    ///
    /// The rest (particles, reanimations, trails, attachments, the cursor
    /// preview, the advice widget, the challenge record, the music state) belongs
    /// to layers the board does not own yet, so they stay empty instead of being
    /// written as zeros that would look like state.
    pub fn capture_from(board: &Board) -> Self {
        let mut save = Self::new(board.base.clone());

        save.zombies = capture_entity_chunk(&board.zombies, zombie_game_object, zombie_tail);
        save.plants = capture_entity_chunk(&board.plants, plant_game_object, plant_tail);
        save.projectiles =
            capture_entity_chunk(&board.projectiles, projectile_game_object, projectile_tail);
        save.coins = capture_entity_chunk(&board.coins, coin_game_object, coin_tail);
        // ref: LawnMower / GridItem do not derive from GameObject, so their
        // chunks carry the tail only
        save.mowers = capture_tail_only_chunk(&board.lawn_mowers, mower_tail);
        save.grid_items = capture_tail_only_chunk(&board.grid_items, grid_item_tail);

        // ref: SyncCursorObjectTailPortable (SaveGame.cpp:658-670) -- `mType` is
        // the seed in hand (the port calls that field `cursor_type_holder`) and
        // `mCursorType` the mode; a seed taken off the bank strip is
        // CURSOR_TYPE_PLANT_FROM_BANK.
        save.cursor = board.cursor_plant.map(|cursor| {
            let mut tail = CursorObjectTail::default();
            tail.seed_bank_index = cursor.seed_bank_index;
            tail.coin_id = board.cursor_usable_coin.map(|index| index + 1).unwrap_or(0);
            tail.cursor_type_holder = cursor.seed_type as i32;
            tail.cursor_type = if board.cursor_usable_coin.is_some() {
                CursorType::CursorTypePlantFromUsableCoin as i32
            } else {
                CursorType::CursorTypePlantFromBank as i32
            };
            tail.imitater_type = cursor.imitater_type as i32;
            (
                GameObject {
                    visible: true,
                    ..GameObject::default()
                },
                tail,
            )
        });

        // ref: chunks 17/18 -- the bank strip and its packets
        let mut bank_tail = SeedBankTail::default();
        bank_tail.num_packets = board.seed_bank.num_packets;
        bank_tail.cut_scene_darken = board.seed_bank.cut_scene_darken;
        bank_tail.conveyor_belt_counter = board.seed_bank.conveyor_belt_counter;
        save.seed_bank = Some((
            GameObject {
                x: board.seed_bank.x,
                y: board.seed_bank.y,
                width: board.seed_bank.width,
                height: board.seed_bank.height,
                visible: true,
                row: 0,
                render_order: 0,
            },
            bank_tail,
        ));
        save.seed_packets = (0..SEEDBANK_MAX)
            .map(|index| {
                let packet = &board.seed_packets[index];
                let mut tail = SeedPacketTail::default();
                tail.refresh_counter = packet.refresh_counter;
                tail.refresh_time = packet.refresh_time;
                tail.index = index as i32;
                tail.offset_x = packet.offset_x;
                tail.packet_type = packet.packet_type as i32;
                tail.imitater_type = packet.imitater_type as i32;
                tail.active = packet.active;
                tail.refreshing = packet.refreshing;
                tail.times_used = packet.times_used;
                tail.slot_machine_countdown = packet.slot_machine_countdown;
                tail.slot_machining_next_seed = packet.slot_machining_next_seed as i32;
                tail.slot_machining_position = packet.slot_machining_position;
                EntitySlot {
                    raw_id: 0,
                    game_object: Some(GameObject {
                        x: packet.x,
                        y: packet.y,
                        visible: true,
                        ..GameObject::default()
                    }),
                    tail: Some(tail),
                }
            })
            .collect();

        // ref: chunk 19 -- SyncChallengeTailPortable (SaveGame.cpp:714-738).
        // The belt timer, the bowling stripe and the survival stage all live
        // here, so a mid-level save of 1-5 resumes with its belt still
        // running.
        save.challenge = Some(challenge_tail(&board.challenge));

        save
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

// =====================================================================
// live board <-> save records
// =====================================================================
//
// `LawnSaveGame` writes each chunk straight out of the live object graph. The
// port's wire types (`*Tail`) are separate from the logic structs on purpose
// (see `tails.rs`), so both directions live here: `*_tail` for the write side
// and `*_from_tail` for the read side. Fields the logic structs do not model
// yet (reanimation ids, animation counters, magnet items, the cached attack
// rect) stay at their zero default -- they are view state or are recomputed,
// and inventing values for them would be worse than a zero.

/// Build one entity chunk from a live `DataArray`.
/// // ref: SyncDataArrayPortableTLV write half (SaveGame.cpp:1407-1456)
fn capture_entity_chunk<T, U, O, F>(
    array: &DataArray<T>,
    to_object: O,
    to_tail: F,
) -> EntityChunk<U>
where
    O: Fn(&T) -> GameObject,
    F: Fn(&T) -> U,
{
    let header = ArrayHeader {
        free_list_head: array.free_list_head(),
        max_used_count: array.max_used_count(),
        size: array.size(),
        next_key: array.next_key(),
        max_size: array.max_size(),
    };
    let mut slots = Vec::with_capacity(header.max_used_count as usize);
    for index in 0..header.max_used_count {
        let raw_id = array.raw_id_at(index).unwrap_or(0);
        match array.get_at(index) {
            Some(value) => slots.push(EntitySlot {
                raw_id,
                game_object: Some(to_object(value)),
                tail: Some(to_tail(value)),
            }),
            // ref: 1453-1455 -- a dead slot keeps its raw id (the free-list
            // link) and carries no payload
            None => slots.push(EntitySlot {
                raw_id,
                game_object: None,
                tail: None,
            }),
        }
    }
    EntityChunk { header, slots }
}

/// The same, for the two arrays whose entity does not derive from `GameObject`
/// (LawnMower, GridItem): no field 1 is written at all.
fn capture_tail_only_chunk<T, U, F>(array: &DataArray<T>, to_tail: F) -> EntityChunk<U>
where
    F: Fn(&T) -> U,
{
    capture_entity_chunk(array, |_| GameObject::default(), to_tail)
}

/// Rebuild a live `DataArray` from one entity chunk.
/// // ref: SyncDataArrayPortableTLV read half (1418-1441)
fn apply_entity_chunk<U, T, F>(chunk: &EntityChunk<U>, array: &mut DataArray<T>, to_value: F)
where
    F: Fn(&U, &GameObject) -> T,
{
    array.clear_slots();
    for (index, slot) in chunk.slots.iter().enumerate() {
        if let Some(tail) = &slot.tail {
            let object = slot.game_object.unwrap_or_default();
            array.set_slot(index as u32, slot.raw_id, to_value(tail, &object));
        } else {
            // a dead slot only restores its raw id (the free-list link)
            array.set_raw_id_at(index as u32, slot.raw_id);
        }
    }
    array.restore_raw_state(
        chunk.header.free_list_head,
        chunk.header.max_used_count,
        chunk.header.size,
        chunk.header.next_key,
    );
}

/// ref: FloatRoundToInt (PvzpCommon.h:178) -- C-style round half away from zero,
/// which is what the C++ `mX = (int)mPosX` sites actually want.
fn round_to_i32(value: f32) -> i32 {
    if value >= 0.0 {
        (value + 0.5) as i32
    } else {
        (value - 0.5) as i32
    }
}

fn zombie_game_object(z: &Zombie) -> GameObject {
    GameObject {
        x: round_to_i32(z.pos_x),
        y: round_to_i32(z.pos_y),
        width: z.width,
        height: z.height,
        visible: true,
        row: z.row,
        render_order: z.render_order,
    }
}

fn zombie_tail(z: &Zombie) -> ZombieTail {
    let mut tail = ZombieTail::default();
    tail.zombie_type = z.zombie_type;
    tail.zombie_phase = z.zombie_phase;
    tail.pos_x = z.pos_x;
    tail.pos_y = z.pos_y;
    tail.vel_x = z.vel_x;
    tail.anim_ticks_per_frame = z.anim_ticks_per_frame;
    tail.anim_counter = z.anim_counter;
    tail.frame = z.frame;
    tail.is_eating = z.is_eating;
    tail.just_got_shot_counter = z.just_got_shot_counter;
    tail.shield_just_got_shot_counter = z.shield_just_got_shot_counter;
    tail.shield_recoil_counter = z.shield_recoil_counter;
    tail.zombie_age = z.zombie_age;
    tail.zombie_height = z.zombie_height;
    tail.from_wave = z.from_wave;
    tail.dropped_loot = z.dropped_loot;
    tail.zombie_fade = z.zombie_fade;
    // ref: SyncZombieTailPortable (SaveGame.cpp:794/798)
    tail.phase_counter = z.phase_counter;
    tail.flat_tires = z.flat_tires;
    tail.target_col = z.target_col;
    tail.related_zombie_id = z.related_zombie_id;
    tail.follower_zombie_id = z.follower_zombie_id;
    tail.summon_counter = z.summon_counter;
    tail.altitude = z.altitude;
    tail.scale_zombie = z.scale_zombie;
    tail.zombie_rect = z.zombie_rect;
    tail.zombie_attack_rect = z.zombie_attack_rect;
    tail.chilled_counter = z.chilled_counter;
    tail.buttered_counter = z.buttered_counter;
    tail.ice_trap_counter = z.ice_trap_counter;
    tail.mind_controlled = z.mind_controlled;
    tail.blowing_away = z.blowing_away;
    tail.has_head = z.has_head;
    tail.has_arm = z.has_arm;
    tail.has_object = z.has_object;
    tail.in_pool = z.in_pool;
    tail.on_high_ground = z.on_high_ground;
    tail.helm_type = z.helm_type;
    tail.body_health = z.body_health;
    tail.body_max_health = z.body_max_health;
    tail.helm_health = z.helm_health;
    tail.helm_max_health = z.helm_max_health;
    tail.shield_type = z.shield_type;
    tail.shield_health = z.shield_health;
    tail.shield_max_health = z.shield_max_health;
    tail.flying_health = z.flying_health;
    tail.flying_max_health = z.flying_max_health;
    tail.dead = z.dead;
    tail.vel_z = z.vel_z;
    tail
}

/// The live `Challenge` record as its save tail.
/// // ref: SyncChallengeTailPortable (SaveGame.cpp:714-738)
///
/// `reanim_challenge` and `reanim_clouds` are view handles the port has no
/// equivalent for; they are written as the null id, which is what the C++
/// writes for a challenge that never spawned one.
fn challenge_tail(challenge: &crate::challenge::Challenge) -> ChallengeTail {
    let mut tail = ChallengeTail::default();
    tail.beghouled_mouse_capture = challenge.beghouled_mouse_capture as i32;
    tail.beghouled_mouse_down_x = challenge.beghouled_mouse_down_x;
    tail.beghouled_mouse_down_y = challenge.beghouled_mouse_down_y;
    // ref: the C++ writes mBeghouledEated as a flat 54-int run, row by row
    let mut index = 0usize;
    for column in challenge.beghouled_eated.iter() {
        for cell in column.iter() {
            tail.beghouled_eated[index] = *cell as i32;
            index += 1;
        }
    }
    for (slot, purchased) in tail
        .beghouled_purchased_upgrade
        .iter_mut()
        .zip(challenge.beghouled_purchased_upgrade.iter())
    {
        *slot = *purchased as i32;
    }
    tail.beghouled_matches_this_move = challenge.beghouled_matches_this_move;
    tail.challenge_state = challenge.challenge_state as i32;
    tail.challenge_state_counter = challenge.challenge_state_counter;
    tail.conveyor_belt_counter = challenge.conveyor_belt_counter;
    tail.challenge_score = challenge.challenge_score;
    tail.show_bowling_line = challenge.show_bowling_line as i32;
    tail.last_conveyor_seed_type = challenge.last_conveyor_seed_type as i32;
    tail.survival_stage = challenge.survival_stage;
    tail.slot_machine_roll_count = challenge.slot_machine_roll_count;
    tail.clouds_counter = challenge.clouds_counter;
    tail.challenge_grid_x = challenge.challenge_grid_x;
    tail.challenge_grid_y = challenge.challenge_grid_y;
    tail.scary_potter_pots = challenge.scary_potter_pots;
    tail.rain_counter = challenge.rain_counter;
    tail.tree_of_wisdom_talk_index = challenge.tree_of_wisdom_talk_index;
    tail
}

/// The save tail back into the live record.
fn challenge_from_tail(tail: &ChallengeTail) -> crate::challenge::Challenge {
    use crate::challenge::{BEGHOULED_STATE_X, BEGHOULED_STATE_Y, NUM_BEGHOULED_UPGRADES};
    let mut challenge = crate::challenge::Challenge::default();
    challenge.beghouled_mouse_capture = tail.beghouled_mouse_capture != 0;
    challenge.beghouled_mouse_down_x = tail.beghouled_mouse_down_x;
    challenge.beghouled_mouse_down_y = tail.beghouled_mouse_down_y;
    for column in 0..BEGHOULED_STATE_X {
        for row in 0..BEGHOULED_STATE_Y {
            challenge.beghouled_eated[column][row] =
                tail.beghouled_eated[column * BEGHOULED_STATE_Y + row] != 0;
        }
    }
    for index in 0..NUM_BEGHOULED_UPGRADES {
        challenge.beghouled_purchased_upgrade[index] = tail.beghouled_purchased_upgrade[index] != 0;
    }
    challenge.beghouled_matches_this_move = tail.beghouled_matches_this_move;
    challenge.challenge_state = crate::enums::ChallengeState::try_from(tail.challenge_state)
        .unwrap_or(crate::enums::ChallengeState::StatechallengeNormal);
    challenge.challenge_state_counter = tail.challenge_state_counter;
    challenge.conveyor_belt_counter = tail.conveyor_belt_counter;
    challenge.challenge_score = tail.challenge_score;
    challenge.show_bowling_line = tail.show_bowling_line != 0;
    challenge.last_conveyor_seed_type =
        SeedType::try_from(tail.last_conveyor_seed_type).unwrap_or(SeedType::SeedNone);
    challenge.survival_stage = tail.survival_stage;
    challenge.slot_machine_roll_count = tail.slot_machine_roll_count;
    challenge.clouds_counter = tail.clouds_counter;
    challenge.challenge_grid_x = tail.challenge_grid_x;
    challenge.challenge_grid_y = tail.challenge_grid_y;
    challenge.scary_potter_pots = tail.scary_potter_pots;
    challenge.rain_counter = tail.rain_counter;
    challenge.tree_of_wisdom_talk_index = tail.tree_of_wisdom_talk_index;
    challenge
}

fn zombie_from_tail(tail: &ZombieTail, object: &GameObject) -> Zombie {
    Zombie {
        zombie_type: tail.zombie_type,
        zombie_phase: tail.zombie_phase,
        zombie_height: tail.zombie_height,
        pos_x: tail.pos_x,
        pos_y: tail.pos_y,
        vel_x: tail.vel_x,
        vel_z: tail.vel_z,
        row: object.row,
        altitude: tail.altitude,
        scale_zombie: if tail.scale_zombie > 0.0 {
            tail.scale_zombie
        } else {
            // a pre-scale port save wrote 0.0 here; fall back to the type default
            crate::zombie::zombie_type_scale(tail.zombie_type)
        },
        dead: tail.dead,
        has_head: tail.has_head,
        has_arm: tail.has_arm,
        has_object: tail.has_object,
        in_pool: tail.in_pool,
        on_high_ground: tail.on_high_ground,
        is_eating: tail.is_eating,
        mind_controlled: tail.mind_controlled,
        body_health: tail.body_health,
        body_max_health: tail.body_max_health,
        helm_type: tail.helm_type,
        helm_health: tail.helm_health,
        helm_max_health: tail.helm_max_health,
        shield_type: tail.shield_type,
        shield_health: tail.shield_health,
        shield_max_health: tail.shield_max_health,
        flying_health: tail.flying_health,
        flying_max_health: tail.flying_max_health,
        just_got_shot_counter: tail.just_got_shot_counter,
        shield_just_got_shot_counter: tail.shield_just_got_shot_counter,
        shield_recoil_counter: tail.shield_recoil_counter,
        chilled_counter: tail.chilled_counter,
        buttered_counter: tail.buttered_counter,
        ice_trap_counter: tail.ice_trap_counter,
        blowing_away: tail.blowing_away,
        target_col: tail.target_col,
        related_zombie_id: tail.related_zombie_id,
        follower_zombie_id: tail.follower_zombie_id,
        summon_counter: tail.summon_counter,
        width: object.width,
        height: object.height,
        render_order: object.render_order,
        zombie_rect: tail.zombie_rect,
        zombie_attack_rect: tail.zombie_attack_rect,
        from_wave: tail.from_wave,
        zombie_age: tail.zombie_age,
        dropped_loot: tail.dropped_loot,
        anim_ticks_per_frame: tail.anim_ticks_per_frame,
        anim_counter: tail.anim_counter,
        frame: tail.frame,
        zombie_fade: tail.zombie_fade,
        phase_counter: tail.phase_counter,
        flat_tires: tail.flat_tires,
        zamboni_wheelie2: false,
        groan_counter: tail.groan_counter,
        variant: tail.variant,
    }
}

fn plant_game_object(p: &Plant) -> GameObject {
    GameObject {
        x: p.x,
        y: p.y,
        width: p.width,
        height: p.height,
        visible: p.visible,
        row: p.row,
        render_order: p.render_order,
    }
}

fn plant_tail(p: &Plant) -> PlantTail {
    let def = plant_def(p.seed_type);
    let mut tail = PlantTail::default();
    tail.seed_type = p.seed_type as i32;
    tail.plant_col = p.plant_col;
    tail.state = p.state as i32;
    tail.plant_health = p.plant_health;
    tail.plant_max_health = p.plant_max_health;
    tail.subclass = def.map(|d| d.sub_class as i32).unwrap_or(0);
    tail.state_countdown = p.state_countdown;
    tail.launch_counter = p.launch_counter;
    tail.launch_rate = def.map(|d| d.launch_rate).unwrap_or(0);
    tail.plant_rect = p.plant_rect();
    // the attack rect is a board query in the port (wall-nut bowling shifts
    // it), so the cached copy the C++ stores stays empty here
    tail.shooting_counter = p.shooting_counter;
    tail.recently_eaten_countdown = p.recently_eaten_countdown;
    tail.is_asleep = p.is_asleep;
    tail.wake_up_counter = p.wake_up_counter;
    tail.eaten_flash_countdown = p.eaten_flash_countdown;
    tail.do_special_countdown = p.do_special_countdown;
    // ref: SaveGame.cpp:866/900 -- the squished plant and its fade counter
    tail.squished = p.squished;
    tail.disappear_countdown = p.disappear_countdown;
    tail.imitater_type = p.imitater_type as i32;
    tail.dead = p.dead;
    tail.target_x = p.target_x;
    tail.target_y = p.target_y;
    tail.start_row = p.start_row;
    // ref: SyncMagnetItemPortable (SaveGame.cpp:632-639)
    for (slot, item) in tail.magnet_items.iter_mut().zip(p.magnet_items.iter()) {
        slot.pos_x = item.pos_x;
        slot.pos_y = item.pos_y;
        slot.dest_offset_x = item.dest_offset_x;
        slot.dest_offset_y = item.dest_offset_y;
        slot.item_type = item.item_type as i32;
    }
    // ref: SyncPlantTailPortable SyncEnumU32(mTargetZombieID) -- encoded like
    // the projectile's target id: 0 means none, otherwise slot index + 1.
    tail.target_zombie_id = p
        .target_zombie_index
        .map(|index| (index as u32).wrapping_add(1))
        .unwrap_or(0);
    tail.potted_plant_index = p.potted_plant_index;
    tail.is_on_board = p.plant_col >= 0;
    // ref: SaveGame.cpp:903 -- SyncBool(thePlant.mHighlighted)
    tail.highlighted = p.highlighted;
    tail
}

fn plant_from_tail(tail: &PlantTail, object: &GameObject) -> Plant {
    let seed_type = SeedType::try_from(tail.seed_type).unwrap_or(SeedType::SeedNone);
    let mut plant = Plant::new(seed_type, object.row, tail.plant_col, object.x, object.y);
    plant.width = object.width.max(1);
    plant.height = object.height.max(1);
    plant.state = crate::plant::plant_state_from_i32(tail.state);
    plant.state_countdown = tail.state_countdown;
    plant.launch_counter = tail.launch_counter;
    plant.shooting_counter = tail.shooting_counter;
    plant.eaten_flash_countdown = tail.eaten_flash_countdown;
    plant.dead = tail.dead;
    plant.visible = object.visible;
    plant.render_order = object.render_order;
    plant.plant_health = tail.plant_health;
    plant.plant_max_health = tail.plant_max_health;
    plant.recently_eaten_countdown = tail.recently_eaten_countdown;
    plant.is_asleep = tail.is_asleep;
    plant.wake_up_counter = tail.wake_up_counter;
    plant.do_special_countdown = tail.do_special_countdown;
    plant.squished = tail.squished;
    plant.disappear_countdown = tail.disappear_countdown;
    plant.imitater_type = SeedType::try_from(tail.imitater_type).unwrap_or(SeedType::SeedNone);
    plant.target_x = tail.target_x;
    plant.target_y = tail.target_y;
    plant.start_row = tail.start_row;
    // ref: SyncMagnetItemPortable -- map the raw discriminator back
    for (item, slot) in tail.magnet_items.iter().zip(plant.magnet_items.iter_mut()) {
        slot.pos_x = item.pos_x;
        slot.pos_y = item.pos_y;
        slot.dest_offset_x = item.dest_offset_x;
        slot.dest_offset_y = item.dest_offset_y;
        slot.item_type = crate::enums::MagnetItemType::try_from(item.item_type)
            .unwrap_or_default();
    }
    plant.target_zombie_index = if tail.target_zombie_id == 0 {
        None
    } else {
        Some(tail.target_zombie_id as usize - 1)
    };
    plant.potted_plant_index = tail.potted_plant_index;
    plant.highlighted = tail.highlighted;
    plant
}

fn projectile_game_object(p: &Projectile) -> GameObject {
    GameObject {
        x: p.x,
        y: p.y,
        width: p.width,
        height: p.height,
        visible: true,
        row: p.row,
        render_order: p.render_order,
    }
}

fn projectile_tail(p: &Projectile) -> ProjectileTail {
    let mut tail = ProjectileTail::default();
    tail.pos_x = p.pos_x;
    tail.pos_y = p.pos_y;
    tail.pos_z = p.pos_z;
    tail.vel_x = p.vel_x;
    tail.vel_y = p.vel_y;
    tail.vel_z = p.vel_z;
    tail.acc_z = p.acc_z;
    tail.shadow_y = p.shadow_y;
    tail.dead = p.dead;
    tail.motion_type = p.motion_type as i32;
    tail.projectile_type = p.projectile_type as i32;
    tail.projectile_age = p.projectile_age;
    tail.rotation = p.rotation;
    tail.rotation_speed = p.rotation_speed;
    tail.on_high_ground = p.on_high_ground;
    tail.damage_range_flags = p.damage_range_flags;
    // ref: SyncProjectileTailPortable mHitTorchwoodGridX (SaveGame.cpp:929)
    tail.hit_torchwood_grid_x = p.hit_torchwood_grid_x;
    tail.cob_target_x = p.cob_target_x;
    tail.cob_target_row = p.cob_target_row;
    // ref: SyncEnumU32(mTargetZombieID) -- a live handle, 0 for "no target"
    tail.target_zombie_id = p
        .target_zombie_index
        .map(|index| (index as u32).wrapping_add(1))
        .unwrap_or(0);
    tail
}

fn projectile_from_tail(tail: &ProjectileTail, object: &GameObject) -> Projectile {
    let mut projectile = Projectile::new(
        ProjectileType::try_from(tail.projectile_type)
            .unwrap_or(crate::enums::ProjectileType::ProjectilePea),
        ProjectileMotion::try_from(tail.motion_type)
            .unwrap_or(crate::enums::ProjectileMotion::MotionStraight),
        object.row,
        tail.pos_x,
        tail.pos_y,
    );
    projectile.pos_z = tail.pos_z;
    projectile.vel_x = tail.vel_x;
    projectile.vel_y = tail.vel_y;
    projectile.vel_z = tail.vel_z;
    projectile.acc_z = tail.acc_z;
    projectile.shadow_y = tail.shadow_y;
    projectile.dead = tail.dead;
    projectile.projectile_age = tail.projectile_age;
    projectile.rotation = tail.rotation;
    projectile.rotation_speed = tail.rotation_speed;
    projectile.on_high_ground = tail.on_high_ground;
    projectile.damage_range_flags = tail.damage_range_flags;
    projectile.hit_torchwood_grid_x = tail.hit_torchwood_grid_x;
    projectile.cob_target_x = tail.cob_target_x;
    projectile.cob_target_row = tail.cob_target_row;
    projectile.target_zombie_index = if tail.target_zombie_id == 0 {
        None
    } else {
        Some(tail.target_zombie_id as usize - 1)
    };
    projectile.width = object.width.max(1);
    projectile.height = object.height.max(1);
    projectile.x = object.x;
    projectile.y = object.y;
    projectile.render_order = object.render_order;
    projectile
}

fn coin_game_object(c: &Coin) -> GameObject {
    GameObject {
        x: c.pos_x as i32,
        y: c.pos_y as i32,
        width: c.width,
        height: c.height,
        visible: true,
        row: 0,
        render_order: c.render_order,
    }
}

fn coin_tail(c: &Coin) -> CoinTail {
    let mut tail = CoinTail::default();
    tail.pos_x = c.pos_x;
    tail.pos_y = c.pos_y;
    tail.vel_x = c.vel_x;
    tail.vel_y = c.vel_y;
    tail.scale = c.scale;
    tail.dead = c.dead;
    tail.fade_count = c.fade_count;
    tail.collect_x = c.collect_x;
    tail.collect_y = c.collect_y;
    tail.ground_y = c.ground_y;
    tail.coin_age = c.coin_age;
    tail.is_being_collected = c.is_being_collected;
    tail.disappear_counter = c.disappear_counter;
    tail.coin_type = c.coin_type as i32;
    tail.coin_motion = c.coin_motion as i32;
    tail.collection_distance = c.collection_distance;
    tail.usable_seed_type = c.usable_seed_type as i32;
    tail.needs_bouncy_arrow = c.needs_bouncy_arrow;
    tail.has_bouncy_arrow = c.has_bouncy_arrow;
    tail.hit_ground = c.hit_ground;
    tail.times_dropped = c.times_dropped;
    tail
}

fn coin_from_tail(tail: &CoinTail, object: &GameObject) -> Coin {
    let mut coin = Coin::default();
    coin.pos_x = tail.pos_x;
    coin.pos_y = tail.pos_y;
    coin.vel_x = tail.vel_x;
    coin.vel_y = tail.vel_y;
    coin.scale = tail.scale;
    coin.dead = tail.dead;
    coin.fade_count = tail.fade_count;
    coin.collect_x = tail.collect_x;
    coin.collect_y = tail.collect_y;
    coin.ground_y = tail.ground_y;
    coin.coin_age = tail.coin_age;
    coin.is_being_collected = tail.is_being_collected;
    coin.disappear_counter = tail.disappear_counter;
    coin.coin_type = CoinType::try_from(tail.coin_type).unwrap_or(CoinType::CoinSilver);
    coin.coin_motion = CoinMotion::try_from(tail.coin_motion).unwrap_or(CoinMotion::CoinMotionCoin);
    coin.collection_distance = tail.collection_distance;
    coin.usable_seed_type =
        SeedType::try_from(tail.usable_seed_type).unwrap_or(SeedType::SeedNone);
    coin.needs_bouncy_arrow = tail.needs_bouncy_arrow;
    coin.has_bouncy_arrow = tail.has_bouncy_arrow;
    coin.hit_ground = tail.hit_ground;
    coin.times_dropped = tail.times_dropped;
    coin.width = object.width.max(1);
    coin.height = object.height.max(1);
    coin.render_order = object.render_order;
    coin
}

fn mower_tail(m: &LawnMower) -> LawnMowerTail {
    let mut tail = LawnMowerTail::default();
    tail.pos_x = m.pos_x;
    tail.pos_y = m.pos_y;
    tail.render_order = m.render_order;
    tail.row = m.row;
    tail.anim_ticks_per_frame = m.anim_ticks_per_frame;
    tail.chomp_counter = m.chomp_counter;
    tail.rolling_in_counter = m.rolling_in_counter;
    tail.squished_counter = m.squished_counter;
    tail.mower_state = m.mower_state as i32;
    tail.dead = m.dead;
    tail.visible = m.visible;
    tail.mower_type = m.mower_type as i32;
    tail.altitude = m.altitude;
    tail.mower_height = m.mower_height as i32;
    tail.last_portal_x = m.last_portal_x;
    tail
}

fn mower_from_tail(tail: &LawnMowerTail) -> LawnMower {
    let mut mower = LawnMower::default();
    mower.pos_x = tail.pos_x;
    mower.pos_y = tail.pos_y;
    mower.render_order = tail.render_order;
    mower.row = tail.row;
    mower.anim_ticks_per_frame = tail.anim_ticks_per_frame;
    mower.chomp_counter = tail.chomp_counter;
    mower.rolling_in_counter = tail.rolling_in_counter;
    mower.squished_counter = tail.squished_counter;
    mower.mower_state =
        LawnMowerState::try_from(tail.mower_state).unwrap_or(LawnMowerState::MowerReady);
    mower.dead = tail.dead;
    mower.visible = tail.visible;
    mower.mower_type =
        LawnMowerType::try_from(tail.mower_type).unwrap_or(LawnMowerType::LawnmowerLawn);
    mower.altitude = tail.altitude;
    mower.mower_height =
        MowerHeight::try_from(tail.mower_height).unwrap_or(MowerHeight::MowerHeightLand);
    mower.last_portal_x = tail.last_portal_x;
    mower
}

fn grid_item_tail(g: &GridItem) -> GridItemTail {
    let mut tail = GridItemTail::default();
    tail.grid_item_type = g.grid_item_type as i32;
    tail.grid_item_state = g.grid_item_state as i32;
    tail.grid_x = g.grid_x;
    tail.grid_y = g.grid_y;
    tail.grid_item_counter = g.grid_item_counter;
    tail.render_order = g.render_order;
    tail.dead = g.dead;
    tail.pos_x = g.pos_x;
    tail.pos_y = g.pos_y;
    tail.goal_x = g.goal_x;
    tail.goal_y = g.goal_y;
    tail.zombie_type = g.zombie_type.map(|t| t as i32).unwrap_or(0);
    tail.seed_type = g.seed_type.map(|t| t as i32).unwrap_or(0);
    tail.scary_pot_type = g.scary_pot_type as i32;
    tail.highlighted = g.highlighted;
    tail.transparent_counter = g.transparent_counter;
    tail.sun_count = g.sun_count;
    for (slot, frame) in tail
        .motion_trail_frames
        .iter_mut()
        .zip(g.motion_trail_frames)
    {
        slot.pos_x = frame.pos_x;
        slot.pos_y = frame.pos_y;
        slot.anim_time = frame.anim_time;
    }
    tail.motion_trail_count = g.motion_trail_count;
    tail
}

fn grid_item_from_tail(tail: &GridItemTail) -> GridItem {
    let mut item = GridItem::default();
    item.grid_item_type =
        GridItemType::try_from(tail.grid_item_type).unwrap_or(GridItemType::GriditemNone);
    item.grid_item_state =
        GridItemState::try_from(tail.grid_item_state).unwrap_or(GridItemState::GriditemStateNormal);
    item.grid_x = tail.grid_x;
    item.grid_y = tail.grid_y;
    item.grid_item_counter = tail.grid_item_counter;
    item.render_order = tail.render_order;
    item.dead = tail.dead;
    item.pos_x = tail.pos_x;
    item.pos_y = tail.pos_y;
    item.goal_x = tail.goal_x;
    item.goal_y = tail.goal_y;
    // ref: ZOMBIE_INVALID / SEED_NONE are the zero discriminants
    item.zombie_type = ZombieType::try_from(tail.zombie_type)
        .ok()
        .filter(|t| *t != ZombieType::ZombieInvalid);
    item.seed_type = SeedType::try_from(tail.seed_type)
        .ok()
        .filter(|t| *t != SeedType::SeedNone);
    item.scary_pot_type = crate::enums::ScaryPotType::try_from(tail.scary_pot_type)
        .unwrap_or(crate::enums::ScaryPotType::ScarypotNone);
    item.highlighted = tail.highlighted;
    item.transparent_counter = tail.transparent_counter;
    item.sun_count = tail.sun_count;
    for (slot, frame) in item
        .motion_trail_frames
        .iter_mut()
        .zip(tail.motion_trail_frames)
    {
        slot.pos_x = frame.pos_x;
        slot.pos_y = frame.pos_y;
        slot.anim_time = frame.anim_time;
    }
    item.motion_trail_count = tail.motion_trail_count;
    item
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
