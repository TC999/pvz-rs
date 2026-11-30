//! Slot-map object array with stable u32 IDs.
//!
//! Clean-room translation of `src/PvzpLib/DataArray.h`.
//!
//! ## ID encoding contract (save-file visible, do not change)
//!
//! A live slot's ID is `(generation << 16) | slot_index` where:
//! - `generation` starts at **1001** when the array is initialized
//!   (`DataArrayInitialize`, DataArray.h:70) and wraps 1..65535
//!   (`mNextKey == DATA_ARRAY_MAX_SIZE` → 1, line 176),
//! - `slot_index` is the backing-array position,
//! - free-list links reuse `mItemIds[slot]` (0 = end of chain, so slot 0 can
//!   never be the free-list head sentinel — matches the C++ use of 0).
//!
//! The high-16 "generation" half is what makes a stale handle from a freed
//! slot fail lookup after the slot is reused with a new generation.
//!
//! C++ stores items inline (`DataArrayItem : T`) with placement new/destroy;
//! the Rust port stores `Option<T>` which keeps the same ID stability
//! semantics. `DATA_ARRAY_MAX_SIZE = 65536`.

use std::marker::PhantomData;

/// ref: DATA_ARRAY_INDEX_MASK
pub const DATA_ARRAY_INDEX_MASK: u32 = 0xFFFF;
/// ref: DATA_ARRAY_KEY_MASK
pub const DATA_ARRAY_KEY_MASK: u32 = 0xFFFF_0000;
/// ref: DATA_ARRAY_KEY_SHIFT
pub const DATA_ARRAY_KEY_SHIFT: u32 = 16;
/// ref: DATA_ARRAY_MAX_SIZE
pub const DATA_ARRAY_MAX_SIZE: u32 = 65536;
/// The generation the C++ constructor jumps to on initialize.
/// // ref: mNextKey = 1001U (DataArray.h:70)
pub const DATA_ARRAY_KEY_FIRST: u32 = 1001;
/// ID 0 is never valid for a live object (TryToGet rejects it).
pub const DATA_ARRAY_NULL_ID: u32 = 0;

/// Stable handle to a live object. Cheap to copy; safe to store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(transparent)]
pub struct DataArrayId(pub u32);

impl DataArrayId {
    /// Decode the slot index half. // ref: theId & DATA_ARRAY_INDEX_MASK
    pub fn index(self) -> u32 {
        self.0 & DATA_ARRAY_INDEX_MASK
    }

    /// Decode the generation half. // ref: theId >> DATA_ARRAY_KEY_SHIFT
    pub fn generation(self) -> u32 {
        (self.0 & DATA_ARRAY_KEY_MASK) >> DATA_ARRAY_KEY_SHIFT
    }
}

