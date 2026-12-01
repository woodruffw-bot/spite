//! Native hooks used by external hosts.

use super::{Builtin, WaitRegistry};
use crate::execution_context::ExecutionContext;
use crate::{
    AgentControl, Error, ExceptionKind, Limits, ObjectHandle, Realm, SharedBuffer, Value, object,
};
use spite_bigint::BigInt;
use spite_core::{DiagnosticKind, JsString, Span};
use std::any::Any;
use std::fmt::Debug;
use std::time::Instant;

/// The arguments and return value of a native host function.
pub type NativeCall =
    fn(&mut Realm, Value, std::vec::IntoIter<Value>, Span) -> Result<Value, Error>;

/// Metadata and entry point for an immutable native host function.
#[derive(Clone, Copy, Debug)]
pub struct NativeFunction {
    /// Initial name of the built-in function.
    pub name: &'static str,
    /// Initial value of the function’s length property.
    pub length: f64,
    /// Native call entry point.
    pub call: NativeCall,
}

/// Engine operations an embedding can install as host functions.
pub enum Function {
    /// A callback supplied by the host.
    Native(NativeFunction),
    /// Evaluate a string as a Script in the current realm.
    EvalScript,
    /// Detach an ordinary ArrayBuffer.
    DetachArrayBuffer,
    /// Request collection at the next host checkpoint.
    RequestGc,
    /// Report an unavailable host facility when called.
    Unavailable(&'static str),
}

/// A native extension owned by an agent and shared between its realms.
/// Root any retained JavaScript values across collection.
pub trait AgentState: Any + Debug {
    /// Supplies the native failure that caused termination, when available.
    fn termination_error(&self, span: Span) -> Option<Error>;
}

/// Borrows the attached agent state when it has the requested type.
pub fn state<T: AgentState>(realm: &Realm) -> Option<&T> {
    (realm.agent.host.as_deref()? as &dyn Any).downcast_ref()
}

/// Mutably borrows the attached agent state when it has the requested type.
pub fn state_mut<T: AgentState>(realm: &mut Realm) -> Option<&mut T> {
    (realm.agent.host.as_deref_mut()? as &mut dyn Any).downcast_mut()
}

/// Attaches native state shared by the current agent’s realms.
pub fn set_state(realm: &mut Realm, state: impl AgentState) {
    realm.agent.host = Some(Box::new(state));
}

/// Removes and returns the attached state when it has the requested type.
pub fn take_state<T: AgentState>(realm: &mut Realm) -> Option<T> {
    state::<T>(realm)?;
    let state: Box<dyn Any> = realm.agent.host.take()?;
    state.downcast::<T>().ok().map(|state| *state)
}

/// Initializes the realm and starts an idle host allowance.
pub fn prepare_installation(realm: &mut Realm) -> Result<(), Error> {
    realm.initialize_realm()?;
    if !realm.agent.job_active {
        realm.agent.remaining_steps = realm.agent.limits.max_steps;
    }
    Ok(())
}

/// Returns the initialized realm’s global object.
pub fn global_object(realm: &Realm) -> ObjectHandle {
    realm.global_object()
}

/// Creates an ordinary object using the active realm’s Object prototype.
pub fn create_object(realm: &mut Realm, span: Span) -> Result<ObjectHandle, Error> {
    let prototype = realm
        .record
        .intrinsics
        .as_ref()
        .expect("initialized")
        .object_prototype
        .clone();
    realm.object_work(span, |objects, _| objects.create(Some(&prototype)))
}

/// Creates an unrooted function in the active realm.
pub fn create_function(
    realm: &mut Realm,
    function: Function,
    span: Span,
) -> Result<ObjectHandle, Error> {
    let builtin = match function {
        Function::Native(function) => Builtin::NativeHost(function),
        Function::EvalScript => Builtin::EvalScript,
        Function::DetachArrayBuffer => Builtin::DetachArrayBuffer,
        Function::RequestGc => Builtin::RequestGc,
        Function::Unavailable(name) => Builtin::UnavailableHost(name),
    };
    create_builtin(realm, builtin, span)
}

/// Creates the Annex B host object when Annex B is enabled.
pub fn create_html_dda(realm: &mut Realm, span: Span) -> Result<Option<ObjectHandle>, Error> {
    #[cfg(feature = "annex_b")]
    {
        create_builtin(realm, Builtin::HtmlDda, span).map(Some)
    }
    #[cfg(not(feature = "annex_b"))]
    {
        let _ = (realm, span);
        Ok(None)
    }
}

fn create_builtin(realm: &mut Realm, builtin: Builtin, span: Span) -> Result<ObjectHandle, Error> {
    let prototype = realm
        .record
        .intrinsics
        .as_ref()
        .expect("initialized")
        .function_prototype
        .clone();
    realm.new_builtin(&prototype, builtin, span)
}

/// Defines a writable, non-enumerable host property with an object value.
pub fn define_object_property(
    realm: &mut Realm,
    object: &ObjectHandle,
    name: &str,
    function: ObjectHandle,
    span: Span,
) -> Result<(), Error> {
    realm.define_builtin_property(object, name, Value::Object(function), true, span)
}

/// Defines a host property using an explicit descriptor.
pub fn define_property(
    realm: &mut Realm,
    object: &ObjectHandle,
    name: JsString,
    descriptor: object::PropertyDescriptor,
    span: Span,
) -> Result<(), Error> {
    realm.define_property_or_throw(object, name, descriptor, span)
}

/// Reads a property using the object as its receiver.
pub fn get_property(
    realm: &mut Realm,
    object: &ObjectHandle,
    name: &JsString,
    span: Span,
) -> Result<Value, Error> {
    realm.get_property(object, name, span)
}

/// Runs initialization in a fresh realm on the same agent.
pub fn with_new_realm<T>(
    realm: &mut Realm,
    span: Span,
    initialize: impl FnOnce(&mut Realm) -> Result<T, Error>,
) -> Result<T, Error> {
    realm
        .with_new_realm(span, initialize)
        .map(|(_, value)| value)
}

/// Charges native work against the current execution allowance.
pub fn with_budget<T>(
    realm: &mut Realm,
    span: Span,
    work: impl FnOnce(&mut object::Budget) -> Result<T, Error>,
) -> Result<T, Error> {
    realm.object_work(span, |_, budget| Ok(work(budget)))?
}

/// Consumes work from a native operation’s budget.
pub fn charge(budget: &mut object::Budget, amount: usize, span: Span) -> Result<(), Error> {
    budget.charge(amount).map_err(|error| Error::Limit {
        span,
        message: error.to_string(),
    })
}

/// Returns the agent’s configured resource limits.
pub fn limits(realm: &Realm) -> Limits {
    realm.agent.limits
}

/// Reports whether a host operation may run outside JavaScript execution.
pub fn is_idle(realm: &Realm) -> bool {
    realm.agent.call_depth == 0 && realm.agent.evaluation_depth == 0 && !realm.agent.job_active
}

/// Creates a termination control before the target agent starts.
pub fn new_control() -> AgentControl {
    AgentControl::new()
}

/// Creates a realm whose agent can block and shares the supplied control.
pub fn new_suspending_realm(limits: Limits, control: &AgentControl) -> Realm {
    let mut realm = Realm::new_suspending(limits);
    realm.agent.atomic_waits = Some(WaitRegistry::with_owner(control.owner().clone()));
    realm
}

/// Parses UTF-16 Script source under a fresh job work allowance.
pub fn prepare_script_job(
    realm: &mut Realm,
    source: &JsString,
    span: Span,
) -> Result<spite_parser::ast::Script, Error> {
    realm.agent.remaining_steps = realm.agent.limits.max_steps;
    realm.prepare_host_script(source, span)
}

/// Reports whether an outstanding atomic wait needs host service.
pub fn has_pending_wait(realm: &Realm) -> bool {
    realm
        .agent
        .atomic_waits
        .as_ref()
        .is_some_and(WaitRegistry::has_pending)
}

/// Returns the host failure for terminating the agent.
pub fn termination_error(realm: &Realm, span: Span) -> Error {
    realm.agent_termination(span)
}

/// Coerces a duration in milliseconds and sleeps until it expires or termination is requested.
pub fn sleep(realm: &mut Realm, millis: Value, span: Span) -> Result<(), Error> {
    let millis = realm.number(millis, span)?;
    let millis = if millis.is_nan() {
        0.0
    } else {
        millis.max(0.0)
    };
    let timeout = millis
        .is_finite()
        .then(|| object::WaitTimeout::new(millis, Instant::now()));
    let control = realm.agent_control();
    realm.object_work(span, |_, budget| control.owner().sleep(timeout, budget))
}

/// Applies ECMAScript ToString in the current realm.
pub fn to_string(realm: &mut Realm, value: Value, span: Span) -> Result<JsString, Error> {
    realm.string(value, span)
}

/// Coerces a value to BigInt or a signed 32-bit Number.
pub fn int32_or_bigint(realm: &mut Realm, value: Value, span: Span) -> Result<Value, Error> {
    match realm.numeric(value, span)? {
        value @ Value::BigInt(_) => Ok(value),
        Value::Number(number) => Ok(Value::Number(f64::from(
            crate::value::to_uint32(number) as i32
        ))),
        _ => unreachable!("ToNumeric result"),
    }
}

/// Copies a native BigInt under the receiving agent’s value and work limits.
pub fn copy_bigint(realm: &mut Realm, value: &BigInt, span: Span) -> Result<BigInt, Error> {
    realm.integer_work(span, |budget| value.add(&BigInt::default(), budget))
}

/// Checks whether a JavaScript value can be called.
pub fn is_callable(realm: &mut Realm, value: &Value, span: Span) -> Result<bool, Error> {
    realm.is_callable(value, span)
}

/// Calls a JavaScript function with an undefined receiver.
pub fn call(
    realm: &mut Realm,
    function: Value,
    arguments: Vec<Value>,
    span: Span,
) -> Result<Value, Error> {
    realm.call(function, Value::Undefined, arguments, span)
}

/// Obtains native shared backing from a SharedArrayBuffer value.
pub fn shared_buffer(
    realm: &mut Realm,
    value: Value,
    span: Span,
) -> Result<Option<SharedBuffer>, Error> {
    let Value::Object(handle) = value else {
        return Ok(None);
    };
    realm.object_work(span, |objects, _| {
        Ok(objects
            .inspect(&handle)?
            .shared_array_buffer_data()
            .cloned()
            .map(|data| SharedBuffer { data }))
    })
}

/// Creates a realm-local wrapper over shared backing.
pub fn wrap_shared_buffer(
    realm: &mut Realm,
    buffer: &SharedBuffer,
    span: Span,
) -> Result<ObjectHandle, Error> {
    realm.create_shared_buffer_wrapper(buffer, span)
}

impl Realm {
    pub(super) fn host_eval_script(&mut self, source: Value, span: Span) -> Result<Value, Error> {
        // Test262 INTERPRETING.md: ParseScript followed by ScriptEvaluation.
        // This is a String-taking host API, independent of public eval hooks.
        let Value::String(source) = source else {
            return Err(Self::exception(
                ExceptionKind::TypeError,
                span,
                "evalScript requires a String",
            ));
        };
        let script = self.prepare_host_script(&source, span)?;
        self.object_work(span, |_, budget| budget.charge(1))?;
        let global = self
            .execution
            .scopes
            .first()
            .expect("global environment")
            .clone();
        let mut scopes = Vec::new();
        scopes.try_reserve_exact(1).map_err(|_| Error::Limit {
            span,
            message: "Script scope allocation failed".into(),
        })?;
        scopes.push(global.clone());
        let context = ExecutionContext::new(scopes, Some(global), false, None);
        // Re-entry belongs to the current execution sequence. In particular,
        // evaluate() must not reset the work allowance for each nested Script.
        let caller_job = std::mem::replace(&mut self.agent.job_active, true);
        let result =
            self.with_source_execution_context(context, span, |realm| realm.evaluate(&script));
        self.agent.job_active = caller_job;
        result
    }

