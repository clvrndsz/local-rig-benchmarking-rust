//! A generational arena: a slot map where handles are invalidated by removal.
//!
//! The point of the data structure is that a handle to a removed value must not
//! silently resolve to whatever was inserted into that slot afterwards. Each
//! slot carries a generation counter that is bumped on removal, and a handle
//! carries the generation it was issued under. A stale handle therefore fails
//! the comparison and reads as absent rather than as someone else's data.

use std::marker::PhantomData;

/// One slot in the arena. `value` is `None` when the slot is free.
#[derive(Debug)]
struct Slot<T> {
    generation: u32,
    value: Option<T>,
}

/// A handle to a value in an [`Arena`].
///
/// `Copy` regardless of whether `T` is: a handle is an index, not the value.
///
/// The `PhantomData<fn() -> T>` is deliberate. `PhantomData<T>` would make
/// `Handle<T>` covariant in `T` and inherit its drop-check obligations, which a
/// plain index has no business doing. A function-returning-`T` marker gives
/// covariance without ownership, and keeps `Handle<T>: Send + Sync` even when
/// `T` is neither.
pub struct Handle<T> {
    index: u32,
    generation: u32,
    _marker: PhantomData<fn() -> T>,
}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Handle<T> {}

impl<T> PartialEq for Handle<T> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index && self.generation == other.generation
    }
}

impl<T> Eq for Handle<T> {}

impl<T> std::fmt::Debug for Handle<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Handle")
            .field("index", &self.index)
            .field("generation", &self.generation)
            .finish()
    }
}

/// A generational arena.
#[derive(Debug)]
pub struct Arena<T> {
    slots: Vec<Slot<T>>,
    /// Indices of slots whose `value` is `None`, newest first.
    free: Vec<u32>,
    len: usize,
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Arena<T> {
    /// An empty arena.
    pub fn new() -> Self {
        Arena {
            slots: Vec::new(),
            free: Vec::new(),
            len: 0,
        }
    }

    /// An empty arena with room for `capacity` values before reallocating.
    pub fn with_capacity(capacity: usize) -> Self {
        Arena {
            slots: Vec::with_capacity(capacity),
            free: Vec::new(),
            len: 0,
        }
    }

    /// Number of live values.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether the arena holds no live values.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Inserts `value`, reusing a free slot when one exists.
    ///
    /// Reusing a slot does *not* bump its generation — removal already did. The
    /// handle returned here is issued under the current generation and is the
    /// only one that will resolve.
    ///
    /// # Panics
    ///
    /// If the arena would exceed `u32::MAX` slots.
    pub fn insert(&mut self, value: T) -> Handle<T> {
        self.len += 1;

        if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            slot.value = Some(value);
            return Handle {
                index,
                generation: slot.generation,
                _marker: PhantomData,
            };
        }

        let index = u32::try_from(self.slots.len()).expect("arena index overflow");
        self.slots.push(Slot {
            generation: 0,
            value: Some(value),
        });
        Handle {
            index,
            generation: 0,
            _marker: PhantomData,
        }
    }

    /// The slot `handle` refers to, if the handle is still valid.
    fn slot(&self, handle: Handle<T>) -> Option<&Slot<T>> {
        let slot = self.slots.get(handle.index as usize)?;
        (slot.generation == handle.generation).then_some(slot)
    }

    /// Whether `handle` still refers to a live value.
    pub fn contains(&self, handle: Handle<T>) -> bool {
        self.slot(handle).is_some_and(|s| s.value.is_some())
    }

    /// Borrows the value `handle` refers to, or `None` if the handle is stale.
    pub fn get(&self, handle: Handle<T>) -> Option<&T> {
        self.slot(handle)?.value.as_ref()
    }

    /// Mutably borrows the value `handle` refers to.
    pub fn get_mut(&mut self, handle: Handle<T>) -> Option<&mut T> {
        let slot = self.slots.get_mut(handle.index as usize)?;
        if slot.generation != handle.generation {
            return None;
        }
        slot.value.as_mut()
    }

    /// Removes and returns the value, invalidating every handle to that slot.
    pub fn remove(&mut self, handle: Handle<T>) -> Option<T> {
        let slot = self.slots.get_mut(handle.index as usize)?;
        if slot.generation != handle.generation {
            return None;
        }
        let value = slot.value.take()?;

        // Bumping on removal is what makes the stale handle fail. A slot whose
        // generation saturates is retired rather than reused, so a wrapped
        // counter can never make an old handle valid again.
        match slot.generation.checked_add(1) {
            Some(next) => {
                slot.generation = next;
                self.free.push(handle.index);
            }
            None => slot.generation = u32::MAX,
        }

        self.len -= 1;
        Some(value)
    }

