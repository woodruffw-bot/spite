//! Declaration instantiation and evaluation for Annex B.3.2.

use crate::environment::{BindingState, EnvironmentHandle};
use crate::{Error, Realm, Reference, Value};
use spite_core::{JsString, Span};
use spite_parser::ast::{BoundName, Function, FunctionBody, Parameter, Script};
use std::collections::BTreeSet;
use std::rc::Rc;

#[derive(Clone, Debug, Default)]
pub(crate) struct BlockFunctionAliases(Option<Rc<BTreeSet<usize>>>);

impl BlockFunctionAliases {
    fn new(sites: BTreeSet<usize>) -> Self {
        Self((!sites.is_empty()).then(|| Rc::new(sites)))
    }

    fn contains(&self, span: Span) -> bool {
        self.0
            .as_ref()
            .is_some_and(|sites| sites.contains(&span.start))
    }
}

impl Realm {
    pub(crate) fn instantiate_annex_b_script_aliases(
        &mut self,
        script: &Script,
        function_names: &BTreeSet<&str>,
        var_names: &[BoundName<'_>],
        eval_variable: Option<&EnvironmentHandle>,
    ) -> Result<(), Error> {
        if script.is_strict() {
            return Ok(());
        }
        let candidates = script.annex_b_function_aliases();
        if candidates.is_empty() {
            return Ok(());
        }
        let global = self
            .execution
            .scopes
            .first()
            .expect("global environment")
            .clone();
        let variable = eval_variable.unwrap_or(&global);
        let mut created: BTreeSet<_> = function_names
            .iter()
            .copied()
            .chain(var_names.iter().map(|binding| binding.name))
            .collect();
        let mut sites = BTreeSet::new();
        for BoundName { name, span } in candidates {
            self.tick(span)?;
            if eval_variable.is_some() && self.annex_b_eval_alias_conflicts(variable, name, span)? {
                continue;
            }
            if variable == &global
                && (self
                    .agent
                    .objects
                    .environment(&global)
                    .expect("global environment")
                    .bindings
                    .contains_key(name)
                    || !self.can_declare_global_var(name, span)?)
            {
                continue;
            }
            if created.insert(name) {
                if variable == &global {
                    self.create_global_var_binding(name, eval_variable.is_some(), span)?;
                } else {
                    self.declare_annex_b_alias(variable, name, true, span)?;
                }
            }
            sites.insert(span.start);
        }
        self.execution.code.block_function_aliases = BlockFunctionAliases::new(sites);
        Ok(())
    }

    fn annex_b_eval_alias_conflicts(
        &mut self,
        variable: &EnvironmentHandle,
        name: &str,
        span: Span,
    ) -> Result<bool, Error> {
        let mut environment = self
            .execution
            .scopes
            .last()
            .expect("eval environment")
            .clone();
        while &environment != variable {
            let (conflict, outer) = self.object_work(span, |objects, budget| {
                budget.charge(1)?;
                let record = objects.environment(&environment)?;
                Ok((
                    record.checks_eval_var_conflicts() && record.bindings.contains_key(name),
                    record.outer.clone(),
                ))
            })?;
            if conflict {
                return Ok(true);
            }
            environment = outer.expect("variable environment is an ancestor");
        }
        Ok(false)
    }

    pub(crate) fn instantiate_annex_b_function_aliases(
        &mut self,
        body: &FunctionBody,
        parameters: &[Parameter],
        environment: &EnvironmentHandle,
    ) -> Result<(), Error> {
        if self.execution.code.strict {
            return Ok(());
        }
        let candidates = body.annex_b_function_aliases();
        if candidates.is_empty() {
            return Ok(());
        }
        let parameters: BTreeSet<_> = parameters
            .iter()
            .flat_map(|parameter| parameter.binding().pattern.bound_names())
            .map(|(name, _)| name)
            .collect();
        let mut sites = BTreeSet::new();
        for BoundName { name, span } in candidates {
            self.tick(span)?;
            if parameters.contains(name) {
                continue;
            }
            // Edition 17 distinguishes formal parameter names from the
            // optional arguments binding. The latter skips predeclaration.
            if name != "arguments" {
                self.declare_annex_b_alias(environment, name, false, span)?;
            }
            sites.insert(span.start);
        }
        self.execution.code.block_function_aliases = BlockFunctionAliases::new(sites);
        Ok(())
    }

    fn declare_annex_b_alias(
        &mut self,
        environment: &EnvironmentHandle,
        name: &str,
        deletable: bool,
        span: Span,
    ) -> Result<(), Error> {
        self.object_work(span, |objects, budget| {
            budget.charge(name.len() + 1)?;
            let bindings = &mut objects.environment_mut(environment)?.bindings;
            if !bindings.contains_key(name) {
                bindings.insert(
                    name.to_owned(),
                    BindingState {
                        value: Some(Value::Undefined),
                        mutable: true,
                        deletable,
                        strict: true,
                    },
                );
            }
            Ok(())
        })
    }

    pub(crate) fn evaluate_annex_b_function_alias(
        &mut self,
        function: &Function,
    ) -> Result<(), Error> {
        let Some(name) = &function.name else {
            return Ok(());
        };
        if !self
            .execution
            .code
            .block_function_aliases
            .contains(name.span)
        {
            return Ok(());
        }
        let block = self
            .execution
            .scopes
            .last()
            .expect("block environment")
            .clone();
        let mut source = Reference::Lexical(block, name.name.as_str().into());
        let value = self.get(&mut source, name.span)?;
        let variable = self
            .execution
            .code
            .variable_environment
            .as_ref()
            .expect("variable environment");
        let target = if Some(variable) == self.execution.scopes.first() {
            Reference::Global {
                name: name.name.as_str().into(),
                key: JsString::from(name.name.as_str()),
            }
        } else {
            Reference::Lexical(variable.clone(), name.name.as_str().into())
        };
        self.put(target, value, name.span)
    }
}
