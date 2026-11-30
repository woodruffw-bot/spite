//! Maps backing-buffer failures at the boundary between storage and evaluation.

use crate::object::{self, ArrayBufferError, Budget, Objects};
use crate::{Error, ExceptionKind, Realm};
use spite_core::Span;

enum CapacityError {
    RangeError,
    HostLimit,
}

impl Realm {
    /// Performs an ArrayBuffer operation that reports backing capacity as RangeError.
    pub(super) fn array_buffer_work<T>(
        &mut self,
        span: Span,
        work: impl FnOnce(&mut Objects, &mut Budget) -> Result<T, ArrayBufferError>,
    ) -> Result<T, Error> {
        self.buffer_work(span, CapacityError::RangeError, work)
    }

    /// Performs backing-store work, including lazy page allocation and copy staging.
    ///
    /// GetValueFromBuffer and SetValueInBuffer (25.1.3) do not allocate a new
    /// Data Block. Failure to allocate internal storage is a host limit.
    pub(super) fn buffer_storage_work<T>(
        &mut self,
        span: Span,
        work: impl FnOnce(&mut Objects, &mut Budget) -> Result<T, ArrayBufferError>,
    ) -> Result<T, Error> {
        self.buffer_work(span, CapacityError::HostLimit, work)
    }

    fn buffer_work<T>(
        &mut self,
        span: Span,
        capacity: CapacityError,
        work: impl FnOnce(&mut Objects, &mut Budget) -> Result<T, ArrayBufferError>,
    ) -> Result<T, Error> {
        let result = self.object_work(span, |objects, budget| {
            match (work(objects, budget), capacity) {
                (Err(ArrayBufferError::Storage(error)), _) => Err(error),
                (Err(ArrayBufferError::Capacity), CapacityError::HostLimit) => {
                    Err(object::Error::Heap(spite_heap::Error::Capacity))
                }
                (result, _) => Ok(result),
            }
        })?;
        result.map_err(|error| {
            let kind = match error {
                ArrayBufferError::Capacity | ArrayBufferError::OutOfBounds => {
                    ExceptionKind::RangeError
                }
                ArrayBufferError::Detached
                | ArrayBufferError::NotResizable
                | ArrayBufferError::SameBuffer => ExceptionKind::TypeError,
                ArrayBufferError::Storage(_) => unreachable!("storage errors returned above"),
            };
            Self::exception(kind, span, error.to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::object::{self, ArrayBufferError};
    use crate::{Error, ExceptionKind, Realm};
    use spite_core::Span;

    #[test]
    fn capacity_failure_uses_the_callers_error_category() {
        let mut realm = Realm::default();
        let span = Span::new(1, 2);
        let fail = |_: &mut object::Objects, _: &mut object::Budget| {
            Err::<(), _>(ArrayBufferError::Capacity)
        };
        assert_eq!(
            realm.array_buffer_work(span, fail),
            Err(Error::Exception {
                kind: ExceptionKind::RangeError,
                span,
                message: "ArrayBuffer backing allocation failed".into(),
            }),
        );
        assert_eq!(
            realm.buffer_storage_work(span, fail),
            Err(Error::Limit {
                span,
                message: object::Error::Heap(spite_heap::Error::Capacity).to_string(),
            }),
        );
    }
}
