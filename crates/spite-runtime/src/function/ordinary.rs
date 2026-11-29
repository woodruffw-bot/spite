//! Ordinary function allocation, prototype properties, and declaration instantiation.

use super::ScriptFunction;
use crate::environment::EnvironmentHandle;
use crate::object::DataDescriptor;
use crate::{BindingState, Error, ObjectHandle, Realm, Value};
use spite_core::{JsString, Span};
use spite_parser::ast::{
    ArrowBody, BindingPattern, BindingPatternKind, Function, FunctionBody, FunctionSource,
    Parameter,
};
use std::collections::{BTreeMap, BTreeSet};

/// Inputs consumed by ordinary and method call setup before body execution.
pub(super) struct OrdinaryInvocation {
    pub code: ScriptFunction,
    pub callee: ObjectHandle,
    pub this: Value,
    pub context: crate::environment::FunctionContext,
    pub arguments: std::vec::IntoIter<Value>,
}

struct OrdinaryCallContext {
    caller_depth: usize,
    caller_module: Option<ObjectHandle>,
    caller_strict: bool,
    caller_variable: Option<EnvironmentHandle>,
    constructor_environment: Option<EnvironmentHandle>,
}

impl Realm {
    pub(super) fn source_may_observe_arguments(&self, source: &FunctionSource) -> bool {
        // An escaped identifier may hide its decoded spelling. Keep the
        // conservative path for escapes, direct eval, and lossless UTF-16.
        self.limits.max_steps.is_some()
            || source.as_str().is_none_or(|source| {
                source.contains('\\') || source.contains("arguments") || source.contains("eval")
            })
    }

    pub(super) fn call_ordinary(
        &mut self,
        code: ScriptFunction,
        callee: ObjectHandle,
        this: Value,
        context: crate::environment::FunctionContext,
        arguments: std::vec::IntoIter<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        let outcome = self.call_ordinary_outcome(code, callee, this, context, arguments, span)?;
        self.finish_call_outcome(outcome)
    }

    pub(super) fn call_ordinary_outcome(
        &mut self,
        code: ScriptFunction,
        callee: ObjectHandle,
        this: Value,
        context: crate::environment::FunctionContext,
        arguments: std::vec::IntoIter<Value>,
        span: Span,
    ) -> Result<super::CallOutcome, Error> {
        let invocation = OrdinaryInvocation {
            code,
            callee,
            this,
            context,
            arguments,
        };
        let (outcome, constructor_environment) =
            self.with_ordinary_call(invocation, span, |realm, body| {
                realm.function_body(body, span)
            })?;
        // Constructors use construct_source so their Realm is restored before
        // tail dispatch and derived-return validation (10.2.2, 15.10).
        debug_assert!(constructor_environment.is_none());
        Ok(outcome)
    }

    // Keep parameter/var instantiation and caller restoration shared by body
    // evaluators. The driver runs with the callee's context still installed.
    pub(super) fn with_ordinary_call<T>(
        &mut self,
        invocation: OrdinaryInvocation,
        span: Span,
        evaluate_body: impl FnOnce(&mut Self, &FunctionBody) -> Result<T, Error>,
    ) -> Result<(T, Option<EnvironmentHandle>), Error> {
        let (body, context) = self.enter_ordinary_call(invocation, span)?;
        let result = evaluate_body(self, &body);
        let constructor_environment = self.leave_ordinary_call(context);
        result.map(|value| (value, constructor_environment))
    }

