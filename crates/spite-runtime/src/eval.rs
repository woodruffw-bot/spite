//! PerformEval and EvalDeclarationInstantiation (19.2.1.1–3).

use crate::environment::{EnvironmentHandle, ThisBinding};
use crate::execution_context::ExecutionContext;
use crate::{BindingState, CompletionKind, Error, ExceptionKind, Realm, Reference, Value};
use spite_core::{DiagnosticKind, JsString, Span};
use spite_parser::EvalContext;
use spite_parser::ast::Script;
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EvalMode {
    Direct,
    Indirect,
}

impl Realm {
    pub(super) fn perform_eval(
        &mut self,
        value: Value,
        mode: EvalMode,
        span: Span,
    ) -> Result<Value, Error> {
        // Non-String values precede compilation, quotas, and context creation.
        let Value::String(source) = value else {
            return Ok(value);
        };
        // Indirect calls already pass through call(); direct eval bypasses it.
        // Both forms must share the native-stack guard and caller's work budget.
        let direct = mode == EvalMode::Direct;
        if direct {
            self.enter_call(span)?;
        }
        let result = self.eval_string(&source, mode, span);
        if direct {
            self.agent.call_depth -= 1;
        }
        result
    }

    fn eval_string(
        &mut self,
        source: &JsString,
        mode: EvalMode,
        span: Span,
    ) -> Result<Value, Error> {
        let bytes = char::decode_utf16(source.code_units().iter().copied())
            .try_fold(0usize, |n, point| {
                n.checked_add(point.map_or(3, char::len_utf8))
            })
            .ok_or_else(|| Error::Limit {
                span,
                message: "eval source capacity exceeded".into(),
            })?;
        if self
            .agent
            .limits
            .max_source_bytes
            .is_some_and(|limit| bytes > limit)
        {
            return Err(Error::Limit {
                span,
                message: "eval source size limit exceeded".into(),
            });
        }
        self.object_work(span, |_, budget| budget.charge(bytes))?;
        let direct = mode == EvalMode::Direct;
        let mut context = EvalContext::default();
        if direct {
            let strict = self.execution.code.strict;
            context.strict = strict;
            // GetThisEnvironment skips declarative/with/arrow environments.
            let mut next = self.execution.scopes.last().cloned();
            while let Some(environment) = next {
                let (caller, outer) = self.object_work(span, |objects, budget| {
                    budget.charge(1)?;
                    let record = objects.environment(&environment)?;
                    let caller = record.this.as_ref().map(|binding| EvalContext {
                        strict,
                        in_function: !matches!(binding, ThisBinding::Module(_)),
                        in_method: record.home_object.is_some(),
                        in_derived_constructor: record.derived_constructor.is_some(),
                        in_class_field_initializer: record.class_field_initializer,
                    });
                    Ok((caller, record.outer.clone()))
                })?;
                if let Some(caller) = caller {
                    context = caller;
                    break;
                }
                next = outer;
            }
        }
        let private_names = if direct {
            self.eval_private_names(span)?
        } else {
            BTreeSet::new()
        };
        let script =
            spite_parser::parse_eval_utf16_with_private_names(source, context, &private_names)
                .map_err(|diagnostic| match diagnostic.kind {
                    DiagnosticKind::Syntax => {
                        Self::exception(ExceptionKind::SyntaxError, span, diagnostic.message)
                    }
                    DiagnosticKind::Unsupported => Self::unsupported(span, diagnostic.message),
                    DiagnosticKind::Limit => Error::Limit {
                        span,
                        message: diagnostic.message,
                    },
                })?;
        if script.statements().is_empty() {
            return Ok(Value::Undefined);
        }
        let global = self
            .execution
            .scopes
            .first()
            .expect("global environment")
            .clone();
        let outer = if direct {
            self.execution
                .scopes
                .last()
                .expect("caller lexical environment")
                .clone()
        } else {
            global.clone()
        };
        let lexical = self.object_work(span, |objects, budget| {
            objects.create_environment(Some(outer), Default::default(), budget)
        })?;
        let variable = if script.is_strict() {
            lexical.clone()
        } else if direct {
            self.execution
                .code
                .variable_environment
                .as_ref()
                .expect("caller variable environment")
                .clone()
        } else {
            global.clone()
        };
        // The lexical chain retains the direct caller; indirect eval starts from
        // GlobalEnv. Restore all caller state after language and host failures.
        let context = ExecutionContext::new(
            vec![global, lexical],
            Some(variable.clone()),
            script.is_strict(),
            self.execution.code.module.clone(),
        );
        self.with_execution_context(context, |realm| {
            realm.instantiate_eval(&script, &variable)?;
            let completion = realm.statements(script.statements())?;
            debug_assert_eq!(completion.kind, CompletionKind::Normal);
            Ok(completion.value.unwrap_or(Value::Undefined))
        })
    }

