//! Paged slot storage with stable numeric indices.

use super::{Error, Slot};
use std::ops::{Index, IndexMut};

const PAGE_SLOTS: usize = 256;

/// Appending can grow the page directory or the final page. Earlier slot
/// pages stay in place, and every page except the last has `PAGE_SLOTS` entries.
#[derive(Debug)]
pub(super) struct SlotTable<T> {
    pages: Vec<Vec<Slot<T>>>,
    len: usize,
}

impl<T> SlotTable<T> {
    pub(super) fn new() -> Self {
        Self {
            pages: Vec::new(),
            len: 0,
        }
    }

    pub(super) fn len(&self) -> usize {
        self.len
    }

    pub(super) fn get(&self, index: usize) -> Option<&Slot<T>> {
        self.pages.get(index / PAGE_SLOTS)?.get(index % PAGE_SLOTS)
    }

    pub(super) fn get_mut(&mut self, index: usize) -> Option<&mut Slot<T>> {
        self.pages
            .get_mut(index / PAGE_SLOTS)?
            .get_mut(index % PAGE_SLOTS)
    }

    pub(super) fn try_push(&mut self, slot: Slot<T>) -> Result<(), Error> {
        if self.len.is_multiple_of(PAGE_SLOTS) {
            self.pages.try_reserve(1).map_err(|_| Error::Capacity)?;
            let mut page = Vec::new();
            page.try_reserve(1).map_err(|_| Error::Capacity)?;
            page.push(slot);
            self.pages.push(page);
        } else {
            let page = self.pages.last_mut().expect("nonempty slot table");
            page.try_reserve(1).map_err(|_| Error::Capacity)?;
            page.push(slot);
        }
        self.len += 1;
        Ok(())
    }
}

impl<T> Index<usize> for SlotTable<T> {
    type Output = Slot<T>;

    fn index(&self, index: usize) -> &Self::Output {
        self.get(index).expect("allocated heap slot")
    }
}

impl<T> IndexMut<usize> for SlotTable<T> {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        self.get_mut(index).expect("allocated heap slot")
    }
}
