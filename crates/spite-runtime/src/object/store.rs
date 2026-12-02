//! Heap context for ordinary and exotic internal methods with bounded work.

use super::entry::{Entry, EnvironmentEntry, PromiseResolvingCell, RealmStorage};
use super::{
    DataDescriptor, DataProperty, DescriptorKind, OrdinaryObject, PrimitiveData, Property,
    PropertyDescriptor,
};
use crate::Value;
use crate::environment::{Bindings, Environment, EnvironmentHandle};
use crate::function::{ArrayBuiltin, StringBuiltin};
use crate::function::{BoundFunction, Builtin, Callable, MethodFunction, ScriptFunction};
use crate::module::ModuleBinding;
use crate::realm_record::{RealmHandle, RealmRecord};
use spite_bigint::BigInt;
use spite_core::{JsString, JsSymbol, PropertyKey, PropertyKeyRef};
use spite_heap::{Collection, Handle, Heap};
use std::collections::BTreeMap;
use std::fmt;
use std::rc::{Rc, Weak};

/// A host-held root that keeps an object reachable until its last clone is dropped.
///
/// Store unrooted handles in object fields, never roots: roots belong to host and
/// interpreter lifetimes outside the heap graph. The token owns only a handle;
/// it neither owns object data nor prevents the owning heap from being dropped.
#[must_use = "keep the token for as long as the object needs to stay rooted"]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Root {
    handle: Rc<Handle>,
}

impl Root {
    /// Borrows the rooted object's handle.
    #[must_use]
    pub fn handle(&self) -> &Handle {
        &self.handle
    }
}

/// A host failure from ordinary-object storage or work accounting.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// An invalid handle or exhausted heap capacity.
    Heap(spite_heap::Error),
    /// Numeric element conversion exhausted an integer limit or failed.
    Integer(spite_bigint::Error),
    /// The operation exhausted its work budget.
    WorkLimit,
    /// A permitted new property would exceed the object's capacity.
    PropertyLimit,
    /// A supplied function handle does not refer to a callable object.
    NotCallable,
    /// A valid handle refers to a different kind of runtime heap entry.
    WrongKind,
    /// An exotic internal method needs the Realm to execute its JavaScript hooks.
    RequiresRuntime,
    /// A shared backing store was poisoned by an interrupted native operation.
    PoisonedSharedStorage,
    /// The host requested permanent cooperative termination of this agent.
    AgentTerminated,
    /// Array length has not been converted to an integral Number in the u32 range.
    /// JavaScript's two observable numeric conversions belong to the Realm layer.
    UnnormalizedArrayLength,
    /// An indexed TypedArray write requires a Number or BigInt converted by its Realm.
    UnnormalizedTypedArrayElement,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Heap(error) => error.fmt(f),
            Self::Integer(error) => error.fmt(f),
            Self::WorkLimit => f.write_str("object work limit exceeded"),
            Self::PropertyLimit => f.write_str("object property limit exceeded"),
            Self::NotCallable => f.write_str("function handle must be callable"),
            Self::WrongKind => f.write_str("heap entry has the wrong kind"),
            Self::RequiresRuntime => f.write_str("object internal method requires the Realm"),
            Self::PoisonedSharedStorage => f.write_str("shared backing storage lock is poisoned"),
            Self::AgentTerminated => f.write_str("agent terminated by host"),
            Self::UnnormalizedArrayLength => {
                f.write_str("array length requires a preconverted u32 Number")
            }
            Self::UnnormalizedTypedArrayElement => {
                f.write_str("TypedArray element requires a preconverted numeric value")
            }
        }
    }
}
impl std::error::Error for Error {}
impl From<spite_heap::Error> for Error {
    fn from(error: spite_heap::Error) -> Self {
        Self::Heap(error)
    }
}

/// Optional work and integer-magnitude limits shared by object operations.
/// Work covers prototype hops, property scans, element codecs, and value copies.
#[derive(Debug)]
pub struct Budget {
    remaining: Option<usize>,
    max_bigint_bits: Option<usize>,
}

impl Budget {
    /// Creates an object-operation budget.
    #[must_use]
    pub fn new(work: usize) -> Self {
        Self::with_work_limit(Some(work))
    }

    /// Creates an object-operation budget with an optional work limit.
    /// `None` disables work accounting; storage and identity checks still apply.
    #[must_use]
    pub fn with_work_limit(work: Option<usize>) -> Self {
        Self::with_limits(None, work)
    }

    /// Creates a budget sharing optional integer-magnitude and object-work limits.
    #[must_use]
    pub fn with_limits(max_bigint_bits: Option<usize>, work: Option<usize>) -> Self {
        Self {
            remaining: work,
            max_bigint_bits,
        }
    }

    /// Returns the unconsumed work units, or `None` when work is unlimited.
    #[must_use]
    pub fn remaining_work(&self) -> Option<usize> {
        self.remaining
    }

    pub(crate) fn charge(&mut self, work: usize) -> Result<(), Error> {
        if let Some(remaining) = &mut self.remaining {
            *remaining = remaining.checked_sub(work).ok_or(Error::WorkLimit)?;
        }
        Ok(())
    }

    pub(crate) fn integer<T>(
        &mut self,
        work: impl FnOnce(&mut spite_bigint::Budget) -> Result<T, spite_bigint::Error>,
    ) -> Result<T, Error> {
        let mut budget = spite_bigint::Budget::with_limits(self.max_bigint_bits, self.remaining);
        let result = work(&mut budget);
        self.remaining = budget.remaining_work();
        result.map_err(Error::Integer)
    }

    pub(super) fn lookup<'key>(
        &mut self,
        object: &OrdinaryObject,
        key: impl Into<PropertyKeyRef<'key>>,
    ) -> Result<(), Error> {
        if self.remaining.is_none() {
            return Ok(());
        }
        let key = key.into();
        let comparisons = key
            .as_string()
            .map_or(0, JsString::len)
            .checked_add(1)
            .and_then(|units| units.checked_mul(object.property_count()))
            .and_then(|units| units.checked_add(1))
            .ok_or(Error::WorkLimit)?;
        self.charge(comparisons)
    }

    pub(crate) fn value(&mut self, value: &Value) -> Result<(), Error> {
        let size = match value {
            Value::String(value) => value.len(),
            Value::BigInt(value) => value.bit_length().div_ceil(32),
            Value::Undefined
            | Value::Null
            | Value::Boolean(_)
            | Value::Number(_)
            | Value::Symbol(_)
            | Value::Object(_) => 1,
        };
        self.charge(size)
    }
}

/// A property lookup result, performed after releasing storage borrows.
#[derive(Clone, Debug, PartialEq)]
pub enum GetAction {
    /// Return the supplied data value (or undefined for an absent getter).
    Value(Value),
    /// Call this getter with the original receiver and no arguments.
    Call(Handle),
}

pub(crate) enum GetStep {
    Complete(GetAction),
    Proxy,
    Namespace(Option<ModuleBinding>),
    Prototype {
        target: Option<Handle>,
        is_global: bool,
    },
}

/// A property write result or continuation outside storage borrows.
#[derive(Clone, Debug, PartialEq)]
pub enum SetAction {
    /// The write completed or was rejected, without invoking a setter.
    Done(bool),
    /// Call this setter with the original receiver and assigned value, then return true.
    Call(Handle),
    /// Define this Array receiver's length after performing ArraySetLength's
    /// numeric conversions on the originally assigned value outside storage.
    ArrayLength(Handle),
    /// Convert this assigned value in its Realm, then recheck and write the element.
    TypedArrayElement {
        /// The integer-indexed target whose receiver is itself.
        target: Handle,
        /// The canonical numeric index, including invalid indices.
        index: f64,
        /// The original value, before observable numeric coercion.
        value: Value,
    },
}

