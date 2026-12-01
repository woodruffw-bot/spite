//! ClassDefinitionEvaluation and immutable internal names (15.7.14–16).

use crate::environment::{BindingState, Bindings};
use crate::object::DataDescriptor;
use crate::{Error, Realm, Value};
use spite_core::{JsString, PropertyKey};
use spite_parser::ast::{Class, ClassElement, Expr, ExprKind, PropertyName};
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub(crate) struct ClassConstructor {
    pub method: super::MethodFunction,
    pub derived: bool,
    pub default: bool,
    pub elements: super::class_field::InstanceElements,
}

/// A class name's TDZ and strict context survive a suspended heritage expression.
#[derive(Debug)]
pub(crate) struct ClassDefinitionContext {
    pub environment: crate::environment::EnvironmentHandle,
    previous_strict: bool,
}

/// Partially defined elements retained across computed-name suspension.
#[derive(Debug)]
pub(crate) struct ClassDefinitionState {
    function: crate::ObjectHandle,
    prototype: crate::ObjectHandle,
    environment: crate::environment::EnvironmentHandle,
    instance_fields: Vec<super::ClassField>,
    instance_methods: Vec<crate::private::PrivateMethod>,
    static_methods: Vec<crate::private::PrivateMethod>,
    static_elements: Vec<super::class_static::StaticElement>,
}

impl ClassDefinitionState {
    // Keep absent references as slots so each metadata inspection is charged.
    fn field_slots(&self) -> impl Iterator<Item = Option<&super::ClassField>> {
        self.instance_fields
            .iter()
            .map(Some)
            .chain(self.static_elements.iter().map(|element| match element {
                super::class_static::StaticElement::Field(field) => Some(field),
                super::class_static::StaticElement::Block { .. } => None,
            }))
    }

    fn block_slots(
        &self,
    ) -> impl Iterator<Item = Option<(&super::ScriptFunction, &crate::ObjectHandle)>> {
        self.static_elements.iter().map(|element| match element {
            super::class_static::StaticElement::Block {
                code, home_object, ..
            } => Some((code, home_object)),
            super::class_static::StaticElement::Field(_) => None,
        })
    }

    fn private_methods(&self) -> impl Iterator<Item = &crate::private::PrivateMethod> {
        self.instance_methods.iter().chain(&self.static_methods)
    }

    pub(crate) fn symbol_slots(&self) -> impl Iterator<Item = Option<&spite_core::JsSymbol>> {
        self.field_slots()
            .map(|field| field.and_then(super::ClassField::symbol_name))
            .chain(
                self.private_methods()
                    .map(|method| Some(method.name.symbol())),
            )
    }

    pub(crate) fn environment_slots(
        &self,
    ) -> impl Iterator<Item = Option<&crate::environment::EnvironmentHandle>> {
        std::iter::once(Some(&self.environment))
            .chain(self.field_slots().map(|field| {
                field
                    .and_then(|field| field.initializer.as_ref())
                    .map(|initializer| &initializer.environment)
            }))
            .chain(
                self.block_slots()
                    .map(|block| block.map(|(code, _)| &code.environment)),
            )
    }

    pub(crate) fn object_slots(&self) -> impl Iterator<Item = Option<&crate::ObjectHandle>> {
        [Some(&self.function), Some(&self.prototype)]
            .into_iter()
            .chain(self.field_slots().flat_map(|field| {
                let initializer = field.and_then(|field| field.initializer.as_ref());
                std::iter::once(initializer.map(|initializer| &initializer.home_object)).chain(
                    initializer
                        .and_then(|initializer| initializer.module.as_ref())
                        .map(Some),
                )
            }))
            .chain(self.block_slots().flat_map(|block| {
                std::iter::once(block.map(|(_, home)| home))
                    .chain(block.and_then(|(code, _)| code.module.as_ref()).map(Some))
            }))
            .chain(
                self.private_methods()
                    .flat_map(|method| method.kind.trace())
                    .flatten()
                    .map(Some),
            )
    }
}

