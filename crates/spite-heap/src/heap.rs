//! Heap handles, storage operations, and mark-and-sweep collection.

use super::marks::Marks;
use super::slot_table::SlotTable;
use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::num::NonZeroUsize;
use std::rc::Rc;

#[derive(Debug)]
struct Identity;

/// An opaque, unrooted reference to one generation of one heap slot.
///
/// The identity token contains no object data. Handles from another heap, or from
/// a removed value, are rejected even when their slot numbers happen to match.
#[derive(Clone)]
pub struct Handle {
    owner: Rc<Identity>,
    slot: usize,
    generation: u64,
}

impl PartialEq for Handle {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.owner, &other.owner)
            && self.slot == other.slot
            && self.generation == other.generation
    }
}
impl Eq for Handle {}

impl Hash for Handle {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Rc::as_ptr(&self.owner).hash(state);
        self.slot.hash(state);
        self.generation.hash(state);
    }
}

impl fmt::Debug for Handle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Handle")
            .field("slot", &self.slot)
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

/// An invalid reference or exhausted storage limit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The configured slot quota or allocator capacity has been exhausted.
    Capacity,
    /// The handle belongs to a different heap.
    ForeignHandle,
    /// The handle's slot is empty or belongs to a later generation.
    StaleHandle,
    /// Collection exhausted its work budget before sweeping any values.
    Limit,
    /// A prepared collection's ownership or index state was inconsistent.
    ///
    /// Reported before any logical retirement, value removal or generation edit.
    CollectionState,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Capacity => "heap storage capacity exceeded",
            Self::ForeignHandle => "handle belongs to another heap",
            Self::StaleHandle => "handle refers to a removed value",
            Self::Limit => "heap collection work limit exceeded",
            Self::CollectionState => "heap collection state is inconsistent",
        })
    }
}
impl std::error::Error for Error {}

/// Enumerates the fields a collector must inspect to find outgoing references.
///
/// Yield `Some(handle)` for an outgoing edge and `None` for an inspected value
/// that contains no edge. Yielding non-reference fields lets the collector charge
/// for scanning primitive-valued properties too. Each iterator step must perform
/// bounded work; do not hide an unbounded filter or scan inside `next`.
pub trait Trace {
    /// Returns each inspected field, without cloning handles or mutating the graph.
    fn trace(&self) -> impl Iterator<Item = Option<&Handle>>;

    /// Returns weak keys and their conditionally retained values.
    ///
    /// These entries do not retain their keys. A reachable container retains a
    /// value only when its key is independently reachable; `None` denotes a
    /// primitive value. Stale keys are ignored, while foreign keys and active
    /// invalid value handles fail collection before sweeping. Each iterator
    /// step must perform bounded work. Do not also yield these entries from
    /// [`Self::trace`].
    fn ephemerons(&self) -> impl Iterator<Item = (&Handle, Option<&Handle>)> {
        std::iter::empty()
    }

    /// Removes entries whose keys the completed mark does not retain.
    ///
    /// Called only for reachable containers that enumerated ephemerons, after
    /// every fallible collection check and before sweeping. Inspect only the
    /// entries returned by [`Self::ephemerons`], with bounded work per entry.
    /// Do not allocate, add graph edges, or change retained entries. The default
    /// keeps unrooted handles; containers that own primitive values should
    /// override this method to release those values when their keys disappear.
    fn retain_ephemerons(&mut self, _retain: impl Fn(&Handle) -> bool) {}
}

/// The result of a completed mark-and-sweep collection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Collection {
    /// Number of unreachable values removed.
    pub reclaimed: usize,
    /// Number of values remaining reachable from the supplied roots.
    pub live: usize,
    /// Work used by slot scans, roots, values, fields, and ephemeron processing.
    pub work_used: usize,
}

#[derive(Debug)]
struct Slot<T> {
    generation: u64,
    state: SlotState<T>,
}

#[derive(Debug)]
enum SlotState<T> {
    Occupied(T),
    // Links store the next slot index plus one, leaving zero for the end.
    Free(Option<NonZeroUsize>),
    Retired,
}

