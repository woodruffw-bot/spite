//! Environment identity and tracing, shared with the object heap.

use crate::Value;
use spite_heap::{Handle, Trace};
use std::collections::BTreeMap;

mod bindings;
pub(crate) use bindings::Bindings;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EnvironmentHandle(pub(crate) Handle);

#[derive(Debug)]
pub(crate) struct BindingState {
    pub value: Option<Value>,
    pub mutable: bool,
    pub deletable: bool,
    // Immutable named-function bindings reject writes only from strict code.
    pub strict: bool,
}

#[derive(Debug)]
pub(crate) enum ThisBinding {
    Module(Handle),
    Uninitialized,
    Initialized(Value),
}

#[derive(Debug)]
pub(crate) struct Environment {
    pub outer: Option<EnvironmentHandle>,
    // A global environment owns its Realm data while that Realm is inactive.
    pub bindings: Bindings,
    pub imports: BTreeMap<String, crate::module::ModuleBinding>,
    // Transparent class-body records supply a separate private namespace.
    pub private_names: BTreeMap<String, crate::private::PrivateName>,
    // Some only for with environments; their properties are resolved live.
    pub binding_object: Option<Handle>,
    #[cfg(feature = "annex_b")]
    pub is_catch_parameter: bool,
    // None for declarative/arrow environments; Modules supply undefined.
    pub this: Option<ThisBinding>,
    // None means undefined for ordinary calls; declarative environments ignore it.
    pub new_target: Option<Handle>,
    // MakeMethod's home object supplies HasSuperBinding for direct eval.
    pub home_object: Option<Handle>,
    // The active derived constructor, needed by GetSuperConstructor through arrows/eval.
    pub derived_constructor: Option<Handle>,
    pub class_field_initializer: bool,
    // Empty until the first non-null synchronous using resource is registered.
    pub disposable_resources: Option<Handle>,
}

#[derive(Default)]
pub(crate) struct FunctionContext {
    pub new_target: Option<Handle>,
    pub home_object: Option<Handle>,
    pub derived_constructor: Option<Handle>,
    pub class_field_initializer: bool,
}

impl Environment {
    pub(crate) fn checks_eval_var_conflicts(&self) -> bool {
        #[cfg(feature = "annex_b")]
        if self.is_catch_parameter {
            return false;
        }
        self.binding_object.is_none()
    }
}

