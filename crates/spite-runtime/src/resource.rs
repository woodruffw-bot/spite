//! Synchronous lexical resource registration and DisposeResources completions.

use crate::environment::EnvironmentHandle;
use crate::error::{LanguageException, language_result};
use crate::object::{DisposableResource, DisposableStackKind, DisposalHint};
use crate::{Completion, Error, Realm, Value};
use spite_core::{JsString, Span};
use spite_parser::ast::{BindingElement, BindingPattern, BindingPatternKind};

impl Realm {
    pub(super) fn initialize_using_bindings(
        &mut self,
        bindings: &[BindingElement],
    ) -> Result<(), Error> {
        let environment = self
            .execution
            .scopes
            .last()
            .expect("using environment")
            .clone();
        for binding in bindings {
            self.tick(binding.pattern.span)?;
            let BindingPatternKind::Identifier(name) = &binding.pattern.kind else {
                unreachable!("using declarations only bind identifiers");
            };
            let initializer = binding.initializer.as_ref().expect("using initializer");
            let value = self.named_expression(initializer, JsString::from(name.as_str()))?;
            self.initialize_using_value(&binding.pattern, value, &environment)?;
        }
        Ok(())
    }

    pub(super) fn initialize_using_value(
        &mut self,
        binding: &BindingPattern,
        value: Value,
        environment: &EnvironmentHandle,
    ) -> Result<(), Error> {
        if let Some(resource) =
            self.create_disposable_resource(&value, DisposableStackKind::Sync, binding.span)?
        {
            self.object_work(binding.span, |objects, budget| {
                objects.push_environment_disposable_resource(environment, resource, budget)
            })?;
        }
        // AddDisposableResource precedes InitializeReferencedBinding (14.3.1).
        self.initialize_pattern(binding, value, environment)
    }

    pub(super) fn dispose_environment_resources(
        &mut self,
        environment: &EnvironmentHandle,
        completion: Result<Completion, Error>,
        span: Span,
    ) -> Result<Completion, Error> {
        let resources = self
            .agent
            .objects
            .take_environment_disposable_resources(environment)
            .expect("active resource environment");
        self.dispose_resource_list(resources, completion, span)
    }

    pub(super) fn dispose_resource_list(
        &mut self,
        resources: Vec<DisposableResource>,
        completion: Result<Completion, Error>,
        span: Span,
    ) -> Result<Completion, Error> {
        let mut completion = language_result(completion)?;
        for resource in resources.into_iter().rev() {
            debug_assert_eq!(resource.hint, DisposalHint::Sync);
            if let Err(error) = self.call_disposable_resource(resource, span) {
                let error = error.into_language_exception()?;
                completion = Err(if let Err(previous) = completion {
                    let error = self.materialize_language_exception(error)?;
                    let suppressed = self.materialize_language_exception(previous)?;
                    LanguageException::Thrown(
                        self.create_intrinsic_suppressed_error(error, suppressed, span)?,
                    )
                } else {
                    error
                });
            }
        }
        completion.map_err(LanguageException::into_error)
    }
}