enum FoundProperty<'a> {
    Stored(Handle, &'a Property),
    Element(Handle, f64),
}

/// An object heap that validates prototypes and prevents their cycles.
///
/// Allocation and internal methods never trigger collection. Returned handles
/// are unrooted: retain a `Root` or include each live host/interpreter handle in
/// the explicit collection roots. Accessor calls are returned as actions for
/// the evaluator; storage never executes JavaScript under a heap borrow.
#[derive(Debug)]
pub struct Objects {
    heap: Heap<Entry>,
    max_properties: Option<usize>,
    roots: Vec<Weak<Handle>>,
    pub(super) active_realm: Option<crate::realm_record::RealmHandle>,
    // One-way: only a committed private WeakMap Symbol insertion/overwrite
    // sets this. Never reset it after deletion or collection.
    pub(super) symbol_keys_ever_stored: bool,
    // Actual jobs strongly root only registries already marked by collection.
    pub(super) finalization_jobs: Vec<Handle>,
    pub(super) finalization_active_held: Option<Handle>,
    pub(super) finalization_registries_ever_stored: bool,
}

impl Objects {
    /// Creates an empty heap with slot and per-object property limits.
    #[must_use]
    pub fn new(max_entries: usize, max_properties: usize) -> Self {
        Self::with_limits(Some(max_entries), Some(max_properties))
    }

    /// Creates an empty heap with optional slot and per-object property limits.
    #[must_use]
    pub fn with_limits(max_entries: Option<usize>, max_properties: Option<usize>) -> Self {
        Self {
            heap: Heap::with_capacity_limit(max_entries),
            max_properties,
            roots: Vec::new(),
            active_realm: None,
            symbol_keys_ever_stored: false,
            finalization_jobs: Vec::new(),
            finalization_active_held: None,
            finalization_registries_ever_stored: false,
        }
    }

    /// Allocates an extensible object after validating its prototype.
    pub fn create(&mut self, prototype: Option<&Handle>) -> Result<Handle, Error> {
        if let Some(prototype) = prototype {
            self.inspect(prototype)?;
        }
        Ok(self
            .heap
            .insert(Entry::Object(OrdinaryObject::with_property_limit(
                prototype.cloned(),
                self.max_properties,
            )))?)
    }

    /// Creates a sparse Array exotic object with the supplied logical length.
    ///
    /// Holes allocate no indexed properties. The fixed length descriptor counts
    /// against property capacity. This storage API accepts only validated u32
    /// lengths; JavaScript constructor/coercion rules belong to the Realm layer.
    pub fn create_array(
        &mut self,
        prototype: Option<&Handle>,
        length: u32,
        budget: &mut Budget,
    ) -> Result<Handle, Error> {
        if let Some(prototype) = prototype {
            self.inspect(prototype)?;
        }
        budget.charge(1)?;
        let mut record =
            OrdinaryObject::with_property_limit(prototype.cloned(), self.max_properties);
        record
            .define_own_property(
                JsString::from("length"),
                DataDescriptor {
                    value: Some(Value::Number(f64::from(length))),
                    writable: Some(true),
                    enumerable: Some(false),
                    configurable: Some(false),
                },
            )
            .map_err(|_| Error::PropertyLimit)?;
        record.array = true;
        record.dense_index_start = None;
        Ok(self.heap.insert(Entry::Object(record))?)
    }

    /// Initializes all indexed elements of an unexposed fresh Array.
    /// Validates value edges and preserves ordinary descriptor/length invariants.
    pub(crate) fn initialize_array_elements(
        &mut self,
        array: &Handle,
        values: Vec<Value>,
        budget: &mut Budget,
    ) -> Result<(), Error> {
        self.inspect(array)?;
        for value in &values {
            if let Value::Object(handle) = value {
                self.inspect(handle)?;
            }
        }
        self.object_mut(array)?
            .initialize_array_elements(values, budget)
    }

    pub(crate) fn create_builtin(
        &mut self,
        prototype: &Handle,
        builtin: Builtin,
    ) -> Result<Handle, Error> {
        self.inspect(prototype)?;
        let mut object =
            OrdinaryObject::with_property_limit(Some(prototype.clone()), self.max_properties);
        object.realm = self.active_function_realm()?;
        object.callable = Some(Callable::Builtin(builtin));
        object.constructible = matches!(
            builtin,
            Builtin::GlobalMetadataConstructor(_)
                | Builtin::ArrayBuffer
                | Builtin::TypedArray(_)
                | Builtin::TypedArrayAbstract
                | Builtin::DataView
                | Builtin::Set
                | Builtin::DisposableStack(_)
                | Builtin::WeakSet
                | Builtin::WeakMap
                | Builtin::Map
                | Builtin::Boolean
                | Builtin::BigInt
                | Builtin::Symbol
                | Builtin::Date
                | Builtin::RegExp
                | Builtin::Function
                | Builtin::AsyncFunction
                | Builtin::GeneratorFunction
                | Builtin::AsyncGeneratorFunction
                | Builtin::Iterator
                | Builtin::Number
                | Builtin::Array(ArrayBuiltin::Constructor)
                | Builtin::String(StringBuiltin::Constructor)
                | Builtin::Object
                | Builtin::Error(_)
        );
        Ok(self.heap.insert(Entry::Object(object))?)
    }

    pub(crate) fn create_raw_json(&mut self) -> Result<Handle, Error> {
        let mut object = OrdinaryObject::with_property_limit(None, self.max_properties);
        object.raw_json = true;
        Ok(self.heap.insert(Entry::Object(object))?)
    }

    pub(crate) fn create_error(&mut self, prototype: &Handle) -> Result<Handle, Error> {
        self.inspect(prototype)?;
        let mut object =
            OrdinaryObject::with_property_limit(Some(prototype.clone()), self.max_properties);
        object.error_data = true;
        Ok(self.heap.insert(Entry::Object(object))?)
    }

    pub(crate) fn create_boolean(
        &mut self,
        prototype: &Handle,
        value: bool,
    ) -> Result<Handle, Error> {
        self.create_wrapper(prototype, PrimitiveData::Boolean(value))
    }

    pub(crate) fn create_number(
        &mut self,
        prototype: &Handle,
        value: f64,
    ) -> Result<Handle, Error> {
        self.create_wrapper(prototype, PrimitiveData::Number(value))
    }

    pub(crate) fn create_date(&mut self, prototype: &Handle, value: f64) -> Result<Handle, Error> {
        self.inspect(prototype)?;
        let mut object =
            OrdinaryObject::with_property_limit(Some(prototype.clone()), self.max_properties);
        object.date_value = Some(Box::new(spite_core::date::time_clip(value)));
        Ok(self.heap.insert(Entry::Object(object))?)
    }

    pub(crate) fn set_date_value(&mut self, object: &Handle, value: f64) -> Result<(), Error> {
        let slot = self
            .object_mut(object)?
            .date_value
            .as_mut()
            .ok_or(Error::WrongKind)?;
        **slot = spite_core::date::time_clip(value);
        Ok(())
    }

    pub(crate) fn create_symbol(
        &mut self,
        prototype: &Handle,
        value: JsSymbol,
    ) -> Result<Handle, Error> {
        self.create_wrapper(prototype, PrimitiveData::Symbol(value))
    }

    pub(crate) fn create_bigint(
        &mut self,
        prototype: &Handle,
        value: BigInt,
    ) -> Result<Handle, Error> {
        self.create_wrapper(prototype, PrimitiveData::BigInt(value))
    }