impl Realm {
    pub(crate) fn class_definition(
        &mut self,
        syntax: &Class,
        inferred_name: Option<PropertyKey>,
    ) -> Result<Value, Error> {
        let context = self.begin_class_definition(syntax)?;
        let superclass = match syntax
            .heritage
            .as_ref()
            .map(|heritage| self.expression(heritage))
            .transpose()
        {
            Ok(superclass) => superclass,
            Err(error) => {
                self.leave_class_definition(&context);
                return Err(error);
            }
        };
        self.class_definition_from_heritage(syntax, inferred_name, context, superclass)
    }

    pub(super) fn begin_class_definition(
        &mut self,
        syntax: &Class,
    ) -> Result<ClassDefinitionContext, Error> {
        let span = syntax.source.span();
        self.ensure_object_intrinsics(span)?;
        let mut bindings = Bindings::default();
        if let Some(name) = &syntax.name {
            self.object_work(name.span, |_, budget| budget.charge(name.name.len() + 1))?;
            bindings.insert(
                name.name.clone(),
                BindingState {
                    value: None,
                    mutable: false,
                    deletable: false,
                    strict: true,
                },
            );
        }
        self.push_scope(bindings, span)?;
        let environment = self
            .execution
            .scopes
            .last()
            .expect("class environment")
            .clone();
        let previous_strict = self.execution.code.strict;
        self.execution.code.strict = true;
        Ok(ClassDefinitionContext {
            environment,
            previous_strict,
        })
    }

    pub(super) fn leave_class_definition(&mut self, context: &ClassDefinitionContext) {
        while let Some(environment) = self.execution.scopes.pop() {
            if environment == context.environment {
                self.execution.code.strict = context.previous_strict;
                return;
            }
        }
        unreachable!("active class environment")
    }

    pub(super) fn class_definition_from_heritage(
        &mut self,
        syntax: &Class,
        inferred_name: Option<PropertyKey>,
        context: ClassDefinitionContext,
        superclass: Option<Value>,
    ) -> Result<Value, Error> {
        let result = (|| {
            let mut state = self.prepare_class_definition(syntax, inferred_name, superclass)?;
            for element in &syntax.elements {
                self.tick(element.span())?;
                let name = self.class_element_name(element)?;
                self.define_class_element(&mut state, syntax, element, name)?;
            }
            Ok(state)
        })();
        match result {
            Ok(state) => self.finish_class_definition(syntax, context, state),
            Err(error) => {
                self.leave_class_definition(&context);
                Err(error)
            }
        }
    }

