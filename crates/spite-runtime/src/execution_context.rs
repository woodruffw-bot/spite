//! Active and suspended source evaluation contexts (9.4).

use crate::environment::EnvironmentHandle;
use crate::{ObjectHandle, Realm};

/// Source-specific state swapped on a call while the scope stack stays live.
#[derive(Clone, Debug, Default)]
pub(crate) struct CodeContext {
    pub variable_environment: Option<EnvironmentHandle>,
    #[cfg(feature = "annex_b")]
    pub block_function_aliases: crate::annex_b::BlockFunctionAliases,
    pub strict: bool,
    pub module: Option<ObjectHandle>,
}

impl CodeContext {
    pub(crate) fn new(
        variable_environment: Option<EnvironmentHandle>,
        strict: bool,
        module: Option<ObjectHandle>,
    ) -> Self {
        Self {
            variable_environment,
            strict,
            module,
            #[cfg(feature = "annex_b")]
            block_function_aliases: Default::default(),
        }
    }
}

/// The scope stack and code currently running or saved across suspension.
#[derive(Debug, Default)]
pub(crate) struct ExecutionContext {
    pub scopes: Vec<EnvironmentHandle>,
    pub code: CodeContext,
}

impl ExecutionContext {
    pub(crate) fn new(
        scopes: Vec<EnvironmentHandle>,
        variable_environment: Option<EnvironmentHandle>,
        strict: bool,
        module: Option<ObjectHandle>,
    ) -> Self {
        Self {
            scopes,
            code: CodeContext::new(variable_environment, strict, module),
        }
    }

    pub(crate) fn environments(&self) -> impl Iterator<Item = &EnvironmentHandle> {
        self.scopes
            .iter()
            .chain(self.code.variable_environment.iter())
    }
}

impl Realm {
    pub(crate) fn with_execution_context<T>(
        &mut self,
        context: ExecutionContext,
        execute: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let caller = std::mem::replace(&mut self.execution, context);
        let result = execute(self);
        self.execution = caller;
        result
    }
}
