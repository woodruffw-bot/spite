//! Arrow closures, shared formal binding initialization, and function name inference.

use super::source_context::SourceCallContext;
use crate::environment::EnvironmentHandle;
use crate::{BindingState, CompletionKind, Error, Realm, Value};
use spite_core::{JsString, Span};
use spite_parser::ast::{
    ArrowBody, Expr, ExprKind, FunctionBody, FunctionSource, Parameter, StatementKind,
};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Clone, Debug)]
pub(crate) struct ScriptFunction {
    pub kind: spite_parser::ast::FunctionKind,
    pub environment: EnvironmentHandle,
    pub module: Option<crate::ObjectHandle>,
    pub parameters: Rc<[Parameter]>,
    pub body: ArrowBody,
    pub source: FunctionSource,
    pub strict: bool,
    pub may_observe_arguments: bool,
}

impl Realm {
    pub(crate) fn arrow_function(
        &mut self,
        kind: spite_parser::ast::FunctionKind,
        parameters: &Rc<[Parameter]>,
        body: &ArrowBody,
        source: &FunctionSource,
        span: Span,
    ) -> Result<Value, Error> {
        self.ensure_object_intrinsics(span)?;
        let intrinsic = self.record.intrinsics.as_ref().expect("initialized");
        let prototype = if kind == spite_parser::ast::FunctionKind::Async {
            intrinsic.async_function.prototype.clone()
        } else {
            intrinsic.function_prototype.clone()
        };
        let arrow = ScriptFunction {
            kind,
            module: self.execution.code.module.clone(),
            environment: self
                .execution
                .scopes
                .last()
                .expect("active environment")
                .clone(),
            parameters: parameters.clone(),
            body: body.clone(),
            source: source.clone(),
            strict: self.execution.code.strict
                || matches!(body, ArrowBody::Block(body) if body.is_strict()),
            may_observe_arguments: false,
        };
        let function =
            self.object_work(span, |objects, _| objects.create_arrow(&prototype, arrow))?;
        self.define_builtin_property(
            &function,
            "length",
            Value::Number(
                parameters
                    .iter()
                    .take_while(|p| p.counts_toward_length())
                    .count() as f64,
            ),
            false,
            span,
        )?;
        self.define_builtin_property(
            &function,
            "name",
            Value::String(JsString::from("")),
            false,
            span,
        )?;
        Ok(Value::Object(function))
    }

    pub(super) fn call_arrow(
        &mut self,
        arrow: ScriptFunction,
        arguments: std::vec::IntoIter<Value>,
        span: Span,
    ) -> Result<super::CallOutcome, Error> {
        self.with_arrow_call(arrow, arguments, span, |realm, body| match &body {
            ArrowBody::Expression(body) => {
                realm.with_tail_calls(|realm| realm.return_expression(body))
            }
            ArrowBody::Block(body) => realm.function_body(body, span),
        })
    }

    pub(super) fn with_arrow_call<T>(
        &mut self,
        arrow: ScriptFunction,
        arguments: std::vec::IntoIter<Value>,
        span: Span,
        evaluate_body: impl FnOnce(&mut Self, ArrowBody) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let (body, caller) = self.enter_arrow_call(arrow, arguments, span)?;
        let result = evaluate_body(self, body);
        self.leave_source_call_context(caller);
        result
    }

    #[inline(never)]
    fn enter_arrow_call(
        &mut self,
        arrow: ScriptFunction,
        mut arguments: std::vec::IntoIter<Value>,
        span: Span,
    ) -> Result<(ArrowBody, SourceCallContext), Error> {
        let bindings = self.pattern_bindings(
            arrow
                .parameters
                .iter()
                .map(|parameter| &parameter.binding().pattern),
            true,
        )?;
        let separate_parameters =
            !arrow.strict && arrow.parameters.iter().any(Parameter::contains_expression);
        let mut bindings = bindings;
        let parameters = if separate_parameters {
            std::mem::take(&mut bindings)
        } else {
            BTreeMap::new()
        };
        let environment = self.object_work(span, |objects, budget| {
            objects.create_environment(Some(arrow.environment), bindings, budget)
        })?;
        let caller = self.enter_source_call_context(environment, arrow.strict, arrow.module);
        let result = (|| {
            if separate_parameters {
                // 10.2.11: defaults' eval vars go outside parameter bindings.
                self.push_scope(parameters, span)?;
            }
            self.initialize_parameters(&arrow.parameters, &mut arguments)?;
            let body = match &arrow.body {
                ArrowBody::Block(body) => Some(body),
                ArrowBody::Expression(_) => None,
            };
            self.instantiate_function_vars(&arrow.parameters, body, span)
        })();
        if let Err(error) = result {
            self.leave_source_call_context(caller);
            return Err(error);
        }
        Ok((arrow.body, caller))
    }

