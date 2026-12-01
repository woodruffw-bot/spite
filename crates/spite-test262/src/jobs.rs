//! The scheduling operations shared by the Test262 runner and its workers.

use spite_runtime::{Error, FinalizationCleanupOutcome, PromiseJobOutcome, Realm};

/// Checks native wait delivery before queued finalization.
pub(super) fn run_maintenance_job(realm: &mut Realm) -> Result<bool, Error> {
    if realm.run_next_atomics_wait_job()? {
        return Ok(true);
    }
    match realm.run_finalization_cleanup_job()? {
        FinalizationCleanupOutcome::NoJob => Ok(false),
        FinalizationCleanupOutcome::Completed => Ok(true),
        FinalizationCleanupOutcome::Reported(error) => Err(error),
    }
}

pub(super) fn run_promise_job(realm: &mut Realm) -> Result<bool, Error> {
    match realm.run_next_promise_job()? {
        PromiseJobOutcome::NoJob => Ok(false),
        PromiseJobOutcome::Completed => Ok(true),
        PromiseJobOutcome::Reported(error) => Err(error),
    }
}
