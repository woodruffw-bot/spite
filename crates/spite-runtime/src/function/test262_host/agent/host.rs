//! Native worker lifetime and string reports, without foreign heap references.

use crate::function::WaitRegistry;
use crate::{AgentControl, Error, Limits, Realm, object};
use spite_core::{DiagnosticKind, JsString, Span};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

#[derive(Debug)]
pub(super) enum BroadcastValue {
    Int(i32),
    BigInt(spite_bigint::BigInt),
}

#[derive(Debug)]
pub(super) struct Broadcast {
    pub(super) data: object::SharedArrayBufferData,
    pub(super) value: BroadcastValue,
    generation: usize,
}

#[derive(Clone, Debug)]
enum Failure {
    Unsupported(String),
    Limit(String),
    Host(String),
}

impl Failure {
    fn from_error(error: &Error) -> Self {
        let message = format!("Test262 worker: {error}");
        match error {
            Error::Unsupported { .. } => Self::Unsupported(message),
            Error::Limit { .. } => Self::Limit(message),
            Error::Parse(error) if error.kind == DiagnosticKind::Unsupported => {
                Self::Unsupported(message)
            }
            Error::Parse(error) if error.kind == DiagnosticKind::Limit => Self::Limit(message),
            _ => Self::Host(message),
        }
    }

    fn error(&self, span: Span) -> Error {
        match self {
            Self::Unsupported(message) => Realm::unsupported(span, message.clone()),
            Self::Limit(message) => Error::Limit {
                span,
                message: message.clone(),
            },
            Self::Host(message) => Error::Host {
                span,
                message: message.clone(),
            },
        }
    }
}

#[derive(Debug)]
struct Worker {
    control: Option<AgentControl>,
    finished: bool,
    inbox: Option<Arc<Broadcast>>,
    retrieved: usize,
}

#[derive(Debug, Default)]
struct State {
    workers: Vec<Worker>,
    reports: VecDeque<JsString>,
    failure: Option<Failure>,
    closed: bool,
    generation: usize,
}

#[derive(Debug)]
pub(super) struct Hub {
    state: Mutex<State>,
    parent: AgentControl,
    wake: Condvar,
}

#[derive(Debug)]
struct RunningWorker {
    owner: Arc<object::WaitOwner>,
    thread: JoinHandle<()>,
}

#[derive(Debug)]
pub(crate) struct AgentContext {
    pub(super) hub: Arc<Hub>,
    pub(super) worker: Option<usize>,
    // Only the parent retains worker lifetimes. Shutdown can cancel and join
    // them even when the shared message state has been poisoned.
    threads: Vec<RunningWorker>,
}

impl AgentContext {
    pub(super) fn main(control: AgentControl) -> Self {
        Self {
            hub: Arc::new(Hub {
                state: Mutex::new(State::default()),
                parent: control,
                wake: Condvar::new(),
            }),
            worker: None,
            threads: Vec::new(),
        }
    }

    pub(crate) fn failure(&self, span: Span) -> Option<Error> {
        self.hub.failure(span)
    }

    pub(crate) fn finish(mut self, span: Span) -> Result<(), Error> {
        self.shutdown();
        self.failure(span).map_or(Ok(()), Err)
    }

    pub(super) fn thread_count(&self) -> usize {
        self.threads.len()
    }

    pub(super) fn start_worker(
        &mut self,
        source: JsString,
        limits: Limits,
        span: Span,
    ) -> Result<(), Error> {
        self.threads.try_reserve(1).map_err(|_| capacity(span))?;
        let id = self.hub.add_worker(span)?;
        let owner = Arc::new(object::WaitOwner::default());
        let worker_owner = Arc::clone(&owner);
        let hub = Arc::clone(&self.hub);
        let (ready, started) = std::sync::mpsc::channel();
        let thread = std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn(move || {
                let mut realm = Realm::new_suspending(limits);
                realm.agent.atomic_waits = Some(WaitRegistry::with_owner(worker_owner));
                let control = realm.agent_control();
                {
                    let Ok(mut state) = hub.lock(span) else {
                        hub.parent.terminate();
                        return;
                    };
                    state.workers[id].control = Some(control.clone());
                }
                realm.agent.test262_agents = Some(AgentContext {
                    hub: Arc::clone(&hub),
                    worker: Some(id),
                    threads: Vec::new(),
                });
                if let Err(error) = realm.install_test262_host() {
                    hub.fail(Failure::from_error(&error));
                    return;
                }
                realm.agent.remaining_steps = realm.agent.limits.max_steps;
                let script = match realm.prepare_host_script(&source, Span::new(0, 0)) {
                    Ok(script) => script,
                    Err(error) => {
                        hub.fail(Failure::from_error(&error));
                        return;
                    }
                };
                if ready.send(()).is_err() {
                    control.terminate();
                }
                if let Err(error) = super::run_worker(&mut realm, &control, &script) {
                    let terminated = matches!(
                        &error, Error::Host { message, .. } if message == "agent terminated by host"
                    );
                    if !terminated {
                        hub.fail(Failure::from_error(&error));
                    }
                }
            })
            .map_err(|error| {
                self.hub.mark_finished(id);
                Error::Host {
                    span,
                    message: format!("cannot start Test262 worker: {error}"),
                }
            })?;
        self.threads.push(RunningWorker { owner, thread });
        started.recv().map_err(|_| {
            self.failure(span).unwrap_or_else(|| Error::Host {
                span,
                message: "Test262 worker failed before startup".into(),
            })
        })
    }

