//! Property storage, integer-indexed buffer views, and function call metadata.
//!
//! This layer implements own string/symbol data and accessor properties.
//! Mapped arguments synchronize indexed properties with traced parameter
//! environments; TypedArray elements read and write their viewed buffer.
//! Handles are unrooted and checked by the owning heap, not by these records.

use crate::Value;
use crate::function::Callable;
use spite_bigint::BigInt;
use spite_core::{JsString, JsSymbol, PropertyKey, PropertyKeyRef};
use spite_heap::{Handle, Trace};
use std::fmt;

#[cfg(test)]
mod accessor_tests;
mod arguments;
mod array;
mod array_buffer;
#[cfg(test)]
mod indexed_tests;
pub(crate) use array_buffer::{ArrayBufferData, ArrayBufferError};
#[cfg(test)]
mod symbol_tests;
use arguments::ParameterMap;
mod data_view;
pub(crate) use data_view::DataViewData;
mod typed_array;
pub(crate) use typed_array::{TypedArrayData, TypedArrayDefineAction, TypedArraySetAction};
pub(crate) mod array_from_async;
pub(crate) mod async_assignment;
pub(crate) mod async_binding;
mod async_dispose;
pub(crate) mod async_execution;
pub(crate) mod async_expression;
pub(crate) mod async_generator;
mod descriptor;
mod disposable_stack;
pub(crate) mod generator;
mod module;
pub(crate) use module::ModuleExecutionStatus;
pub(crate) use module::ModuleLinkState;
mod module_namespace;
pub(crate) mod source_context;
pub(crate) use disposable_stack::{DisposableResource, DisposableStackKind, DisposalHint};
mod iterator;
mod map;
use iterator::IteratorState;
use iterator::MapIterator;
use iterator::SetIterator;
pub(crate) use iterator::{
    ArrayIterationKind, ArrayIterator, CallbackIterator, CallbackKind, ConcatIterable,
    HelperStatus, IteratorHelper, IteratorWrapper, LimitKind, RegExpStringIterator, StringIterator,
};
pub(crate) use map::CollectionKey;
mod private;
mod promise;
pub(crate) use promise::PromiseReaction;
pub use promise::PromiseState;
mod module_import;
mod shared_array_buffer;
pub(crate) use shared_array_buffer::{SharedArrayBufferData, SharedBufferError};
mod wait_owner;
pub(crate) use wait_owner::WaitOwner;
mod wait_timeout;
pub(crate) use wait_timeout::WaitTimeout;
mod promise_aggregate;
mod proxy;
pub(crate) mod shared_page;
pub(crate) use proxy::{ProxySnapshot, ProxyState};
mod regexp;
pub(crate) use regexp::{RegExpData, RegExpMatcher, RegExpNamedGroup};
mod set;
pub(crate) use set::SetData;
mod entry;
pub(crate) use entry::PromiseResolvingCell;
mod finalization_registry;
pub(crate) use finalization_registry::{
    FinalizationCleanupCall, FinalizationCleanupCell, FinalizationCleanupJob,
};
mod function_realm;
mod store;
mod symbol_gc;
mod weak_map;
mod weak_ref;
mod weak_set;
pub use descriptor::{
    AccessorProperty, DataDescriptor, DataProperty, DescriptorKind, Property, PropertyDescriptor,
};
pub use store::{Budget, Error, GetAction, Objects, Root, SetAction};

/// The host-configured property capacity was exhausted.
///
/// This is a host failure, not a JavaScript exception or descriptor rejection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PropertyLimit;

impl fmt::Display for PropertyLimit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("object property limit exceeded")
    }
}
impl std::error::Error for PropertyLimit {}

#[derive(Clone, Debug)]
pub(crate) enum PrimitiveData {
    Boolean(bool),
    Number(f64),
    String(JsString),
    Symbol(JsSymbol),
    BigInt(BigInt),
}