    fn create_wrapper(
        &mut self,
        prototype: &Handle,
        value: PrimitiveData,
    ) -> Result<Handle, Error> {
        self.inspect(prototype)?;
        let mut object =
            OrdinaryObject::with_property_limit(Some(prototype.clone()), self.max_properties);
        object.primitive_data = Some(value);
        Ok(self.heap.insert(Entry::Object(object))?)
    }

    pub(crate) fn create_string(
        &mut self,
        prototype: &Handle,
        value: JsString,
        budget: &mut Budget,
    ) -> Result<Handle, Error> {
        self.inspect(prototype)?;
        // StringCreate (10.4.3.4): materialize immutable index descriptors so
        // ordinary descriptor validation enforces the exotic invariants. Each
        // index consumes the same property limit as an ordinary own property.
        if self
            .max_properties
            .is_some_and(|limit| value.len() >= limit)
        {
            return Err(Error::PropertyLimit);
        }
        budget.charge(value.len())?;
        let mut object =
            OrdinaryObject::with_property_limit(Some(prototype.clone()), self.max_properties);
        let count = value.len().checked_add(1).ok_or(Error::PropertyLimit)?;
        // StringCreate populates indices and its trailing length directly.
        object.dense_index_start = None;
        object
            .properties
            .try_reserve_exact(count)
            .map_err(|_| Error::PropertyLimit)?;
        for (index, &unit) in value.code_units().iter().enumerate() {
            let key = JsString::from_index(index as u64);
            budget.charge(key.len() + 1)?;
            // Fresh keys are unique. Their order also places every String
            // index before length, including indices beyond the array range.
            object.properties.push((
                key.into(),
                Property::Data(DataProperty {
                    value: Value::String(JsString::from([unit])),
                    writable: false,
                    enumerable: true,
                    configurable: false,
                }),
            ));
        }
        budget.charge(1)?;
        object.properties.push((
            PropertyKey::from("length"),
            Property::Data(DataProperty {
                value: Value::Number(value.len() as f64),
                writable: false,
                enumerable: false,
                configurable: false,
            }),
        ));
        object.primitive_data = Some(PrimitiveData::String(value));
        Ok(self.heap.insert(Entry::Object(object))?)
    }

    pub(crate) fn create_arrow(
        &mut self,
        prototype: &Handle,
        arrow: ScriptFunction,
    ) -> Result<Handle, Error> {
        self.inspect(prototype)?;
        self.environment(&arrow.environment)?;
        if let Some(module) = &arrow.module {
            self.module_realm(module)?;
        }
        let mut object =
            OrdinaryObject::with_property_limit(Some(prototype.clone()), self.max_properties);
        object.realm = self.active_function_realm()?;
        object.callable = Some(Callable::Arrow(arrow));
        Ok(self.heap.insert(Entry::Object(object))?)
    }

    pub(crate) fn create_ordinary_function(
        &mut self,
        prototype: &Handle,
        function: ScriptFunction,
    ) -> Result<Handle, Error> {
        self.inspect(prototype)?;
        self.environment(&function.environment)?;
        if let Some(module) = &function.module {
            self.module_realm(module)?;
        }
        let mut object =
            OrdinaryObject::with_property_limit(Some(prototype.clone()), self.max_properties);
        object.constructible = function.kind == spite_parser::ast::FunctionKind::Ordinary;
        object.realm = self.active_function_realm()?;
        object.callable = Some(Callable::Ordinary(function));
        Ok(self.heap.insert(Entry::Object(object))?)
    }

    pub(crate) fn create_method(
        &mut self,
        prototype: &Handle,
        method: MethodFunction,
    ) -> Result<Handle, Error> {
        self.inspect(prototype)?;
        self.inspect(&method.home_object)?;
        self.environment(&method.code.environment)?;
        if let Some(module) = &method.code.module {
            self.module_realm(module)?;
        }
        let mut object =
            OrdinaryObject::with_property_limit(Some(prototype.clone()), self.max_properties);
        object.realm = self.active_function_realm()?;
        object.callable = Some(Callable::Method(Box::new(method)));
        Ok(self.heap.insert(Entry::Object(object))?)
    }

    pub(crate) fn make_class_constructor(
        &mut self,
        function: &Handle,
        home_object: &Handle,
        derived: bool,
        default: bool,
    ) -> Result<(), Error> {
        // Validate every edge and the function kind before changing the object.
        self.inspect(home_object)?;
        let object = self.object_mut(function)?;
        if !matches!(object.callable, Some(Callable::Ordinary(_))) {
            return Err(Error::WrongKind);
        }
        let Some(Callable::Ordinary(code)) = object.callable.take() else {
            unreachable!("validated ordinary function");
        };
        object.callable = Some(Callable::ClassConstructor(Box::new(
            crate::function::ClassConstructor {
                method: MethodFunction {
                    code,
                    home_object: home_object.clone(),
                },
                derived,
                default,
                elements: Default::default(),
            },
        )));
        Ok(())
    }

    pub(crate) fn set_class_fields(
        &mut self,
        function: &Handle,
        fields: std::rc::Rc<[crate::function::ClassField]>,
        budget: &mut Budget,
    ) -> Result<(), Error> {
        for field in fields.iter() {
            budget.charge(1)?;
            if let Some(initializer) = &field.initializer {
                self.environment(&initializer.environment)?;
                self.inspect(&initializer.home_object)?;
                if let Some(module) = &initializer.module {
                    self.module_realm(module)?;
                }
            }
        }
        let Some(Callable::ClassConstructor(class)) = &mut self.object_mut(function)?.callable
        else {
            return Err(Error::WrongKind);
        };
        class.elements.fields = fields;
        Ok(())
    }

    pub(crate) fn set_class_private_methods(
        &mut self,
        function: &Handle,
        methods: std::rc::Rc<[crate::private::PrivateMethod]>,
        budget: &mut Budget,
    ) -> Result<(), Error> {
        for method in methods.iter() {
            self.check_private_method(&method.kind, budget)?;
        }
        let Some(Callable::ClassConstructor(class)) = &mut self.object_mut(function)?.callable
        else {
            return Err(Error::WrongKind);
        };
        class.elements.private_methods = methods;
        Ok(())
    }

    pub(crate) fn create_bound(
        &mut self,
        bound: BoundFunction,
        budget: &mut Budget,
    ) -> Result<Handle, Error> {
        budget.charge(1)?;
        let target = self.inspect(&bound.target)?;
        if target.is_proxy() {
            return Err(Error::RequiresRuntime);
        }
        if !target.is_callable() {
            return Err(Error::NotCallable);
        }
        let prototype = target.prototype().cloned();
        let constructible = target.is_constructor();
        self.create_bound_record(bound, prototype, constructible, budget)
    }

    // BoundFunctionCreate observes [[GetPrototypeOf]] in the Realm before this
    // allocation (10.4.1.3); never read a Proxy's physical prototype here.
    pub(crate) fn create_bound_with_prototype(
        &mut self,
        bound: BoundFunction,
        prototype: Option<&Handle>,
        budget: &mut Budget,
    ) -> Result<Handle, Error> {
        budget.charge(1)?;
        let target = self.inspect(&bound.target)?;
        if !target.is_callable() {
            return Err(Error::NotCallable);
        }
        let constructible = target.is_constructor();
        if let Some(prototype) = prototype {
            self.inspect(prototype)?;
        }
        self.create_bound_record(bound, prototype.cloned(), constructible, budget)
    }

