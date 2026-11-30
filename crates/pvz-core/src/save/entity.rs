//! Entity-array TLV framework shared by the entity chunks.
//!
//! Clean-room translation of the DataArray serialization layer in
//! `src/Lawn/System/SaveGame.cpp`:
//! - `SyncDataArrayPortableTLV` (1404-1458) — five u32 bookkeeping words
//!   (`mFreeListHead`, `mMaxUsedCount`, `mSize`, `mNextKey`, `mMaxSize`)
//!   followed by `mMaxUsedCount` entries of `(raw_id, item_size, TLV bytes)`,
//! - `SyncDataArrayObjectsTLV` (1460-1485) and `SyncSingleObjectTLV`
//!   (1075-1115) — inside each item TLV stream, field `1` is the
//!   `GameObject` base and field `100` (`PORTABLE_FIELD_TAIL`) the entity
//!   tail,
//! - `SyncGameObjectPortable` (535-544) — the seven base fields,
//! - `ApplyFieldWithSync` (1028-1036) — a field whose payload does not parse
//!   is skipped, never fatal.
//!
//! Points that matter for compatibility:
//! - the id word written per slot is the **raw** `mItemIds[i]`; for a dead
//!   slot that is the free-list link, not a generation-tagged handle,
//! - a dead slot still gets an entry, but with `item_size == 0` and no TLV
//!   payload (1453-1455),
//! - `mMaxSize` is validated on read; a mismatch fails the whole chunk
//!   (1413-1415).

use crate::data_array::{DataArray, DATA_ARRAY_KEY_MASK};
use crate::save::datasync::{DataError, DataSync};

/// ref: PORTABLE_FIELD_TAIL (SaveGame.cpp:546)
pub const PORTABLE_FIELD_TAIL: u32 = 100;
/// ref: the GameObject base field id written by WriteGameObjectField
pub const GAMEOBJECT_FIELD: u32 = 1;

/// ref: SyncGameObjectPortable (SaveGame.cpp:535-544)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GameObject {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub visible: bool,
    pub row: i32,
    pub render_order: i32,
}

impl GameObject {
    /// ref: SyncGameObjectPortable
    pub fn sync(&mut self, sync: &mut DataSync<'_>) -> Result<(), DataError> {
        sync.sync_i32(&mut self.x)?;
        sync.sync_i32(&mut self.y)?;
        sync.sync_i32(&mut self.width)?;
        sync.sync_i32(&mut self.height)?;
        sync.sync_bool(&mut self.visible)?;
        sync.sync_i32(&mut self.row)?;
        sync.sync_i32(&mut self.render_order)?;
        Ok(())
    }
}

/// One parsed TLV entry inside an item payload.
pub struct FieldEntry<'a> {
    pub id: u32,
    pub data: &'a [u8],
}