    fn prepare_host_script(
        &mut self,
        source: &JsString,
        span: Span,
    ) -> Result<spite_parser::ast::Script, Error> {
        let bytes = char::decode_utf16(source.code_units().iter().copied())
            .try_fold(0usize, |length, point| {
                length.checked_add(point.map_or(3, char::len_utf8))
            })
            .ok_or_else(|| Error::Limit {
                span,
                message: "Script source capacity exceeded".into(),
            })?;
        if self
            .agent
            .limits
            .max_source_bytes
            .is_some_and(|limit| bytes > limit)
        {
            return Err(Error::Limit {
                span,
                message: "Script source size limit exceeded".into(),
            });
        }
        self.object_work(span, |_, budget| budget.charge(bytes))?;
        let script =
            spite_parser::parse_script_utf16(source).map_err(|diagnostic| {
                match diagnostic.kind {
                    DiagnosticKind::Syntax => Self::exception(
                        ExceptionKind::SyntaxError,
                        diagnostic.span,
                        diagnostic.message,
                    ),
                    DiagnosticKind::Unsupported => {
                        Self::unsupported(diagnostic.span, diagnostic.message)
                    }
                    DiagnosticKind::Limit => Error::Limit {
                        span: diagnostic.span,
                        message: diagnostic.message,
                    },
                }
            })?;
        Ok(script)
    }