    fn create_bound_record(
        &mut self,
        bound: BoundFunction,
        prototype: Option<Handle>,
        constructible: bool,
        budget: &mut Budget,
    ) -> Result<Handle, Error> {
        for value in std::iter::once(&bound.this).chain(&bound.arguments) {
            budget.charge(1)?;
            if let Value::Object(handle) = value {
                self.inspect(handle)?;
            }
        }
        let mut object = OrdinaryObject::with_property_limit(prototype, self.max_properties);
        object.callable = Some(Callable::Bound(bound));
        object.constructible = constructible;
        Ok(self.heap.insert(Entry::Object(object))?)
    }

    pub(crate) fn create_proxy(
        &mut self,
        target: &Handle,
        handler: &Handle,
        budget: &mut Budget,
    ) -> Result<Handle, Error> {
        let target_record = self.inspect(target)?;
        let callable = target_record.is_callable();
        let constructible = target_record.is_constructor();
        self.inspect(handler)?;
        budget.charge(3)?;
        let mut record = OrdinaryObject::with_property_limit(None, self.max_properties);
        record.proxy = Some(super::proxy::ProxyData {
            snapshot: Some(super::ProxySnapshot {
                target: target.clone(),
                handler: handler.clone(),
            }),
            callable,
        });
        record.constructible = constructible;
        Ok(self.heap.insert(Entry::Object(record))?)
    }

    pub(crate) fn create_proxy_revoker(
        &mut self,
        function_prototype: &Handle,
        proxy: &Handle,
        budget: &mut Budget,
    ) -> Result<Handle, Error> {
        if !self.inspect(proxy)?.is_proxy() {
            return Err(Error::WrongKind);
        }
        self.inspect(function_prototype)?;
        budget.charge(2)?;
        let mut record = OrdinaryObject::with_property_limit(
            Some(function_prototype.clone()),
            self.max_properties,
        );
        record.realm = self.active_function_realm()?;
        record.callable = Some(Callable::ProxyRevoker(Some(proxy.clone())));
        Ok(self.heap.insert(Entry::Object(record))?)
    }

    pub(crate) fn create_promise_capability_executor(
        &mut self,
        prototype: &Handle,
        capability: &Handle,
    ) -> Result<Handle, Error> {
        self.inspect(prototype)?;
        self.inspect(capability)?;
        let mut record =
            OrdinaryObject::with_property_limit(Some(prototype.clone()), self.max_properties);
        record.realm = self.active_function_realm()?;
        record.callable = Some(Callable::PromiseCapabilityExecutor(capability.clone()));
        Ok(self.heap.insert(Entry::Object(record))?)
    }

    pub(crate) fn create_promise_resolving_cell(
        &mut self,
        promise: &Handle,
        budget: &mut Budget,
    ) -> Result<PromiseResolvingCell, Error> {
        budget.charge(1)?;
        if self.inspect(promise)?.promise_state().is_none() {
            return Err(Error::WrongKind);
        }
        let entry = Entry::PromiseResolvingCell(Some(promise.clone()));
        Ok(PromiseResolvingCell(self.heap.insert(entry)?))
    }

    pub(crate) fn take_promise_to_resolve(
        &mut self,
        cell: &PromiseResolvingCell,
        budget: &mut Budget,
    ) -> Result<Option<Handle>, Error> {
        budget.charge(1)?;
        let Entry::PromiseResolvingCell(promise) = self.heap.get_mut(&cell.0)? else {
            return Err(Error::WrongKind);
        };
        Ok(promise.take())
    }

    pub(crate) fn create_promise_resolving_function(
        &mut self,
        prototype: &Handle,
        cell: &PromiseResolvingCell,
        resolve: bool,
    ) -> Result<Handle, Error> {
        self.inspect(prototype)?;
        if !matches!(self.heap.get(&cell.0)?, Entry::PromiseResolvingCell(_)) {
            return Err(Error::WrongKind);
        }
        let mut record =
            OrdinaryObject::with_property_limit(Some(prototype.clone()), self.max_properties);
        record.realm = self.active_function_realm()?;
        record.callable = Some(Callable::PromiseResolvingFunction {
            cell: cell.clone(),
            resolve,
        });
        Ok(self.heap.insert(Entry::Object(record))?)
    }

    pub(crate) fn create_promise_finally_function(
        &mut self,
        prototype: &Handle,
        cell: &Handle,
        kind: crate::function::PromiseFinallyKind,
    ) -> Result<Handle, Error> {
        self.inspect(prototype)?;
        self.inspect(cell)?;
        let mut record =
            OrdinaryObject::with_property_limit(Some(prototype.clone()), self.max_properties);
        record.realm = self.active_function_realm()?;
        record.callable = Some(Callable::PromiseFinally {
            cell: cell.clone(),
            kind,
        });
        Ok(self.heap.insert(Entry::Object(record))?)
    }

    pub(crate) fn create_object_prototype(&mut self) -> Result<Handle, Error> {
        let mut object = OrdinaryObject::with_property_limit(None, self.max_properties);
        object.immutable_prototype = true;
        Ok(self.heap.insert(Entry::Object(object))?)
    }

    pub(crate) fn create_async_from_sync_unwrap(
        &mut self,
        prototype: &Handle,
        done: bool,
    ) -> Result<Handle, Error> {
        let function = self.create(Some(prototype))?;
        self.initialize_callable(&function, Callable::AsyncFromSyncUnwrap { done })?;
        Ok(function)
    }

    pub(crate) fn create_async_from_sync_close(
        &mut self,
        prototype: &Handle,
        iterator: &Handle,
    ) -> Result<Handle, Error> {
        self.inspect(iterator)?;
        let function = self.create(Some(prototype))?;
        self.initialize_callable(&function, Callable::AsyncFromSyncClose(iterator.clone()))?;
        Ok(function)
    }

    pub(crate) fn create_async_resume(
        &mut self,
        prototype: &Handle,
        state: &Handle,
        kind: crate::function::async_native::AsyncResumeKind,
        fulfilled: bool,
    ) -> Result<Handle, Error> {
        self.inspect(prototype)?;
        self.inspect(state)?;
        let function = self.create(Some(prototype))?;
        self.initialize_callable(
            &function,
            Callable::AsyncResume {
                state: state.clone(),
                kind,
                fulfilled,
            },
        )?;
        Ok(function)
    }

    /// Borrows a record for host inspection without traversing prototypes.
    pub fn inspect(&self, object: &Handle) -> Result<&OrdinaryObject, Error> {
        match self.heap.get(object)? {
            Entry::Object(object) => Ok(object),
            Entry::Environment(_) | Entry::PromiseResolvingCell(_) => Err(Error::WrongKind),
        }
    }

    pub(super) fn object_mut(&mut self, object: &Handle) -> Result<&mut OrdinaryObject, Error> {
        match self.heap.get_mut(object)? {
            Entry::Object(object) => Ok(object),
            Entry::Environment(_) | Entry::PromiseResolvingCell(_) => Err(Error::WrongKind),
        }
    }

    pub(crate) fn create_arguments(&mut self, prototype: &Handle) -> Result<Handle, Error> {
        self.inspect(prototype)?;
        let mut object =
            OrdinaryObject::with_property_limit(Some(prototype.clone()), self.max_properties);
        object.arguments = true;
        Ok(self.heap.insert(Entry::Object(object))?)
    }