// Buffer and view constructors install mutually exclusive internal slots.
#[derive(Debug)]
enum BufferSlots {
    ArrayBuffer(ArrayBufferData),
    SharedArrayBuffer(SharedArrayBufferData),
    DataView(DataViewData),
    TypedArray(TypedArrayData),
}

/// Stored object properties, prototype, extensibility, and internal-slot metadata.
///
/// Contiguous indexed properties have direct lookup; other keys use a linear
/// search. String keys compare UTF-16 units; symbols compare identity.
/// An optional property quota bounds storage; callers account for lookup and enumeration work when
/// integrating these records into an evaluator.
#[derive(Debug)]
pub struct OrdinaryObject {
    prototype: Option<Handle>,
    extensible: bool,
    properties: Vec<(PropertyKey, Property)>,
    // A non-index prefix followed only by keys "0", "1", ... in slot order.
    // Updated only after successful insertion/deletion; no key owners are added.
    dense_index_start: Option<usize>,
    private_elements: Vec<(crate::private::PrivateName, private::PrivateElement)>,
    max_properties: Option<usize>,
    callable: Option<Callable>,
    // Checked creation Realm for functions and the branded global object.
    // Bound functions and Proxies resolve through their targets instead.
    realm: Option<crate::environment::EnvironmentHandle>,
    global: bool,
    constructible: bool,
    proxy: Option<proxy::ProxyData>,
    primitive_data: Option<PrimitiveData>,
    date_value: Option<Box<f64>>,
    buffer_slots: Option<BufferSlots>,
    regexp: Option<Box<RegExpData>>,
    error_data: bool,
    promise: Option<Box<promise::PromiseData>>,
    promise_aggregate: Option<Box<promise_aggregate::PromiseAggregateData>>,
    disposable_stack: Option<Box<disposable_stack::DisposableStackData>>,
    async_disposal: Option<Box<async_dispose::AsyncDisposeData>>,
    async_execution: Option<Box<async_execution::AsyncExecutionData>>,
    generator: Option<Box<generator::GeneratorData>>,
    async_generator: Option<Box<async_generator::AsyncGeneratorData>>,
    module_record: Option<Box<module::ModuleData>>,
    module_import: Option<Box<module_import::ModuleImportData>>,
    module_namespace: Option<Box<module_namespace::NamespaceData>>,
    array_from_async: Option<Box<array_from_async::AsyncArrayData>>,
    disposable_resources: Option<Box<disposable_stack::DisposableResourceList>>,
    raw_json: bool,
    map: Option<Box<map::MapData>>,
    set: Option<Box<SetData>>,
    weak_map: Option<Box<weak_map::WeakMapData>>,
    weak_ref: Option<Box<weak_ref::WeakRefData>>,
    finalization_registry: Option<Box<finalization_registry::FinalizationRegistryData>>,
    weak_set: Option<Box<weak_set::WeakSetData>>,
    immutable_prototype: bool,
    // Presence of [[ParameterMap]], including the empty unmapped form.
    arguments: bool,
    parameter_map: Option<ParameterMap>,
    array: bool,
    iterator: Option<IteratorState>,
}

impl OrdinaryObject {
    /// Creates an extensible object with no own properties.
    ///
    /// The caller must supply a prototype from the intended owning heap.
    #[must_use]
    pub fn new(prototype: Option<Handle>, max_properties: usize) -> Self {
        Self::with_property_limit(prototype, Some(max_properties))
    }

    /// Creates an extensible object with an optional own-property limit.
    #[must_use]
    pub fn with_property_limit(prototype: Option<Handle>, max_properties: Option<usize>) -> Self {
        Self {
            prototype,
            extensible: true,
            properties: Vec::new(),
            dense_index_start: Some(0),
            private_elements: Vec::new(),
            max_properties,
            callable: None,
            realm: None,
            global: false,
            constructible: false,
            proxy: None,
            primitive_data: None,
            date_value: None,
            buffer_slots: None,
            regexp: None,
            error_data: false,
            promise: None,
            promise_aggregate: None,
            disposable_stack: None,
            async_disposal: None,
            async_execution: None,
            generator: None,
            async_generator: None,
            module_record: None,
            module_import: None,
            module_namespace: None,
            array_from_async: None,
            disposable_resources: None,
            raw_json: false,
            map: None,
            set: None,
            weak_map: None,
            weak_ref: None,
            finalization_registry: None,
            weak_set: None,
            immutable_prototype: false,
            arguments: false,
            parameter_map: None,
            array: false,
            iterator: None,
        }
    }

