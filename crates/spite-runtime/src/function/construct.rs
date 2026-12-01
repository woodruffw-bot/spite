//! Ordinary construction and iterative forwarding (10.2.2, 10.4.1.2, 15.7.14).

use super::ordinary::OrdinaryInvocation;
use super::realm::RealmTransition;
use super::{Builtin, Callable, ClassConstructor};
use crate::environment::{EnvironmentHandle, FunctionContext};
use crate::function::{ArrayBuiltin, StringBuiltin};
use crate::object::ProxyState;
use crate::{Error, ExceptionKind, ObjectHandle, Realm, Value};
use spite_core::{JsString, Span};
use spite_parser::ast::{ArrowBody, ExprKind, StatementKind};

enum FunctionRealmStep {
    Known(Option<crate::environment::EnvironmentHandle>),
    Target(ObjectHandle),
    Revoked,
}

// Default derived constructors are built-ins whose contexts remain suspended
// across Construct(super). Retain their contexts without recursive Rust calls.
struct PendingDefaultConstructor {
    transition: Option<RealmTransition>,
    elements: super::class_field::InstanceElements,
}

impl Realm {
    pub(crate) fn construct(
        &mut self,
        function: Value,
        arguments: Vec<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        self.construct_with_new_target(function, arguments, None, span)
    }

    pub(crate) fn construct_with_new_target(
        &mut self,
        function: Value,
        arguments: Vec<Value>,
        new_target: Option<ObjectHandle>,
        span: Span,
    ) -> Result<Value, Error> {
        self.enter_call(span)?;
        let tail_scope = self.agent.tail_scope.take();
        let mut pending = Vec::new();
        let mut result = self.construct_inner(function, arguments, new_target, &mut pending, span);
        while let Some(frame) = pending.pop() {
            result = result.and_then(|value| {
                self.initialize_elements(&value, &frame.elements, span)?;
                Ok(value)
            });
            // Restore every suspended context, including after host aborts or
            // an initializer error. Only successful construction runs fields.
            result = self.leave_function_realm(frame.transition, result);
        }
        self.agent.call_depth -= 1;
        self.agent.tail_scope = tail_scope;
        result
    }