    pub(crate) fn create_function_environment(
        &mut self,
        outer: EnvironmentHandle,
        bindings: Bindings,
        this: Value,
        context: crate::environment::FunctionContext,
        budget: &mut Budget,
    ) -> Result<EnvironmentHandle, Error> {
        budget.value(&this)?;
        if let Value::Object(handle) = &this {
            self.inspect(handle)?;
        }
        if let Some(target) = &context.new_target {
            budget.charge(1)?;
            if !self.inspect(target)?.is_constructor() {
                return Err(Error::WrongKind);
            }
        }
        if let Some(home) = &context.home_object {
            budget.charge(1)?;
            self.inspect(home)?;
        }
        if let Some(constructor) = &context.derived_constructor {
            budget.charge(1)?;
            if !self.inspect(constructor)?.is_constructor() {
                return Err(Error::WrongKind);
            }
        }
        let environment = self.create_environment(Some(outer), bindings, budget)?;
        let record = self.environment_mut(&environment)?;
        record.this = Some(if context.derived_constructor.is_some() {
            crate::environment::ThisBinding::Uninitialized
        } else {
            crate::environment::ThisBinding::Initialized(this)
        });
        record.new_target = context.new_target;
        record.home_object = context.home_object;
        record.derived_constructor = context.derived_constructor;
        record.class_field_initializer = context.class_field_initializer;
        Ok(environment)
    }

    pub(crate) fn create_with_environment(
        &mut self,
        outer: Option<EnvironmentHandle>,
        object: Handle,
        budget: &mut Budget,
    ) -> Result<EnvironmentHandle, Error> {
        budget.charge(1)?;
        self.inspect(&object)?;
        let environment = self.create_environment(outer, Bindings::default(), budget)?;
        self.environment_mut(&environment)?.binding_object = Some(object);
        Ok(environment)
    }

    pub(crate) fn create_environment(
        &mut self,
        outer: Option<EnvironmentHandle>,
        bindings: Bindings,
        budget: &mut Budget,
    ) -> Result<EnvironmentHandle, Error> {
        if let Some(outer) = &outer {
            self.environment(outer)?;
        }
        for binding in bindings.values() {
            budget.charge(1)?;
            if let Some(Value::Object(handle)) = &binding.value {
                self.inspect(handle)?;
            }
        }
        Ok(EnvironmentHandle(self.heap.insert(Entry::Environment(
            EnvironmentEntry {
                realm: None,
                environment: Environment {
                    outer,
                    bindings,
                    imports: BTreeMap::new(),
                    private_names: BTreeMap::new(),
                    binding_object: None,
                    #[cfg(feature = "annex_b")]
                    is_catch_parameter: false,
                    this: None,
                    new_target: None,
                    home_object: None,
                    derived_constructor: None,
                    class_field_initializer: false,
                    disposable_resources: None,
                },
            },
        ))?))
    }

    pub(crate) fn environment(&self, handle: &EnvironmentHandle) -> Result<&Environment, Error> {
        match self.heap.get(&handle.0)? {
            Entry::Environment(environment) => Ok(&environment.environment),
            Entry::Object(_) | Entry::PromiseResolvingCell(_) => Err(Error::WrongKind),
        }
    }

    pub(crate) fn environment_mut(
        &mut self,
        handle: &EnvironmentHandle,
    ) -> Result<&mut Environment, Error> {
        match self.heap.get_mut(&handle.0)? {
            Entry::Environment(environment) => Ok(&mut environment.environment),
            Entry::Object(_) | Entry::PromiseResolvingCell(_) => Err(Error::WrongKind),
        }
    }

    pub(crate) fn register_realm(
        &mut self,
        environment: &EnvironmentHandle,
    ) -> Result<RealmHandle, Error> {
        let Entry::Environment(entry) = self.heap.get_mut(&environment.0)? else {
            return Err(Error::WrongKind);
        };
        match entry.realm {
            None => entry.realm = Some(RealmStorage::Active),
            Some(RealmStorage::Active) => {}
            Some(RealmStorage::Inactive(_)) => return Err(Error::WrongKind),
        }
        Ok(RealmHandle(environment.0.clone()))
    }

    pub(crate) fn realm_for_environment(
        &self,
        environment: &EnvironmentHandle,
    ) -> Result<RealmHandle, Error> {
        let realm = RealmHandle(environment.0.clone());
        self.realm_storage(&realm)?;
        Ok(realm)
    }

    fn realm_storage(&self, realm: &RealmHandle) -> Result<&RealmStorage, Error> {
        let Entry::Environment(entry) = self.heap.get(&realm.0)? else {
            return Err(Error::WrongKind);
        };
        entry.realm.as_ref().ok_or(Error::WrongKind)
    }

    fn realm_storage_mut(&mut self, realm: &RealmHandle) -> Result<&mut RealmStorage, Error> {
        let Entry::Environment(entry) = self.heap.get_mut(&realm.0)? else {
            return Err(Error::WrongKind);
        };
        entry.realm.as_mut().ok_or(Error::WrongKind)
    }

    pub(crate) fn is_active_realm(&self, realm: &RealmHandle) -> Result<bool, Error> {
        Ok(matches!(self.realm_storage(realm)?, RealmStorage::Active))
    }

    pub(crate) fn inactive_realm(&self, realm: &RealmHandle) -> Result<&RealmRecord, Error> {
        match self.realm_storage(realm)? {
            RealmStorage::Inactive(record) => Ok(record),
            RealmStorage::Active => Err(Error::WrongKind),
        }
    }

    pub(crate) fn store_inactive_realm(
        &mut self,
        realm: &RealmHandle,
        record: Box<RealmRecord>,
    ) -> Result<(), Error> {
        let storage = self.realm_storage_mut(realm)?;
        if !matches!(storage, RealmStorage::Active) || record.identity.as_ref() != Some(realm) {
            return Err(Error::WrongKind);
        }
        *storage = RealmStorage::Inactive(record);
        Ok(())
    }

    pub(crate) fn take_inactive_realm(
        &mut self,
        realm: &RealmHandle,
    ) -> Result<Box<RealmRecord>, Error> {
        let storage = self.realm_storage_mut(realm)?;
        if !matches!(storage, RealmStorage::Inactive(_)) {
            return Err(Error::WrongKind);
        }
        let RealmStorage::Inactive(record) = std::mem::replace(storage, RealmStorage::Active)
        else {
            unreachable!("validated inactive Realm");
        };
        Ok(record)
    }

    pub(super) fn validate_realm(&self, realm: &RealmHandle) -> Result<(), Error> {
        self.realm_storage(realm).map(|_| ())
    }

    /// Retains an object across collections, validating ownership and liveness.
    ///
    /// Repeated roots of the same object share a token. Expired registry entries
    /// are reused, so the registry cannot exceed the heap's slot capacity. Work
    /// exhaustion creates no root and leaves existing root lifetimes unchanged.
    pub fn root(&mut self, object: &Handle, budget: &mut Budget) -> Result<Root, Error> {
        self.inspect(object)?;
        budget.charge(self.roots.len().checked_add(1).ok_or(Error::WorkLimit)?)?;
        let mut empty = None;
        for (index, entry) in self.roots.iter().enumerate() {
            if let Some(handle) = entry.upgrade() {
                if handle.as_ref() == object {
                    return Ok(Root { handle });
                }
            } else if empty.is_none() {
                empty = Some(index);
            }
        }
        let handle = Rc::new(object.clone());
        let entry = Rc::downgrade(&handle);
        if let Some(index) = empty {
            self.roots[index] = entry;
        } else {
            self.roots.push(entry);
        }
        Ok(Root { handle })
    }

    /// Prevents extensions, returning false when a TypedArray's indices can change.
    /// Rejection preserves extensibility and existing property attributes.
    pub fn prevent_extensions(&mut self, object: &Handle) -> Result<bool, Error> {
        let record = self.inspect(object)?;
        if record.is_proxy() {
            return Err(Error::RequiresRuntime);
        }
        if let Some(data) = record.typed_array_data() {
            let buffer = self
                .inspect(data.buffer())?
                .buffer_info()?
                .ok_or(Error::WrongKind)?;
            // IsTypedArrayFixedLength (10.4.5): fixed views over growable
            // shared buffers cannot gain, lose or regain indexed properties.
            if data.array_length().is_none() || (buffer.is_resizable() && !buffer.shared) {
                return Ok(false);
            }
        }
        self.object_mut(object)?.prevent_extensions();
        Ok(true)
    }