    /// Returns the unrooted prototype handle, or `None` for a null prototype.
    /// This is physical inspection, not a Proxy's `[[GetPrototypeOf]]` operation.
    #[must_use]
    pub fn prototype(&self) -> Option<&Handle> {
        self.prototype.as_ref()
    }

    /// Returns whether the object has a `[[Call]]` internal method.
    #[must_use]
    pub fn is_callable(&self) -> bool {
        self.callable.is_some() || self.proxy.as_ref().is_some_and(|proxy| proxy.callable)
    }

    pub(crate) fn function_realm(&self) -> Option<&crate::environment::EnvironmentHandle> {
        if self.global {
            None
        } else {
            self.realm.as_ref()
        }
    }

    pub(crate) fn global_realm(&self) -> Option<&crate::environment::EnvironmentHandle> {
        if self.global {
            self.realm.as_ref()
        } else {
            None
        }
    }

    /// Returns whether the object has a `[[Construct]]` internal method.
    #[must_use]
    pub fn is_constructor(&self) -> bool {
        self.constructible
    }

    pub(crate) fn is_proxy(&self) -> bool {
        self.proxy.is_some()
    }

    /// Returns whether the object has the ErrorData internal slot.
    #[must_use]
    pub fn is_error(&self) -> bool {
        self.error_data
    }

    pub(crate) fn is_raw_json(&self) -> bool {
        self.raw_json
    }

    pub(crate) fn is_map(&self) -> bool {
        self.map.is_some()
    }

    pub(crate) fn is_set(&self) -> bool {
        self.set.is_some()
    }

    /// Returns whether this record has Array exotic internal methods.
    #[must_use]
    pub fn is_array(&self) -> bool {
        self.array
    }

    pub(crate) fn array_iterator(&self) -> Option<&ArrayIterator> {
        match &self.iterator {
            Some(IteratorState::Array(state)) => Some(state),
            _ => None,
        }
    }

    pub(crate) fn map_iterator(&self) -> Option<&MapIterator> {
        match &self.iterator {
            Some(IteratorState::Map(state)) => Some(state),
            _ => None,
        }
    }

    pub(crate) fn set_iterator(&self) -> Option<&SetIterator> {
        match &self.iterator {
            Some(IteratorState::Set(state)) => Some(state),
            _ => None,
        }
    }

    pub(crate) fn string_iterator(&self) -> Option<&StringIterator> {
        match &self.iterator {
            Some(IteratorState::String(state)) => Some(state),
            _ => None,
        }
    }

    pub(crate) fn regexp_string_iterator(&self) -> Option<&RegExpStringIterator> {
        match &self.iterator {
            Some(IteratorState::RegExp(state)) => Some(state),
            _ => None,
        }
    }

    pub(crate) fn async_from_sync_iterator(&self) -> Option<&IteratorWrapper> {
        match &self.iterator {
            Some(IteratorState::AsyncFromSync(state)) => Some(state),
            _ => None,
        }
    }

    pub(crate) fn iterator_wrapper(&self) -> Option<&IteratorWrapper> {
        match &self.iterator {
            Some(IteratorState::Wrapper(state)) => Some(state),
            _ => None,
        }
    }

    pub(crate) fn iterator_helper(&self) -> Option<&IteratorHelper> {
        match &self.iterator {
            Some(IteratorState::Helper(state)) => Some(state),
            _ => None,
        }
    }

    pub(crate) fn is_arguments(&self) -> bool {
        self.arguments
    }

    pub(crate) fn boolean_data(&self) -> Option<bool> {
        match &self.primitive_data {
            Some(PrimitiveData::Boolean(value)) => Some(*value),
            _ => None,
        }
    }

