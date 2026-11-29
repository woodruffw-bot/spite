//! One checked heap graph for objects, environments, and shared internal records.

use super::OrdinaryObject;
use crate::environment::Environment;
use spite_heap::{Handle, Trace};

#[derive(Debug)]
#[allow(
    clippy::large_enum_variant,
    reason = "Heap slots primarily hold objects; keep records inline and box optional collection payloads"
)]
pub(super) enum Entry {
    Object(OrdinaryObject),
    Environment(Environment),
    PromiseResolvingCell(Option<Handle>),
}

#[derive(Clone, Debug)]
pub(crate) struct PromiseResolvingCell(pub(super) Handle);

// Keep only the selected iterator to bound unoptimized collection frames.
enum EntryTrace<'a, O, E> {
    Object(O),
    Environment(E),
    PromiseResolvingCell(Option<&'a Handle>),
}

impl<'a, O, E> Iterator for EntryTrace<'a, O, E>
where
    O: Iterator<Item = Option<&'a Handle>>,
    E: Iterator<Item = Option<&'a Handle>>,
{
    type Item = Option<&'a Handle>;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Object(iterator) => iterator.next(),
            Self::Environment(iterator) => iterator.next(),
            Self::PromiseResolvingCell(promise) => promise.take().map(Some),
        }
    }
}

impl Trace for Entry {
    #[inline]
    fn trace(&self) -> impl Iterator<Item = Option<&Handle>> {
        match self {
            Self::Object(object) => EntryTrace::Object(object.trace()),
            Self::Environment(environment) => EntryTrace::Environment(environment.trace()),
            Self::PromiseResolvingCell(promise) => {
                EntryTrace::PromiseResolvingCell(promise.as_ref())
            }
        }
    }

    fn ephemerons(&self) -> impl Iterator<Item = (&Handle, Option<&Handle>)> {
        let object = match self {
            Self::Object(object) => Some(object),
            Self::Environment(_) | Self::PromiseResolvingCell(_) => None,
        };
        object.into_iter().flat_map(Trace::ephemerons)
    }

    fn retain_ephemerons(&mut self, retain: impl Fn(&Handle) -> bool) {
        if let Self::Object(object) = self {
            object.retain_ephemerons(retain);
        }
    }
}