    fn construct_inner(
        &mut self,
        function: Value,
        mut arguments: Vec<Value>,
        new_target: Option<ObjectHandle>,
        pending: &mut Vec<PendingDefaultConstructor>,
        mut span: Span,
    ) -> Result<Value, Error> {
        self.check_argument_count(arguments.len(), span)?;
        // EvaluateNew (13.3.5.1.1) evaluates every argument before IsConstructor.
        if !self.is_constructor(&function, span)? {
            return Err(Self::exception(
                ExceptionKind::TypeError,
                span,
                "value is not a constructor",
            ));
        }
        let Value::Object(mut function) = function else {
            unreachable!("constructor object")
        };
        let mut new_target = new_target.unwrap_or_else(|| function.clone());
        if !self.is_constructor(&Value::Object(new_target.clone()), span)? {
            return Err(Self::exception(
                ExceptionKind::TypeError,
                span,
                "newTarget is not a constructor",
            ));
        }
        loop {
            let (callable, proxy, creation_realm) = self.object_work(span, |objects, budget| {
                let proxy = objects.proxy_state(&function, budget)?;
                if proxy.is_some() {
                    return Ok((None, proxy, None));
                }
                let callable = objects
                    .inspect(&function)?
                    .callable()
                    .expect("ordinary constructor has call metadata")
                    .copy_with_budget(budget)?;
                Ok((
                    Some(callable),
                    None,
                    objects.inspect(&function)?.function_realm().cloned(),
                ))
            })?;
            if let Some(proxy) = proxy {
                match self.proxy_construct(proxy, &arguments, &new_target, span)? {
                    super::proxy::ProxyInvocation::Forward(target) => {
                        function = target;
                        continue;
                    }
                    super::proxy::ProxyInvocation::Complete(value) => return Ok(value),
                }
            }
            let callable = callable.expect("non-Proxy constructor metadata");
            if let Callable::Builtin(builtin) = callable {
                return if let Some(realm) = creation_realm {
                    self.with_function_realm(&realm, span, |realm| {
                        realm.construct_builtin(builtin, function, new_target, arguments, span)
                    })
                } else {
                    self.construct_builtin(builtin, function, new_target, arguments, span)
                };
            }
            match callable {
                Callable::Bound(bound) => {
                    let count = bound
                        .arguments
                        .len()
                        .checked_add(arguments.len())
                        .ok_or_else(|| Error::Limit {
                            span,
                            message: "call argument limit exceeded".into(),
                        })?;
                    self.check_argument_count(count, span)?;
                    let mut values = bound.arguments;
                    values.extend(arguments);
                    arguments = values;
                    if new_target == function {
                        new_target = bound.target.clone();
                    }
                    function = bound.target;
                    // [[BoundThis]] is ignored during construction.
                }
                Callable::Ordinary(code) => {
                    return self.construct_source(
                        OrdinaryInvocation {
                            code,
                            callee: function,
                            this: Value::Undefined,
                            context: FunctionContext {
                                new_target: Some(new_target),
                                ..Default::default()
                            },
                            arguments: arguments.into_iter(),
                        },
                        creation_realm,
                        span,
                    );
                }
                Callable::ClassConstructor(class) if class.default && class.derived => {
                    let has_elements = !class.elements.is_empty();
                    let foreign = creation_realm.as_ref().is_some_and(|realm| {
                        self.record.global_environment.as_ref() != Some(realm)
                    });
                    // Reserve before entering: every successful Realm entry
                    // must have an unwind record before the next fallible step.
                    if foreign || has_elements {
                        pending.try_reserve(1).map_err(|_| Error::Limit {
                            span,
                            message: "derived constructor forwarding capacity exceeded".into(),
                        })?;
                    }
                    let transition = match creation_realm {
                        Some(realm) => self.enter_function_realm(&realm, span)?,
                        None => None,
                    };
                    if foreign || has_elements {
                        pending.push(PendingDefaultConstructor {
                            transition,
                            elements: class.elements,
                        });
                    }
                    // 15.7.14: the default built-in forwards the argument List
                    // without observing Array iteration. Its Realm is active
                    // during superclass validation, construction and fields.
                    let superclass = self.object_work(span, |objects, budget| {
                        budget.charge(1)?;
                        Ok(objects
                            .inspect(&function)?
                            .prototype()
                            .cloned()
                            .map_or(Value::Null, Value::Object))
                    })?;
                    if !self.is_constructor(&superclass, span)? {
                        return Err(Self::exception(
                            ExceptionKind::TypeError,
                            span,
                            "class superclass is not a constructor",
                        ));
                    }
                    let Value::Object(superclass) = superclass else {
                        unreachable!("constructor")
                    };
                    function = superclass;
                }
                Callable::ClassConstructor(class) if class.default => {
                    let execute = |realm: &mut Self| {
                        let this = realm.constructor_instance(&new_target, span)?;
                        realm.initialize_elements(&this, &class.elements, span)?;
                        Ok(this)
                    };
                    return match creation_realm {
                        Some(realm) => self.with_function_realm(&realm, span, execute),
                        None => execute(self),
                    };
                }
                Callable::ClassConstructor(class) => {
                    if let Some((superclass, super_span)) =
                        self.explicit_super_forwarding(&function, &class, creation_realm.as_ref())?
                    {
                        function = superclass;
                        arguments = Vec::new();
                        span = super_span;
                        continue;
                    }
                    return self.construct_source(
                        OrdinaryInvocation {
                            code: class.method.code,
                            callee: function.clone(),
                            this: Value::Undefined,
                            context: FunctionContext {
                                new_target: Some(new_target),
                                home_object: Some(class.method.home_object),
                                derived_constructor: class.derived.then_some(function),
                                class_field_initializer: false,
                            },
                            arguments: arguments.into_iter(),
                        },
                        creation_realm,
                        span,
                    );
                }
                _ => unreachable!("built-in constructors dispatch before source construction"),
            }
        }
    }