    pub(crate) fn number_data(&self) -> Option<f64> {
        match &self.primitive_data {
            Some(PrimitiveData::Number(value)) => Some(*value),
            _ => None,
        }
    }

    pub(crate) fn date_value(&self) -> Option<f64> {
        self.date_value.as_deref().copied()
    }

    pub(crate) fn array_buffer_data(&self) -> Option<&ArrayBufferData> {
        match &self.buffer_slots {
            Some(BufferSlots::ArrayBuffer(data)) => Some(data),
            _ => None,
        }
    }

    pub(crate) fn shared_array_buffer_data(&self) -> Option<&SharedArrayBufferData> {
        match &self.buffer_slots {
            Some(BufferSlots::SharedArrayBuffer(data)) => Some(data),
            _ => None,
        }
    }

    pub(crate) fn data_view_data(&self) -> Option<&DataViewData> {
        match &self.buffer_slots {
            Some(BufferSlots::DataView(data)) => Some(data),
            _ => None,
        }
    }

    pub(crate) fn typed_array_data(&self) -> Option<&TypedArrayData> {
        match &self.buffer_slots {
            Some(BufferSlots::TypedArray(data)) => Some(data),
            _ => None,
        }
    }

    pub(crate) fn regexp_data(&self) -> Option<&RegExpData> {
        self.regexp.as_deref()
    }

    pub(crate) fn callable(&self) -> Option<&Callable> {
        self.callable.as_ref()
    }

    pub(crate) fn string_data(&self) -> Option<&JsString> {
        match &self.primitive_data {
            Some(PrimitiveData::String(value)) => Some(value),
            _ => None,
        }
    }

    pub(crate) fn symbol_data(&self) -> Option<&JsSymbol> {
        match &self.primitive_data {
            Some(PrimitiveData::Symbol(value)) => Some(value),
            _ => None,
        }
    }

    pub(crate) fn bigint_data(&self) -> Option<&BigInt> {
        match &self.primitive_data {
            Some(PrimitiveData::BigInt(value)) => Some(value),
            _ => None,
        }
    }

    /// Returns the physical record's extensibility bit.
    /// Proxy `[[IsExtensible]]` requires the Realm rather than this inspection.
    #[must_use]
    pub fn is_extensible(&self) -> bool {
        self.extensible
    }

    /// Permanently disallows creation of new own properties.
    pub fn prevent_extensions(&mut self) {
        self.extensible = false;
    }

    /// Returns the number of physically stored ordinary properties.
    /// Virtual TypedArray elements and namespace exports use [`Objects::own_keys`].
    #[must_use]
    pub fn property_count(&self) -> usize {
        self.properties.len()
    }

