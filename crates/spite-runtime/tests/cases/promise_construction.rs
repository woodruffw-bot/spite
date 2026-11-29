//! Promise construction, branded resolution and host-scheduled thenables (27.2).

use crate::common::{assert_true, checkpoint_and_collect, drain_promise_jobs};
use spite_runtime::{Realm, Value};
use test_case::test_case;

#[test_case("resolve"; "fulfilled")]
#[test_case("reject"; "rejected")]
fn retained_resolvers_release_the_promise_after_first_use(settle: &str) {
    let mut realm = Realm::default();
    realm
        .eval(
            r#"
                const state = (() => {
                    const { promise, resolve, reject } = Promise.withResolvers();
                    return { promise: new WeakRef(promise), resolve, reject };
                })();
            "#,
        )
        .unwrap();
    checkpoint_and_collect(&mut realm);
    assert_eq!(
        realm.eval("state.promise.deref() instanceof Promise"),
        Ok(Value::Boolean(true))
    );

    realm.eval(&format!("state.{settle}(42)")).unwrap();
    checkpoint_and_collect(&mut realm);
    assert_eq!(realm.eval("state.promise.deref()"), Ok(Value::Undefined));
    assert_eq!(
        realm.eval("state.resolve(1); state.reject(2)"),
        Ok(Value::Undefined)
    );
}

#[test]
fn thenable_job_keeps_the_promise_until_the_job_resolves_it() {
    let mut realm = Realm::default();
    realm
        .eval(
            r#"
                let jobResolve;
                const thenable = {
                    then(resolve) {
                        jobResolve = resolve;
                    }
                };
                const state = (() => {
                    const { promise, resolve, reject } = Promise.withResolvers();
                    const reference = new WeakRef(promise);
                    resolve(thenable);
                    return { promise: reference, resolve, reject };
                })();
            "#,
        )
        .unwrap();

    checkpoint_and_collect(&mut realm);
    assert_eq!(
        realm.eval("state.promise.deref() instanceof Promise"),
        Ok(Value::Boolean(true))
    );
    drain_promise_jobs(&mut realm);
    checkpoint_and_collect(&mut realm);
    assert_eq!(
        realm.eval("state.promise.deref() instanceof Promise"),
        Ok(Value::Boolean(true))
    );

    realm.eval("jobResolve(42)").unwrap();
    checkpoint_and_collect(&mut realm);
    assert_eq!(realm.eval("state.promise.deref()"), Ok(Value::Undefined));
}

#[test]
fn constructor_validates_executor_before_prototype_and_invokes_it_synchronously() {
    assert_true(
        r#"
            let calls = 0,
                resolve, reject, p = new Promise(function(r, j) {
                    'use strict';
                    if (this !== undefined || arguments.length !== 2) throw 1;
                    resolve = r;
                    reject = j;
                    calls++
                });
            calls === 1 && p instanceof Promise && Object.getOwnPropertyNames(p).length === 0 && resolve
                .length === 1 && reject.length === 1 && resolve.name === '' && reject.name === '' && Object
                .getPrototypeOf(resolve) === Function.prototype && !Object.hasOwn(resolve, 'prototype') &&
                Object.getOwnPropertyNames(resolve).join(',') === 'length,name'
        "#,
    );
    assert_true(
        r#"
            let gets = 0,
                calls = 0,
                marker = {},
                N = new Proxy(function() {}, {
                    get(t, p) {
                        if (p === 'prototype') {
                            gets++;
                            throw marker
                        }
                        return t[p]
                    }
                }),
                bad = false,
                abrupt = false;
            try {
                Reflect.construct(Promise, [null], N)
            } catch (e) {
                bad = e instanceof TypeError
            }
            let before = gets;
            try {
                Reflect.construct(Promise, [() => {
                    calls++
                }], N)
            } catch (e) {
                abrupt = e === marker
            }
            bad && before === 0 && abrupt && gets === 1 && calls === 0
        "#,
    );
    assert_true(
        r#"
            class S extends Promise {}
            let p = new S(() => {});
            p instanceof S && p instanceof Promise && Object.getPrototypeOf(p) === S.prototype
        "#,
    );
    assert_true(
        r#"
            let Saved = Promise,
                proto = Saved.prototype;

            function F() {}
            F.prototype = null;
            Promise = function() {
                throw 1
            };
            Object.getPrototypeOf(Reflect.construct(Saved, [() => {}], F)) === proto
        "#,
    );
}

#[test]
fn resolution_identity_requires_the_brand_and_constructor_identity_before_constructibility() {
    assert_true(
        r#"
            let p = Promise.resolve(7);
            Object.defineProperty(p, 'then', {
                get() {
                    throw 1
                }
            });
            Promise.resolve(p) === p
        "#,
    );
    assert_true(
        r#"
            let p = Promise.resolve(7),
                C = {};
            p.constructor = C;
            Promise.resolve.call(C, p) === p
        "#,
    );
    assert_true(
        r#"
            let fake = {
                    get constructor() {
                        throw 1
                    },
                    [Symbol.toStringTag]: 'Promise'
                },
                p = Promise.resolve(fake);
            p !== fake && p instanceof Promise
        "#,
    );
    assert_true(
        r#"
            let p = Promise.resolve(7),
                marker = {},
                caught = 0;
            Object.defineProperty(p, 'constructor', {
                get() {
                    throw marker
                }
            });
            try {
                Promise.resolve(p)
            } catch (e) {
                if (e === marker) caught++
            }
            caught === 1
        "#,
    );
}