    pub(super) fn prepare_class_definition(
        &mut self,
        syntax: &Class,
        inferred_name: Option<PropertyKey>,
        superclass: Option<Value>,
    ) -> Result<ClassDefinitionState, Error> {
        let span = syntax.source.span();
        let mut private_names = BTreeMap::new();
        for element in &syntax.elements {
            if let Some(PropertyName::Private(name)) = element.name() {
                self.object_work(name.span, |_, budget| budget.charge(name.name.len() + 1))?;
                private_names
                    .entry(name.name.clone())
                    .or_insert_with(|| crate::private::PrivateName::new(&name.name));
            }
        }
        let (function_prototype, prototype_parent) = if let Some(heritage) = &syntax.heritage {
            let superclass = superclass.expect("evaluated heritage");
            if matches!(superclass, Value::Null) {
                (
                    self.record
                        .intrinsics
                        .as_ref()
                        .expect("initialized")
                        .function_prototype
                        .clone(),
                    None,
                )
            } else {
                if !self.is_constructor(&superclass, heritage.span)? {
                    return Err(Self::exception(
                        crate::ExceptionKind::TypeError,
                        heritage.span,
                        "class superclass is not a constructor",
                    ));
                }
                let Value::Object(superclass) = superclass else {
                    unreachable!("constructor object")
                };
                let prototype =
                    self.get_property(&superclass, &JsString::from("prototype"), heritage.span)?;
                let prototype = match prototype {
                    Value::Object(prototype) => Some(prototype),
                    Value::Null => None,
                    _ => {
                        return Err(Self::exception(
                            crate::ExceptionKind::TypeError,
                            heritage.span,
                            "class superclass prototype is not an object or null",
                        ));
                    }
                };
                (superclass, prototype)
            }
        } else {
            let intrinsics = self.record.intrinsics.as_ref().expect("initialized");
            (
                intrinsics.function_prototype.clone(),
                Some(intrinsics.object_prototype.clone()),
            )
        };
        // Heritage runs with the outer private environment (15.7.14).
        // Use a separate child record so heritage closures cannot later
        // acquire the class body's shadowing private names.
        if !private_names.is_empty() {
            self.push_scope(Bindings::default(), span)?;
            let environment = self
                .execution
                .scopes
                .last()
                .expect("class private environment");
            self.agent
                .objects
                .environment_mut(environment)
                .expect("class private environment")
                .private_names = private_names;
        }
        let environment = self
            .execution
            .scopes
            .last()
            .expect("class body environment")
            .clone();
        let Value::Object(function) = self.allocate_ordinary_function(
            &syntax.constructor,
            environment.clone(),
            &function_prototype,
            true,
            span,
        )?
        else {
            unreachable!("ordinary function object")
        };
        let Value::Object(prototype) =
            self.get_property(&function, &JsString::from("prototype"), span)?
        else {
            unreachable!("new constructor prototype");
        };
        let changed = self.object_work(span, |objects, budget| {
            let changed = objects.set_prototype(&prototype, prototype_parent.as_ref(), budget)?;
            debug_assert!(changed, "fresh class prototype");
            objects.make_class_constructor(
                &function,
                &prototype,
                syntax.heritage.is_some(),
                syntax.default_constructor,
            )?;
            objects.define(
                &function,
                JsString::from("prototype"),
                DataDescriptor {
                    writable: Some(false),
                    ..Default::default()
                },
                budget,
            )
        })?;
        debug_assert!(changed, "new constructor prototype is writable");
        let name = syntax
            .name
            .as_ref()
            .map(|name| PropertyKey::from(name.name.as_str()))
            .or(inferred_name)
            .unwrap_or_else(|| PropertyKey::from(""));
        // SetFunctionName precedes every computed name and static method.
        self.set_function_name(&function, name, None, span)?;
        Ok(ClassDefinitionState {
            function,
            prototype,
            environment,
            instance_fields: Vec::new(),
            instance_methods: Vec::new(),
            static_methods: Vec::new(),
            static_elements: Vec::new(),
        })
    }

    pub(super) fn class_element_name(
        &mut self,
        element: &ClassElement,
    ) -> Result<Option<super::class_field::ClassFieldName>, Error> {
        if matches!(element, ClassElement::StaticBlock { .. }) {
            return Ok(None);
        }
        let span = element.span();
        let name = match element.name().expect("field or method key") {
            PropertyName::Private(name) => super::class_field::ClassFieldName::Private(
                self.resolve_private_name(&name.name, name.span)?,
            ),
            name => {
                let key = match name {
                    PropertyName::Literal(literal) => self.literal_value(literal, span)?,
                    PropertyName::Computed(expression) => self.expression(expression)?,
                    PropertyName::Private(_) => unreachable!("private name handled"),
                };
                super::class_field::ClassFieldName::Public(self.property_key(key, span)?)
            }
        };
        Ok(Some(name))
    }