    // Declaration instantiation's native storage is gone before evaluating a
    // recursively called body. Only its lexical context remains active.
    #[inline(never)]
    fn enter_ordinary_call(
        &mut self,
        invocation: OrdinaryInvocation,
        span: Span,
    ) -> Result<(FunctionBody, OrdinaryCallContext), Error> {
        let OrdinaryInvocation {
            code,
            callee,
            this,
            context,
            mut arguments,
        } = invocation;
        let derived = context.derived_constructor.is_some();
        let this = if code.strict {
            this
        } else {
            match this {
                Value::Undefined | Value::Null => Value::Object(self.global_object()),
                Value::Object(_) => this,
                _ => self.box_primitive(this, span)?,
            }
        };
        let ArrowBody::Block(body) = code.body else {
            unreachable!("ordinary functions have block bodies")
        };
        let non_simple = code
            .parameters
            .iter()
            .any(|parameter| !parameter.is_simple());
        let has_parameter_expressions = code.parameters.iter().any(Parameter::contains_expression);
        let binds_arguments = |pattern: &BindingPattern| match &pattern.kind {
            BindingPatternKind::Identifier(name) => name == "arguments",
            _ => pattern
                .bound_names()
                .into_iter()
                .any(|(name, _)| name == "arguments"),
        };
        // 10.2.11: body lexical/function names suppress arguments when parameters
        // have no expressions; a parameter named arguments always suppresses it.
        // When the source cannot reference the implicit binding, its creation
        // has no observable effect. Direct eval can still observe the binding.
        let arguments_needed = code.may_observe_arguments
            && !code
                .parameters
                .iter()
                .any(|parameter| binds_arguments(&parameter.binding().pattern))
            && (has_parameter_expressions
                || !body
                    .statements()
                    .iter()
                    .any(|statement| match &statement.kind {
                        spite_parser::ast::StatementKind::Function(function) => function
                            .name
                            .as_ref()
                            .is_some_and(|name| name.name == "arguments"),
                        spite_parser::ast::StatementKind::Lexical { bindings, .. }
                        | spite_parser::ast::StatementKind::Using(bindings) => bindings
                            .iter()
                            .any(|binding| binds_arguments(&binding.pattern)),
                        _ => false,
                    }));
        let mut bindings = self.pattern_bindings(
            code.parameters
                .iter()
                .map(|parameter| &parameter.binding().pattern),
            true,
        )?;
        if arguments_needed {
            bindings.insert(
                "arguments".into(),
                BindingState {
                    value: None,
                    mutable: !code.strict,
                    deletable: false,
                    strict: code.strict,
                },
            );
        }
        // Sloppy parameter expressions get their own environment outside body vars.
        let separate_parameters = has_parameter_expressions && !code.strict;
        let parameters = if separate_parameters {
            std::mem::take(&mut bindings)
        } else {
            BTreeMap::new()
        };
        let environment = self.object_work(span, |objects, budget| {
            objects.create_function_environment(code.environment, bindings, this, context, budget)
        })?;
        let call = OrdinaryCallContext {
            caller_depth: self.scopes.len(),
            caller_module: std::mem::replace(&mut self.active_module, code.module),
            caller_strict: self.strict,
            caller_variable: self.variable_environment.replace(environment.clone()),
            constructor_environment: derived.then(|| environment.clone()),
        };
        self.scopes.push(environment);
        self.strict = code.strict;
        let result = (|| {
            if separate_parameters {
                self.push_scope(parameters, span)?;
            }
            let environment = self.scopes.last().expect("parameter environment").clone();
            if arguments_needed {
                let value = if code.strict || non_simple {
                    self.unmapped_arguments(arguments.as_slice(), span)?
                } else {
                    self.mapped_arguments(
                        &code.parameters,
                        arguments.as_slice(),
                        callee,
                        environment.clone(),
                        span,
                    )?
                };
                self.objects
                    .environment_mut(&environment)
                    .expect("parameter environment")
                    .bindings
                    .get_mut("arguments")
                    .expect("arguments binding")
                    .value = Some(value);
            }
            self.initialize_parameters(&code.parameters, &mut arguments)?;
            self.instantiate_function_vars(&code.parameters, Some(&body), span)
        })();
        if let Err(error) = result {
            self.leave_ordinary_call(call);
            return Err(error);
        }
        Ok((body, call))
    }

    fn leave_ordinary_call(&mut self, call: OrdinaryCallContext) -> Option<EnvironmentHandle> {
        self.active_module = call.caller_module;
        self.strict = call.caller_strict;
        self.variable_environment = call.caller_variable;
        self.scopes.truncate(call.caller_depth);
        call.constructor_environment
    }

    pub(crate) fn this_value(&mut self, span: Span) -> Result<Value, Error> {
        let mut next = self.scopes.last().cloned();
        while let Some(environment) = next {
            let (function, outer) = self.object_work(span, |objects, _| {
                let environment = objects.environment(&environment)?;
                Ok((environment.this.is_some(), environment.outer.clone()))
            })?;
            if function {
                return self.function_this_binding(&environment, span);
            }
            next = outer;
        }
        Ok(Value::Object(self.global_object()))
    }