    /// An empty-argument `super()` can forward through another source class
    /// without retaining a native frame. This constructor has no parameters,
    /// other code, or initializers that could observe its own context (13.3.7.1).
    fn explicit_super_forwarding(
        &mut self,
        function: &ObjectHandle,
        class: &ClassConstructor,
        creation_realm: Option<&EnvironmentHandle>,
    ) -> Result<Option<(ObjectHandle, Span)>, Error> {
        if !class.derived
            || !class.elements.is_empty()
            || !class.method.code.parameters.is_empty()
            || creation_realm != self.record.global_environment.as_ref()
            || self.agent.limits.max_steps.is_some()
            || self.agent.limits.max_heap_entries.is_some()
        {
            return Ok(None);
        }
        let ArrowBody::Block(body) = &class.method.code.body else {
            unreachable!("class constructor body")
        };
        let [statement] = body.statements() else {
            return Ok(None);
        };
        let StatementKind::Expression(expression) = &statement.kind else {
            return Ok(None);
        };
        let ExprKind::SuperCall(arguments) = &expression.kind else {
            return Ok(None);
        };
        if !arguments.is_empty() {
            return Ok(None);
        }
        let span = expression.span;
        // Only follow ordinary explicit class links, whose prototype chain is
        // acyclic. A proxy or default forwarding constructor can target a
        // previously visited class and must enter through normal source code.
        let superclass = self.object_work(span, |objects, _| {
            let Some(superclass) = objects.inspect(function)?.prototype() else {
                return Ok(None);
            };
            match objects.inspect(superclass)?.callable() {
                Some(Callable::ClassConstructor(parent)) if !parent.default => {
                    Ok(Some(superclass.clone()))
                }
                _ => Ok(None),
            }
        })?;
        if superclass.is_some() {
            self.tick(span)?;
        }
        Ok(superclass.map(|target| (target, span)))
    }

