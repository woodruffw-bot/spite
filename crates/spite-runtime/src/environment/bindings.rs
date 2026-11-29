//! Storage for small lexical scopes and larger ordered binding tables.

use super::BindingState;
use std::collections::{BTreeMap, btree_map};
use std::{ops, slice};

const SMALL_SCOPE_LIMIT: usize = 8;

type Binding = (String, BindingState);

#[derive(Debug)]
pub(crate) struct Bindings {
    entries: Entries,
}

#[derive(Debug)]
enum Entries {
    Small(Vec<Binding>),
    Ordered(BTreeMap<String, BindingState>),
}

impl Bindings {
    pub(crate) fn from_map(
        bindings: BTreeMap<String, BindingState>,
    ) -> Result<Self, spite_heap::Error> {
        if bindings.len() > SMALL_SCOPE_LIMIT {
            return Ok(Self {
                entries: Entries::Ordered(bindings),
            });
        }
        let mut entries = Vec::new();
        entries
            .try_reserve_exact(bindings.len())
            .map_err(|_| spite_heap::Error::Capacity)?;
        entries.extend(bindings);
        Ok(Self {
            entries: Entries::Small(entries),
        })
    }

    pub(crate) fn get(&self, name: &str) -> Option<&BindingState> {
        match &self.entries {
            Entries::Small(entries) => find(entries, name).ok().map(|index| &entries[index].1),
            Entries::Ordered(entries) => entries.get(name),
        }
    }

    pub(crate) fn get_mut(&mut self, name: &str) -> Option<&mut BindingState> {
        match &mut self.entries {
            Entries::Small(entries) => find(entries, name).ok().map(|index| &mut entries[index].1),
            Entries::Ordered(entries) => entries.get_mut(name),
        }
    }

    pub(crate) fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub(crate) fn insert(&mut self, name: String, binding: BindingState) {
        match &mut self.entries {
            Entries::Small(entries) => match find(entries, &name) {
                Ok(index) => {
                    entries[index].1 = binding;
                }
                Err(index) if entries.len() < SMALL_SCOPE_LIMIT => {
                    entries.insert(index, (name, binding));
                }
                Err(_) => {
                    let mut promoted: BTreeMap<_, _> =
                        std::mem::take(entries).into_iter().collect();
                    promoted.insert(name, binding);
                    self.entries = Entries::Ordered(promoted);
                }
            },
            Entries::Ordered(entries) => {
                entries.insert(name, binding);
            }
        }
    }

    pub(crate) fn remove(&mut self, name: &str) -> Option<BindingState> {
        match &mut self.entries {
            Entries::Small(entries) => find(entries, name)
                .ok()
                .map(|index| entries.remove(index).1),
            Entries::Ordered(entries) => entries.remove(name),
        }
    }

    pub(crate) fn values(&self) -> impl Iterator<Item = &BindingState> {
        match &self.entries {
            Entries::Small(entries) => Values::Small(entries.iter()),
            Entries::Ordered(entries) => Values::Ordered(entries.values()),
        }
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.values().next().is_none()
    }
}

impl ops::Index<&str> for Bindings {
    type Output = BindingState;

    fn index(&self, name: &str) -> &BindingState {
        self.get(name).expect("existing binding")
    }
}

fn find(entries: &[Binding], name: &str) -> Result<usize, usize> {
    entries.binary_search_by(|(key, _)| key.as_str().cmp(name))
}

enum Values<'a> {
    Small(slice::Iter<'a, Binding>),
    Ordered(btree_map::Values<'a, String, BindingState>),
}

impl<'a> Iterator for Values<'a> {
    type Item = &'a BindingState;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Small(entries) => entries.next().map(|(_, binding)| binding),
            Self::Ordered(entries) => entries.next(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BindingState, Bindings, Entries, SMALL_SCOPE_LIMIT};
    use crate::Value;
    use std::collections::BTreeMap;

    fn binding(value: usize) -> BindingState {
        BindingState {
            value: Some(Value::Number(value as f64)),
            mutable: true,
            deletable: false,
            strict: true,
        }
    }

    #[test]
    fn small_bindings_keep_lookup_and_iteration_order_when_promoted() {
        let mut bindings = Bindings::from_map(BTreeMap::new()).unwrap();
        for index in (1..=SMALL_SCOPE_LIMIT).rev() {
            bindings.insert(format!("binding{index}"), binding(index));
        }
        bindings.insert("binding1".into(), binding(1));
        assert!(matches!(bindings.entries, Entries::Small(_)));
        bindings.insert("binding0".into(), binding(0));
        assert!(matches!(bindings.entries, Entries::Ordered(_)));
        let values: Vec<_> = bindings.values().map(|entry| entry.value.clone()).collect();
        let expected: Vec<_> = (0..=SMALL_SCOPE_LIMIT)
            .map(|index| binding(index).value)
            .collect();
        assert_eq!(values, expected);
        bindings.get_mut("binding1").unwrap().value = None;
        assert!(bindings.remove("binding1").unwrap().value.is_none());
        assert!(!bindings.contains_key("binding1"));
    }
}