    pub(crate) fn function_this_binding(
        &mut self,
        environment: &EnvironmentHandle,
        span: Span,
    ) -> Result<Value, Error> {
        let value = self.object_work(span, |objects, budget| {
            match objects
                .environment(environment)?
                .this
                .as_ref()
                .expect("function this binding")
            {
                crate::environment::ThisBinding::Initialized(value) => {
                    budget.value(value)?;
                    Ok(Some(value.clone()))
                }
                crate::environment::ThisBinding::Uninitialized => Ok(None),
                crate::environment::ThisBinding::Module(_) => Ok(Some(Value::Undefined)),
            }
        })?;
        value.ok_or_else(|| {
            Self::exception(
                crate::ExceptionKind::ReferenceError,
                span,
                "derived constructor this is uninitialized",
            )
        })
    }

    pub(crate) fn new_target_value(&mut self, span: Span) -> Result<Value, Error> {
        let mut next = self.scopes.last().cloned();
        while let Some(environment) = next {
            let (function, target, outer) = self.object_work(span, |objects, _| {
                let environment = objects.environment(&environment)?;
                Ok((
                    environment.this.is_some(),
                    environment.new_target.clone(),
                    environment.outer.clone(),
                ))
            })?;
            if function {
                return Ok(target.map_or(Value::Undefined, Value::Object));
            }
            next = outer;
        }
        unreachable!("new.target is validated inside a non-arrow function")
    }

    pub(crate) fn ordinary_function(
        &mut self,
        syntax: &Function,
        expression: bool,
        span: Span,
    ) -> Result<Value, Error> {
        self.ensure_object_intrinsics(span)?;
        let intrinsics = self.record.intrinsics.as_ref().expect("initialized");
        let function_prototype = match syntax.kind {
            spite_parser::ast::FunctionKind::AsyncGenerator => {
                intrinsics.async_generator.function_prototype.clone()
            }
            spite_parser::ast::FunctionKind::Async => intrinsics.async_function.prototype.clone(),
            spite_parser::ast::FunctionKind::Generator => {
                intrinsics.generator.function_prototype.clone()
            }
            spite_parser::ast::FunctionKind::Ordinary => intrinsics.function_prototype.clone(),
        };
        let mut environment = self.scopes.last().expect("active environment").clone();
        // 15.2.5: a named expression captures a private immutable self binding.
        let local_name = syntax.name.as_ref().filter(|_| expression);
        if let Some(name) = local_name {
            self.object_work(name.span, |_, budget| budget.charge(name.name.len() + 1))?;
            let bindings = BTreeMap::from([(
                name.name.clone(),
                BindingState {
                    value: None,
                    mutable: false,
                    deletable: false,
                    strict: false,
                },
            )]);
            environment = self.object_work(span, |objects, budget| {
                objects.create_environment(Some(environment), bindings, budget)
            })?;
        }
        let value = self.allocate_ordinary_function(
            syntax,
            environment.clone(),
            &function_prototype,
            self.strict || syntax.body.is_strict(),
            span,
        )?;
        if let Some(name) = local_name {
            self.objects
                .environment_mut(&environment)
                .expect("function name environment")
                .bindings
                .get_mut(&name.name)
                .expect("local name exists")
                .value = Some(value.clone());
        }
        Ok(value)
    }

    // OrdinaryFunctionCreate / MakeConstructor with an explicit environment,
    // strictness, and [[Prototype]]; dynamic functions capture only GlobalEnv.
    pub(super) fn allocate_ordinary_function(
        &mut self,
        syntax: &Function,
        environment: EnvironmentHandle,
        prototype: &ObjectHandle,
        strict: bool,
        span: Span,
    ) -> Result<Value, Error> {
        let object_prototype = self
            .record
            .intrinsics
            .as_ref()
            .expect("initialized")
            .object_prototype
            .clone();
        let code = ScriptFunction {
            kind: syntax.kind,
            module: self.active_module.clone(),
            environment,
            parameters: syntax.parameters.clone(),
            body: ArrowBody::Block(syntax.body.clone()),
            source: syntax.source.clone(),
            strict,
            may_observe_arguments: self.source_may_observe_arguments(&syntax.source),
        };
        let function = self.object_work(span, |objects, _| {
            objects.create_ordinary_function(prototype, code)
        })?;
        let length = syntax
            .parameters
            .iter()
            .take_while(|parameter| parameter.counts_toward_length())
            .count();
        self.define_builtin_property(
            &function,
            "length",
            Value::Number(length as f64),
            false,
            span,
        )?;
        let name = syntax.name.as_ref().map_or("", |name| name.name.as_str());
        self.object_work(span, |_, budget| budget.charge(name.len() + 1))?;
        let name = Value::String(JsString::from(name));
        self.check_string(&name, span)?;
        self.define_builtin_property(&function, "name", name, false, span)?;
        if syntax.kind == spite_parser::ast::FunctionKind::Async {
            return Ok(Value::Object(function));
        }
        if matches!(
            syntax.kind,
            spite_parser::ast::FunctionKind::Generator
                | spite_parser::ast::FunctionKind::AsyncGenerator
        ) {
            self.define_generator_function_prototype(&function, syntax.kind, span)?;
            return Ok(Value::Object(function));
        }
        // 10.2.5 MakeConstructor: every ordinary function owns its prototype;
        // the prototype's constructor points back to the same function object.
        let prototype =
            self.object_work(span, |objects, _| objects.create(Some(&object_prototype)))?;
        self.define_builtin_property(
            &prototype,
            "constructor",
            Value::Object(function.clone()),
            true,
            span,
        )?;
        self.object_work(span, |objects, budget| {
            objects.define(
                &function,
                JsString::from("prototype"),
                DataDescriptor {
                    value: Some(Value::Object(prototype)),
                    writable: Some(true),
                    enumerable: Some(false),
                    configurable: Some(false),
                },
                budget,
            )
        })?;
        Ok(Value::Object(function))
    }