    pub(super) fn initialize_parameters(
        &mut self,
        parameters: &[Parameter],
        arguments: &mut std::vec::IntoIter<Value>,
    ) -> Result<(), Error> {
        let environment = self
            .execution
            .scopes
            .last()
            .expect("parameter environment")
            .clone();
        let mut names = BTreeSet::new();
        let mut duplicates = false;
        // A single plain identifier cannot introduce duplicate bound names.
        if !matches!(parameters, [parameter] if parameter.is_simple()) {
            for (name, _) in parameters
                .iter()
                .flat_map(|parameter| parameter.binding().pattern.bound_names())
            {
                duplicates |= !names.insert(name);
            }
        }
        // 10.2.11: duplicate names only occur in simple, sloppy lists. Their
        // bindings start at undefined and use assignment initialization.
        if duplicates {
            for name in names {
                self.agent
                    .objects
                    .environment_mut(&environment)
                    .expect("parameter environment")
                    .bindings
                    .get_mut(name)
                    .expect("parameter exists")
                    .value = Some(Value::Undefined);
            }
        }
        for parameter in parameters {
            let binding = parameter.binding();
            self.tick(binding.pattern.span)?;
            let value = if matches!(parameter, Parameter::Rest(_)) {
                self.create_array_from_list(arguments.by_ref(), binding.pattern.span)?
            } else {
                arguments.next().unwrap_or(Value::Undefined)
            };
            if duplicates {
                debug_assert!(parameter.is_simple());
                self.assign_pattern(&binding.pattern, value)?;
            } else {
                self.initialize_binding_element(binding, value, &environment)?;
            }
        }
        Ok(())
    }

    pub(super) fn instantiate_function_vars(
        &mut self,
        parameters: &[Parameter],
        body: Option<&FunctionBody>,
        span: Span,
    ) -> Result<(), Error> {
        let parameter_environment = self
            .execution
            .scopes
            .last()
            .expect("parameter environment")
            .clone();
        let separate = parameters.iter().any(Parameter::contains_expression);
        if separate {
            // ECMA-262 10.2.11: pattern expressions cannot see body vars, even
            // through closures created by defaults or computed property keys.
            self.push_scope(BTreeMap::new(), span)?;
        }
        let environment = self
            .execution
            .scopes
            .last()
            .expect("var environment")
            .clone();
        self.execution.code.variable_environment = Some(environment.clone());
        if let Some(body) = body {
            let functions = body.function_declarations();
            let function_names: std::collections::BTreeSet<_> = functions
                .iter()
                .map(|f| f.name.as_ref().expect("named declaration").name.as_str())
                .collect();
            let variables = body.var_declarations();
            let declarations = variables
                .iter()
                .map(|binding| (binding.name, binding.span))
                .chain(functions.iter().map(|function| {
                    let name = function.name.as_ref().expect("named declaration");
                    (name.name.as_str(), name.span)
                }));
            for (name, span) in declarations {
                self.object_work(span, |_, budget| budget.charge(name.len() + 1))?;
                if self
                    .agent
                    .objects
                    .environment(&environment)
                    .expect("active environment")
                    .bindings
                    .contains_key(name)
                {
                    continue;
                }
                let value = if function_names.contains(name) {
                    Value::Undefined
                } else {
                    self.object_work(span, |objects, budget| {
                        let value = objects
                            .environment(&parameter_environment)?
                            .bindings
                            .get(name)
                            .and_then(|binding| binding.value.as_ref());
                        match value {
                            Some(value) => {
                                budget.value(value)?;
                                Ok(value.clone())
                            }
                            None => Ok(Value::Undefined),
                        }
                    })?
                };
                self.agent
                    .objects
                    .environment_mut(&environment)
                    .expect("active environment")
                    .bindings
                    .insert(
                        name.to_owned(),
                        BindingState {
                            value: Some(value),
                            mutable: true,
                            deletable: false,
                            strict: true,
                        },
                    );
            }
            #[cfg(feature = "annex_b")]
            self.instantiate_annex_b_function_aliases(body, parameters, &environment)?;
        }
        Ok(())
    }

    pub(super) fn function_body(
        &mut self,
        body: &FunctionBody,
        span: Span,
    ) -> Result<super::CallOutcome, Error> {
        self.with_tail_calls(|realm| {
            let environment = realm.prepare_function_body(body, span)?;
            let completion = realm.statements(body.statements());
            let mut completion =
                realm.dispose_environment_resources(&environment, completion, span)?;
            match completion.kind {
                CompletionKind::Return => match completion.tail_call.take() {
                    Some(call) => Ok(super::CallOutcome::Tail(call)),
                    None => Ok(super::CallOutcome::Value(
                        completion.value.expect("return has a value"),
                    )),
                },
                CompletionKind::Normal => Ok(super::CallOutcome::Value(Value::Undefined)),
                CompletionKind::Break | CompletionKind::Continue => {
                    unreachable!("validated control target")
                }
            }
        })
    }