impl Trace for Environment {
    #[inline]
    fn trace(&self) -> impl Iterator<Item = Option<&Handle>> {
        std::iter::once(self.outer.as_ref().map(|outer| &outer.0))
            .chain(std::iter::once(self.binding_object.as_ref()))
            .chain(std::iter::once(self.new_target.as_ref()))
            .chain(std::iter::once(self.home_object.as_ref()))
            .chain(std::iter::once(self.derived_constructor.as_ref()))
            .chain(std::iter::once(self.this.as_ref().and_then(
                |value| match value {
                    ThisBinding::Initialized(Value::Object(handle))
                    | ThisBinding::Module(handle) => Some(handle),
                    _ => None,
                },
            )))
            .chain(self.bindings.values().map(|binding| match &binding.value {
                Some(Value::Object(handle)) => Some(handle),
                _ => None,
            }))
            .chain(self.private_names.values().map(|_| None))
            .chain(self.disposable_resources.iter().map(Some))
            .chain(self.imports.values().map(|binding| Some(&binding.module)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object::{Budget, DataDescriptor, Error as ObjectError, Objects};
    use crate::{Error, Limits, Realm, Reference};
    use spite_core::{JsString, JsSymbol, Span};
    use spite_parser::ast::{ForInitializer, StatementKind};
    use spite_parser::parse_script;

    fn binding(value: Value) -> BindingState {
        BindingState {
            value: Some(value),
            mutable: true,
            deletable: false,
            strict: true,
        }
    }

    #[test]
    fn references_retain_environment_identity_and_lookup_follows_outer_links() {
        let mut realm = Realm::default();
        realm.eval("let x = 0").unwrap();
        let span = Span::new(0, 0);
        realm
            .push_scope(
                Bindings::from([("x".into(), binding(Value::Number(1.0)))]),
                span,
            )
            .unwrap();
        let captured = realm.execution.scopes.last().unwrap().clone();
        let reference = realm.resolve("x", span).unwrap();
        realm.execution.scopes.pop();
        realm
            .push_scope(
                Bindings::from([("x".into(), binding(Value::Number(2.0)))]),
                span,
            )
            .unwrap();
        realm.put(reference, Value::Number(7.0), span).unwrap();
        assert_eq!(realm.eval("x"), Ok(Value::Number(2.0)));
        let nested = realm
            .agent
            .objects
            .create_environment(Some(captured), Bindings::default(), &mut Budget::new(100))
            .unwrap();
        realm.execution.scopes.push(nested);
        assert_eq!(realm.eval("x"), Ok(Value::Number(7.0)));
        assert_eq!(
            realm.collect(usize::MAX).unwrap().live,
            crate::test_support::REALM_ENTRIES + 3
        );
        realm.execution.scopes.pop();
        realm.execution.scopes.pop();
        assert_eq!(realm.eval("x"), Ok(Value::Number(0.0)));
        assert_eq!(realm.collect(usize::MAX).unwrap().reclaimed, 3);
    }

    #[test]
    fn writes_recreate_deleted_bindings_in_the_resolved_environment_only_when_sloppy() {
        for strict in [false, true] {
            let mut realm = Realm::default();
            realm.eval("let x=1").unwrap();
            let span = Span::new(0, 0);
            realm
                .push_scope(
                    Bindings::from([(
                        "x".into(),
                        BindingState {
                            value: Some(Value::Number(3.0)),
                            mutable: true,
                            deletable: true,
                            strict: false,
                        },
                    )]),
                    span,
                )
                .unwrap();
            let environment = realm.execution.scopes.last().unwrap().clone();
            let reference = realm.resolve("x", span).unwrap();
            realm
                .agent
                .objects
                .environment_mut(&environment)
                .unwrap()
                .bindings
                .remove("x");
            realm.execution.code.strict = strict;
            let result = realm.put(reference, Value::Number(7.0), span);
            let bindings = &realm
                .agent
                .objects
                .environment(&environment)
                .unwrap()
                .bindings;
            if strict {
                assert!(matches!(
                    result,
                    Err(Error::Exception {
                        kind: crate::ExceptionKind::ReferenceError,
                        ..
                    })
                ));
                assert!(!bindings.contains_key("x"));
            } else {
                assert_eq!(result, Ok(()));
                let binding = &bindings["x"];
                assert_eq!(binding.value, Some(Value::Number(7.0)));
                assert!(binding.mutable && binding.deletable && !binding.strict);
            }
            realm.execution.scopes.pop();
            realm.execution.code.strict = false;
            assert_eq!(realm.eval("x"), Ok(Value::Number(1.0)));
            assert_eq!(
                realm.eval("Object.hasOwn(globalThis,'x')"),
                Ok(Value::Boolean(false))
            );
        }
    }

    #[test]
    fn statements_without_lexical_declarations_preserve_completions_at_a_full_heap() {
        for prefix in ["", "'use strict';"] {
            let mut realm = Realm::new(Limits {
                max_heap_entries: Some(crate::test_support::REALM_ENTRIES),
                ..Limits::default()
            });
            let source = format!("{prefix}17;{}label:{{}}", "{}".repeat(4096));
            assert_eq!(realm.eval(&source), Ok(Value::Number(17.0)));
            assert_eq!(
                realm.eval(
                    "var counter = 0; while (counter < 64) { counter++; } label: { counter; break label; }"
                ),
                Ok(Value::Number(64.0))
            );
            assert_eq!(
                realm.eval("switch (0) { case 0: 42; break; default: 3; }"),
                Ok(Value::Number(42.0))
            );
            for source in [
                "{ let local = 17; local; }",
                "switch (0) { case 0: let local = 17; local; }",
            ] {
                assert!(matches!(realm.eval(source), Err(Error::Limit { .. })));
            }
        }
    }

    #[test]
    fn suspended_blocks_and_switches_without_bindings_allocate_no_environment() {
        let mut reclaimed = Vec::new();
        for statement in [
            "await 0;",
            "{ await 0; }",
            "switch (0) { case await 0: break; }",
        ] {
            let mut realm = Realm::default();
            realm
                .eval(&format!(
                    r#"
                        var result;
                        async function f() {{
                            {statement}
                            return 17;
                        }}
                        f().then(value => result = value);
                    "#
                ))
                .unwrap();
            loop {
                match realm.run_next_promise_job().unwrap() {
                    crate::PromiseJobOutcome::NoJob => break,
                    crate::PromiseJobOutcome::Completed => (),
                    outcome => panic!("unexpected job result: {outcome:?}"),
                }
            }
            assert_eq!(realm.eval("result"), Ok(Value::Number(17.0)));
            reclaimed.push(realm.collect(usize::MAX).unwrap().reclaimed);
        }
        assert_eq!(reclaimed, [reclaimed[0]; 3]);
    }

    #[test]
    fn per_iteration_copies_preserve_old_bindings_and_share_the_same_outer() {
        let mut realm = Realm::default();
        realm.eval("let outer = 9").unwrap();
        let script = parse_script("for (let i = 0; false;) {}").unwrap();
        let StatementKind::For {
            initializer: Some(ForInitializer::Lexical { bindings, .. }),
            ..
        } = &script.statements()[0].kind
        else {
            panic!("for")
        };
        let span = Span::new(0, 0);
        realm
            .push_scope(
                Bindings::from([("i".into(), binding(Value::Number(1.0)))]),
                span,
            )
            .unwrap();
        let old = realm.execution.scopes.last().unwrap().clone();
        realm.create_per_iteration_environment(bindings).unwrap();
        let current = realm.execution.scopes.last().unwrap().clone();
        assert_ne!(old, current);
        assert_eq!(
            realm.agent.objects.environment(&old).unwrap().outer,
            realm.agent.objects.environment(&current).unwrap().outer
        );
        realm
            .put(
                Reference::Lexical(current, "i".into()),
                Value::Number(2.0),
                span,
            )
            .unwrap();
        assert_eq!(
            realm.get(&mut Reference::Lexical(old, "i".into()), span),
            Ok(Value::Number(1.0))
        );
        assert_eq!(realm.eval("i + outer"), Ok(Value::Number(11.0)));
        realm.execution.scopes.pop();
        assert_eq!(realm.collect(usize::MAX).unwrap().reclaimed, 2);
    }

    #[test]
    fn environment_handles_cannot_be_used_as_objects_and_all_edges_are_checked() {
        let mut objects = Objects::new(5, 2);
        let object = objects.create(None).unwrap();
        let environment = objects
            .create_environment(None, Bindings::default(), &mut Budget::new(100))
            .unwrap();
        assert!(matches!(
            objects.inspect(&environment.0),
            Err(ObjectError::WrongKind)
        ));
        assert!(matches!(
            objects.root(&environment.0, &mut Budget::new(100)),
            Err(ObjectError::WrongKind)
        ));
        assert_eq!(
            objects.create(Some(&environment.0)),
            Err(ObjectError::WrongKind)
        );
        assert_eq!(
            objects.define(
                &object,
                JsString::from("bad"),
                DataDescriptor {
                    value: Some(Value::Object(environment.0.clone())),
                    ..Default::default()
                },
                &mut Budget::new(100)
            ),
            Err(ObjectError::WrongKind)
        );
        assert_eq!(
            objects.create_environment(
                Some(EnvironmentHandle(object.clone())),
                Bindings::default(),
                &mut Budget::new(100)
            ),
            Err(ObjectError::WrongKind)
        );
        let bad = Bindings::from([("bad".into(), binding(Value::Object(environment.0.clone())))]);
        assert_eq!(
            objects.create_environment(None, bad, &mut Budget::new(100)),
            Err(ObjectError::WrongKind)
        );
        objects.collect([&object], 100).unwrap();
        assert!(matches!(
            objects.environment(&environment),
            Err(ObjectError::Heap(spite_heap::Error::StaleHandle))
        ));
        assert_eq!(
            objects.create_environment(
                Some(environment),
                Bindings::default(),
                &mut Budget::new(100)
            ),
            Err(ObjectError::Heap(spite_heap::Error::StaleHandle))
        );
    }

    #[test]
    fn with_environment_validates_and_traces_binding_object_and_outer_identity() {
        let mut objects = Objects::new(8, 0);
        let object = objects.create(None).unwrap();
        let outer = objects
            .create_environment(None, Bindings::default(), &mut Budget::new(100))
            .unwrap();
        assert_eq!(
            objects.create_with_environment(None, outer.0.clone(), &mut Budget::new(100)),
            Err(ObjectError::WrongKind)
        );
        let foreign = Objects::new(1, 0).create(None).unwrap();
        assert_eq!(
            objects.create_with_environment(None, foreign, &mut Budget::new(100)),
            Err(ObjectError::Heap(spite_heap::Error::ForeignHandle))
        );
        assert_eq!(
            objects.create_with_environment(None, object.clone(), &mut Budget::new(0)),
            Err(ObjectError::WorkLimit)
        );
        let environment = objects
            .create_with_environment(Some(outer.clone()), object.clone(), &mut Budget::new(100))
            .unwrap();
        let garbage = objects.create(None).unwrap();
        let record = objects.environment(&environment).unwrap();
        assert_eq!(record.binding_object.as_ref(), Some(&object));
        assert_eq!(record.outer.as_ref(), Some(&outer));
        assert!(record.this.is_none() && record.new_target.is_none() && record.bindings.is_empty());
        let collection = objects.collect([&environment.0], 100).unwrap();
        assert_eq!((collection.live, collection.reclaimed), (3, 1));
        assert!(objects.inspect(&object).is_ok());
        assert!(objects.environment(&outer).is_ok());
        assert!(objects.inspect(&garbage).is_err());
        assert_eq!(objects.collect([], 100).unwrap().reclaimed, 3);
        assert_eq!(
            objects.create_with_environment(None, object, &mut Budget::new(100)),
            Err(ObjectError::Heap(spite_heap::Error::StaleHandle))
        );
    }

    #[test]
    fn environment_tracing_retains_outer_and_object_bindings_and_budgets_primitive_fields() {
        let mut objects = Objects::new(5, 0);
        let value = objects.create(None).unwrap();
        let garbage = objects.create(None).unwrap();
        let outer = objects
            .create_environment(
                None,
                Bindings::from([("object".into(), binding(Value::Object(value.clone())))]),
                &mut Budget::new(100),
            )
            .unwrap();
        let bindings = (0..100)
            .map(|index| {
                (
                    format!("b{index}"),
                    BindingState {
                        value: None,
                        mutable: true,
                        deletable: false,
                        strict: true,
                    },
                )
            })
            .collect();
        let inner = objects
            .create_environment(Some(outer), bindings, &mut Budget::new(1000))
            .unwrap();
        assert_eq!(
            objects.collect([&inner.0], 50),
            Err(spite_heap::Error::Limit)
        );
        assert!(objects.inspect(&garbage).is_ok());
        let result = objects.collect([&inner.0], 1000).unwrap();
        assert_eq!(result.live, 3);
        assert_eq!(result.reclaimed, 1);
        assert!(objects.inspect(&value).is_ok());
        assert_eq!(objects.collect([], 1000).unwrap().reclaimed, 3);
    }

    #[test]
    fn environment_allocation_is_lazy_bounded_and_reusable_only_after_collection() {
        let mut empty = Realm::new(Limits {
            max_heap_entries: Some(0),
            ..Limits::default()
        });
        assert!(matches!(empty.eval("const x;"), Err(Error::Parse(_))));
        assert!(matches!(empty.eval("0"), Err(Error::Limit { .. })));
        assert_eq!(empty.collect(usize::MAX).unwrap().live, 0);
        let mut realm = Realm::new(Limits {
            max_heap_entries: Some(crate::test_support::REALM_ENTRIES + 2),
            ..Limits::default()
        });
        for _ in 0..2 {
            realm.eval("{ let transient = 1; }").unwrap();
        }
        assert!(matches!(
            realm.eval("{ let transient = 3; }"),
            Err(Error::Limit { .. })
        ));
        assert_eq!(
            realm.eval("typeof transient"),
            Ok(Value::String(JsString::from("undefined")))
        );
        let result = realm.collect(usize::MAX).unwrap();
        assert_eq!(result.live, crate::test_support::REALM_ENTRIES);
        assert_eq!(result.reclaimed, 2);
        realm.eval("{ let transient = 2; }").unwrap();
    }

    #[test]
    fn for_numeric_environment_reuse_checks_complete_syntax_and_actual_values() {
        fn eligible(realm: &mut Realm, source: &str, value: Value) -> bool {
            let script = parse_script(source).unwrap();
            let StatementKind::For {
                initializer: Some(ForInitializer::Lexical { bindings, .. }),
                test,
                update,
                body,
            } = &script.statements()[0].kind
            else {
                panic!("lexical for")
            };
            // Inspect initialized data without executing the parsed initializers.
            let scope = bindings
                .iter()
                .flat_map(|binding| binding.pattern.bound_names())
                .map(|(name, _)| (name.to_owned(), binding(value.clone())))
                .collect();
            realm.push_scope(scope, Span::new(0, 0)).unwrap();
            let result =
                realm.can_reuse_for_environment(bindings, test.as_ref(), update.as_ref(), body);
            realm.execution.scopes.pop();
            result
        }

        let mut realm = Realm::default();
        for source in [
            "for (let length = 0, codePoint = start; codePoint <= end; codePoint++) {
                codePoints[length++] = codePoint;
                if (length === CHUNK_SIZE) {
                    result += String.fromCodePoint.apply(null, codePoints);
                    codePoints.length = length = 0;
                }
            }",
            "for (let i = 2; 0 <= i; i--) box[(i)] = (i);",
            "for (let i = 0; i < 2; i++) visit(i);",
            "for (let i = 0; i < 2; i++) sum = (sum + i) | 0;",
        ] {
            assert!(eligible(&mut realm, source, Value::Number(0.0)), "{source}");
        }
        let simple = "for (let i = 0; i < 2; i++) ;";
        let object = realm.agent.objects.create(None).unwrap();
        for value in [
            Value::Undefined,
            Value::Symbol(JsSymbol::new(None)),
            Value::Object(object),
        ] {
            assert!(!eligible(&mut realm, simple, value));
        }
        for source in [
            "for (let i = 0; i < 2; i++) i += 1;",
            "for (let i = 0; i < 2; i++) i = next;",
            "for (let i = 0; i < 2; i++) i = i + next;",
            "for (let i = 0; i < 2; i++) (i) = next;",
            "for (let i = 0; i < 2; i++) (i)++;",
            "for (let i = 0; i < 2; i++) box[i = next] = 0;",
            "for (let i = 0; i < 2; i++) visit(() => i);",
            "for (let i = 0; i < 2; i++) sum = (() => i) + i;",
            "for (let i = 0; i < 2; i++) if (false) box.run(() => i);",
            "for (let i = box.run(() => i); i < 2; i++) ;",
            "for (let i = 0; eval('i < 2'); i++) ;",
            "for (let i = 0; i < 2; box.run(() => i)) ;",
            "for (let [i = box.run(() => i)] = box; i < 2; i++) ;",
        ] {
            assert!(
                !eligible(&mut realm, source, Value::Number(0.0)),
                "{source}"
            );
        }
        for limits in [
            Limits {
                max_steps: Some(100),
                ..Limits::default()
            },
            Limits {
                max_heap_entries: Some(100),
                ..Limits::default()
            },
        ] {
            assert!(!eligible(
                &mut Realm::new(limits),
                simple,
                Value::Number(0.0)
            ));
        }
    }

    #[test]
    fn for_numeric_environment_reuse_preserves_fallback_lifetimes_and_limits() {
        let mut realm = Realm::default();
        let weak = {
            let Value::Symbol(symbol) = realm.eval("var s = Symbol('kept'); s").unwrap() else {
                panic!("symbol")
            };
            symbol.downgrade()
        };
        // Numeric initialization cannot permit a later Symbol header write.
        realm
            .eval("for (let x = 0, j = 0; j <= 1; j++) { x = s; s = undefined; }")
            .unwrap();
        assert!(weak.upgrade().is_some());
        realm.collect(usize::MAX).unwrap();
        assert!(weak.upgrade().is_none());
        assert_eq!(
            Realm::default().eval(
                "let result = ''; const end = 2, CHUNK_SIZE = 2; let codePoints = [];
                 for (let length = 0, codePoint = 0; codePoint <= end; codePoint++) {
                     codePoints[length++] = codePoint;
                     if (length === CHUNK_SIZE) {
                         result += String.fromCodePoint.apply(null, codePoints);
                         codePoints.length = length = 0;
                     }
                 }
                 result += String.fromCodePoint.apply(null, codePoints); result;"
            ),
            Ok(Value::String(JsString::from_code_units(vec![0, 1, 2])))
        );
        assert_eq!(
            Realm::default().eval("for (let i = 0; i < 2; i++) i;"),
            Ok(Value::Number(1.0))
        );
        assert_eq!(
            Realm::default().eval(
                "var indirect = eval, seen;
                 for (let i = 0; i < 2; i++) seen = indirect('typeof i'); seen;"
            ),
            Ok(Value::String(JsString::from("undefined")))
        );
        // Intentional failures under explicit caller-selected quotas.
        let mut limited = Realm::new(Limits {
            max_steps: Some(1000),
            ..Limits::default()
        });
        // Separate setup evaluations keep this quota test focused on loop
        // execution as the intrinsic inventory grows.
        limited.eval("let marker = -1;").unwrap();
        limited.eval("let caught = false;").unwrap();
        limited.eval("let finalized = false;").unwrap();
        assert!(matches!(
            limited.eval(
                "try { for (let i = 0;; i++) marker = i; }
                 catch (e) { caught = true; } finally { finalized = true; }"
            ),
            Err(Error::Limit { .. })
        ));
        assert_eq!(
            limited.eval(
                "marker >= 0 && caught === false && finalized === false && typeof i === 'undefined'"
            ),
            Ok(Value::Boolean(true))
        );
        let mut limited = Realm::new(Limits {
            max_heap_entries: Some(crate::test_support::REALM_ENTRIES + 3),
            ..Limits::default()
        });
        limited.eval("let marker = -1;").unwrap();
        assert!(matches!(
            limited.eval("for (let i = 0; i < 2; i++) marker = i;"),
            Err(Error::Limit { .. })
        ));
        assert_eq!(limited.eval("marker"), Ok(Value::Number(1.0)));
        assert_eq!(limited.collect(usize::MAX).unwrap().reclaimed, 3);
    }
}