    pub(super) fn define_class_element(
        &mut self,
        state: &mut ClassDefinitionState,
        syntax: &Class,
        element: &ClassElement,
        name: Option<super::class_field::ClassFieldName>,
    ) -> Result<(), Error> {
        let span = element.span();
        if let ClassElement::StaticBlock { body, .. } = element {
            state
                .static_elements
                .try_reserve(1)
                .map_err(|_| Error::Limit {
                    span,
                    message: "static initialization allocation capacity exceeded".into(),
                })?;
            state
                .static_elements
                .push(super::class_static::StaticElement::Block {
                    code: super::ScriptFunction {
                        kind: spite_parser::ast::FunctionKind::Ordinary,
                        module: self.execution.code.module.clone(),
                        environment: state.environment.clone(),
                        parameters: Rc::from([]),
                        body: spite_parser::ast::ArrowBody::Block(body.clone()),
                        source: syntax.source.clone(),
                        strict: true,
                        may_observe_arguments: self.source_may_observe_arguments(&syntax.source),
                    },
                    home_object: state.function.clone(),
                    span,
                });
            return Ok(());
        }
        let name = name.expect("field or method key");
        let home = if element.is_static() {
            &state.function
        } else {
            &state.prototype
        };
        match element {
            ClassElement::Method { property, .. } => match name {
                super::class_field::ClassFieldName::Public(key) => {
                    self.define_method_property(home, key, property, false)?;
                }
                super::class_field::ClassFieldName::Private(name) => {
                    let container = if element.is_static() {
                        &mut state.static_methods
                    } else {
                        &mut state.instance_methods
                    };
                    self.private_method_definition(home, name, property, container)?;
                }
            },
            ClassElement::Field { initializer, .. } => {
                let field = super::ClassField {
                    name,
                    initializer: initializer.as_ref().map(|expression| {
                        super::class_field::FieldInitializer {
                            expression: expression.clone(),
                            module: self.execution.code.module.clone(),
                            environment: state.environment.clone(),
                            home_object: home.clone(),
                        }
                    }),
                    span,
                };
                self.object_work(span, |_, budget| budget.charge(1))?;
                if element.is_static() {
                    state
                        .static_elements
                        .try_reserve(1)
                        .map_err(|_| Error::Limit {
                            span,
                            message: "static initialization allocation capacity exceeded".into(),
                        })?;
                    state
                        .static_elements
                        .push(super::class_static::StaticElement::Field(field));
                } else {
                    state
                        .instance_fields
                        .try_reserve(1)
                        .map_err(|_| Error::Limit {
                            span,
                            message: "class field allocation capacity exceeded".into(),
                        })?;
                    state.instance_fields.push(field);
                }
            }
            ClassElement::StaticBlock { .. } => unreachable!("static block handled"),
        }
        Ok(())
    }

    pub(super) fn finish_class_definition(
        &mut self,
        syntax: &Class,
        context: ClassDefinitionContext,
        state: ClassDefinitionState,
    ) -> Result<Value, Error> {
        let span = syntax.source.span();
        let result = (|| {
            self.object_work(span, |objects, budget| {
                objects.set_class_fields(&state.function, state.instance_fields.into(), budget)
            })?;
            self.object_work(span, |objects, budget| {
                objects.set_class_private_methods(
                    &state.function,
                    state.instance_methods.into(),
                    budget,
                )
            })?;
            Ok((state.function, state.static_methods, state.static_elements))
        })();
        self.leave_class_definition(&context);
        let (function, static_methods, static_elements) = result?;
        let value = Value::Object(function);
        // The name remains uninitialized during *all* computed names. Methods
        // capture this immutable binding, not the mutable declaration binding.
        if let Some(name) = &syntax.name {
            self.agent
                .objects
                .environment_mut(&context.environment)
                .expect("class environment")
                .bindings
                .get_mut(&name.name)
                .expect("class name")
                .value = Some(value.clone());
        }
        // Initialize the internal class name before static initializers. All
        // computed names and method definitions have already completed (15.7.14).
        self.initialize_private_methods(&value, &static_methods, span)?;
        self.initialize_static_elements(&value, static_elements)?;
        Ok(value)
    }

    pub(super) fn named_class_expression(
        &mut self,
        expression: &Expr,
        name: PropertyKey,
    ) -> Result<Value, Error> {
        // Keep the same guards and accounting as ordinary expression evaluation
        // while providing the name before ClassDefinitionEvaluation begins.
        self.enter_evaluation(expression.span)?;
        let result = self
            .tick(expression.span)
            .and_then(|()| match &expression.kind {
                ExprKind::Class(class) => self.class_definition(class, Some(name)),
                ExprKind::Parenthesized(inner) => self.named_class_expression(inner, name),
                _ => unreachable!("anonymous class definition"),
            });
        self.agent.evaluation_depth -= 1;
        result
    }
}

