//! State shared by the Realms on one agent (9.7).

use crate::{Limits, ModuleImportRequest, RootedValue, function, object};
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
    pub test262_agents: Option<function::AgentContext>,
    // Retained until the embedding ends its synchronous sequence (9.11).
    pub kept_alive: Vec<RootedValue>,
    // Native execution accounting spans calls into other Realms.
    pub call_depth: usize,
    pub evaluation_depth: usize,
    pub tail_scope: Option<usize>,
}

impl Agent {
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
            test262_agents: None,
            kept_alive: Vec::new(),
            call_depth: 0,
            evaluation_depth: 0,
            tail_scope: None,
        }
    }
}