    /// Applies OrdinarySetPrototypeOf (10.1.2.1), returning false on rejection.
    ///
    /// A same-prototype request succeeds even for a non-extensible object.
    /// Budget exhaustion or a cycle leaves the existing prototype unchanged.
    pub fn set_prototype(
        &mut self,
        object: &Handle,
        prototype: Option<&Handle>,
        budget: &mut Budget,
    ) -> Result<bool, Error> {
        budget.charge(1)?;
        let current = self.inspect(object)?;
        if current.is_proxy() {
            return Err(Error::RequiresRuntime);
        }
        if let Some(prototype) = prototype {
            self.inspect(prototype)?;
        }
        if current.prototype() == prototype {
            return Ok(true);
        }
        if !current.is_extensible() || current.immutable_prototype {
            return Ok(false);
        }
        let mut next = prototype;
        while let Some(parent) = next {
            budget.charge(1)?;
            if parent == object {
                return Ok(false);
            }
            let record = self.inspect(parent)?;
            // 10.1.2.1 stops when [[GetPrototypeOf]] is not the ordinary method,
            // including a revoked Proxy; it does not invoke or validate it.
            if record.is_proxy() {
                break;
            }
            next = record.prototype();
        }
        self.object_mut(object)?.prototype = prototype.cloned();
        Ok(true)
    }

    /// Appends an already deduplicated key to a fresh extensible ordinary object.
    /// The caller must exclude exotic objects and existing keys. This is used
    /// after GroupBy has established distinct keys, without executing user code.
    pub(crate) fn append_unique_data_property(
        &mut self,
        object: &Handle,
        key: PropertyKey,
        value: Value,
        budget: &mut Budget,
    ) -> Result<(), Error> {
        if let Value::Object(handle) = &value {
            self.inspect(handle)?;
        }
        budget.value(&value)?;
        self.object_mut(object)?
            .append_unique_property(
                key,
                Property::Data(DataProperty {
                    value,
                    writable: true,
                    enumerable: true,
                    configurable: true,
                }),
            )
            .map_err(|_| Error::PropertyLimit)
    }

    /// Applies an own descriptor, validating value edges and accessor callability.
    ///
    /// Array length values must already be Numbers in the u32 range; this storage
    /// layer cannot execute the observable ArraySetLength conversions. Array
    /// truncation can return false after deleting higher configurable elements.
    /// TypedArray element values must already have the matching numeric type;
    /// callers needing observable coercion first use its definition continuation.
    pub fn define(
        &mut self,
        object: &Handle,
        key: impl Into<PropertyKey>,
        descriptor: impl Into<PropertyDescriptor>,
        budget: &mut Budget,
    ) -> Result<bool, Error> {
        let key = key.into();
        let mut descriptor = descriptor.into().normalize();
        let record = self.inspect(object)?;
        if record.is_proxy() {
            return Err(Error::RequiresRuntime);
        }
        if record.namespace_has_export((&key).into(), budget)? {
            return Err(Error::RequiresRuntime);
        };
        if record.typed_array_data().is_some() {
            match self.typed_array_define_action(object, &key, &descriptor, budget)? {
                super::TypedArrayDefineAction::Ordinary => {}
                super::TypedArrayDefineAction::Done(allowed) => return Ok(allowed),
                super::TypedArrayDefineAction::Element { index } => {
                    let DescriptorKind::Data {
                        value: Some(value), ..
                    } = descriptor.kind
                    else {
                        unreachable!("element definition requires a value")
                    };
                    self.typed_array_set_element(object, index, value, budget)?;
                    return Ok(true);
                }
            }
        }
        budget.lookup(record, &key)?;
        let mapping = self.mapped_target(object, &key, budget)?;
        // Prepare copies and charge all work before changing either the ordinary
        // descriptor or its aliased environment cell (10.4.4.2).
        let mapped_value = if mapping.is_some() {
            if let DescriptorKind::Data {
                value: Some(value), ..
            } = &descriptor.kind
            {
                budget.value(value)?;
                Some(value.clone())
            } else {
                None
            }
        } else {
            None
        };
        let detach = mapping.is_some()
            && matches!(
                descriptor.kind,
                DescriptorKind::Accessor { .. }
                    | DescriptorKind::Data {
                        writable: Some(false),
                        ..
                    }
            );
        if mapping.is_some()
            && let DescriptorKind::Data {
                value: None,
                writable: Some(false),
            } = &descriptor.kind
        {
            let value = self
                .mapped_value(record, &key, budget)?
                .expect("existing mapping");
            budget.value(value)?;
            descriptor.kind = DescriptorKind::Data {
                value: Some(value.clone()),
                writable: Some(false),
            };
        }
        match &descriptor.kind {
            DescriptorKind::Data {
                value: Some(value), ..
            } => {
                if let Value::Object(handle) = value {
                    self.inspect(handle)?;
                }
                budget.value(value)?;
            }
            DescriptorKind::Accessor { get, set } => {
                for handle in [get, set].into_iter().flatten().flatten() {
                    budget.charge(1)?;
                    if !self.inspect(handle)?.is_callable() {
                        return Err(Error::NotCallable);
                    }
                }
            }
            _ => {}
        }
        let record = self.inspect(object)?;
        let array_length = record.prepare_array_definition(&key, &descriptor, budget)?;
        let record = self.object_mut(object)?;
        let allowed = if record.is_array() {
            record.define_array_property(key, descriptor, array_length)
        } else {
            record.define_own_property(key, descriptor)
        }
        .map_err(|_| Error::PropertyLimit)?;
        if allowed && let Some((environment, name, index)) = mapping {
            if let Some(value) = mapped_value {
                self.environment_mut(&environment)?
                    .bindings
                    .get_mut(&name)
                    .ok_or(Error::WrongKind)?
                    .value = Some(value);
            }
            if detach {
                let record = self.object_mut(object)?;
                let map = record.parameter_map.as_mut().expect("existing map");
                map.names.remove(&index);
                if map.names.is_empty() {
                    record.parameter_map = None;
                }
            }
        }
        Ok(allowed)
    }

    /// Copies own string/symbol keys in specification order with bounded work.
    pub fn own_keys(
        &self,
        object: &Handle,
        budget: &mut Budget,
    ) -> Result<Vec<PropertyKey>, Error> {
        let record = self.inspect(object)?;
        if record.is_proxy() {
            return Err(Error::RequiresRuntime);
        }
        if record.is_module_namespace() {
            return self.namespace_own_keys(object, budget);
        };
        if record.typed_array_data().is_some() {
            return self.typed_array_own_keys(object, budget);
        }
        let count = record.property_count();
        let sorting = count
            .checked_mul(count.max(1).ilog2() as usize + 1)
            .ok_or(Error::WorkLimit)?;
        budget.charge(sorting.checked_add(1).ok_or(Error::WorkLimit)?)?;
        for (key, _) in &record.properties {
            // Account for index classification and string copying. Symbol
            // identity clones never scan or copy description text.
            budget.charge(
                key.as_string()
                    .map_or(Some(1), |key| key.len().checked_mul(2))
                    .ok_or(Error::WorkLimit)?,
            )?;
        }
        Ok(record.own_keys())
    }