    /// Looks up a stored own property without consulting the prototype.
    /// Use [`Objects::get_own`] or [`Objects::has_own`] for exotic properties and
    /// current mapped-argument values. Namespace export reads require the Realm.
    pub fn own_property<'key>(&self, key: impl Into<PropertyKeyRef<'key>>) -> Option<&Property> {
        let key = key.into();
        self.property_index(key)
            .map(|index| &self.properties[index].1)
    }

    /// Applies an ordinary descriptor (ECMA-262 10.1.6.3).
    ///
    /// Descriptor rejection or capacity failure leaves this record unchanged.
    /// New attributes default to undefined/false; omitted fields are preserved
    /// on existing properties. Heap callers must validate getter/setter handles.
    pub fn define_own_property(
        &mut self,
        key: impl Into<PropertyKey>,
        descriptor: impl Into<PropertyDescriptor>,
    ) -> Result<bool, PropertyLimit> {
        let key = key.into();
        let descriptor = descriptor.into().normalize();
        if let Some(index) = self.property_index(PropertyKeyRef::from(&key)) {
            return Ok(self.properties[index].1.apply(descriptor));
        }
        if !self.extensible {
            return Ok(false);
        }
        self.append_unique_property(key, descriptor.complete())?;
        Ok(true)
    }

    // The caller has established that this extensible ordinary record does
    // not contain key. Keep capacity checks and dense-index metadata shared.
    fn append_unique_property(
        &mut self,
        key: PropertyKey,
        property: Property,
    ) -> Result<(), PropertyLimit> {
        if self
            .max_properties
            .is_some_and(|limit| self.properties.len() >= limit)
        {
            return Err(PropertyLimit);
        }
        self.properties.try_reserve(1).map_err(|_| PropertyLimit)?;
        self.properties.push((key, property));
        self.record_property_append();
        Ok(())
    }

    /// Implements OrdinaryDelete (10.1.10.1), without strict-mode throw handling.
    pub fn delete<'key>(&mut self, key: impl Into<PropertyKeyRef<'key>>) -> bool {
        let key = key.into();
        let Some(index) = self.property_index(key) else {
            return true;
        };
        if !self.properties[index].1.configurable() {
            return false;
        }
        if let Some(start) = self.dense_index_start {
            if index < start {
                self.dense_index_start = Some(start - 1);
            } else if index != self.properties.len() - 1 {
                self.dense_index_start = None;
            }
        }
        self.properties.remove(index);
        true
    }

    /// Returns stored ordinary keys in OrdinaryOwnPropertyKeys order (10.1.11.1).
    /// Use [`Objects::own_keys`] to include virtual TypedArray elements.
    ///
    /// Array indices precede other strings and sort numerically. Other strings
    /// retain creation order, followed by symbols in their creation order.
    /// Non-enumerable properties are included in each group.
    #[must_use]
    pub fn own_keys(&self) -> Vec<PropertyKey> {
        let mut indices = Vec::new();
        let mut strings = Vec::new();
        let mut symbols = Vec::new();
        for (key, _) in &self.properties {
            if let Some(index) = array_index(key) {
                indices.push((index, key));
            } else if matches!(key, PropertyKey::Symbol(_)) {
                symbols.push(key);
            } else {
                strings.push(key);
            }
        }
        indices.sort_unstable_by_key(|(index, _)| *index);
        indices
            .into_iter()
            .map(|(_, key)| key)
            .chain(strings)
            .chain(symbols)
            .cloned()
            .collect()
    }
}