pub(super) fn anonymous_class(expression: &Expr) -> bool {
    match &expression.kind {
        ExprKind::Class(class) => class.name.is_none(),
        ExprKind::Parenthesized(inner) => anonymous_class(inner),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ObjectHandle;
    use crate::function::Callable;
    use crate::object::Error as ObjectError;

    fn object(value: Value) -> ObjectHandle {
        let Value::Object(handle) = value else {
            panic!("object")
        };
        handle
    }

    #[test]
    fn marking_constructors_validates_home_and_function_before_mutating() {
        let mut realm = Realm::default();
        let function = object(realm.eval("let f=function(){};f").unwrap());
        let home = object(realm.eval("let home={};home").unwrap());
        let method = object(realm.eval("let m=({m(){}}).m;m").unwrap());
        let stale = object(realm.eval("({})").unwrap());
        realm.collect(usize::MAX).unwrap();
        let mut other = Realm::default();
        let foreign = object(other.eval("({})").unwrap());
        for (home, expected) in [
            (foreign, ObjectError::Heap(spite_heap::Error::ForeignHandle)),
            (stale, ObjectError::Heap(spite_heap::Error::StaleHandle)),
            (
                realm.execution.scopes.last().unwrap().0.clone(),
                ObjectError::WrongKind,
            ),
        ] {
            assert_eq!(
                realm
                    .agent
                    .objects
                    .make_class_constructor(&function, &home, false, false),
                Err(expected)
            );
            assert!(matches!(
                realm.agent.objects.inspect(&function).unwrap().callable(),
                Some(Callable::Ordinary(_))
            ));
        }
        assert_eq!(
            realm
                .agent
                .objects
                .make_class_constructor(&method, &home, false, false),
            Err(ObjectError::WrongKind)
        );
        assert!(matches!(
            realm.agent.objects.inspect(&method).unwrap().callable(),
            Some(Callable::Method(_))
        ));
        realm
            .agent
            .objects
            .make_class_constructor(&function, &home, false, false)
            .unwrap();
        let Some(Callable::ClassConstructor(method)) =
            realm.agent.objects.inspect(&function).unwrap().callable()
        else {
            panic!("class constructor")
        };
        assert_eq!(method.method.home_object, home);
    }

    #[test]
    fn derived_environment_checks_constructor_handles_before_allocation() {
        let mut realm = Realm::default();
        let constructor = object(realm.eval("class C extends Object{};C").unwrap());
        let non_constructor = object(realm.eval("let notConstructor={};notConstructor").unwrap());
        let stale = object(realm.eval("({})").unwrap());
        let before = realm.collect(usize::MAX).unwrap().live;
        let mut other = Realm::default();
        let foreign = object(other.eval("class C{};C").unwrap());
        for (derived, expected) in [
            (foreign, ObjectError::Heap(spite_heap::Error::ForeignHandle)),
            (stale, ObjectError::Heap(spite_heap::Error::StaleHandle)),
            (non_constructor, ObjectError::WrongKind),
        ] {
            let result = realm.agent.objects.create_function_environment(
                realm.execution.scopes.last().unwrap().clone(),
                Bindings::default(),
                Value::Undefined,
                crate::environment::FunctionContext {
                    new_target: Some(constructor.clone()),
                    derived_constructor: Some(derived),
                    ..Default::default()
                },
                &mut crate::object::Budget::new(100),
            );
            assert_eq!(result, Err(expected));
            assert_eq!(realm.collect(usize::MAX).unwrap().live, before);
        }
    }

    #[test]
    fn opt_in_class_name_limit_restores_outer_strictness_and_environment() {
        let mut realm = Realm::default();
        realm.eval("let flag=0;").unwrap();
        realm.agent.limits.max_string_units = Some(8);
        assert!(matches!(
            realm.eval("try{class LongClassName{}}catch{flag=1;}finally{flag=2;}"),
            Err(Error::Limit { .. })
        ));
        realm.agent.limits.max_string_units = None;
        assert_eq!(realm.eval("flag"), Ok(Value::Number(0.0)));
        assert_eq!(realm.eval("after=3"), Ok(Value::Number(3.0)));
        assert_eq!(
            realm.eval("try{LongClassName;}catch(e){e instanceof ReferenceError;}"),
            Ok(Value::Boolean(true))
        );
    }
}