    /// Checks own property presence without copying its value or visiting prototypes.
    pub fn has_own<'key>(
        &self,
        object: &Handle,
        key: impl Into<PropertyKeyRef<'key>>,
        budget: &mut Budget,
    ) -> Result<bool, Error> {
        let key = key.into();
        let record = self.inspect(object)?;
        if record.is_proxy() {
            return Err(Error::RequiresRuntime);
        }
        if record.namespace_has_export(key, budget)? {
            budget.lookup(record, key)?;
            return Ok(true);
        };
        if record.typed_array_data().is_some()
            && let Some(index) = self.typed_array_numeric_index(object, key, budget)?
        {
            return self.typed_array_has_index(object, index, budget);
        }
        budget.lookup(record, key)?;
        Ok(record.own_property(key).is_some())
    }

    /// Copies an own complete descriptor with bounded key scans and value-copy work.
    /// Namespace export descriptors require Realm dispatch for live values and TDZ.
    pub fn get_own<'key>(
        &self,
        object: &Handle,
        key: impl Into<PropertyKeyRef<'key>>,
        budget: &mut Budget,
    ) -> Result<Option<Property>, Error> {
        let key = key.into();
        let record = self.inspect(object)?;
        if record.is_proxy() {
            return Err(Error::RequiresRuntime);
        }
        if record.namespace_has_export(key, budget)? {
            return Err(Error::RequiresRuntime);
        };
        if record.typed_array_data().is_some()
            && let Some(index) = self.typed_array_numeric_index(object, key, budget)?
        {
            return self.typed_array_get_own_element(object, index, budget);
        }
        budget.lookup(record, key)?;
        match record.own_property(key) {
            Some(Property::Data(data)) => Ok(Some(Property::Data(super::DataProperty {
                value: self.get_data_value(record, key, data, budget)?,
                writable: data.writable,
                enumerable: data.enumerable,
                configurable: data.configurable,
            }))),
            Some(property) => {
                budget.charge(2)?;
                Ok(Some(property.clone()))
            }
            None => Ok(None),
        }
    }

    fn get_data_value(
        &self,
        record: &OrdinaryObject,
        key: PropertyKeyRef<'_>,
        data: &DataProperty,
        budget: &mut Budget,
    ) -> Result<Value, Error> {
        let value = self
            .mapped_value(record, key, budget)?
            .unwrap_or(&data.value);
        budget.value(value)?;
        Ok(value.clone())
    }

    pub(crate) fn get_step(
        &self,
        object: &Handle,
        key: PropertyKeyRef<'_>,
        budget: &mut Budget,
    ) -> Result<GetStep, Error> {
        let record = self.inspect(object)?;
        if record.is_module_namespace() {
            return Ok(GetStep::Namespace(
                self.namespace_binding(object, key, budget)?,
            ));
        }
        if record.is_proxy() {
            self.proxy_state(object, budget)?;
            return Ok(GetStep::Proxy);
        }
        if record.typed_array_data().is_none() {
            return self.get_stored_property_step(record, key, budget);
        }
        if let Some(index) = self.typed_array_numeric_index(object, key, budget)? {
            let value = self.typed_array_get_element(object, index, budget)?;
            if matches!(value, Value::Undefined) && budget.remaining_work().is_some() {
                // Keep the work formerly charged by the terminal-miss check.
                self.typed_array_numeric_index(object, key, budget)?;
            }
            return Ok(GetStep::Complete(GetAction::Value(value)));
        }
        let step = self.get_stored_property_step(record, key, budget)?;
        if matches!(step, GetStep::Prototype { .. }) && budget.remaining_work().is_some() {
            self.typed_array_numeric_index(object, key, budget)?;
        }
        Ok(step)
    }

    pub(crate) fn get_namespace_property_step(
        &self,
        object: &Handle,
        key: PropertyKeyRef<'_>,
        budget: &mut Budget,
    ) -> Result<GetStep, Error> {
        let record = self.inspect(object)?;
        if record.namespace_has_export(key, budget)? {
            return Err(Error::RequiresRuntime);
        }
        self.get_stored_property_step(record, key, budget)
    }

    fn get_stored_property_step(
        &self,
        record: &OrdinaryObject,
        key: PropertyKeyRef<'_>,
        budget: &mut Budget,
    ) -> Result<GetStep, Error> {
        budget.lookup(record, key)?;
        let action = match record.own_property(key) {
            Some(Property::Data(data)) => {
                GetAction::Value(self.get_data_value(record, key, data, budget)?)
            }
            Some(Property::Accessor(accessor)) => {
                budget.charge(2)?;
                accessor
                    .get
                    .as_ref()
                    .map_or(GetAction::Value(Value::Undefined), |getter| {
                        GetAction::Call(getter.clone())
                    })
            }
            None => {
                return Ok(GetStep::Prototype {
                    target: record.prototype().cloned(),
                    is_global: record.global_realm().is_some(),
                });
            }
        };
        Ok(GetStep::Complete(action))
    }

    /// Finds a data result or getter call, searching prototypes iteratively.
    pub fn get<'key>(
        &self,
        object: &Handle,
        key: impl Into<PropertyKeyRef<'key>>,
        budget: &mut Budget,
    ) -> Result<GetAction, Error> {
        let key = key.into();
        match self.find(object, key, budget)? {
            Some(FoundProperty::Element(owner, index)) => self
                .typed_array_get_element(&owner, index, budget)
                .map(GetAction::Value),
            Some(FoundProperty::Stored(owner, Property::Data(property))) => self
                .get_data_value(self.inspect(&owner)?, key, property, budget)
                .map(GetAction::Value),
            Some(FoundProperty::Stored(_, Property::Accessor(property))) => {
                budget.charge(1)?;
                Ok(match &property.get {
                    Some(getter) => GetAction::Call(getter.clone()),
                    None => GetAction::Value(Value::Undefined),
                })
            }
            None => Ok(GetAction::Value(Value::Undefined)),
        }
    }

    /// Implements OrdinaryHasProperty, including properties whose value is undefined.
    pub fn has<'key>(
        &self,
        object: &Handle,
        key: impl Into<PropertyKeyRef<'key>>,
        budget: &mut Budget,
    ) -> Result<bool, Error> {
        let key = key.into();
        match self.find(object, key, budget)? {
            Some(FoundProperty::Element(owner, index)) => {
                self.typed_array_has_index(&owner, index, budget)
            }
            Some(FoundProperty::Stored(..)) => Ok(true),
            None => Ok(false),
        }
    }

    /// Applies ordinary data writes or returns a setter call with an explicit receiver.
    ///
    /// `None` represents a primitive receiver. Setter calls preserve the actual
    /// receiver in the evaluator. A completed rejection leaves strict-mode error
    /// handling to the evaluator (10.1.9.2).
    pub fn set(
        &mut self,
        object: &Handle,
        key: impl Into<PropertyKey>,
        value: Value,
        receiver: Option<&Handle>,
        budget: &mut Budget,
    ) -> Result<SetAction, Error> {
        let key = key.into();
        if let Some(receiver) = receiver {
            self.inspect(receiver)?;
        }
        match self.find(object, &key, budget)? {
            Some(FoundProperty::Element(owner, _)) => {
                match self.typed_array_set_action(&owner, &key, receiver, budget)? {
                    super::TypedArraySetAction::Ordinary => {}
                    super::TypedArraySetAction::Done(allowed) => {
                        return Ok(SetAction::Done(allowed));
                    }
                    super::TypedArraySetAction::Element { index } => {
                        return Ok(SetAction::TypedArrayElement {
                            target: owner,
                            index,
                            value,
                        });
                    }
                }
            }
            Some(FoundProperty::Stored(_, Property::Accessor(property))) => {
                budget.charge(1)?;
                return Ok(match &property.set {
                    Some(setter) => SetAction::Call(setter.clone()),
                    None => SetAction::Done(false),
                });
            }
            Some(FoundProperty::Stored(_, Property::Data(property))) if !property.writable => {
                return Ok(SetAction::Done(false));
            }
            _ => {}
        }
        let Some(receiver) = receiver else {
            return Ok(SetAction::Done(false));
        };
        let destination = self.inspect(receiver)?;
        if destination.is_proxy() {
            return Err(Error::RequiresRuntime);
        }
        let array_length = destination.is_array() && super::array::is_length(&key);
        let own_writable =
            if let Some(index) = self.typed_array_numeric_index(receiver, &key, budget)? {
                self.typed_array_has_index(receiver, index, budget)?
                    .then_some(true)
            } else {
                budget.lookup(destination, &key)?;
                destination
                    .own_property(&key)
                    .map(|property| matches!(property, Property::Data(data) if data.writable))
            };
        let descriptor = if let Some(writable) = own_writable {
            if !writable {
                return Ok(SetAction::Done(false));
            }
            DataDescriptor {
                value: Some(value),
                ..Default::default()
            }
        } else {
            DataDescriptor {
                value: Some(value),
                writable: Some(true),
                enumerable: Some(true),
                configurable: Some(true),
            }
        };
        if array_length {
            return Ok(SetAction::ArrayLength(receiver.clone()));
        }
        let descriptor: PropertyDescriptor = descriptor.into();
        match self.typed_array_define_action(receiver, &key, &descriptor, budget)? {
            super::TypedArrayDefineAction::Ordinary => {}
            super::TypedArrayDefineAction::Done(allowed) => {
                return Ok(SetAction::Done(allowed));
            }
            super::TypedArrayDefineAction::Element { index } => {
                let DescriptorKind::Data {
                    value: Some(value), ..
                } = descriptor.kind
                else {
                    unreachable!("element definition requires a value")
                };
                return Ok(SetAction::TypedArrayElement {
                    target: receiver.clone(),
                    index,
                    value,
                });
            }
        }
        self.define(receiver, key, descriptor, budget)
            .map(SetAction::Done)
    }

    /// Deletes only an own property, with OrdinaryDelete's Boolean result.
    pub fn delete<'key>(
        &mut self,
        object: &Handle,
        key: impl Into<PropertyKeyRef<'key>>,
        budget: &mut Budget,
    ) -> Result<bool, Error> {
        let key = key.into();
        let record = self.inspect(object)?;
        if record.is_proxy() {
            return Err(Error::RequiresRuntime);
        }
        if record.namespace_has_export(key, budget)? {
            budget.lookup(record, key)?;
            return Ok(false);
        };
        if record.typed_array_data().is_some()
            && let Some(index) = self.typed_array_numeric_index(object, key, budget)?
        {
            return self
                .typed_array_has_index(object, index, budget)
                .map(|valid| !valid);
        }
        // Deletion may shift the remaining vector entries after the key scan.
        budget.charge(record.property_count())?;
        budget.lookup(record, key)?;
        let index = super::array_index(key);
        let record = self.object_mut(object)?;
        let deleted = record.delete(key);
        if deleted && let (Some(map), Some(index)) = (&mut record.parameter_map, index) {
            map.names.remove(&index);
            if map.names.is_empty() {
                record.parameter_map = None;
            }
        }
        Ok(deleted)
    }

    /// Collects from live `Root` tokens and additional caller-supplied handles.
    ///
    /// Registry scans consume the same collection budget. Failure occurs before
    /// sweeping, including when the registry scan itself exceeds the budget.
    pub fn collect<'a>(
        &mut self,
        roots: impl IntoIterator<Item = &'a Handle>,
        max_work: usize,
    ) -> Result<Collection, spite_heap::Error> {
        if !self.symbol_keys_ever_stored && !self.finalization_registries_ever_stored {
            // With no registries or Symbol-key ephemerons ever stored, physical
            // Arc drops cannot lose a local conditional value by activation.
            // Keep the existing collector and work accounting exactly intact;
            // ordinary Symbols/WeakSet keys need no census or retirement gate.
            let remaining = max_work
                .checked_sub(self.roots.len())
                .ok_or(spite_heap::Error::Limit)?;
            let retained: Vec<_> = self.roots.iter().filter_map(Weak::upgrade).collect();
            let mut registered = retained.iter();
            let mut supplied = roots.into_iter();
            let combined = std::iter::from_fn(|| match registered.next() {
                Some(root) => Some(root.as_ref()),
                None => supplied.next(),
            });
            let mut result = self.heap.collect(combined, remaining)?;
            result.work_used += self.roots.len();
            return Ok(result);
        }
        let mut remaining = max_work;
        let mut retained = Vec::new();
        // Drain and drop all caller-defined iterator state before a Symbol
        // commit gate exists: next/IntoIterator/Drop may upgrade weak Symbols.
        // These are only unrooted Handle clones, never owning Symbol temporaries.
        for weak in &self.roots {
            remaining = remaining.checked_sub(1).ok_or(spite_heap::Error::Limit)?;
            if let Some(root) = weak.upgrade() {
                if retained.len() == retained.capacity() {
                    remaining = remaining
                        .checked_sub(retained.len())
                        .ok_or(spite_heap::Error::Limit)?;
                }
                retained
                    .try_reserve(1)
                    .map_err(|_| spite_heap::Error::Capacity)?;
                retained.push(root.as_ref().clone());
            }
        }
        for root in roots {
            remaining = remaining.checked_sub(1).ok_or(spite_heap::Error::Limit)?;
            if retained.len() == retained.capacity() {
                remaining = remaining
                    .checked_sub(retained.len())
                    .ok_or(spite_heap::Error::Limit)?;
            }
            retained
                .try_reserve(1)
                .map_err(|_| spite_heap::Error::Capacity)?;
            retained.push(root.clone());
        }
        // Captures belong to this heap context, so raw Objects-only collection
        // observes the same strong jobs as Realm::collect. No owning Symbol or
        // arbitrary caller iterator survives into the collector's commit gate.
        for root in self
            .finalization_jobs
            .iter()
            .chain(self.finalization_active_held.iter())
        {
            remaining = remaining.checked_sub(1).ok_or(spite_heap::Error::Limit)?;
            if retained.len() == retained.capacity() {
                remaining = remaining
                    .checked_sub(retained.len())
                    .ok_or(spite_heap::Error::Limit)?;
            }
            retained
                .try_reserve(1)
                .map_err(|_| spite_heap::Error::Capacity)?;
            retained.push(root.clone());
        }
        let prepaid = max_work - remaining;
        let mut result = super::symbol_gc::collect(
            &mut self.heap,
            &mut self.finalization_jobs,
            retained,
            remaining,
        )?;
        result.work_used += prepaid;
        Ok(result)
    }

    fn find<'key>(
        &self,
        object: &Handle,
        key: impl Into<PropertyKeyRef<'key>>,
        budget: &mut Budget,
    ) -> Result<Option<FoundProperty<'_>>, Error> {
        let key = key.into();
        let mut next = Some(object);
        while let Some(handle) = next {
            let record = self.inspect(handle)?;
            if record.is_proxy() {
                return Err(Error::RequiresRuntime);
            }
            if record.typed_array_data().is_some()
                && let Some(index) = self.typed_array_numeric_index(handle, key, budget)?
            {
                return Ok(Some(FoundProperty::Element(handle.clone(), index)));
            }
            budget.lookup(record, key)?;
            if let Some(property) = record.own_property(key) {
                return Ok(Some(FoundProperty::Stored(handle.clone(), property)));
            }
            next = record.prototype();
        }
        Ok(None)
    }
}