    fn instantiate_eval(
        &mut self,
        script: &Script,
        variable: &EnvironmentHandle,
    ) -> Result<(), Error> {
        // Last declarations win; instantiate only their function objects.
        let mut seen = BTreeSet::new();
        let mut functions = Vec::new();
        for function in script.function_declarations().into_iter().rev() {
            let name = function.name.as_ref().expect("named declaration");
            if seen.insert(name.name.as_str()) {
                functions.push(function);
            }
        }
        functions.reverse();
        let variables = script.var_declarations();
        let global = self.execution.scopes.first().expect("global environment") == variable;
        let names: Vec<_> = variables
            .iter()
            .map(|binding| (binding.name, binding.span))
            .chain(functions.iter().map(|function| {
                let name = function.name.as_ref().expect("named declaration");
                (name.name.as_str(), name.span)
            }))
            .collect();
        if !self.execution.code.strict {
            if global {
                self.check_eval_conflicts(variable, &names)?;
            }
            // Skip object environments without invoking property hooks. B.3.4
            // also lets eval hoist var declarations across catch parameter records.
            let mut environment = self
                .execution
                .scopes
                .last()
                .expect("eval lexical environment")
                .clone();
            while &environment != variable {
                let (check_bindings, outer) =
                    self.object_work(script.statements()[0].span, |objects, budget| {
                        budget.charge(1)?;
                        let record = objects.environment(&environment)?;
                        Ok((record.checks_eval_var_conflicts(), record.outer.clone()))
                    })?;
                if check_bindings {
                    self.check_eval_conflicts(&environment, &names)?;
                }
                environment = outer.expect("variable environment is an ancestor");
            }
        }
        if global {
            // Complete every global check before creating any binding.
            for &(name, range) in &names {
                if self.record.unsupported_host_globals.contains(name)
                    && self.global_own(name, range)?.is_none()
                    && !seen.contains(name)
                {
                    return Err(Self::unsupported(
                        range,
                        format!("{name} is not implemented"),
                    ));
                }
            }
            for function in &functions {
                let name = function.name.as_ref().expect("named declaration");
                if !self.can_declare_global_function(&name.name, name.span)? {
                    return Err(Self::exception(
                        ExceptionKind::TypeError,
                        name.span,
                        "cannot declare eval function over restricted global",
                    ));
                }
            }
            for binding in &variables {
                if !seen.contains(binding.name)
                    && !self.can_declare_global_var(binding.name, binding.span)?
                {
                    return Err(Self::exception(
                        ExceptionKind::TypeError,
                        binding.span,
                        "cannot declare eval var on non-extensible global object",
                    ));
                }
            }
        }
        #[cfg(feature = "annex_b")]
        self.instantiate_annex_b_script_aliases(script, &seen, &variables, Some(variable))?;
        self.instantiate(script.statements().iter(), false, false)?;
        for function in functions {
            let name = function.name.as_ref().expect("named declaration");
            let value = self.ordinary_function(function, false, name.span)?;
            if global {
                self.create_global_function_binding(&name.name, value, true, name.span)?;
            } else {
                let exists = self
                    .agent
                    .objects
                    .environment(variable)
                    .expect("eval variable environment")
                    .bindings
                    .contains_key(&name.name);
                if exists {
                    self.put(
                        Reference::Lexical(variable.clone(), name.name.as_str().into()),
                        value,
                        name.span,
                    )?;
                } else {
                    self.agent
                        .objects
                        .environment_mut(variable)
                        .expect("eval variable environment")
                        .bindings
                        .insert(
                            name.name.clone(),
                            BindingState {
                                value: Some(value),
                                mutable: true,
                                deletable: true,
                                strict: false,
                            },
                        );
                }
            }
        }
        for binding in variables {
            if seen.contains(binding.name) {
                continue;
            }
            if global {
                self.create_global_var_binding(binding.name, true, binding.span)?;
            } else {
                let bindings = &mut self
                    .agent
                    .objects
                    .environment_mut(variable)
                    .expect("eval variable environment")
                    .bindings;
                if !bindings.contains_key(binding.name) {
                    bindings.insert(
                        binding.name.to_owned(),
                        BindingState {
                            value: Some(Value::Undefined),
                            mutable: true,
                            deletable: true,
                            strict: false,
                        },
                    );
                }
            }
        }
        Ok(())
    }

    fn check_eval_conflicts(
        &mut self,
        environment: &EnvironmentHandle,
        names: &[(&str, Span)],
    ) -> Result<(), Error> {
        for &(name, span) in names {
            self.tick(span)?;
            if self
                .agent
                .objects
                .environment(environment)
                .expect("eval environment")
                .bindings
                .contains_key(name)
            {
                return Err(Self::exception(
                    ExceptionKind::SyntaxError,
                    span,
                    "eval var declaration conflicts with lexical binding",
                ));
            }
        }
        Ok(())
    }
}