/// Walk a TLV stream, calling `f` for each `(id, payload)` entry.
/// // ref: the TLVReader loops throughout SaveGame.cpp
pub fn walk_fields<'a, F>(data: &'a [u8], mut f: F)
where
    F: FnMut(FieldEntry<'a>),
{
    let mut pos = 0usize;
    while pos + 8 <= data.len() {
        let id = u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
        let size = u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
            as usize;
        pos += 8;
        if pos + size > data.len() {
            break;
        }
        f(FieldEntry {
            id,
            data: &data[pos..pos + size],
        });
        pos += size;
    }
}

/// Append one TLV entry.
/// // ref: AppendFieldWithSync (SaveGame.cpp:1010-1026)
pub fn push_field(out: &mut Vec<u8>, id: u32, payload: &[u8]) {
    out.extend_from_slice(&id.to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
}

/// Build the payload for one entity: field 1 = GameObject, field 100 = tail.
/// // ref: SyncDataArrayObjectsTLV write half (1464-1470)
pub fn build_object_payload<T, F>(object: &GameObject, item: &mut T, tail: F) -> Vec<u8>
where
    F: FnOnce(&mut T, &mut DataSync<'_>) -> Result<(), DataError>,
{
    let mut out = Vec::new();
    let mut base = *object;
    let mut base_bytes = Vec::new();
    {
        let mut sync = DataSync::writer(&mut base_bytes);
        base.sync(&mut sync).expect("game object write cannot fail");
    }
    push_field(&mut out, GAMEOBJECT_FIELD, &base_bytes);

    let mut tail_bytes = Vec::new();
    {
        let mut sync = DataSync::writer(&mut tail_bytes);
        tail(item, &mut sync).expect("entity tail write cannot fail");
    }
    push_field(&mut out, PORTABLE_FIELD_TAIL, &tail_bytes);
    out
}

/// Apply one entity payload: field 1 -> GameObject, field 100 -> tail.
/// // ref: SyncDataArrayObjectsTLV read half (1471-1484)
pub fn apply_object_payload<T, F>(
    payload: &[u8],
    object: &mut GameObject,
    item: &mut T,
    mut tail: F,
) where
    F: FnMut(&mut T, &mut DataSync<'_>) -> Result<(), DataError>,
{
    walk_fields(payload, |entry| match entry.id {
        GAMEOBJECT_FIELD => {
            let mut sync = DataSync::reader(entry.data);
            // ref: a field that fails to parse is skipped, not fatal
            let _ = object.sync(&mut sync);
        }
        PORTABLE_FIELD_TAIL => {
            let mut sync = DataSync::reader(entry.data);
            let _ = tail(item, &mut sync);
        }
        _ => {}
    });
}

/// Serialize a whole `DataArray<T>` of entities.
/// // ref: SyncDataArrayPortableTLV write half (1407-1456)
pub fn write_entity_array<T, F>(arr: &DataArray<T>, mut payload_for: F) -> Vec<u8>
where
    F: FnMut(&T) -> (GameObject, Vec<u8>),
{
    let mut out = Vec::new();
    {
        let mut sync = DataSync::writer(&mut out);
        let mut free_list_head = arr.free_list_head();
        let mut max_used_count = arr.max_used_count();
        let mut size = arr.size();
        let mut next_key = arr.next_key();
        let mut max_size = arr.max_size();
        sync.sync_u32(&mut free_list_head).unwrap();
        sync.sync_u32(&mut max_used_count).unwrap();
        sync.sync_u32(&mut size).unwrap();
        sync.sync_u32(&mut next_key).unwrap();
        sync.sync_u32(&mut max_size).unwrap();
    }

    for index in 0..arr.max_used_count() {
        let mut raw_id = arr.raw_id_at(index).unwrap_or(0);
        out.extend_from_slice(&raw_id.to_le_bytes());

        // ref: only live slots carry a payload (1445-1455)
        let live = raw_id & DATA_ARRAY_KEY_MASK != 0;
        let item_payload = if live {
            match arr.get_at(index) {
                Some(item) => {
                    let (object, bytes) = payload_for(item);
                    Some((object, bytes))
                }
                None => None,
            }
        } else {
            None
        };

        let item_bytes = match item_payload {
            Some((object, tail_bytes)) => {
                // rebuild the (GameObject, tail) pair into one TLV payload
                let mut payload = Vec::new();
                let mut base = object;
                let mut base_bytes = Vec::new();
                {
                    let mut sync = DataSync::writer(&mut base_bytes);
                    base.sync(&mut sync).unwrap();
                }
                push_field(&mut payload, GAMEOBJECT_FIELD, &base_bytes);
                push_field(&mut payload, PORTABLE_FIELD_TAIL, &tail_bytes);
                payload
            }
            None => Vec::new(),
        };
        out.extend_from_slice(&(item_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&item_bytes);
        let _ = &mut raw_id;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_object_round_trips() {
        let mut obj = GameObject {
            x: 10,
            y: -20,
            width: 30,
            height: 40,
            visible: true,
            row: 2,
            render_order: 1234,
        };
        let mut out = Vec::new();
        {
            let mut sync = DataSync::writer(&mut out);
            obj.sync(&mut sync).unwrap();
        }
        // 6 x i32 + 1 byte bool = 25 bytes
        assert_eq!(out.len(), 25);

        let mut back = GameObject::default();
        let mut sync = DataSync::reader(&out);
        back.sync(&mut sync).unwrap();
        assert_eq!(back, obj);
    }

    #[test]
    fn field_walk_visits_every_entry() {
        let mut blob = Vec::new();
        push_field(&mut blob, 1, &[1, 2, 3]);
        push_field(&mut blob, 100, &[4, 5]);
        let mut seen = Vec::new();
        walk_fields(&blob, |e| seen.push((e.id, e.data.to_vec())));
        assert_eq!(seen, vec![(1, vec![1, 2, 3]), (100, vec![4, 5])]);
    }

    #[test]
    fn truncated_field_is_ignored() {
        let mut blob = Vec::new();
        push_field(&mut blob, 1, &[1]);
        // claim a 10-byte field but supply 2 bytes
        blob.extend_from_slice(&100u32.to_le_bytes());
        blob.extend_from_slice(&10u32.to_le_bytes());
        blob.extend_from_slice(&[9, 9]);
        let mut seen = Vec::new();
        walk_fields(&blob, |e| seen.push(e.id));
        assert_eq!(seen, vec![1]);
    }

    #[test]
    fn object_payload_carries_both_fields() {
        let obj = GameObject::default();
        let mut item = 7u32;
        let payload = build_object_payload(&obj, &mut item, |v, sync| {
            let mut copy = *v;
            sync.sync_u32(&mut copy)?;
            *v = copy;
            Ok(())
        });
        let mut ids = Vec::new();
        walk_fields(&payload, |e| ids.push(e.id));
        assert_eq!(ids, vec![GAMEOBJECT_FIELD, PORTABLE_FIELD_TAIL]);
    }
}
