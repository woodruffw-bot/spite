//! Caller restoration for source calls and resumed execution.

use crate::environment::EnvironmentHandle;
use crate::execution_context::{CodeContext, ExecutionContext};
use crate::{Error, ObjectHandle, Realm};
use spite_core::Span;

pub(super) struct SourceCallContext {
    scope_depth: usize,
    code: CodeContext,
}

impl Realm {
    pub(super) fn enter_source_call_context(
        &mut self,
        environment: EnvironmentHandle,
        strict: bool,
        module: Option<ObjectHandle>,
    ) -> SourceCallContext {
        let code = CodeContext::new(Some(environment.clone()), strict, module);
        let caller = SourceCallContext {
            scope_depth: self.execution.scopes.len(),
            code: std::mem::replace(&mut self.execution.code, code),
        };
        self.execution.scopes.push(environment);
        caller
    }

    pub(super) fn leave_source_call_context(&mut self, caller: SourceCallContext) {
        self.execution.code = caller.code;
        self.execution.scopes.truncate(caller.scope_depth);
    }

    pub(super) fn capture_source_execution_context(
        &mut self,
        base: usize,
        span: Span,
        allocation_message: &'static str,
    ) -> Result<ExecutionContext, Error> {
        let count = self.execution.scopes.len() - base + 1;
        self.object_work(span, |_, budget| budget.charge(count))?;
        let mut scopes = Vec::new();
        scopes.try_reserve(count).map_err(|_| Error::Limit {
            span,
            message: allocation_message.into(),
        })?;
        scopes.push(
            self.execution
                .scopes
                .first()
                .expect("global environment")
                .clone(),
        );
        scopes.extend(self.execution.scopes[base..].iter().cloned());
        Ok(ExecutionContext {
            scopes,
            code: self.execution.code.clone(),
        })
    }

    pub(super) fn with_source_execution_context<T>(
        &mut self,
        context: ExecutionContext,
        span: Span,
        execute: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        // Generator methods may be borrowed across Realms. The saved global
        // environment identifies the source execution's Realm (9.3, 27.5–6).
        let environment = context.scopes.first().expect("saved global environment");
        let target = self
            .agent
            .objects
            .realm_for_environment(environment)
            .map_err(Error::InvalidObject)?;
        let transition = self.enter_function_realm(&target, span)?;
        let result = self.with_execution_context(context, execute);
        self.leave_function_realm(transition, result)
    }
}