    fn construct_builtin(
        &mut self,
        builtin: Builtin,
        function: ObjectHandle,
        new_target: ObjectHandle,
        arguments: Vec<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        match builtin {
            builtin @ (Builtin::Symbol | Builtin::BigInt) => {
                // These have [[Construct]] and are valid heritage/newTarget
                // values, but reject every construction before coercion or
                // prototype lookup (20.4.1.1, 21.2.1.1).
                let name = if matches!(builtin, Builtin::Symbol) {
                    "Symbol"
                } else {
                    "BigInt"
                };
                Err(Self::exception(
                    ExceptionKind::TypeError,
                    span,
                    format!("{name} cannot be constructed"),
                ))
            }
            Builtin::Function => self.dynamic_function(
                spite_parser::ast::FunctionKind::Ordinary,
                Some(new_target),
                arguments.into_iter(),
                span,
            ),
            Builtin::AsyncFunction => self.dynamic_function(
                spite_parser::ast::FunctionKind::Async,
                Some(new_target),
                arguments.into_iter(),
                span,
            ),
            Builtin::AsyncGeneratorFunction => self.dynamic_function(
                spite_parser::ast::FunctionKind::AsyncGenerator,
                Some(new_target),
                arguments.into_iter(),
                span,
            ),
            Builtin::GeneratorFunction => self.dynamic_function(
                spite_parser::ast::FunctionKind::Generator,
                Some(new_target),
                arguments.into_iter(),
                span,
            ),
            Builtin::GlobalMetadataConstructor(super::global_metadata::Constructor::Proxy) => {
                let mut arguments = arguments.into_iter();
                self.proxy_constructor(
                    arguments.next().unwrap_or(Value::Undefined),
                    arguments.next().unwrap_or(Value::Undefined),
                    span,
                )
            }
            Builtin::GlobalMetadataConstructor(super::global_metadata::Constructor::WeakRef) => {
                self.weak_ref_constructor(
                    new_target,
                    arguments.into_iter().next().unwrap_or(Value::Undefined),
                    span,
                )
            }
            Builtin::GlobalMetadataConstructor(
                super::global_metadata::Constructor::FinalizationRegistry,
            ) => self.finalization_registry_constructor(
                new_target,
                arguments.into_iter().next().unwrap_or(Value::Undefined),
                span,
            ),
            Builtin::GlobalMetadataConstructor(super::global_metadata::Constructor::Promise) => {
                self.promise_constructor(
                    new_target,
                    arguments.into_iter().next().unwrap_or(Value::Undefined),
                    span,
                )
            }
            Builtin::GlobalMetadataConstructor(
                super::global_metadata::Constructor::SharedArrayBuffer,
            ) => {
                let mut arguments = arguments.into_iter();
                self.shared_array_buffer_constructor(
                    new_target,
                    arguments.next().unwrap_or(Value::Undefined),
                    arguments.next().unwrap_or(Value::Undefined),
                    span,
                )
            }
            Builtin::Object => self.object_constructor(
                Some(new_target),
                arguments.into_iter().next().unwrap_or(Value::Undefined),
                span,
            ),
            Builtin::DisposableStack(kind) => {
                self.disposable_stack_constructor(kind, new_target, span)
            }
            Builtin::Set => self.set_constructor(
                new_target,
                arguments.into_iter().next().unwrap_or(Value::Undefined),
                span,
            ),
            Builtin::WeakMap => self.weak_map_constructor(
                new_target,
                arguments.into_iter().next().unwrap_or(Value::Undefined),
                span,
            ),
            Builtin::WeakSet => self.weak_set_constructor(
                new_target,
                arguments.into_iter().next().unwrap_or(Value::Undefined),
                span,
            ),
            Builtin::Map => self.map_constructor(
                new_target,
                arguments.into_iter().next().unwrap_or(Value::Undefined),
                span,
            ),
            Builtin::Array(ArrayBuiltin::Constructor) => {
                self.array_constructor(Some(new_target), arguments.into_iter(), span)
            }
            Builtin::ArrayBuffer => {
                let mut arguments = arguments.into_iter();
                self.array_buffer_constructor(
                    new_target,
                    arguments.next().unwrap_or(Value::Undefined),
                    arguments.next().unwrap_or(Value::Undefined),
                    span,
                )
            }
            Builtin::TypedArray(element) => {
                self.typed_array_constructor(element, new_target, arguments, span)
            }
            Builtin::TypedArrayAbstract => {
                // %TypedArray% is abstract even with a distinct newTarget
                // (23.2.1.1). No prototype lookup or coercion occurs.
                Err(Self::exception(
                    ExceptionKind::TypeError,
                    span,
                    "TypedArray is an abstract constructor",
                ))
            }
            Builtin::Iterator => {
                // Iterator (27.1.3.1.1) is abstract but has [[Construct]].
                // Reject the active function before reading newTarget.prototype.
                if new_target == function {
                    return Err(Self::exception(
                        ExceptionKind::TypeError,
                        span,
                        "Iterator requires a distinct newTarget",
                    ));
                }
                let prototype =
                    self.get_property(&new_target, &JsString::from("prototype"), span)?;
                let prototype = if let Value::Object(prototype) = prototype {
                    prototype
                } else {
                    self.function_realm_intrinsic(&new_target, span, |intrinsics| {
                        intrinsics.iterator.prototype.clone()
                    })?
                };
                self.object_work(span, |objects, _| objects.create(Some(&prototype)))
                    .map(Value::Object)
            }
            Builtin::String(StringBuiltin::Constructor) => {
                self.string_constructor(Some(new_target), arguments.into_iter().next(), span)
            }
            Builtin::Error(kind) => {
                self.error_constructor(kind, Some(new_target), arguments.into_iter(), span)
            }
            Builtin::Boolean => {
                let value = self.to_boolean(arguments.first().unwrap_or(&Value::Undefined));
                let prototype =
                    self.get_property(&new_target, &JsString::from("prototype"), span)?;
                let prototype = if let Value::Object(prototype) = prototype {
                    prototype
                } else {
                    self.function_realm_intrinsic(&new_target, span, |intrinsics| {
                        intrinsics.boolean.prototype.clone()
                    })?
                };
                self.object_work(span, |objects, _| objects.create_boolean(&prototype, value))
                    .map(Value::Object)
            }
            Builtin::RegExp => {
                let mut arguments = arguments.into_iter();
                self.regexp_constructor(
                    Some(new_target),
                    arguments.next().unwrap_or(Value::Undefined),
                    arguments.next().unwrap_or(Value::Undefined),
                    span,
                )
            }
            Builtin::Date => self.date_constructor(new_target, arguments, span),
            Builtin::DataView => {
                let mut arguments = arguments.into_iter();
                self.data_view_constructor(
                    new_target,
                    arguments.next().unwrap_or(Value::Undefined),
                    arguments.next().unwrap_or(Value::Undefined),
                    arguments.next().unwrap_or(Value::Undefined),
                    span,
                )
            }
            Builtin::Number => {
                let value = self.number_constructor_value(arguments.into_iter().next(), span)?;
                let prototype =
                    self.get_property(&new_target, &JsString::from("prototype"), span)?;
                let prototype = if let Value::Object(prototype) = prototype {
                    prototype
                } else {
                    self.function_realm_intrinsic(&new_target, span, |intrinsics| {
                        intrinsics.number.prototype.clone()
                    })?
                };
                self.object_work(span, |objects, _| objects.create_number(&prototype, value))
                    .map(Value::Object)
            }
            _ => unreachable!("constructibility is enabled only for known constructors"),
        }
    }

