//! Test262 agent methods and worker service loop.

use spite_core::Span;
use spite_runtime::host::{self, Function, NativeFunction};
use spite_runtime::{
    AgentControl, Error, ExceptionKind, FinalizationCleanupOutcome, ObjectHandle,
    PromiseJobOutcome, Realm, Value,
};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

mod worker;
use worker::AgentContext;

const START: NativeFunction = NativeFunction {
    name: "start",
    length: 1.0,
    call: start,
};
const BROADCAST: NativeFunction = NativeFunction {
    name: "broadcast",
    length: 2.0,
    call: broadcast,
};
const RECEIVE_BROADCAST: NativeFunction = NativeFunction {
    name: "receiveBroadcast",
    length: 1.0,
    call: receive_broadcast,
};
const GET_REPORT: NativeFunction = NativeFunction {
    name: "getReport",
    length: 0.0,
    call: get_report,
};
const REPORT: NativeFunction = NativeFunction {
    name: "report",
    length: 1.0,
    call: report,
};
const LEAVING: NativeFunction = NativeFunction {
    name: "leaving",
    length: 0.0,
    call: leaving,
};
const SLEEP: NativeFunction = NativeFunction {
    name: "sleep",
    length: 1.0,
    call: sleep,
};
const MONOTONIC_NOW: NativeFunction = NativeFunction {
    name: "monotonicNow",
    length: 0.0,
    call: monotonic_now,
};

pub(super) fn create_object(realm: &mut Realm, span: Span) -> Result<ObjectHandle, Error> {
    let is_worker =
        host::state::<AgentContext>(realm).is_some_and(|context| context.worker.is_some());
    let object = host::create_object(realm, span)?;
    let methods = if is_worker {
        [RECEIVE_BROADCAST, REPORT, LEAVING, SLEEP, MONOTONIC_NOW]
    } else {
        [START, BROADCAST, GET_REPORT, SLEEP, MONOTONIC_NOW]
    };
    for method in methods {
        let function = host::create_function(realm, Function::Native(method), span)?;
        host::define_object_property(realm, &object, method.name, function, span)?;
    }
    Ok(object)
}

fn agent_context(realm: &mut Realm) -> &mut AgentContext {
    if host::state::<AgentContext>(realm).is_none() {
        let control = realm.agent_control();
        host::set_state(realm, AgentContext::main(control));
    }
    host::state_mut::<AgentContext>(realm).expect("agent context")
}

fn start(
    realm: &mut Realm,
    _receiver: Value,
    mut arguments: std::vec::IntoIter<Value>,
    span: Span,
) -> Result<Value, Error> {
    let Value::String(source) = arguments.next().unwrap_or(Value::Undefined) else {
        return Err(exception(
            ExceptionKind::TypeError,
            span,
            "agent.start requires a String",
        ));
    };
    let context = agent_context(realm);
    let hub = context.hub.clone();
    let thread_count = context.thread_count();
    host::with_budget(realm, span, |budget| {
        hub.charge_worker_start(thread_count, budget, span)
    })?;
    let limits = host::limits(realm);
    agent_context(realm).start_worker(source, limits, span)?;
    Ok(Value::Undefined)
}

fn broadcast(
    realm: &mut Realm,
    _receiver: Value,
    mut arguments: std::vec::IntoIter<Value>,
    span: Span,
) -> Result<Value, Error> {
    let buffer = arguments.next().unwrap_or(Value::Undefined);
    let Some(data) = host::shared_buffer(realm, buffer, span)? else {
        return Err(exception(
            ExceptionKind::TypeError,
            span,
            "broadcast requires a SharedArrayBuffer",
        ));
    };
    let value =
        match host::int32_or_bigint(realm, arguments.next().unwrap_or(Value::Undefined), span)? {
            Value::Number(value) => worker::BroadcastValue::Int(value as i32),
            Value::BigInt(value) => worker::BroadcastValue::BigInt(value),
            _ => unreachable!("broadcast numeric value"),
        };
    let hub = agent_context(realm).hub.clone();
    host::with_budget(realm, span, |budget| {
        hub.broadcast(data, value, budget, span)
    })?;
    Ok(Value::Undefined)
}

