//! Safe generational storage with optional capacity limits for object graphs.
//!
//! Handles validate both heap identity and slot generation. Cloning a handle does
//! not keep its stored value alive; collection roots are supplied explicitly.
//! Allocation never performs implicit collection.

mod heap;
mod marks;
mod slot_table;

#[doc(hidden)]
pub use heap::SweepSession;
pub use heap::{Collection, Error, Handle, Heap, Trace};