    fn constructor_instance(
        &mut self,
        new_target: &ObjectHandle,
        span: Span,
    ) -> Result<Value, Error> {
        let prototype = self.get_property(new_target, &JsString::from("prototype"), span)?;
        let prototype = if let Value::Object(prototype) = prototype {
            prototype
        } else {
            self.function_realm_intrinsic(new_target, span, |intrinsics| {
                intrinsics.object_prototype.clone()
            })?
        };
        self.object_work(span, |objects, _| objects.create(Some(&prototype)))
            .map(Value::Object)
    }

    fn construct_source(
        &mut self,
        mut invocation: OrdinaryInvocation,
        creation_realm: Option<EnvironmentHandle>,
        span: Span,
    ) -> Result<Value, Error> {
        let base = invocation.context.derived_constructor.is_none();
        // 10.2.2: source base allocation precedes PrepareForOrdinaryCall and
        // therefore runs in the caller's Realm, unlike default class built-ins.
        if base {
            invocation.this = self.constructor_instance(
                invocation
                    .context
                    .new_target
                    .as_ref()
                    .expect("constructor newTarget"),
                span,
            )?;
        }
        let this = invocation.this.clone();
        let execute = |realm: &mut Self| {
            // Base fields precede parameter defaults, in the callee's Realm.
            if base {
                realm.initialize_instance_elements(&this, &invocation.callee, span)?;
            }
            realm.with_ordinary_call(invocation, span, |realm, body| {
                realm.function_body(body, span)
            })
        };
        let (outcome, environment) = match creation_realm {
            Some(realm) => self.with_function_realm(&realm, span, execute),
            None => execute(self),
        }?;
        // Retire the source context before tail dispatch and return validation
        // (10.2.2, 15.10). Late errors belong to the restored caller's Realm.
        let value = self.finish_call_outcome(outcome)?;
        match value {
            value @ Value::Object(_) => Ok(value),
            _ if base => Ok(this),
            Value::Undefined => self.function_this_binding(
                &environment.expect("derived constructor environment"),
                span,
            ),
            _ => Err(Self::exception(
                ExceptionKind::TypeError,
                span,
                "derived constructor returned a primitive",
            )),
        }
    }