    /// Removes every value, invalidating all outstanding handles.
    pub fn clear(&mut self) {
        for (index, slot) in self.slots.iter_mut().enumerate() {
            // insert() is the only path that grows `slots` and it refuses past
            // u32::MAX, so every index here fits.
            let index = index as u32;
            if slot.value.take().is_some() {
                if let Some(next) = slot.generation.checked_add(1) {
                    slot.generation = next;
                    self.free.push(index);
                } else {
                    slot.generation = u32::MAX;
                }
            }
        }
        self.len = 0;
    }

    /// Iterates live values with their handles, in slot order.
    pub fn iter(&self) -> impl Iterator<Item = (Handle<T>, &T)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                let value = slot.value.as_ref()?;
                // Bounded by insert(); see the note in clear().
                let index = index as u32;
                Some((
                    Handle {
                        index,
                        generation: slot.generation,
                        _marker: PhantomData,
                    },
                    value,
                ))
            })
    }

    /// Keeps only the values for which `keep` returns true.
    ///
    /// Dropped values invalidate their handles exactly as [`remove`] does.
    ///
    /// [`remove`]: Arena::remove
    pub fn retain<F>(&mut self, mut keep: F)
    where
        F: FnMut(Handle<T>, &mut T) -> bool,
    {
        for (index, slot) in self.slots.iter_mut().enumerate() {
            let index = index as u32;
            let Some(value) = slot.value.as_mut() else {
                continue;
            };
            let handle = Handle {
                index,
                generation: slot.generation,
                _marker: PhantomData,
            };
            if keep(handle, value) {
                continue;
            }
            slot.value = None;
            self.len -= 1;
            if let Some(next) = slot.generation.checked_add(1) {
                slot.generation = next;
                self.free.push(index);
            } else {
                slot.generation = u32::MAX;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_then_get() {
        let mut a = Arena::new();
        let h = a.insert(7);
        assert_eq!(a.get(h), Some(&7));
        assert_eq!(a.len(), 1);
        assert!(!a.is_empty());
    }

    #[test]
    fn new_arena_is_empty() {
        let a: Arena<i32> = Arena::new();
        assert_eq!(a.len(), 0);
        assert!(a.is_empty());
        assert_eq!(a.iter().count(), 0);
    }

    #[test]
    fn get_mut_writes_through() {
        let mut a = Arena::new();
        let h = a.insert(String::from("x"));
        a.get_mut(h).unwrap().push('y');
        assert_eq!(a.get(h).map(String::as_str), Some("xy"));
    }

    #[test]
    fn remove_returns_the_value() {
        let mut a = Arena::new();
        let h = a.insert(3);
        assert_eq!(a.remove(h), Some(3));
        assert_eq!(a.len(), 0);
    }

    #[test]
    fn removed_handle_is_stale() {
        let mut a = Arena::new();
        let h = a.insert(1);
        a.remove(h);
        assert_eq!(a.get(h), None);
        assert!(!a.contains(h));
    }

    #[test]
    fn double_remove_is_none() {
        let mut a = Arena::new();
        let h = a.insert(1);
        assert_eq!(a.remove(h), Some(1));
        assert_eq!(a.remove(h), None);
        assert_eq!(a.len(), 0);
    }

    /// The reason this data structure exists.
    #[test]
    fn stale_handle_does_not_see_the_replacement() {
        let mut a = Arena::new();
        let old = a.insert("first");
        a.remove(old);
        let new = a.insert("second");

        assert_eq!(a.get(new), Some(&"second"));
        assert_eq!(a.get(old), None, "stale handle resolved to a later value");
        assert_ne!(old, new);
    }

    #[test]
    fn freed_slot_is_reused() {
        let mut a = Arena::new();
        let h = a.insert(1);
        a.remove(h);
        a.insert(2);
        assert_eq!(a.slots.len(), 1, "insert after remove should reuse the slot");
    }

    #[test]
    fn generation_advances_on_removal() {
        let mut a = Arena::new();
        let first = a.insert(1);
        a.remove(first);
        let second = a.insert(2);
        assert_eq!(first.index, second.index);
        assert_eq!(second.generation, first.generation + 1);
    }

    #[test]
    fn handles_from_different_slots_differ() {
        let mut a = Arena::new();
        let x = a.insert(1);
        let y = a.insert(2);
        assert_ne!(x, y);
        assert_eq!(a.get(x), Some(&1));
        assert_eq!(a.get(y), Some(&2));
    }

    #[test]
    fn get_mut_rejects_a_stale_handle() {
        let mut a = Arena::new();
        let h = a.insert(1);
        a.remove(h);
        a.insert(2);
        assert_eq!(a.get_mut(h), None);
    }

    #[test]
    fn remove_rejects_a_stale_handle() {
        let mut a = Arena::new();
        let h = a.insert(1);
        a.remove(h);
        let live = a.insert(2);
        assert_eq!(a.remove(h), None);
        assert_eq!(a.get(live), Some(&2), "stale remove took the live value");
    }

    #[test]
    fn out_of_range_handle_is_absent() {
        let mut a = Arena::new();
        let h = a.insert(1);
        let other: Arena<i32> = Arena::new();
        assert_eq!(other.get(h), None);
    }

    #[test]
    fn clear_empties_and_invalidates() {
        let mut a = Arena::new();
        let x = a.insert(1);
        let y = a.insert(2);
        a.clear();
        assert!(a.is_empty());
        assert_eq!(a.get(x), None);
        assert_eq!(a.get(y), None);
    }

    #[test]
    fn insert_after_clear_works() {
        let mut a = Arena::new();
        let old = a.insert(1);
        a.clear();
        let new = a.insert(2);
        assert_eq!(a.get(new), Some(&2));
        assert_eq!(a.get(old), None);
        assert_eq!(a.len(), 1);
    }

    #[test]
    fn iter_yields_live_values_only() {
        let mut a = Arena::new();
        a.insert(1);
        let mid = a.insert(2);
        a.insert(3);
        a.remove(mid);

        let mut seen: Vec<i32> = a.iter().map(|(_, v)| *v).collect();
        seen.sort_unstable();
        assert_eq!(seen, vec![1, 3]);
    }

    #[test]
    fn iter_handles_round_trip() {
        let mut a = Arena::new();
        a.insert(10);
        a.insert(20);
        let pairs: Vec<(Handle<i32>, i32)> = a.iter().map(|(h, v)| (h, *v)).collect();
        for (h, v) in pairs {
            assert_eq!(a.get(h), Some(&v));
        }
    }

    #[test]
    fn retain_keeps_matching_values() {
        let mut a = Arena::new();
        for n in 1..=5 {
            a.insert(n);
        }
        a.retain(|_, v| *v % 2 == 1);
        let mut seen: Vec<i32> = a.iter().map(|(_, v)| *v).collect();
        seen.sort_unstable();
        assert_eq!(seen, vec![1, 3, 5]);
        assert_eq!(a.len(), 3);
    }

    #[test]
    fn retain_can_mutate_survivors() {
        let mut a = Arena::new();
        a.insert(1);
        a.insert(2);
        a.retain(|_, v| {
            *v *= 10;
            true
        });
        let mut seen: Vec<i32> = a.iter().map(|(_, v)| *v).collect();
        seen.sort_unstable();
        assert_eq!(seen, vec![10, 20]);
    }

    #[test]
    fn retain_invalidates_dropped_handles() {
        let mut a = Arena::new();
        let keep = a.insert(1);
        let drop = a.insert(2);
        a.retain(|_, v| *v == 1);
        assert_eq!(a.get(keep), Some(&1));
        assert_eq!(a.get(drop), None);
    }

    #[test]
    fn retain_none_empties_the_arena() {
        let mut a = Arena::new();
        a.insert(1);
        a.insert(2);
        a.retain(|_, _| false);
        assert!(a.is_empty());
        assert_eq!(a.iter().count(), 0);
    }

    #[test]
    fn with_capacity_starts_empty() {
        let a: Arena<u8> = Arena::with_capacity(16);
        assert!(a.is_empty());
        assert!(a.slots.capacity() >= 16);
    }

    #[test]
    fn holds_non_copy_values() {
        let mut a = Arena::new();
        let h = a.insert(vec![1, 2, 3]);
        assert_eq!(a.get(h).map(Vec::len), Some(3));
        assert_eq!(a.remove(h), Some(vec![1, 2, 3]));
    }

    #[test]
    fn handle_is_copy_even_when_value_is_not() {
        let mut a = Arena::new();
        let h = a.insert(String::from("s"));
        let copied = h;
        assert_eq!(a.get(copied).map(String::as_str), Some("s"));
        assert_eq!(a.get(h).map(String::as_str), Some("s"));
    }

    #[test]
    fn many_values_round_trip() {
        let mut a = Arena::new();
        let handles: Vec<Handle<usize>> = (0..100).map(|n| a.insert(n)).collect();
        assert_eq!(a.len(), 100);
        for (n, h) in handles.iter().enumerate() {
            assert_eq!(a.get(*h), Some(&n));
        }
    }

    #[test]
    fn interleaved_insert_and_remove_keeps_len_honest() {
        let mut a = Arena::new();
        let mut live = Vec::new();
        for n in 0..50 {
            let h = a.insert(n);
            if n % 3 == 0 {
                a.remove(h);
            } else {
                live.push((h, n));
            }
        }
        assert_eq!(a.len(), live.len());
        for (h, n) in live {
            assert_eq!(a.get(h), Some(&n));
        }
    }

    #[test]
    fn default_matches_new() {
        let a: Arena<i32> = Arena::default();
        assert!(a.is_empty());
    }
}