    fn shutdown(&mut self) {
        if let Ok(mut state) = self.hub.state.lock() {
            state.closed = true;
        }
        self.hub.wake.notify_all();
        for worker in &self.threads {
            worker.owner.terminate();
        }
        for worker in self.threads.drain(..) {
            if worker.thread.join().is_err() {
                self.hub
                    .fail(Failure::Host("Test262 worker panicked".into()));
            }
        }
    }
}

impl Drop for AgentContext {
    fn drop(&mut self) {
        if let Some(id) = self.worker {
            if std::thread::panicking() {
                self.hub
                    .fail(Failure::Host("Test262 worker panicked".into()));
            }
            self.hub.mark_finished(id);
        } else {
            self.shutdown();
        }
    }
}

impl Hub {
    fn lock(&self, span: Span) -> Result<MutexGuard<'_, State>, Error> {
        self.state.lock().map_err(|_| poisoned(span))
    }

    fn mark_finished(&self, id: usize) {
        if let Ok(mut state) = self.state.lock() {
            state.workers[id].finished = true;
        }
        self.wake.notify_all();
    }

    pub(super) fn failure(&self, span: Span) -> Option<Error> {
        match self.lock(span) {
            Ok(state) => state.failure.as_ref().map(|failure| failure.error(span)),
            Err(error) => Some(error),
        }
    }

    fn fail(&self, failure: Failure) {
        if let Ok(mut state) = self.state.lock() {
            state.failure.get_or_insert(failure);
        }
        self.wake.notify_all();
        self.parent.terminate();
    }

    pub(super) fn charge_worker_start(
        &self,
        thread_count: usize,
        budget: &mut object::Budget,
        span: Span,
    ) -> Result<(), Error> {
        let state = self.lock(span)?;
        let work = state.workers.len() + thread_count + 2;
        charge(budget, work, span)
    }

    fn add_worker(&self, span: Span) -> Result<usize, Error> {
        let mut state = self.lock(span)?;
        if state.closed {
            return Err(Error::Host {
                span,
                message: "Test262 agent host is closed".into(),
            });
        }
        state.workers.try_reserve(1).map_err(|_| capacity(span))?;
        let id = state.workers.len();
        state.workers.push(Worker {
            control: None,
            finished: false,
            inbox: None,
            retrieved: 0,
        });
        Ok(id)
    }

    pub(super) fn report(
        &self,
        message: JsString,
        budget: &mut object::Budget,
        span: Span,
    ) -> Result<(), Error> {
        let mut state = self.lock(span)?;
        charge(
            budget,
            if state.reports.len() == state.reports.capacity() {
                state.reports.len() + 1
            } else {
                1
            },
            span,
        )?;
        state.reports.try_reserve(1).map_err(|_| capacity(span))?;
        state.reports.push_back(message);
        Ok(())
    }

    pub(super) fn report_next(
        &self,
        budget: &mut object::Budget,
        span: Span,
    ) -> Result<Option<JsString>, Error> {
        charge(budget, 1, span)?;
        Ok(self.lock(span)?.reports.pop_front())
    }

    pub(super) fn broadcast(
        &self,
        data: object::SharedArrayBufferData,
        value: BroadcastValue,
        budget: &mut object::Budget,
        span: Span,
    ) -> Result<(), Error> {
        let mut state = self.lock(span)?;
        if let Some(failure) = &state.failure {
            return Err(failure.error(span));
        }
        if state.closed {
            return Err(terminated(span));
        }
        charge(budget, state.workers.len() + 1, span)?;
        let mut selected = Vec::new();
        selected
            .try_reserve_exact(state.workers.len())
            .map_err(|_| capacity(span))?;
        for (id, worker) in state.workers.iter().enumerate() {
            if worker.finished
                || worker
                    .control
                    .as_ref()
                    .is_none_or(AgentControl::is_terminated)
            {
                continue;
            }
            if worker.inbox.is_some() {
                return Err(Error::Host {
                    span,
                    message: "previous broadcast has not been retrieved".into(),
                });
            }
            selected.push(id);
        }
        let generation = state
            .generation
            .checked_add(1)
            .ok_or_else(|| capacity(span))?;
        let message = Arc::new(Broadcast {
            data,
            value,
            generation,
        });
        for id in &selected {
            state.workers[*id].inbox = Some(message.clone());
        }
        state.generation = generation;
        self.wake.notify_all();
        loop {
            if let Some(failure) = &state.failure {
                return Err(failure.error(span));
            }
            if state.closed || self.parent.is_terminated() {
                return Err(terminated(span));
            }
            charge(budget, selected.len() + 1, span)?;
            if selected
                .iter()
                .all(|id| state.workers[*id].retrieved == generation)
            {
                return Ok(());
            }
            if selected
                .iter()
                .any(|id| state.workers[*id].finished && state.workers[*id].retrieved != generation)
            {
                return Err(Error::Host {
                    span,
                    message: "worker retired before retrieving its broadcast".into(),
                });
            }
            // Native scheduling slices also observe external termination of
            // the parent. They do not impose a broadcast deadline or quota.
            (state, _) = self
                .wake
                .wait_timeout(state, Duration::from_millis(10))
                .map_err(|_| poisoned(span))?;
        }
    }

    pub(super) fn receive(
        &self,
        id: usize,
        control: &AgentControl,
        budget: &mut object::Budget,
        span: Span,
    ) -> Result<Arc<Broadcast>, Error> {
        let mut state = self.lock(span)?;
        loop {
            if let Some(failure) = &state.failure {
                return Err(failure.error(span));
            }
            if state.closed || control.is_terminated() {
                return Err(terminated(span));
            }
            charge(budget, 1, span)?;
            if let Some(message) = state.workers[id].inbox.take() {
                state.workers[id].retrieved = message.generation;
                self.wake.notify_all();
                return Ok(message);
            }
            (state, _) = self
                .wake
                .wait_timeout(state, Duration::from_millis(10))
                .map_err(|_| poisoned(span))?;
        }
    }
}

