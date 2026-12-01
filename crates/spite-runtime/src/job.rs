//! Work allowances and source context for host jobs.

use crate::Realm;

impl Realm {
    pub(crate) fn with_job_budget<T>(&mut self, run: impl FnOnce(&mut Self) -> T) -> T {
        debug_assert!(self.agent.is_idle());
        let caller_work =
            std::mem::replace(&mut self.agent.remaining_steps, self.agent.limits.max_steps);
        let result = run(self);
        self.agent.remaining_steps = caller_work;
        result
    }

    pub(crate) fn with_active_job<T>(&mut self, run: impl FnOnce(&mut Self) -> T) -> T {
        debug_assert!(self.agent.is_idle());
        self.agent.job_active = true;
        let result = run(self);
        self.agent.job_active = false;
        result
    }

    // 9.5: source callbacks start with the job Realm's global environment.
    pub(crate) fn with_global_job<T>(&mut self, run: impl FnOnce(&mut Self) -> T) -> T {
        let global = self
            .execution
            .scopes
            .first()
            .expect("queued job has a Realm")
            .clone();
        let caller_variable = self.execution.code.variable_environment.replace(global);
        let caller_strict = std::mem::replace(&mut self.execution.code.strict, false);
        let caller_scope_depth = self.execution.scopes.len();
        let result = self.with_active_job(run);
        self.execution.code.strict = caller_strict;
        self.execution.code.variable_environment = caller_variable;
        debug_assert_eq!(self.execution.scopes.len(), caller_scope_depth);
        result
    }
}
