//! State shared by the Realms on one agent (9.7).

use crate::{Limits, ModuleImportRequest, RootedValue, function, object};
use spite_bigint::Budget;
use std::collections::VecDeque;

#[derive(Debug)]
pub(crate) struct Agent {
    pub objects: object::Objects,
    pub limits: Limits,
    pub remaining_steps: Option<usize>,
    pub job_active: bool,
    pub promise_jobs: VecDeque<function::PromiseJob>,
    pub module_async_order: usize,
    pub module_import_requests: Option<VecDeque<ModuleImportRequest>>,
    pub gc_requests: VecDeque<function::GcRequest>,
    pub atomic_waits: Option<function::WaitRegistry>,
    pub can_suspend: bool,
    pub host: Option<Box<dyn function::host::AgentState>>,
    // Retained until the embedding ends its synchronous sequence (9.11).
    pub kept_alive: Vec<RootedValue>,
    // Native execution accounting spans calls into other Realms.
    pub call_depth: usize,
    pub evaluation_depth: usize,
    pub tail_scope: Option<usize>,
}

impl Agent {
    pub(crate) fn is_idle(&self) -> bool {
        self.call_depth == 0 && self.evaluation_depth == 0 && !self.job_active
    }

    pub(crate) fn new(limits: Limits) -> Self {
        Self {
            objects: object::Objects::with_limits(limits.max_heap_entries, limits.max_properties),
            limits,
            remaining_steps: limits.max_steps,
            job_active: false,
            promise_jobs: VecDeque::new(),
            module_async_order: 0,
            module_import_requests: None,
            gc_requests: VecDeque::new(),
            atomic_waits: None,
            can_suspend: false,
            host: None,
            kept_alive: Vec::new(),
            call_depth: 0,
            evaluation_depth: 0,
            tail_scope: None,
        }
    }

    /// Applies the current work allowance to integer operations and records
    /// the remaining work even when the operation fails.
    pub(crate) fn with_integer_budget<T>(
        &mut self,
        max_bits: Option<usize>,
        work: impl FnOnce(&mut object::Objects, &mut Budget) -> T,
    ) -> T {
        let mut budget = Budget::with_limits(max_bits, self.remaining_steps);
        let result = work(&mut self.objects, &mut budget);
        self.remaining_steps = budget.remaining_work();
        result
    }
}