fn poisoned(span: Span) -> Error {
    Error::Host {
        span,
        message: "Test262 agent host lock is poisoned".into(),
    }
}

fn terminated(span: Span) -> Error {
    Error::Host {
        span,
        message: "agent terminated by host".into(),
    }
}

fn capacity(span: Span) -> Error {
    Error::Limit {
        span,
        message: "Test262 agent host capacity exceeded".into(),
    }
}

fn charge(budget: &mut object::Budget, amount: usize, span: Span) -> Result<(), Error> {
    budget.charge(amount).map_err(|error| Error::Limit {
        span,
        message: error.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::AgentContext;
    use crate::{Error, Limits, Realm};
    use spite_core::{JsString, Span};

    #[test]
    fn poisoned_message_state_still_allows_worker_shutdown() {
        let span = Span::new(0, 0);
        let mut realm = Realm::default();
        let mut context = AgentContext::main(realm.agent_control());
        context
            .start_worker(
                JsString::from("$262.agent.sleep(250)"),
                Limits::default(),
                span,
            )
            .unwrap();
        let owner = context.threads[0].owner.clone();
        let hub = std::sync::Arc::downgrade(&context.hub);
        std::thread::scope(|scope| {
            let result = scope
                .spawn(|| {
                    let _state = context.hub.state.lock().unwrap();
                    panic!("poison the shared Test262 message state");
                })
                .join();
            assert!(result.is_err());
        });
        assert!(
            matches!(context.finish(span), Err(Error::Host {message, ..}) if message == "Test262 agent host lock is poisoned")
        );
        assert!(owner.is_terminated());
        assert!(hub.upgrade().is_none(), "shutdown joins the worker");
    }
}