impl Trace for OrdinaryObject {
    #[inline]
    fn trace(&self) -> impl Iterator<Item = Option<&Handle>> {
        let bound = self.callable.as_ref().and_then(|callable| match callable {
            Callable::Builtin(_)
            | Callable::Arrow(_)
            | Callable::Ordinary(_)
            | Callable::Method(_)
            | Callable::ClassConstructor(_)
            | Callable::ProxyRevoker(_)
            | Callable::PromiseCapabilityExecutor(_)
            | Callable::PromiseResolvingFunction { .. }
            | Callable::PromiseFinally { .. }
            | Callable::PromiseAggregateElement { .. }
            | Callable::AsyncResume { .. }
            | Callable::AsyncFromSyncUnwrap { .. }
            | Callable::AsyncFromSyncClose(_) => None,
            Callable::Bound(bound) => Some(bound),
        });
        let capture = match self.callable.as_ref() {
            Some(Callable::Bound(bound)) => Some(&bound.target),
            Some(Callable::Arrow(function)) | Some(Callable::Ordinary(function)) => {
                Some(&function.environment.0)
            }
            Some(Callable::Method(method)) => Some(&method.code.environment.0),
            Some(Callable::ClassConstructor(class)) => Some(&class.method.code.environment.0),
            Some(Callable::ProxyRevoker(proxy)) => proxy.as_ref(),
            Some(Callable::PromiseCapabilityExecutor(capability)) => Some(capability),
            Some(Callable::PromiseResolvingFunction { cell, .. }) => Some(&cell.0),
            Some(Callable::PromiseFinally { cell, .. }) => Some(cell),
            Some(Callable::PromiseAggregateElement { state, .. })
            | Some(Callable::AsyncResume { state, .. }) => Some(state),
            Some(Callable::AsyncFromSyncClose(iterator)) => Some(iterator),
            Some(Callable::Builtin(_)) | Some(Callable::AsyncFromSyncUnwrap { .. }) | None => None,
        };
        let home_object = match &self.callable {
            Some(Callable::Method(method)) => Some(&method.home_object),
            Some(Callable::ClassConstructor(class)) => Some(&class.method.home_object),
            _ => None,
        };
        let defining_module = match &self.callable {
            Some(Callable::Arrow(code) | Callable::Ordinary(code)) => code.module.as_ref(),
            Some(Callable::Method(method)) => method.code.module.as_ref(),
            Some(Callable::ClassConstructor(class)) => class.method.code.module.as_ref(),
            _ => None,
        };
        let viewed_buffer = match &self.buffer_slots {
            Some(BufferSlots::DataView(data)) => Some(data.buffer()),
            Some(BufferSlots::TypedArray(data)) => Some(data.buffer()),
            _ => None,
        };
        // Preserve slot order while bounding the intermediate iterator values
        // built by this function in unoptimized native stack frames.
        let initial_slots = std::iter::once(self.prototype.as_ref())
            .chain(self.realm.iter().map(|realm| Some(&realm.0)))
            .chain(self.proxy.iter().flat_map(|proxy| {
                proxy
                    .snapshot
                    .iter()
                    .flat_map(|snapshot| [Some(&snapshot.target), Some(&snapshot.handler)])
            }))
            .chain(self.primitive_data.iter().map(|_| None))
            .chain(viewed_buffer.map(Some))
            .chain(self.iterator.iter().flat_map(IteratorState::trace))
            .chain(self.error_data.then_some(None))
            .chain(self.promise.iter().flat_map(|data| data.trace()))
            .chain(self.promise_aggregate.iter().flat_map(|data| data.trace()))
            .chain(self.raw_json.then_some(None))
            .chain(
                self.private_elements
                    .iter()
                    .flat_map(|(_, element)| element.trace()),
            )
            .chain(self.map.iter().flat_map(|data| data.trace()))
            .chain(self.set.iter().flat_map(|data| data.trace()));
        let execution_slots = self
            .disposable_stack
            .iter()
            .flat_map(|data| data.trace())
            .chain(self.async_disposal.iter().flat_map(|data| data.trace()))
            .chain(self.async_execution.iter().flat_map(|data| data.trace()))
            .chain(self.generator.iter().flat_map(|data| data.trace()))
            .chain(self.async_generator.iter().flat_map(|data| data.trace()))
            .chain(self.module_record.iter().flat_map(|data| data.trace()))
            .chain(self.module_import.iter().flat_map(|data| data.trace()))
            .chain(self.module_namespace.iter().flat_map(|data| data.trace()))
            .chain(self.array_from_async.iter().flat_map(|data| data.trace()))
            .chain(self.disposable_resources.iter().flat_map(|resources| {
                resources.entries.iter().flat_map(DisposableResource::trace)
            }));
        let remaining_slots = self
            .weak_map
            .iter()
            .map(|_| None)
            // WeakRef targets are weak; only account for visiting the slot.
            .chain(self.weak_ref.iter().map(|_| None))
            .chain(
                self.finalization_registry
                    .iter()
                    .flat_map(|data| data.trace()),
            )
            .chain(self.weak_set.iter().flat_map(|data| data.trace()))
            .chain(std::iter::once(capture))
            .chain(home_object.map(Some))
            .chain(defining_module.map(Some))
            .chain(self.callable.iter().flat_map(|callable| {
                let fields = match callable {
                    Callable::ClassConstructor(class) => class.elements.fields.as_ref(),
                    _ => &[],
                };
                fields.iter().flat_map(|field| {
                    // A missing initializer still consumes a scan slot;
                    // filtering it out could inspect an unbounded prefix.
                    let (environment, captures) =
                        field
                            .initializer
                            .as_ref()
                            .map_or((None, None), |initializer| {
                                (
                                    Some(&initializer.environment.0),
                                    Some([
                                        Some(&initializer.home_object),
                                        initializer.module.as_ref(),
                                    ]),
                                )
                            });
                    std::iter::once(environment).chain(captures.into_iter().flatten())
                })
            }))
            .chain(self.callable.iter().flat_map(|callable| {
                let methods = match callable {
                    Callable::ClassConstructor(class) => class.elements.private_methods.as_ref(),
                    _ => &[],
                };
                methods.iter().flat_map(|method| method.kind.trace())
            }))
            .chain(self.parameter_map.iter().flat_map(|map| {
                std::iter::once(Some(&map.environment.0)).chain(map.names.values().map(|_| None))
            }))
            .chain(bound.into_iter().flat_map(|bound| {
                std::iter::once(&bound.this)
                    .chain(&bound.arguments)
                    .flat_map(Value::trace)
            }))
            .chain(self.properties.iter().flat_map(|(_, property)| {
                let (first, second) = match property {
                    Property::Data(data) => (data.value.trace().next().flatten(), None),
                    Property::Accessor(accessor) => {
                        (accessor.get.as_ref(), Some(accessor.set.as_ref()))
                    }
                };
                std::iter::once(first).chain(second)
            }));
        initial_slots.chain(execution_slots).chain(remaining_slots)
    }

