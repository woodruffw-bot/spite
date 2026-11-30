//! Heap identity, generation retirement, and prepared sweeps.

use super::{Collection, Error, Handle, Heap};

#[test]
fn dropped_preparation_preserves_values_and_generations_after_invalid_marks() {
    let mut heap = Heap::with_capacity_limit(None);
    let first = heap.insert(11).unwrap();
    let removed = heap.insert(22).unwrap();
    assert_eq!(heap.remove(&removed), Ok(22));
    let mut other = Heap::with_capacity_limit(None);
    let foreign = other.insert(33).unwrap();
    {
        let mut session = heap.prepare_sweep().unwrap();
        assert_eq!(session.index(&removed), Err(Error::StaleHandle));
        assert_eq!(session.index(&foreign), Err(Error::ForeignHandle));
        assert_eq!(session.mark(usize::MAX), Err(Error::CollectionState));
        assert_eq!(session.mark(removed.slot), Err(Error::CollectionState));
        let index = session.index(&first).unwrap();
        assert_eq!(session.mark(index), Ok(true));
        assert_eq!(session.mark(index), Ok(false));
        assert_eq!(session.entry(index), Some(&11));
    }
    assert_eq!(heap.get(&first), Ok(&11));
    assert_eq!(heap.get(&removed), Err(Error::StaleHandle));
    let reused = heap.insert(44).unwrap();
    assert_ne!(reused, removed);
    assert_eq!(heap.get(&first), Ok(&11));
}

#[test]
fn a_single_prepared_mask_accepts_late_marks_before_infallible_sweep() {
    let mut heap = Heap::with_capacity_limit(None);
    let first = heap.insert(11).unwrap();
    let late = heap.insert(22).unwrap();
    let dead = heap.insert(33).unwrap();
    let mut session = heap.prepare_sweep().unwrap();
    let first_index = session.index(&first).unwrap();
    let late_index = session.index(&late).unwrap();
    let dead_index = session.index(&dead).unwrap();
    session.mark(first_index).unwrap();
    assert!(!session.is_marked(late_index));
    // Root discovery can extend the same mask after an earlier complete mark.
    session.mark(late_index).unwrap();
    *session.entry_mut(late_index).unwrap() = 24;
    assert!(!session.is_marked(dead_index));
    assert_eq!(
        session.finish(17),
        Collection {
            reclaimed: 1,
            live: 2,
            work_used: 17
        }
    );
    assert_eq!(heap.get(&first), Ok(&11));
    assert_eq!(heap.get(&late), Ok(&24));
    assert_eq!(heap.get(&dead), Err(Error::StaleHandle));
    let reused = heap.insert(44).unwrap();
    assert_ne!(reused, dead);
    assert_eq!(heap.allocated_slots(), 3);
}

#[test]
fn prepared_sweep_handles_retired_generations_and_empty_heaps_without_trace() {
    // T need not implement Trace: final sweep never calls an extensible walker.
    struct Untraced;
    let mut heap = Heap::with_capacity_limit(None);
    let retired = heap.insert(Untraced).unwrap();
    heap.slots[retired.slot].generation = u64::MAX;
    let current = Handle {
        generation: u64::MAX,
        ..retired
    };
    let session = heap.prepare_sweep().unwrap();
    assert!(session.index(&current).is_ok());
    assert_eq!(
        session.finish(2),
        Collection {
            reclaimed: 1,
            live: 0,
            work_used: 2
        }
    );
    assert_eq!(heap.index(&current), Err(Error::StaleHandle));
    let replacement = heap.insert(Untraced).unwrap();
    assert_ne!(replacement.slot, current.slot);
    heap.remove(&replacement).unwrap();
    let empty = heap.prepare_sweep().unwrap();
    assert_eq!(
        empty.finish(0),
        Collection {
            reclaimed: 0,
            live: 0,
            work_used: 0
        }
    );
}

#[test]
fn hashed_handles_preserve_heap_identity_and_generation() {
    let mut first = Heap::new(1);
    let mut second = Heap::new(1);
    let old = first.insert(1).unwrap();
    let foreign = second.insert(1).unwrap();
    let mut set = std::collections::HashSet::new();
    assert!(set.insert(old.clone()));
    assert!(!set.insert(old.clone()));
    assert!(set.insert(foreign));
    first.remove(&old).unwrap();
    let reused = first.insert(2).unwrap();
    assert_eq!(old.slot, reused.slot);
    assert!(set.insert(reused.clone()));
    assert!(set.contains(&old));
    assert!(set.contains(&reused));
    assert_eq!(set.len(), 3);
}

#[test]
fn exhausted_generations_retire_slots_instead_of_reviving_old_handles() {
    let mut heap = Heap::new(2);
    let mut old = heap.insert(1).unwrap();
    heap.slots[old.slot].generation = u64::MAX;
    old.generation = u64::MAX;
    assert_eq!(heap.remove(&old), Ok(1));
    assert_eq!(heap.get(&old), Err(Error::StaleHandle));
    let next = heap.insert(2).unwrap();
    assert_ne!(old.slot, next.slot);
    assert_eq!(heap.allocated_slots(), 2);
    assert_eq!(heap.insert(3), Err(Error::Capacity));
    assert_eq!(heap.remove(&next), Ok(2));
    assert!(heap.insert(4).is_ok());
    assert_eq!(heap.get(&old), Err(Error::StaleHandle));
}
