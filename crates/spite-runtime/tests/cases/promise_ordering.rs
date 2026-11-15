//! Observable ordering of Promise reactions, assimilation, and async continuations.

use crate::common::eval_string;
use spite_runtime::{PromiseJobOutcome, Realm, Value};
use std::fmt::Write;
use test_case::test_case;

/// Records newly emitted events after each scheduled Promise job.
/// Empty rows distinguish relay jobs from jobs that run observable callbacks.
#[track_caller]
fn job_trace(source: &str) -> String {
    let mut realm = Realm::default();
    realm.eval("const events = [];").unwrap();
    realm.eval(source).unwrap();
    let mut report = String::new();
    let mut consumed = 0;
    writeln!(report, "sync: {}", new_events(&mut realm, &mut consumed)).unwrap();
    let mut job = 0;
    loop {
        // Keep queued callbacks and suspended continuations alive across idle GC.
        realm.collect(usize::MAX).unwrap();
        match realm.run_next_promise_job().unwrap() {
            PromiseJobOutcome::NoJob => {
                writeln!(report, "idle").unwrap();
                return report;
            }
            PromiseJobOutcome::Completed => {
                job += 1;
                writeln!(
                    report,
                    "job {job}: {}",
                    new_events(&mut realm, &mut consumed)
                )
                .unwrap();
            }
            PromiseJobOutcome::Reported(error) => panic!("Promise job failed: {error:?}"),
        }
    }
}

fn new_events(realm: &mut Realm, consumed: &mut usize) -> String {
    let events = eval_string(realm, &format!("JSON.stringify(events.slice({consumed}))"));
    let Value::Number(length) = realm.eval("events.length").unwrap() else {
        panic!("event count must be a number");
    };
    *consumed = length as usize;
    events
}