    pub(super) fn host_detach_array_buffer(
        &mut self,
        mut arguments: impl Iterator<Item = Value>,
        span: Span,
    ) -> Result<Value, Error> {
        let value = arguments.next().unwrap_or(Value::Undefined);
        let Value::Object(buffer) = value else {
            return Err(Self::exception(
                ExceptionKind::TypeError,
                span,
                "detachArrayBuffer requires an ArrayBuffer",
            ));
        };
        let ordinary = self.object_work(span, |objects, _| {
            Ok(objects.inspect(&buffer)?.array_buffer_data().is_some())
        })?;
        if !ordinary {
            return Err(Self::exception(
                ExceptionKind::TypeError,
                span,
                "detachArrayBuffer requires an ordinary ArrayBuffer",
            ));
        }
        // DetachArrayBuffer: all currently exposed ordinary buffers
        // have the undefined detach key; key comparison performs no coercion.
        if !matches!(
            arguments.next().unwrap_or(Value::Undefined),
            Value::Undefined
        ) {
            return Err(Self::exception(
                ExceptionKind::TypeError,
                span,
                "ArrayBuffer detach key mismatch",
            ));
        }
        self.buffer_storage_work(span, |objects, budget| {
            objects.detach_array_buffer(&buffer, budget)
        })?;
        Ok(Value::Undefined)
    }
}
