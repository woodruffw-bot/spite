//! Caller restoration for source calls and resumed execution.

use crate::environment::EnvironmentHandle;
use crate::object::source_context::SourceExecutionContext;
use crate::{Error, ObjectHandle, Realm};
use spite_core::Span;

pub(super) struct SourceCallContext {
    scope_depth: usize,
    variable_environment: Option<EnvironmentHandle>,
    #[cfg(feature = "annex_b")]
    block_function_aliases: crate::annex_b::BlockFunctionAliases,
    strict: bool,
    module: Option<ObjectHandle>,
}

impl Realm {
    pub(super) fn enter_source_call_context(
        &mut self,
        environment: EnvironmentHandle,
        strict: bool,
        module: Option<ObjectHandle>,
    ) -> SourceCallContext {
        let caller = SourceCallContext {
            scope_depth: self.scopes.len(),
            variable_environment: self.variable_environment.replace(environment.clone()),
            #[cfg(feature = "annex_b")]
            block_function_aliases: std::mem::take(&mut self.block_function_aliases),
            strict: std::mem::replace(&mut self.strict, strict),
            module: std::mem::replace(&mut self.active_module, module),
        };
        self.scopes.push(environment);
        caller
    }

    pub(super) fn leave_source_call_context(&mut self, caller: SourceCallContext) {
        self.active_module = caller.module;
        self.strict = caller.strict;
        self.variable_environment = caller.variable_environment;
        #[cfg(feature = "annex_b")]
        {
            self.block_function_aliases = caller.block_function_aliases;
        }
        self.scopes.truncate(caller.scope_depth);
    }

    pub(super) fn capture_source_execution_context(
        &mut self,
        base: usize,
        span: Span,
        allocation_message: &'static str,
    ) -> Result<SourceExecutionContext, Error> {
        let count = self.scopes.len() - base + 1;
        self.object_work(span, |_, budget| budget.charge(count))?;
        let mut scopes = Vec::new();
        scopes.try_reserve(count).map_err(|_| Error::Limit {
            span,
            message: allocation_message.into(),
        })?;
        scopes.push(self.scopes.first().expect("global environment").clone());
        scopes.extend(self.scopes[base..].iter().cloned());
        Ok(SourceExecutionContext {
            scopes,
            variable: self.variable_environment.clone(),
            #[cfg(feature = "annex_b")]
            block_function_aliases: self.block_function_aliases.clone(),
            strict: self.strict,
            module: self.active_module.clone(),
        })
    }

    pub(super) fn with_source_execution_context<T>(
        &mut self,
        context: SourceExecutionContext,
        span: Span,
        execute: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        // Generator methods may be borrowed across Realms. The saved global
        // environment identifies the source execution's Realm (9.3, 27.5–6).
        let target = context
            .scopes
            .first()
            .expect("saved global environment")
            .clone();
        let transition = self.enter_function_realm(&target, span)?;
        let caller = SourceExecutionContext {
            scopes: std::mem::replace(&mut self.scopes, context.scopes),
            variable: std::mem::replace(&mut self.variable_environment, context.variable),
            #[cfg(feature = "annex_b")]
            block_function_aliases: std::mem::replace(
                &mut self.block_function_aliases,
                context.block_function_aliases,
            ),
            strict: std::mem::replace(&mut self.strict, context.strict),
            module: std::mem::replace(&mut self.active_module, context.module),
        };
        let result = execute(self);
        self.scopes = caller.scopes;
        self.variable_environment = caller.variable;
        #[cfg(feature = "annex_b")]
        {
            self.block_function_aliases = caller.block_function_aliases;
        }
        self.strict = caller.strict;
        self.active_module = caller.module;
        self.leave_function_realm(transition, result)
    }
}
