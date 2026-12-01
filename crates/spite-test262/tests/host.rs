//! Test262 host capabilities and collection checkpoints.

#[path = "host/capabilities.rs"]
mod capabilities;
#[path = "host/collection.rs"]
mod collection;

use spite_runtime::{PromiseJobOutcome, Realm, Value};

fn host() -> Realm {
    let mut realm = Realm::default();
    spite_test262::install_host(&mut realm).unwrap();
    realm
}

#[track_caller]
fn assert_true_in(realm: &mut Realm, source: &str) {
    assert_eq!(realm.eval(source), Ok(Value::Boolean(true)), "{source}");
}

#[track_caller]
fn drain_promise_jobs(realm: &mut Realm) {
    loop {
        match realm.run_next_promise_job().unwrap() {
            PromiseJobOutcome::NoJob => return,
            PromiseJobOutcome::Completed => (),
            PromiseJobOutcome::Reported(error) => panic!("unexpected job failure: {error:?}"),
        }
    }
}
