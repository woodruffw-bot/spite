//! A compact mark mask shared by both heap collectors.

use super::Error;

const WORD_BITS: usize = usize::BITS as usize;

pub(super) struct Marks {
    words: Vec<usize>,
    slots: usize,
}

impl Marks {
    pub(super) fn new(slots: usize) -> Result<Self, Error> {
        let count = slots.div_ceil(WORD_BITS);
        let mut words = Vec::new();
        words
            .try_reserve_exact(count)
            .map_err(|_| Error::Capacity)?;
        words.resize(count, 0);
        Ok(Self { words, slots })
    }

    pub(super) fn len(&self) -> usize {
        self.slots
    }

    pub(super) fn contains(&self, index: usize) -> bool {
        index < self.slots && self.words[index / WORD_BITS] & mask(index) != 0
    }

    pub(super) fn insert(&mut self, index: usize) -> bool {
        debug_assert!(index < self.slots);
        let word = &mut self.words[index / WORD_BITS];
        let bit = mask(index);
        let was_clear = *word & bit == 0;
        *word |= bit;
        was_clear
    }
}

fn mask(index: usize) -> usize {
    1 << (index % WORD_BITS)
}

#[cfg(test)]
mod tests {
    use super::{Marks, WORD_BITS};

    #[test]
    fn positions_on_each_side_of_a_word_boundary_are_independent() {
        let mut marks = Marks::new(WORD_BITS + 1).unwrap();
        assert_eq!(marks.len(), WORD_BITS + 1);
        assert!(marks.insert(WORD_BITS - 1));
        assert!(!marks.insert(WORD_BITS - 1));
        assert!(!marks.contains(WORD_BITS));
        assert!(marks.insert(WORD_BITS));
        assert!(marks.contains(WORD_BITS - 1));
        assert!(marks.contains(WORD_BITS));
        assert!(!marks.contains(0));
        assert!(!marks.contains(WORD_BITS + 1));
        assert!(!Marks::new(0).unwrap().contains(0));
    }
}