    // Bound functions and Proxies do not own [[Realm]]. Follow their checked
    // targets without invoking handlers or inspecting mutable prototypes.
    pub(super) fn function_realm_environment(
        &mut self,
        function: &ObjectHandle,
        span: Span,
    ) -> Result<Option<crate::environment::EnvironmentHandle>, Error> {
        let mut function = function.clone();
        loop {
            let step = self.object_work(span, |objects, budget| {
                if let Some(proxy) = objects.proxy_state(&function, budget)? {
                    return Ok(match proxy {
                        ProxyState::Live(snapshot) => FunctionRealmStep::Target(snapshot.target),
                        ProxyState::Revoked => FunctionRealmStep::Revoked,
                    });
                }
                Ok(match objects.inspect(&function)?.callable() {
                    Some(Callable::Bound(bound)) => FunctionRealmStep::Target(bound.target.clone()),
                    _ => FunctionRealmStep::Known(
                        objects.inspect(&function)?.function_realm().cloned(),
                    ),
                })
            })?;
            match step {
                FunctionRealmStep::Known(realm) => return Ok(realm),
                FunctionRealmStep::Target(target) => function = target,
                FunctionRealmStep::Revoked => {
                    return Err(Self::exception(
                        ExceptionKind::TypeError,
                        span,
                        "proxy has been revoked",
                    ));
                }
            }
        }
    }