#[derive(Debug, thiserror::Error)]
pub enum DataArrayError {
    #[error("data array `{name}` is full ({max_size} slots)")]
    Full { name: &'static str, max_size: u32 },
    #[error("data array `{name}` already initialized")]
    AlreadyInitialized { name: &'static str },
    #[error("data array `{name}` not initialized")]
    NotInitialized { name: &'static str },
    #[error("DataArrayGet({0:#x}): no live object with that id")]
    StaleOrInvalidId(u32),
}

/// The slot-map.
pub struct DataArray<T> {
    items: Vec<Option<T>>,
    ids: Vec<u32>,
    max_used_count: u32,
    max_size: u32,
    free_list_head: u32,
    size: u32,
    next_key: u32,
    name: &'static str,
    _marker: PhantomData<T>,
}

impl<T> DataArray<T> {
    /// ref: DataArrayInitialize (theMaxSize, theName)
    pub fn new(max_size: u32, name: &'static str) -> Self {
        Self {
            items: (0..max_size).map(|_| None).collect(),
            ids: vec![0; max_size as usize],
            max_used_count: 0,
            max_size,
            free_list_head: 0,
            size: 0,
            // ref: mNextKey = 1001U — the save-visible contract
            next_key: DATA_ARRAY_KEY_FIRST,
            name,
            _marker: PhantomData,
        }
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn len(&self) -> u32 {
        self.size
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// Highest live slot index + 1. // ref: mMaxUsedCount
    pub fn max_used_count(&self) -> u32 {
        self.max_used_count
    }

    /// ref: DataArrayAlloc (lines 161-180)
    pub fn alloc(&mut self, value: T) -> Result<DataArrayId, DataArrayError> {
        if self.size >= self.max_size {
            return Err(DataArrayError::Full {
                name: self.name,
                max_size: self.max_size,
            });
        }

        let mut next = self.max_used_count;
        if self.free_list_head == self.max_used_count {
            // no recycled slots: extend the used region
            self.max_used_count += 1;
            self.free_list_head = self.max_used_count;
        } else {
            // pop from the free list
            next = self.free_list_head;
            self.free_list_head = self.ids[next as usize];
        }

        self.items[next as usize] = Some(value);
        let id = (self.next_key << DATA_ARRAY_KEY_SHIFT) | next;
        self.ids[next as usize] = id;
        self.next_key += 1;
        // ref: if (mNextKey == DATA_ARRAY_MAX_SIZE) mNextKey = 1;
        if self.next_key == DATA_ARRAY_MAX_SIZE {
            self.next_key = 1;
        }
        self.size += 1;
        Ok(DataArrayId(id))
    }

    /// ref: DataArrayTryToGet — None for id 0, out-of-range index, or a
    /// generation mismatch (freed or stale handle).
    pub fn try_get(&self, id: DataArrayId) -> Option<&T> {
        if id.0 == 0 || id.index() >= self.max_size {
            return None;
        }
        let idx = id.index() as usize;
        if self.ids[idx] != id.0 {
            return None;
        }
        self.items[idx].as_ref()
    }

    pub fn try_get_mut(&mut self, id: DataArrayId) -> Option<&mut T> {
        if id.0 == 0 || id.index() >= self.max_size {
            return None;
        }
        let idx = id.index() as usize;
        if self.ids[idx] != id.0 {
            return None;
        }
        self.items[idx].as_mut()
    }

    /// ref: DataArrayFree (lines 86-94): reset the slot, push it onto the
    /// free list head.
    pub fn free(&mut self, id: DataArrayId) -> Option<T> {
        let idx = id.index() as usize;
        if id.0 == 0 || idx >= self.max_size as usize || self.ids[idx] != id.0 {
            return None;
        }
        let value = self.items[idx].take();
        if value.is_none() {
            return None;
        }
        // free-list link: the slot now stores the previous head
        self.ids[idx] = self.free_list_head;
        self.free_list_head = idx as u32;
        self.size -= 1;
        value
    }

    /// ref: DataArrayGetItemAt — direct slot access (bounds-checked here).
    pub fn get_at(&self, index: u32) -> Option<&T> {
        self.items.get(index as usize)?.as_ref()
    }

    pub fn get_at_mut(&mut self, index: u32) -> Option<&mut T> {
        self.items.get_mut(index as usize)?.as_mut()
    }

    /// Live-slot id at an index (generation + index); None when free.
    /// // ref: DataArrayGetIDAt + the KEY_MASK liveness check
    pub fn id_at(&self, index: u32) -> Option<DataArrayId> {
        let id = *self.ids.get(index as usize)?;
        if id & DATA_ARRAY_KEY_MASK != 0 {
            Some(DataArrayId(id))
        } else {
            None
        }
    }

    /// ref: DataArrayFreeAll
    pub fn free_all(&mut self) {
        let mut idx = 0u32;
        while idx < self.max_used_count {
            if let Some(id) = self.id_at(idx) {
                self.free(id);
            }
            idx += 1;
        }
        self.free_list_head = 0;
        self.max_used_count = 0;
    }

    /// Index-ascending iteration over live slots.
    /// // ref: the Iterator (lines 120-159)
    pub fn iter(&self) -> impl Iterator<Item = (DataArrayId, &T)> {
        let max = self.max_used_count;
        (0..max)
            .map(|i| (i, self.items[i as usize].as_ref()))
            .filter_map(move |(i, v)| v.map(|t| (DataArrayId(self.ids[i as usize]), t)))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (DataArrayId, &mut T)> {
        let max = self.max_used_count;
        self.items
            .iter_mut()
            .take(max as usize)
            .enumerate()
            .filter_map(|(i, slot)| slot.as_mut().map(|t| (DataArrayId(self.ids[i]), t)))
    }
    // --- raw state access, for the save-game layer (SaveGame.cpp:1363-1402) ---
    //
    // The C++ serializes mFreeListHead, mMaxUsedCount, mSize, mNextKey and
    // mMaxSize verbatim, then walks slots 0..mMaxUsedCount reading the RAW
    // mItemIds[i] (a free slots entry there is the free-list link, not a
    // generation-tagged id). Reconstructing that state needs more than the
    // handle-oriented API above, so these accessors exist.

    /// ref: mMaxSize - must match the value in the file exactly.
    pub fn max_size(&self) -> u32 {
        self.max_size
    }

    /// ref: mSize - the live-object count.
    pub fn size(&self) -> u32 {
        self.size
    }

    /// ref: mNextKey - the next generation to hand out.
    pub fn next_key(&self) -> u32 {
        self.next_key
    }

    /// ref: mFreeListHead - slot index of the free-list head (or max_used_count).
    pub fn free_list_head(&self) -> u32 {
        self.free_list_head
    }

    /// Raw mItemIds[i], including free-list links for dead slots.
    pub fn raw_id_at(&self, index: u32) -> Option<u32> {
        self.ids.get(index as usize).copied()
    }

    /// Replace the raw id word at a slot (used while rebuilding from a save).
    pub fn set_raw_id_at(&mut self, index: u32, id: u32) {
        if let Some(slot) = self.ids.get_mut(index as usize) {
            *slot = id;
        }
    }

    /// Place an item into a slot and give it a raw id, without touching the
    /// free list or counters - the save loader restores those separately.
    pub fn set_slot(&mut self, index: u32, id: u32, value: T) {
        if let Some(slot) = self.items.get_mut(index as usize) {
            *slot = Some(value);
        }
        self.set_raw_id_at(index, id);
    }

    /// Overwrite the raw bookkeeping fields after a save load.
    pub fn restore_raw_state(
        &mut self,
        free_list_head: u32,
        max_used_count: u32,
        size: u32,
        next_key: u32,
    ) {
        self.free_list_head = free_list_head;
        self.max_used_count = max_used_count;
        self.size = size;
        self.next_key = next_key;
    }

    /// Reset every slot to empty and ids to 0 (before rebuilding from a save).
    pub fn clear_slots(&mut self) {
        for slot in self.items.iter_mut() {
            *slot = None;
        }
        self.ids.iter_mut().for_each(|id| *id = 0);
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_id_uses_generation_1001() {
        // ref: mNextKey = 1001U on DataArrayInitialize
        let mut arr: DataArray<u32> = DataArray::new(16, "test");
        let id = arr.alloc(42).unwrap();
        assert_eq!(id.generation(), 1001);
        assert_eq!(id.index(), 0);
        assert_eq!(*arr.try_get(id).unwrap(), 42);
    }

    #[test]
    fn ids_increment_and_encode_both_halves() {
        let mut arr: DataArray<u32> = DataArray::new(16, "test");
        let a = arr.alloc(1).unwrap();
        let b = arr.alloc(2).unwrap();
        assert_eq!(a.0, (1001 << 16) | 0);
        assert_eq!(b.0, (1002 << 16) | 1);
        assert_eq!(*arr.try_get(b).unwrap(), 2);
    }

    #[test]
    fn freed_slot_is_recycled_with_new_generation() {
        let mut arr: DataArray<u32> = DataArray::new(16, "test");
        let a = arr.alloc(1).unwrap();
        let b = arr.alloc(2).unwrap();
        arr.free(a).unwrap();
        // the old handle is now stale
        assert!(arr.try_get(a).is_none());
        // a new alloc recycles slot 0 with generation 1003
        let c = arr.alloc(3).unwrap();
        assert_eq!(c.index(), 0);
        assert_eq!(c.generation(), 1003);
        assert_eq!(*arr.try_get(c).unwrap(), 3);
        // b is untouched
        assert_eq!(*arr.try_get(b).unwrap(), 2);
        // freeing with the stale id a again is a no-op (slot now holds c's id)
        assert!(arr.free(a).is_none());
        assert_eq!(*arr.try_get(c).unwrap(), 3);
    }

    #[test]
    fn free_list_reuses_in_reverse_order() {
        // ref: free_list_head LIFO behavior (DataArrayFree pushes head)
        let mut arr: DataArray<u32> = DataArray::new(16, "test");
        let a = arr.alloc(0).unwrap();
        let b = arr.alloc(0).unwrap();
        let c = arr.alloc(0).unwrap();
        arr.free(a).unwrap();
        arr.free(b).unwrap();
        // LIFO: b's slot (1) comes back first, then a's slot (0)
        let x = arr.alloc(10).unwrap();
        assert_eq!(x.index(), 1);
        let y = arr.alloc(11).unwrap();
        assert_eq!(y.index(), 0);
        let _ = c;
    }

    #[test]
    fn generation_wraps_at_max() {
        // ref: if (mNextKey == DATA_ARRAY_MAX_SIZE) mNextKey = 1;
        let mut arr: DataArray<u32> = DataArray::new(4, "test");
        // force next_key near the wrap point
        arr.next_key = DATA_ARRAY_MAX_SIZE - 1;
        let a = arr.alloc(1).unwrap();
        assert_eq!(a.generation(), DATA_ARRAY_MAX_SIZE - 1);
        // this alloc increments next_key to MAX → wraps to 1
        let b = arr.alloc(2).unwrap();
        assert_eq!(b.generation(), 1);
    }

    #[test]
    fn zero_and_out_of_range_ids_are_rejected() {
        let mut arr: DataArray<u32> = DataArray::new(4, "test");
        let _ = arr.alloc(1).unwrap();
        assert!(arr.try_get(DataArrayId(0)).is_none());
        assert!(arr.try_get(DataArrayId((1001 << 16) | 9999)).is_none());
    }

    #[test]
    fn iter_visits_only_live_slots_in_order() {
        let mut arr: DataArray<u32> = DataArray::new(8, "test");
        let a = arr.alloc(10).unwrap();
        let _b = arr.alloc(20).unwrap();
        let c = arr.alloc(30).unwrap();
        arr.free(_b).unwrap();
        let seen: Vec<u32> = arr.iter().map(|(_, v)| *v).collect();
        assert_eq!(seen, vec![10, 30]);
        let ids: Vec<u32> = arr.iter().map(|(id, _)| id.0).collect();
        assert_eq!(ids[0], a.0);
        assert_eq!(ids[1], c.0);
    }

    #[test]
    fn free_all_resets_liveness() {
        let mut arr: DataArray<u32> = DataArray::new(8, "test");
        for i in 0..5 {
            let _ = arr.alloc(i).unwrap();
        }
        assert_eq!(arr.len(), 5);
        arr.free_all();
        assert_eq!(arr.len(), 0);
        assert_eq!(arr.max_used_count(), 0);
        assert!(arr.iter().next().is_none());
        // array remains usable after free_all
        let id = arr.alloc(99).unwrap();
        assert_eq!(*arr.try_get(id).unwrap(), 99);
    }

    #[test]
    fn full_array_errors() {
        let mut arr: DataArray<u32> = DataArray::new(2, "tiny");
        let _ = arr.alloc(1).unwrap();
        let _ = arr.alloc(2).unwrap();
        let err = arr.alloc(3).unwrap_err();
        assert!(matches!(err, DataArrayError::Full { .. }));
    }
}