impl<T> Slot<T> {
    fn value(&self) -> Option<&T> {
        match &self.state {
            SlotState::Occupied(value) => Some(value),
            SlotState::Free(_) | SlotState::Retired => None,
        }
    }

    fn value_mut(&mut self) -> Option<&mut T> {
        match &mut self.state {
            SlotState::Occupied(value) => Some(value),
            SlotState::Free(_) | SlotState::Retired => None,
        }
    }
}

/// Heap-owned values addressed by generation-checked handles.
///
/// The capacity limit includes empty and permanently retired slots. Removed
/// values can free reusable slots, but generations never wrap around.
#[derive(Debug)]
pub struct Heap<T> {
    owner: Rc<Identity>,
    slots: SlotTable<Slot<T>>,
    free_head: Option<NonZeroUsize>,
    live: usize,
    max_slots: Option<usize>,
}

impl<T> Heap<T> {
    /// Creates an empty heap with an explicit maximum number of storage slots.
    #[must_use]
    pub fn new(max_slots: usize) -> Self {
        Self::with_capacity_limit(Some(max_slots))
    }

    /// Creates an empty heap with an optional storage-slot limit.
    /// `None` leaves capacity to the allocator and platform address space.
    #[must_use]
    pub fn with_capacity_limit(max_slots: Option<usize>) -> Self {
        Self {
            owner: Rc::new(Identity),
            slots: SlotTable::new(),
            free_head: None,
            live: 0,
            max_slots,
        }
    }

    /// Returns the number of occupied slots.
    #[must_use]
    pub fn len(&self) -> usize {
        self.live
    }

    /// Returns whether there are no live values.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.live == 0
    }

    /// Returns the number of allocated slots, including reusable and retired slots.
    #[must_use]
    pub fn allocated_slots(&self) -> usize {
        self.slots.len()
    }

    /// Stores a value and returns an unrooted handle, without collecting garbage.
    pub fn insert(&mut self, value: T) -> Result<Handle, Error> {
        let index = if let Some(head) = self.free_head {
            let index = head.get() - 1;
            let slot = &mut self.slots[index];
            let SlotState::Free(next) = &slot.state else {
                unreachable!("available slot on free list");
            };
            self.free_head = *next;
            slot.state = SlotState::Occupied(value);
            index
        } else {
            if self
                .max_slots
                .is_some_and(|limit| self.slots.len() >= limit)
            {
                return Err(Error::Capacity);
            }
            let index = self.slots.len();
            self.slots.try_push(Slot {
                generation: 0,
                state: SlotState::Occupied(value),
            })?;
            index
        };
        self.live += 1;
        Ok(Handle {
            owner: Rc::clone(&self.owner),
            slot: index,
            generation: self.slots[index].generation,
        })
    }

    /// Borrows a live value after validating its handle.
    pub fn get(&self, handle: &Handle) -> Result<&T, Error> {
        let index = self.index(handle)?;
        Ok(self.slots[index].value().expect("validated occupancy"))
    }

    /// Mutably borrows a live value after validating its handle.
    pub fn get_mut(&mut self, handle: &Handle) -> Result<&mut T, Error> {
        let index = self.index(handle)?;
        Ok(self.slots[index].value_mut().expect("validated occupancy"))
    }

    /// Removes a value and invalidates all handles for its old generation.
    pub fn remove(&mut self, handle: &Handle) -> Result<T, Error> {
        let index = self.index(handle)?;
        Ok(self.take(index))
    }

    fn index(&self, handle: &Handle) -> Result<usize, Error> {
        if !Rc::ptr_eq(&self.owner, &handle.owner) {
            return Err(Error::ForeignHandle);
        }
        let slot = self.slots.get(handle.slot).ok_or(Error::StaleHandle)?;
        if slot.generation != handle.generation || slot.value().is_none() {
            return Err(Error::StaleHandle);
        }
        Ok(handle.slot)
    }

    fn take(&mut self, index: usize) -> T {
        let slot = &mut self.slots[index];
        let next_generation = slot.generation.checked_add(1);
        // A free slot stores its own next link. Releasing a value never needs
        // additional storage, including during the final sweep.
        let replacement = if next_generation.is_some() {
            SlotState::Free(self.free_head)
        } else {
            SlotState::Retired
        };
        let SlotState::Occupied(value) = std::mem::replace(&mut slot.state, replacement) else {
            unreachable!("removing an occupied slot");
        };
        if let Some(generation) = next_generation {
            slot.generation = generation;
            self.free_head = NonZeroUsize::new(index + 1);
        }
        self.live -= 1;
        value
    }
}