    pub(crate) fn initialize_functions<'a>(
        &mut self,
        functions: impl DoubleEndedIterator<Item = &'a Function>,
        target: Option<&EnvironmentHandle>,
    ) -> Result<(), Error> {
        // 10.2.11 / 16.1.7: use only the last declaration of each name, retaining
        // source order among the selected declarations.
        let mut names = BTreeSet::new();
        let mut selected = Vec::new();
        for function in functions.rev() {
            let name = function.name.as_ref().expect("named declaration");
            self.tick(name.span)?;
            if names.insert(name.name.as_str()) {
                selected.push(function);
            }
        }
        for function in selected.into_iter().rev() {
            let name = function.name.as_ref().expect("named declaration");
            let value = self.ordinary_function(function, false, name.span)?;
            if let Some(target) = target {
                self.objects
                    .environment_mut(target)
                    .expect("declaration environment")
                    .bindings
                    .get_mut(&name.name)
                    .expect("function binding exists")
                    .value = Some(value);
            } else {
                self.create_global_function(&name.name, value, name.span)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::function::Callable;
    use crate::{ExceptionKind, Reference};

    #[test]
    fn named_expression_self_binding_ignores_sloppy_writes_but_rejects_strict_writes() {
        let mut realm = Realm::default();
        let value = realm.eval("(function local(){})").unwrap();
        let Value::Object(handle) = &value else {
            panic!()
        };
        let Some(Callable::Ordinary(code)) = realm.inspect_object(handle).unwrap().callable()
        else {
            panic!()
        };
        let environment = code.environment.clone();
        let span = Span::new(0, 0);
        realm
            .put(
                Reference::Lexical(environment.clone(), "local".into()),
                Value::Number(1.0),
                span,
            )
            .unwrap();
        assert_eq!(
            realm.get(
                &mut Reference::Lexical(environment.clone(), "local".into()),
                span
            ),
            Ok(value.clone())
        );
        realm.strict = true;
        assert!(matches!(
            realm.put(
                Reference::Lexical(environment.clone(), "local".into()),
                Value::Number(1.0),
                span
            ),
            Err(Error::Exception {
                kind: ExceptionKind::TypeError,
                ..
            })
        ));
        assert_eq!(
            realm.get(&mut Reference::Lexical(environment, "local".into()), span),
            Ok(value)
        );
    }

    #[test]
    fn ordinary_function_metadata_captures_lexical_environment_and_strictness() {
        let mut realm = Realm::default();
        let Value::Object(handle) = realm
            .eval(
                r#"
                    (() => {
                        'use strict';
                        let captured = {
                            value: 7
                        };

                        function f() {
                            return captured;
                        }
                        return f;
                    })()
                "#,
            )
            .unwrap()
        else {
            panic!()
        };
        let Some(Callable::Ordinary(code)) = realm.inspect_object(&handle).unwrap().callable()
        else {
            panic!()
        };
        assert!(code.strict);
        let scope = realm.objects.environment(&code.environment).unwrap();
        assert!(matches!(
            scope.bindings["captured"].value,
            Some(Value::Object(_))
        ));
        assert_eq!(
            scope.bindings["f"].value,
            Some(Value::Object(handle.clone()))
        );
        assert_eq!(realm.scopes.len(), 1);
        assert_eq!(realm.call_depth, 0);
        assert_eq!(realm.evaluation_depth, 0);
    }
}