    pub(crate) fn is_constructor(&mut self, value: &Value, span: Span) -> Result<bool, Error> {
        if let Value::Object(object) = value {
            self.object_work(span, |objects, _| {
                Ok(objects.inspect(object)?.is_constructor())
            })
        } else {
            Ok(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Limits;
    use crate::function::BoundFunction;
    use crate::object::{Budget, DescriptorKind, PropertyDescriptor};

    #[test]
    fn explicit_super_forwarding_preserves_arguments_and_new_target_on_small_stacks() {
        std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn(|| {
                let mut realm = Realm::default();
                assert_eq!(
                    realm.eval(
                        r#"
                        let prototypeReads = 0;
                        class Base {
                            constructor() {
                                this.argumentsSeen = arguments.length;
                                this.target = new.target;
                            }
                        }
                        let current = Base;
                        for (let i = 0; i < 120; i++) {
                            current = class extends current {
                                constructor() { super(); }
                            };
                        }
                        const target = new Proxy(current, {
                            get(object, key, receiver) {
                                if (key === 'prototype') prototypeReads++;
                                return Reflect.get(object, key, receiver);
                            }
                        });
                        const instance = Reflect.construct(current, [1, 2], target);
                        instance.argumentsSeen === 0 && instance.target === target &&
                            prototypeReads === 1
                        "#,
                    ),
                    Ok(Value::Boolean(true)),
                );
                assert!(matches!(
                    realm.eval(
                        r#"
                        class Cycle extends Base {
                            constructor() { super(); }
                        }
                        Object.setPrototypeOf(Cycle, new Proxy(Cycle, {}));
                        new Cycle();
                        "#,
                    ),
                    Err(Error::Limit { .. }),
                ));
                assert_eq!(
                    realm.eval("new current().argumentsSeen"),
                    Ok(Value::Number(0.0))
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn creation_realm_survives_prototype_changes_and_proxy_bound_forwarding() {
        let mut realm = Realm::default();
        let Value::Object(proxy) = realm
            .eval(
                "function F(){};let gets=0;let bound=F.bind(null);\
                 let pair=Proxy.revocable(bound,{get(){gets++;throw 7;}});\
                 Object.setPrototypeOf(F,null);pair.proxy",
            )
            .unwrap()
        else {
            panic!()
        };
        let expected = realm.execution.scopes[0].clone();
        assert_eq!(
            realm
                .function_realm_environment(&proxy, Span::new(0, 0))
                .unwrap(),
            Some(expected)
        );
        assert_eq!(realm.eval("gets"), Ok(Value::Number(0.0)));
        realm.eval("pair.revoke()").unwrap();
        assert!(matches!(
            realm.function_realm_environment(&proxy, Span::new(0, 0)),
            Err(Error::Exception {
                kind: ExceptionKind::TypeError,
                ..
            })
        ));
        assert_eq!(realm.eval("gets"), Ok(Value::Number(0.0)));
    }

    #[test]
    fn bound_prototype_getters_are_ignored_and_constructor_flags_follow_the_target() {
        let mut realm = Realm::default();
        let Value::Object(bound) = realm
            .eval("function F(){this.x=7;}let B=F.bind(null);B")
            .unwrap()
        else {
            panic!()
        };
        let thrower = realm
            .record
            .intrinsics
            .as_ref()
            .unwrap()
            .throw_type_error
            .clone();
        realm
            .agent
            .objects
            .define(
                &bound,
                "prototype",
                PropertyDescriptor {
                    kind: DescriptorKind::Accessor {
                        get: Some(Some(thrower)),
                        set: Some(None),
                    },
                    enumerable: Some(false),
                    configurable: Some(true),
                },
                &mut Budget::new(1000),
            )
            .unwrap();
        assert!(realm.inspect_object(&bound).unwrap().is_constructor());
        assert_eq!(realm.eval("new B().x"), Ok(Value::Number(7.0)));
        for source in [
            "()=>1",
            "({}).toString",
            "(()=>1).bind(null)",
            "({}).toString.bind(null)",
        ] {
            let Value::Object(object) = realm.eval(source).unwrap() else {
                panic!()
            };
            assert!(realm.inspect_object(&object).unwrap().is_callable());
            assert!(!realm.inspect_object(&object).unwrap().is_constructor());
        }
    }

    #[test]
    fn deep_bound_constructors_forward_and_trace_without_rust_recursion() {
        let mut realm = Realm::new(Limits {
            max_heap_entries: Some(20_000),
            ..Limits::default()
        });
        let Value::Object(mut target) = realm.eval("function F(){this.x=7;}F").unwrap() else {
            panic!()
        };
        for _ in 0..10_000 {
            target = realm
                .agent
                .objects
                .create_bound(
                    BoundFunction {
                        target,
                        this: Value::Null,
                        arguments: Vec::new(),
                    },
                    &mut Budget::new(10),
                )
                .unwrap();
        }
        let value = Value::Object(target);
        let root = realm.root_value(value.clone(), 100).unwrap();
        assert_eq!(
            realm.collect(usize::MAX).unwrap().live,
            crate::test_support::REALM_ENTRIES + 10_002
        );
        let instance = realm.construct(value, Vec::new(), Span::new(0, 0)).unwrap();
        assert_eq!(
            realm.get_property_value(&instance, &JsString::from("x"), Span::new(0, 0)),
            Ok(Value::Number(7.0))
        );
        assert_eq!(realm.agent.call_depth, 0);
        drop(root);
        assert_eq!(
            realm.collect(usize::MAX).unwrap().live,
            crate::test_support::REALM_ENTRIES + 2
        );
    }

    #[test]
    fn constructor_abrupt_completions_restore_scope_strictness_and_depth() {
        let mut realm = Realm::default();
        realm
            .eval("let effect=0;function F(){'use strict';throw 7;}")
            .unwrap();
        assert_eq!(realm.eval("new F"), Err(Error::Thrown(Value::Number(7.0))));
        assert_eq!(realm.agent.call_depth, 0);
        assert_eq!(realm.agent.evaluation_depth, 0);
        assert_eq!(realm.execution.scopes.len(), 1);
        assert!(!realm.execution.code.strict);
        assert_eq!(realm.eval("sloppy=7;sloppy"), Ok(Value::Number(7.0)));
        realm.eval("function G(){new G;}").unwrap();
        assert!(matches!(realm.eval("new G"), Err(Error::Limit { .. })));
        assert_eq!(realm.agent.call_depth, 0);
        assert_eq!(realm.agent.evaluation_depth, 0);
        assert_eq!(realm.execution.scopes.len(), 1);
        assert_eq!(realm.eval("effect"), Ok(Value::Number(0.0)));
    }
}