#[test]
fn thenable_getters_and_nested_jobs_preserve_fifo() {
    // https://262.ecma-international.org/17.0/#sec-createresolvingfunctions
    // https://262.ecma-international.org/17.0/#sec-newpromiseresolvethenablejob
    let source = r#"
        const value = {
            get then() {
                events.push('get outer');
                return resolve => {
                    events.push('call outer');
                    resolve({
                        get then() {
                            events.push('get inner');
                            return resolve => {
                                events.push('call inner');
                                resolve(7);
                            };
                        }
                    });
                };
            }
        };
        Promise.resolve(value).then(value => events.push('fulfilled: ' + value));
        Promise.resolve({
            then(resolve) {
                events.push('second thenable');
                resolve(8);
            }
        });
        Promise.resolve().then(() => events.push('sibling'));
        events.push('end');
    "#;
    insta::assert_snapshot!(job_trace(source), @r#"
        sync: ["get outer","end"]
        job 1: ["call outer","get inner"]
        job 2: ["second thenable"]
        job 3: ["sibling"]
        job 4: ["call inner"]
        job 5: ["fulfilled: 7"]
        idle
    "#);
}

#[test]
fn reactions_registered_during_a_job_follow_already_queued_reactions() {
    // https://262.ecma-international.org/17.0/#sec-hostenqueuepromisejob
    // https://262.ecma-international.org/17.0/#sec-performpromisethen
    let source = r#"
        const {promise, resolve} = Promise.withResolvers();
        const child = promise.then(function(value) {
            'use strict';
            if (this !== undefined || arguments.length !== 1 || value !== 7) {
                throw new Error('incorrect reaction call');
            }
            events.push('first');
            promise.then(() => events.push('late'));
            return value + 1;
        });
        promise.then(() => events.push('second'));
        child.then(value => {
            if (value !== 8) throw new Error('incorrect child value');
            events.push('child');
        });
        Promise.resolve().then(() => events.push('queued'));
        resolve(7);
        promise.then(() => events.push('after settlement'));
        events.push('end');
    "#;
    insta::assert_snapshot!(job_trace(source), @r#"
        sync: ["end"]
        job 1: ["queued"]
        job 2: ["first"]
        job 3: ["second"]
        job 4: ["after settlement"]
        job 5: ["late"]
        job 6: ["child"]
        idle
    "#);
}

#[test]
fn await_uses_native_promises_without_a_thenable_relay() {
    // https://262.ecma-international.org/17.0/#await
    // https://262.ecma-international.org/17.0/#sec-promise-resolve
    let source = r#"
        async function observe(label, value) {
            events.push('before ' + label);
            await value;
            events.push('after ' + label);
        }
        observe('primitive', 0);
        observe('native', Promise.resolve(0));
        observe('thenable', {
            then(resolve) {
                events.push('call then');
                resolve(0);
            }
        });
        Promise.resolve().then(() => events.push('tick 1'))
            .then(() => events.push('tick 2'))
            .then(() => events.push('tick 3'));
        events.push('end');
    "#;
    insta::assert_snapshot!(job_trace(source), @r#"
        sync: ["before primitive","before native","before thenable","end"]
        job 1: ["after primitive"]
        job 2: ["after native"]
        job 3: ["call then"]
        job 4: ["tick 1"]
        job 5: ["after thenable"]
        job 6: ["tick 2"]
        job 7: ["tick 3"]
        idle
    "#);
}

#[test]
fn return_await_and_return_schedule_distinct_promise_chains() {
    // https://262.ecma-international.org/17.0/#await
    // https://262.ecma-international.org/17.0/#sec-createresolvingfunctions
    let source = r#"
        const input = Promise.resolve(7);
        async function forward() { return input; }
        async function wait() { return await input; }
        forward().then(value => events.push('return: ' + value));
        wait().then(value => events.push('return await: ' + value));
        Promise.resolve().then(() => events.push('tick 1'))
            .then(() => events.push('tick 2'));
        events.push('end');
    "#;
    insta::assert_snapshot!(job_trace(source), @r#"
        sync: ["end"]
        job 1: []
        job 2: []
        job 3: ["tick 1"]
        job 4: []
        job 5: ["return await: 7"]
        job 6: ["tick 2"]
        job 7: ["return: 7"]
        idle
    "#);
}

#[test]
fn finally_waits_for_cleanup_before_forwarding_the_original_value() {
    // https://262.ecma-international.org/17.0/#sec-promise.prototype.finally
    // https://262.ecma-international.org/17.0/#sec-thenfinallyfunctions
    let source = r#"
        const cleanup = Promise.withResolvers();
        Promise.resolve('original').finally(() => {
            events.push('cleanup');
            return cleanup.promise;
        }).then(value => events.push('value: ' + value));
        Promise.resolve().then(() => {
            events.push('release');
            cleanup.resolve();
        }).then(() => events.push('sibling'));
        events.push('end');
    "#;
    insta::assert_snapshot!(job_trace(source), @r#"
        sync: ["end"]
        job 1: ["cleanup"]
        job 2: ["release"]
        job 3: []
        job 4: []
        job 5: ["sibling"]
        job 6: []
        job 7: ["value: original"]
        idle
    "#);
}

#[test]
fn resolving_functions_lock_before_getters_and_ignore_later_throws() {
    // https://262.ecma-international.org/17.0/#sec-createresolvingfunctions
    // https://262.ecma-international.org/17.0/#sec-newpromiseresolvethenablejob
    let source = r#"
        const {promise, resolve, reject} = Promise.withResolvers();
        promise.then(value => events.push('value: ' + value), () => events.push('wrong rejection'));
        resolve({
            get then() {
                events.push('get then');
                reject('ignored getter rejection');
                resolve('ignored recursive resolution');
                return (resolve, reject) => {
                    events.push('call then');
                    resolve({
                        then(resolve) {
                            events.push('nested');
                            resolve(7);
                        }
                    });
                    reject('ignored later rejection');
                    throw new Error('ignored throw');
                };
            }
        });
        Promise.resolve().then(() => events.push('sibling'));
        events.push('end');
    "#;
    insta::assert_snapshot!(job_trace(source), @r#"
        sync: ["get then","end"]
        job 1: ["call then"]
        job 2: ["sibling"]
        job 3: ["nested"]
        job 4: ["value: 7"]
        idle
    "#);
}

#[test]
fn throwing_species_getters_reject_await_without_escaping_the_job() {
    // https://262.ecma-international.org/17.0/#sec-newpromiseresolvethenablejob
    // https://262.ecma-international.org/17.0/#await
    let source = r#"
        const reason = new Error('boom');
        const input = Promise.resolve(1);
        input.constructor = {
            get [Symbol.species]() {
                events.push('species');
                throw reason;
            }
        };
        async function observe() {
            events.push('before');
            try {
                await input;
                events.push('wrong fulfillment');
            } catch (error) {
                events.push(error === reason ? 'caught original' : 'wrong reason');
            }
        }
        observe();
        Promise.resolve().then(() => events.push('sibling'));
        events.push('outside');
    "#;
    insta::assert_snapshot!(job_trace(source), @r#"
        sync: ["before","outside"]
        job 1: ["species"]
        job 2: ["sibling"]
        job 3: ["caught original"]
        idle
    "#);
}

#[test]
fn getter_errors_and_then_call_errors_resume_at_different_turns() {
    // https://262.ecma-international.org/17.0/#sec-createresolvingfunctions
    // https://262.ecma-international.org/17.0/#sec-newpromiseresolvethenablejob
    let source = r#"
        async function observe(label, value) {
            events.push('before ' + label);
            try {
                await value;
            } catch (error) {
                events.push('caught ' + error);
            }
        }
        observe('getter', {
            get then() {
                events.push('get then');
                throw 'getter';
            }
        });
        observe('call', {
            then() {
                events.push('call then');
                throw 'call';
            }
        });
        Promise.resolve().then(() => events.push('sibling'));
        events.push('end');
    "#;
    insta::assert_snapshot!(job_trace(source), @r#"
        sync: ["before getter","get then","before call","end"]
        job 1: ["caught getter"]
        job 2: ["call then"]
        job 3: ["sibling"]
        job 4: ["caught call"]
        idle
    "#);
}

#[test]
fn async_generator_requests_resume_before_their_observers() {
    // https://262.ecma-international.org/17.0/#sec-asyncgeneratoryield
    let source = r#"
        async function* values() {
            events.push('start');
            yield Promise.resolve(1);
            events.push('after yield');
            return 2;
        }
        const iterator = values();
        iterator.next().then(result => events.push('first: ' + result.value + ', ' + result.done));
        iterator.next().then(result => events.push('second: ' + result.value + ', ' + result.done));
        Promise.resolve().then(() => events.push('tick 1'))
            .then(() => events.push('tick 2'));
        events.push('end');
    "#;
    insta::assert_snapshot!(job_trace(source), @r#"
        sync: ["start","end"]
        job 1: ["after yield"]
        job 2: ["tick 1"]
        job 3: ["first: 1, false"]
        job 4: []
        job 5: ["tick 2"]
        job 6: ["second: 2, true"]
        idle
    "#);
}

#[test]
fn for_await_waits_for_sync_iterator_unwrapping_and_exhaustion() {
    // https://262.ecma-international.org/17.0/#sec-asyncfromsynciteratorcontinuation
    // https://262.ecma-international.org/17.0/#sec-runtime-semantics-forin-div-ofbodyevaluation-lhs-stmt-iterator-lhskind-labelset
    let source = r#"
        async function iterate() {
            for await (const value of [Promise.resolve(1)]) {
                events.push('value: ' + value);
            }
            events.push('loop end');
        }
        iterate();
        Promise.resolve().then(() => events.push('tick 1'))
            .then(() => events.push('tick 2'))
            .then(() => events.push('tick 3'));
        events.push('end');
    "#;
    insta::assert_snapshot!(job_trace(source), @r#"
        sync: ["end"]
        job 1: []
        job 2: ["tick 1"]
        job 3: ["value: 1"]
        job 4: ["tick 2"]
        job 5: []
        job 6: ["tick 3"]
        job 7: ["loop end"]
        idle
    "#);
}

#[test_case("race"; "race output")]
#[test_case("any"; "any output")]
fn settled_native_promises_can_win_over_earlier_thenables(method: &str) {
    // https://262.ecma-international.org/17.0/#sec-performpromiserace
    // https://262.ecma-international.org/17.0/#sec-performpromiseany
    let mut source = format!("const method = {method:?};\n");
    source.push_str(
        r#"
        Promise[method]([{
            then(resolve) {
                events.push('call then');
                resolve('thenable');
            }
        }, Promise.resolve('native')]).then(value => events.push('winner: ' + value));
        Promise.resolve().then(() => events.push('tick 1'))
            .then(() => events.push('tick 2'));
        events.push('end');
    "#,
    );
    insta::allow_duplicates! {
        insta::assert_snapshot!(job_trace(&source), @r#"
            sync: ["end"]
            job 1: ["call then"]
            job 2: []
            job 3: ["tick 1"]
            job 4: []
            job 5: ["winner: native"]
            job 6: ["tick 2"]
            idle
        "#);
    }
}

#[test_case("all"; "all output")]
#[test_case("allSettled"; "allSettled output")]
fn aggregates_settle_after_all_input_reactions(method: &str) {
    // https://262.ecma-international.org/17.0/#sec-performpromiseall
    // https://262.ecma-international.org/17.0/#sec-performpromiseallsettled
    let mut source = format!("const method = {method:?};\n");
    source.push_str(
        r#"
        Promise[method]([Promise.resolve(1), {
            then(resolve) {
                events.push('call then');
                resolve(2);
            }
        }]).then(() => events.push('aggregate'));
        Promise.resolve().then(() => events.push('sibling'));
        events.push('end');
    "#,
    );
    insta::allow_duplicates! {
        insta::assert_snapshot!(job_trace(&source), @r#"
            sync: ["end"]
            job 1: []
            job 2: ["call then"]
            job 3: ["sibling"]
            job 4: []
            job 5: ["aggregate"]
            idle
        "#);
    }
}