fn receive_broadcast(
    realm: &mut Realm,
    _receiver: Value,
    mut arguments: std::vec::IntoIter<Value>,
    span: Span,
) -> Result<Value, Error> {
    let callback = arguments.next().unwrap_or(Value::Undefined);
    if !host::is_callable(realm, &callback, span)? {
        return Err(exception(
            ExceptionKind::TypeError,
            span,
            "receiveBroadcast requires a callable",
        ));
    }
    let context = host::state::<AgentContext>(realm).expect("worker context");
    let id = context.worker.expect("worker receiver");
    let hub = context.hub.clone();
    let control = realm.agent_control();
    let message = host::with_budget(realm, span, |budget| {
        hub.receive(id, &control, budget, span)
    })?;
    // Retrieval is acknowledged before entering user code. Only
    // native bytes and numeric values crossed; make a local wrapper.
    let buffer = host::wrap_shared_buffer(realm, &message.data, span)?;
    let value = match &message.value {
        worker::BroadcastValue::Int(value) => Value::Number(f64::from(*value)),
        worker::BroadcastValue::BigInt(value) => {
            Value::BigInt(host::copy_bigint(realm, value, span)?)
        }
    };
    host::call(realm, callback, vec![Value::Object(buffer), value], span)?;
    Ok(Value::Undefined)
}

fn get_report(
    realm: &mut Realm,
    _receiver: Value,
    _arguments: std::vec::IntoIter<Value>,
    span: Span,
) -> Result<Value, Error> {
    let Some(context) = host::state::<AgentContext>(realm) else {
        return Ok(Value::Null);
    };
    let hub = context.hub.clone();
    let message = host::with_budget(realm, span, |budget| hub.report_next(budget, span))?;
    Ok(message.map_or(Value::Null, Value::String))
}

fn report(
    realm: &mut Realm,
    _receiver: Value,
    mut arguments: std::vec::IntoIter<Value>,
    span: Span,
) -> Result<Value, Error> {
    let message = host::to_string(realm, arguments.next().unwrap_or(Value::Undefined), span)?;
    let hub = agent_context(realm).hub.clone();
    host::with_budget(realm, span, |budget| hub.report(message, budget, span))?;
    Ok(Value::Undefined)
}

fn leaving(
    realm: &mut Realm,
    _receiver: Value,
    _arguments: std::vec::IntoIter<Value>,
    _span: Span,
) -> Result<Value, Error> {
    realm.agent_control().terminate();
    Ok(Value::Undefined)
}

fn sleep(
    realm: &mut Realm,
    _receiver: Value,
    mut arguments: std::vec::IntoIter<Value>,
    span: Span,
) -> Result<Value, Error> {
    host::sleep(realm, arguments.next().unwrap_or(Value::Undefined), span)?;
    Ok(Value::Undefined)
}

fn monotonic_now(
    _realm: &mut Realm,
    _receiver: Value,
    _arguments: std::vec::IntoIter<Value>,
    _span: Span,
) -> Result<Value, Error> {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    Ok(Value::Number(
        ORIGIN.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0,
    ))
}

fn exception(kind: ExceptionKind, span: Span, message: &str) -> Error {
    Error::Exception {
        kind,
        span,
        message: message.into(),
    }
}

/// Retires Test262 workers at an idle boundary and reports worker failures.
pub fn finish_agents(realm: &mut Realm) -> Result<(), Error> {
    let span = Span::new(0, 0);
    if !host::is_idle(realm) {
        return Err(Error::Host {
            span,
            message: "cannot retire Test262 workers during active execution".into(),
        });
    }
    if host::state::<AgentContext>(realm).is_some_and(|context| context.worker.is_some()) {
        return Err(Error::Host {
            span,
            message: "only the parent can retire Test262 workers".into(),
        });
    }
    host::take_state::<AgentContext>(realm).map_or(Ok(()), |context| context.finish(span))
}

fn run_worker(
    realm: &mut Realm,
    control: &AgentControl,
    script: &spite_parser::ast::Script,
) -> Result<(), Error> {
    realm.evaluate(script)?;
    loop {
        if control.is_terminated() {
            return Err(host::termination_error(realm, Span::new(0, 0)));
        }
        if realm.run_requested_gc(usize::MAX)? || realm.run_next_atomics_wait_job()? {
            continue;
        }
        match realm.run_finalization_cleanup_job()? {
            FinalizationCleanupOutcome::NoJob => (),
            FinalizationCleanupOutcome::Completed => continue,
            FinalizationCleanupOutcome::Reported(error) => return Err(error),
        }
        match realm.run_next_promise_job()? {
            PromiseJobOutcome::Completed => continue,
            PromiseJobOutcome::Reported(error) => return Err(error),
            PromiseJobOutcome::NoJob => (),
        }
        if !host::has_pending_wait(realm) {
            return Ok(());
        }
        let delay = realm
            .next_atomics_wait_delay()
            .unwrap_or(Duration::from_millis(10));
        std::thread::sleep(delay.min(Duration::from_millis(10)));
    }
}