    pub(super) fn prepare_function_body(
        &mut self,
        body: &FunctionBody,
        span: Span,
    ) -> Result<EnvironmentHandle, Error> {
        // ECMA-262 10.2.11: strict bodies reuse the var environment. The
        // separate sloppy environment only affects lookup if it has bindings.
        let var_environment = self
            .execution
            .scopes
            .last()
            .expect("var environment")
            .clone();
        if !self.execution.code.strict
            && crate::declaration::needs_lexical_environment(body.statements().iter(), false)
        {
            self.push_scope(BTreeMap::new(), span)?;
        }
        for statement in body.statements() {
            self.tick(statement.span)?;
            if let StatementKind::Lexical { bindings, .. } | StatementKind::Using(bindings) =
                &statement.kind
            {
                for (name, span) in bindings
                    .iter()
                    .flat_map(|binding| binding.pattern.bound_names())
                {
                    self.object_work(span, |_, budget| budget.charge(name.len() + 1))?;
                }
            }
        }
        self.instantiate(body.statements().iter(), false, false)?;
        self.initialize_functions(
            body.function_declarations().into_iter(),
            Some(&var_environment),
        )?;
        Ok(self
            .execution
            .scopes
            .last()
            .expect("function body environment")
            .clone())
    }

    pub(crate) fn named_expression(
        &mut self,
        expression: &Expr,
        name: impl Into<spite_core::PropertyKey>,
    ) -> Result<Value, Error> {
        let name = name.into();
        if super::class::anonymous_class(expression) {
            return self.named_class_expression(expression, name);
        }
        let value = self.expression(expression)?;
        if anonymous_definition(expression) {
            let Value::Object(function) = &value else {
                unreachable!("anonymous function value")
            };
            self.set_function_name(function, name, None, expression.span)?;
        }
        Ok(value)
    }

    pub(crate) fn assignment_expression(
        &mut self,
        target: &Expr,
        expression: &Expr,
    ) -> Result<Value, Error> {
        // IsIdentifierRef is false for parenthesized assignment targets (8.4.4).
        if let ExprKind::Identifier(name) = &target.kind {
            self.named_expression(expression, JsString::from(name.as_str()))
        } else {
            self.expression(expression)
        }
    }
}

fn anonymous_definition(expression: &Expr) -> bool {
    match &expression.kind {
        ExprKind::Arrow { .. } => true,
        ExprKind::Function(function) => function.name.is_none(),
        ExprKind::Parenthesized(inner) => anonymous_definition(inner),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ExceptionKind;
    use crate::object::{Budget, DescriptorKind, PropertyDescriptor};

    #[test]
    fn user_getters_and_setters_execute_in_order_and_apply_snapshots_length_once() {
        let mut realm = Realm::default();
        realm
            .eval(
                r#"
                    let log = '';
                    let list = { length: 2 };
                    let get0 = () => ((log += '0'), (list.length = 0), 1);
                    let get1 = () => ((log += '1'), 2);
                    let setter = x => ((log += x), 999);
                    let target = (a, b) => ((log += 't'), a + b);
                "#,
            )
            .unwrap();
        let Value::Object(list) = realm.eval("list").unwrap() else {
            panic!("object")
        };
        for (name, get_name) in [("0", "get0"), ("1", "get1")] {
            let Value::Object(get) = realm.eval(get_name).unwrap() else {
                panic!("getter")
            };
            let Value::Object(set) = realm.eval("setter").unwrap() else {
                panic!("setter")
            };
            realm
                .agent
                .objects
                .define(
                    &list,
                    JsString::from(name),
                    PropertyDescriptor {
                        kind: DescriptorKind::Accessor {
                            get: Some(Some(get)),
                            set: Some(Some(set)),
                        },
                        configurable: Some(true),
                        enumerable: Some(true),
                    },
                    &mut Budget::new(1000),
                )
                .unwrap();
        }
        assert_eq!(
            realm.eval("target.apply(null,list)"),
            Ok(Value::Number(3.0))
        );
        assert_eq!(realm.eval("log"), Ok(Value::String(JsString::from("01t"))));
        assert_eq!(
            realm.eval("list[0]='s'"),
            Ok(Value::String(JsString::from("s")))
        );
        assert_eq!(realm.eval("log"), Ok(Value::String(JsString::from("01ts"))));
        let Value::Object(thrower) = realm.eval("()=>missing").unwrap() else {
            panic!("getter")
        };
        realm
            .agent
            .objects
            .define(
                &list,
                JsString::from("0"),
                PropertyDescriptor {
                    kind: DescriptorKind::Accessor {
                        get: Some(Some(thrower)),
                        set: None,
                    },
                    ..Default::default()
                },
                &mut Budget::new(1000),
            )
            .unwrap();
        assert!(matches!(
            realm.eval("log=''; list.length=2; target.apply(null,list)"),
            Err(Error::Exception {
                kind: ExceptionKind::ReferenceError,
                ..
            })
        ));
        assert_eq!(realm.eval("log"), Ok(Value::String(JsString::from(""))));
        assert_eq!(realm.agent.call_depth, 0);
        assert_eq!(realm.agent.evaluation_depth, 0);
        assert_eq!(realm.execution.scopes.len(), 1);
    }
}