impl<T: Trace> Heap<T> {
    /// Collects values unreachable from the explicitly supplied roots.
    ///
    /// Traversal is iterative, so cycles and deep graphs do not use Rust recursion.
    /// All roots, strong edges and active ephemeron values are validated before
    /// sweeping; stale weak keys are ignored. A work-limit, capacity or handle
    /// error leaves every value and generation unchanged. Handle variables
    /// outside this root list do not automatically keep their values alive.
    pub fn collect<'a>(
        &mut self,
        roots: impl IntoIterator<Item = &'a Handle>,
        max_work: usize,
    ) -> Result<Collection, Error> {
        let mut remaining = max_work;
        // Reserve both scratch initialization and the final sweep before allocating
        // mark state. The sweep cannot exhaust the budget midway through removal.
        charge(
            &mut remaining,
            self.slots.len().checked_mul(2).ok_or(Error::Limit)?,
        )?;
        let mut marked = Marks::new(self.slots.len())?;
        let mut pending = Vec::new();
        // Index waiting values by key slot. Each ephemeron is inspected and
        // activated at most once, including reverse-ordered chains. Neither a
        // waiting edge nor its Handle identity token keeps the key alive.
        // https://262.ecma-international.org/17.0/#sec-weakmap-objects
        let mut waiting: HashMap<usize, Vec<&Handle>> = HashMap::new();
        // Save validated key generations separately from the values so cleanup
        // can borrow a container mutably without borrowing the heap for lookup.
        let mut key_generations = HashMap::new();
        let mut containers = Vec::new();
        for root in roots {
            charge(&mut remaining, 1)?;
            self.mark(root, &mut marked, &mut pending)?;
        }
        while let Some(index) = pending.pop() {
            charge(&mut remaining, 1)?;
            if let Some(values) = waiting.remove(&index) {
                for value in values {
                    charge(&mut remaining, 1)?;
                    self.mark(value, &mut marked, &mut pending)?;
                }
            }
            let value = self.slots[index].value().expect("marked slot is occupied");
            for field in value.trace() {
                charge(&mut remaining, 1)?;
                if let Some(edge) = field {
                    self.mark(edge, &mut marked, &mut pending)?;
                }
            }
            let mut has_ephemerons = false;
            for (key, edge) in value.ephemerons() {
                // Prepay cleanup now: no work-limit error may occur after it
                // starts releasing stored values, even for stale weak keys.
                charge(&mut remaining, 2)?;
                if !has_ephemerons {
                    charge(&mut remaining, 1)?;
                    containers.try_reserve(1).map_err(|_| Error::Capacity)?;
                    containers.push(index);
                    has_ephemerons = true;
                }
                let key_index = match self.index(key) {
                    Ok(index) => index,
                    Err(Error::StaleHandle) => continue,
                    Err(error) => return Err(error),
                };
                key_generations
                    .try_reserve(1)
                    .map_err(|_| Error::Capacity)?;
                key_generations.insert(key_index, key.generation);
                if let Some(edge) = edge {
                    if marked.contains(key_index) {
                        charge(&mut remaining, 1)?;
                        self.mark(edge, &mut marked, &mut pending)?;
                    } else {
                        waiting.try_reserve(1).map_err(|_| Error::Capacity)?;
                        let values = waiting.entry(key_index).or_default();
                        values.try_reserve(1).map_err(|_| Error::Capacity)?;
                        values.push(edge);
                    }
                }
            }
        }
        drop(waiting);
        for index in containers {
            let value = self.slots[index]
                .value_mut()
                .expect("marked container is occupied");
            value.retain_ephemerons(|key| {
                Rc::ptr_eq(&self.owner, &key.owner)
                    && key_generations.get(&key.slot) == Some(&key.generation)
                    && marked.contains(key.slot)
            });
        }
        let before = self.live;
        for index in 0..marked.len() {
            if !marked.contains(index) && self.slots[index].value().is_some() {
                drop(self.take(index));
            }
        }
        Ok(Collection {
            reclaimed: before - self.live,
            live: self.live,
            work_used: max_work - remaining,
        })
    }

    fn mark(
        &self,
        handle: &Handle,
        marked: &mut Marks,
        pending: &mut Vec<usize>,
    ) -> Result<(), Error> {
        let index = self.index(handle)?;
        if !marked.contains(index) {
            pending.try_reserve(1).map_err(|_| Error::Capacity)?;
            marked.insert(index);
            pending.push(index);
        }
        Ok(())
    }
}

