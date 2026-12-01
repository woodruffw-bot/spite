//! ForIn/Of head evaluation and shared synchronous iterator frames (14.7.5.6–7).

use crate::environment::EnvironmentHandle;
use crate::function::IteratorRecord;
use crate::{Completion, Error, ExceptionKind, Realm, Value};
use spite_core::{Span, WellKnownSymbol};
use spite_parser::ast::{Expr, ForBinding, Statement};

#[derive(Debug)]
pub(crate) struct ForOfFrame {
    pub iterator: IteratorRecord,
    value: Value,
}

impl ForOfFrame {
    pub(crate) fn value(&self) -> &Value {
        &self.value
    }

    pub(crate) fn exhausted(self) -> Completion {
        Completion::normal(Some(self.value))
    }
}

impl Realm {
    pub(super) fn for_of(
        &mut self,
        binding: &ForBinding,
        iterable: &Expr,
        body: &Statement,
        labels: &[&str],
        span: Span,
    ) -> Result<Completion, Error> {
        let source = self.iteration_source(binding, iterable, span)?;
        let mut frame = self.start_for_of(source, span)?;
        while let Some(next) = self.step_for_of(&mut frame, span)? {
            #[cfg(feature = "annex_b")]
            self.reject_legacy_iteration_target(binding)?;
            let result = self.iteration_body(binding, next, body, span);
            if let Some(completion) =
                self.advance_for_of(&mut frame, result, |target| labels.contains(&target), span)?
            {
                return Ok(completion);
            }
        }
        Ok(frame.exhausted())
    }

    pub(crate) fn start_for_of(&mut self, source: Value, span: Span) -> Result<ForOfFrame, Error> {
        let method = self
            .get_method(&source, &WellKnownSymbol::Iterator.symbol(), span)?
            .ok_or_else(|| {
                Self::exception(
                    ExceptionKind::TypeError,
                    span,
                    "for-of value is not iterable",
                )
            })?;
        let iterator = self.get_iterator_from_method(source, method, span)?;
        Ok(ForOfFrame {
            iterator,
            value: Value::Undefined,
        })
    }

    pub(crate) fn step_for_of(
        &mut self,
        frame: &mut ForOfFrame,
        span: Span,
    ) -> Result<Option<Value>, Error> {
        self.tick(span)?;
        // IteratorStepValue marks the record done on step, done, and value
        // failures, which bypass IteratorClose (14.7.5.7).
        self.iterator_step_value(&mut frame.iterator, span)
    }

    /// Carries the last value forward or closes on an abrupt body completion.
    /// `None` advances the loop to its next iteration.
    pub(crate) fn advance_for_of(
        &mut self,
        frame: &mut ForOfFrame,
        result: Result<Completion, Error>,
        has_label: impl FnOnce(&str) -> bool,
        span: Span,
    ) -> Result<Option<Completion>, Error> {
        let mut completion = match result {
            Ok(completion) => {
                completion.update_empty(Some(std::mem::replace(&mut frame.value, Value::Undefined)))
            }
            Err(error) if frame.iterator.is_done() => return Err(error),
            Err(error) => return Err(self.iterator_close_error(&frame.iterator, error, span)),
        };
        if completion.loop_continues(has_label) {
            frame.value = completion
                .value
                .take()
                .expect("loop UpdateEmpty supplies a value");
            Ok(None)
        } else {
            self.iterator_close(&frame.iterator, span)?;
            Ok(Some(completion.consume_unlabelled_break()))
        }
    }

    #[cfg(feature = "annex_b")]
    pub(super) fn reject_legacy_iteration_target(
        &mut self,
        binding: &ForBinding,
    ) -> Result<(), Error> {
        if let ForBinding::Assignment(target) = binding
            && target.is_legacy_call_target()
        {
            // 14.7.5.7 throws immediately after evaluating this grammar form,
            // before processing its completion or closing the iterator.
            if let Err(error) = self.expression(target)
                && !error.is_language_exception()
            {
                return Err(error);
            }
            return Err(Self::legacy_call_target_error(target.span));
        }
        Ok(())
    }

    pub(super) fn iteration_source(
        &mut self,
        binding: &ForBinding,
        iterable: &Expr,
        span: Span,
    ) -> Result<Value, Error> {
        let environment = self.prepare_iteration_head_scope(binding, span)?;
        let result = self.expression(iterable);
        if environment.is_some() {
            self.execution.scopes.pop();
        }
        result
    }

    pub(super) fn prepare_iteration_head_scope(
        &mut self,
        binding: &ForBinding,
        span: Span,
    ) -> Result<Option<EnvironmentHandle>, Error> {
        // The lexical RHS environment is restored before iterator acquisition.
        let lexical = match binding {
            ForBinding::Lexical { mutable, binding } => Some((binding, *mutable)),
            ForBinding::Using(binding) => Some((binding, false)),
            _ => None,
        };
        if let Some((binding, mutable)) = lexical {
            let bindings = self.pattern_bindings([binding], mutable)?;
            self.push_scope(bindings, span)?;
            Ok(Some(
                self.execution
                    .scopes
                    .last()
                    .expect("iteration head environment")
                    .clone(),
            ))
        } else {
            Ok(None)
        }
    }

    pub(super) fn iteration_body(
        &mut self,
        binding: &ForBinding,
        value: Value,
        body: &Statement,
        span: Span,
    ) -> Result<Completion, Error> {
        let scope = self.prepare_iteration_scope(binding, span)?;
        let result = self
            .initialize_iteration_binding(
                binding,
                value,
                scope.as_ref().map(|(environment, _)| environment),
            )
            .and_then(|()| self.statement(body));
        if let Some((environment, disposable)) = scope {
            let result = if disposable {
                self.dispose_environment_resources(&environment, result, span)
            } else {
                result
            };
            self.execution.scopes.pop();
            result
        } else {
            result
        }
    }

    pub(super) fn prepare_iteration_scope(
        &mut self,
        binding: &ForBinding,
        span: Span,
    ) -> Result<Option<(EnvironmentHandle, bool)>, Error> {
        let lexical = match binding {
            ForBinding::Using(pattern) => Some((pattern, false, true)),
            ForBinding::Lexical { mutable, binding } => Some((binding, *mutable, false)),
            _ => None,
        };
        if let Some((pattern, mutable, disposable)) = lexical {
            let bindings = self.pattern_bindings([pattern], mutable)?;
            self.push_scope(bindings, span)?;
            Ok(Some((
                self.execution
                    .scopes
                    .last()
                    .expect("iteration environment")
                    .clone(),
                disposable,
            )))
        } else {
            Ok(None)
        }
    }

    pub(super) fn initialize_iteration_binding(
        &mut self,
        binding: &ForBinding,
        value: Value,
        environment: Option<&EnvironmentHandle>,
    ) -> Result<(), Error> {
        match binding {
            ForBinding::Using(pattern) => self.initialize_using_value(
                pattern,
                value,
                environment.expect("using iteration environment"),
            ),
            ForBinding::Lexical { binding, .. } => self.initialize_pattern(
                binding,
                value,
                environment.expect("lexical iteration environment"),
            ),
            ForBinding::Var(binding) => self.assign_pattern(&binding.pattern, value),
            ForBinding::Assignment(target) => self
                .reference(target)
                .and_then(|reference| self.put(reference, value, target.span)),
            ForBinding::Pattern(pattern) => self.destructuring_assignment(pattern, value),
        }
    }
}