    fn ephemerons(&self) -> impl Iterator<Item = (&Handle, Option<&Handle>)> {
        self.weak_map.iter().flat_map(|data| data.ephemerons())
    }

    fn retain_ephemerons(&mut self, retain: impl Fn(&Handle) -> bool) {
        if let Some(data) = &mut self.weak_map {
            data.retain(retain);
        }
    }
}

/// IsCompatiblePropertyDescriptor (10.1.6.2), without mutation or value copies.
/// Callers account for any potentially large SameValue comparison beforehand.
pub(crate) fn is_compatible_property_descriptor(
    extensible: bool,
    descriptor: &PropertyDescriptor,
    current: Option<&Property>,
) -> bool {
    let Some(current) = current else {
        return extensible;
    };
    if current.configurable() {
        return true;
    }
    if descriptor.configurable == Some(true)
        || descriptor
            .enumerable
            .is_some_and(|value| value != current.enumerable())
    {
        return false;
    }
    match (&descriptor.kind, current) {
        (DescriptorKind::Generic, _)
        | (
            DescriptorKind::Data {
                value: None,
                writable: None,
            },
            _,
        )
        | (
            DescriptorKind::Accessor {
                get: None,
                set: None,
            },
            _,
        ) => true,
        (DescriptorKind::Data { value, writable }, Property::Data(current)) => {
            current.writable
                || (*writable != Some(true)
                    && value
                        .as_ref()
                        .is_none_or(|value| value.same_value(&current.value)))
        }
        (DescriptorKind::Accessor { get, set }, Property::Accessor(current)) => {
            get.as_ref().is_none_or(|value| *value == current.get)
                && set.as_ref().is_none_or(|value| *value == current.set)
        }
        _ => false,
    }
}

/// CompletePropertyDescriptor (6.2.6.6), consuming the owned partial record.
pub(crate) fn complete_property_descriptor(descriptor: PropertyDescriptor) -> Property {
    descriptor.normalize().complete()
}

// Array indices are canonical decimal strings in [0, 2^32 - 2]. Checking code
// units directly preserves non-ASCII and lone-surrogate property names.
fn array_index<'key>(key: impl Into<PropertyKeyRef<'key>>) -> Option<u32> {
    let key = key.into().as_string()?;
    let units = key.code_units();
    if units.is_empty() || units.len() > 10 || (units.len() > 1 && units[0] == u16::from(b'0')) {
        return None;
    }
    let mut index = 0u32;
    for &unit in units {
        let digit = unit.checked_sub(u16::from(b'0'))?;
        if digit > 9 {
            return None;
        }
        index = index.checked_mul(10)?.checked_add(u32::from(digit))?;
    }
    (index != u32::MAX).then_some(index)
}