fn charge(remaining: &mut usize, work: usize) -> Result<(), Error> {
    *remaining = remaining.checked_sub(work).ok_or(Error::Limit)?;
    Ok(())
}

/// An exclusively borrowed heap with reserved sweep capacity and mutable marks.
///
/// A workspace collector plans and validates before acquiring its commit gate.
/// It applies entry cleanup before consuming this session to sweep unmarked
/// slots. The final sweep invokes no tracing or cleanup hooks.
#[doc(hidden)]
pub struct SweepSession<'heap, T> {
    heap: &'heap mut Heap<T>,
    marked: Marks,
}

impl<T> Heap<T> {
    /// Prepares every potentially reclaimed slot, independently of current marks.
    ///
    /// Allocation failure changes no value or generation. The marks cover
    /// late-mark retries, and the final sweep links free slots in place.
    #[doc(hidden)]
    pub fn prepare_sweep(&mut self) -> Result<SweepSession<'_, T>, Error> {
        let marked = Marks::new(self.slots.len())?;
        Ok(SweepSession { heap: self, marked })
    }
}

impl<T> SweepSession<'_, T> {
    /// Returns the fixed slot count, including empty or retired slots.
    #[must_use]
    pub fn slot_count(&self) -> usize {
        self.marked.len()
    }

    /// Borrows an occupied slot without exposing insertion or generation edits.
    #[must_use]
    pub fn entry(&self, index: usize) -> Option<&T> {
        self.heap.slots.get(index)?.value()
    }

    /// Borrows an occupied value for the closed collector's prepared cleanup.
    ///
    /// Call only after all fallible planning and outside any Symbol commit gate.
    pub fn entry_mut(&mut self, index: usize) -> Option<&mut T> {
        self.heap.slots.get_mut(index)?.value_mut()
    }

    /// Resolves a live handle with the heap's existing identity/generation checks.
    pub fn index(&self, handle: &Handle) -> Result<usize, Error> {
        self.heap.index(handle)
    }

    /// Marks an occupied slot, returning whether its state changed.
    ///
    /// Slots and generations cannot change while this session exists. Marks
    /// remain mutable during unlocked fixed-point retries before final commit.
    pub fn mark(&mut self, index: usize) -> Result<bool, Error> {
        if self.entry(index).is_none() {
            return Err(Error::CollectionState);
        }
        Ok(self.marked.insert(index))
    }

    /// Returns whether a slot is currently marked; invalid indices are false.
    #[must_use]
    pub fn is_marked(&self, index: usize) -> bool {
        self.marked.contains(index)
    }

    /// Applies the final mask without collection allocation, errors or tracing.
    ///
    /// Value destructors can allocate or call host code here; release every
    /// Symbol gate before consuming the session. No Trace method is called.
    pub fn finish(self, work_used: usize) -> Collection {
        let before = self.heap.live;
        for index in 0..self.marked.len() {
            if !self.marked.contains(index) && self.heap.slots[index].value().is_some() {
                drop(self.heap.take(index));
            }
        }
        Collection {
            reclaimed: before - self.heap.live,
            live: self.heap.live,
            work_used,
        }
    }
}

#[cfg(test)]
mod tests;
