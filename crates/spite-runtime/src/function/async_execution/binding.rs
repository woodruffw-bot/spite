//! Shared source declaration and for-header initializer continuations.

use super::{AsyncExecutionData, Step, active_statement, expression};
use crate::object::async_binding::BindingRoot;
use crate::object::async_execution::{AsyncForPhase, AsyncStatementFrame, StatementLocation};
use crate::object::async_expression::ExprRoot;
use crate::object::async_expression::ExpressionCompletion;
use crate::{Completion, Error, Realm, Value};
#[cfg(feature = "annex_b")]
use spite_parser::ast::ForBinding;
use spite_parser::ast::{
    ArrowBody, BindingElement, BindingPatternKind, ForInitializer, StatementKind,
};

pub(super) fn binding_location(data: &AsyncExecutionData) -> Option<&StatementLocation> {
    match data.frames.last() {
        Some(AsyncStatementFrame::For(cursor))
            if matches!(cursor.phase, AsyncForPhase::Initialize) =>
        {
            Some(&cursor.location)
        }
        #[cfg(feature = "annex_b")]
        Some(AsyncStatementFrame::IterationHead(head)) => Some(&head.location),
        _ => data.statement.as_ref(),
    }
}

enum BindingKind {
    Lexical,
    Using,
    Var,
}

pub(super) struct BindingSource<'body> {
    pub(super) elements: &'body [BindingElement],
    kind: BindingKind,
}

pub(super) fn binding_source<'body>(
    body: &'body ArrowBody,
    location: Option<&StatementLocation>,
) -> BindingSource<'body> {
    let (elements, kind): (&[BindingElement], _) = match &active_statement(body, location).kind {
        StatementKind::Lexical { bindings, .. }
        | StatementKind::For {
            initializer: Some(ForInitializer::Lexical { bindings, .. }),
            ..
        } => (bindings, BindingKind::Lexical),
        StatementKind::Using(bindings)
        | StatementKind::For {
            initializer: Some(ForInitializer::Using(bindings)),
            ..
        } => (bindings, BindingKind::Using),
        StatementKind::Var(bindings)
        | StatementKind::For {
            initializer: Some(ForInitializer::Var(bindings)),
            ..
        } => (bindings, BindingKind::Var),
        #[cfg(feature = "annex_b")]
        StatementKind::ForIn {
            binding: ForBinding::Var(binding),
            ..
        } => (std::slice::from_ref(binding), BindingKind::Var),
        _ => unreachable!("declaration continuation"),
    };
    BindingSource { elements, kind }
}

impl Realm {
    pub(super) fn async_binding_step(
        &mut self,
        data: &mut AsyncExecutionData,
        first: usize,
        mut resumed: Option<(Value, Option<crate::Reference<'static>>)>,
    ) -> Result<Step, Error> {
        let BindingSource { elements, kind } = binding_source(&data.body, binding_location(data));
        let environment = self
            .execution
            .scopes
            .last()
            .expect("body lexical scope")
            .clone();
        for (element, binding) in elements.iter().enumerate().skip(first) {
            if let Some((value, target)) = resumed.take() {
                match kind {
                    BindingKind::Var => {
                        if let BindingPatternKind::Identifier(_) = &binding.pattern.kind {
                            let target = target.expect("resolved var target");
                            self.put(target, value, binding.pattern.span)?;
                        } else if super::binding_pattern::has_binding_await(&binding.pattern) {
                            return self.start_async_pattern_binding(
                                data,
                                BindingRoot::Declaration(element),
                                value,
                                None,
                            );
                        } else {
                            self.assign_pattern(&binding.pattern, value)?;
                        }
                    }
                    BindingKind::Using => {
                        // AddDisposableResource precedes binding initialization.
                        self.initialize_using_value(&binding.pattern, value, &environment)?;
                    }
                    BindingKind::Lexical => {
                        if super::binding_pattern::has_binding_await(&binding.pattern) {
                            return self.start_async_pattern_binding(
                                data,
                                BindingRoot::Declaration(element),
                                value,
                                Some(environment),
                            );
                        }
                        self.initialize_pattern(&binding.pattern, value, &environment)?;
                    }
                }
            } else if binding
                .initializer
                .as_ref()
                .is_some_and(expression::has_supported_await)
            {
                self.tick(binding.pattern.span)?;
                let target = if matches!(kind, BindingKind::Var)
                    && let BindingPatternKind::Identifier(name) = &binding.pattern.kind
                {
                    Some(
                        self.resolve(name, binding.pattern.span)?
                            .into_owned(binding.pattern.span)?,
                    )
                } else {
                    None
                };
                return self.start_expression_with_completion(
                    data,
                    ExprRoot::Binding { element },
                    ExpressionCompletion::Binding { element, target },
                );
            } else if !matches!(kind, BindingKind::Using)
                && super::binding_pattern::has_binding_await(&binding.pattern)
            {
                self.tick(binding.pattern.span)?;
                let value = self.binding_element_value(binding, Value::Undefined)?;
                return self.start_async_pattern_binding(
                    data,
                    BindingRoot::Declaration(element),
                    value,
                    match kind {
                        BindingKind::Var => None,
                        BindingKind::Lexical | BindingKind::Using => Some(environment),
                    },
                );
            } else {
                let one = std::slice::from_ref(binding);
                match kind {
                    BindingKind::Var => self.evaluate_var_bindings(one)?,
                    BindingKind::Using => self.initialize_using_bindings(one)?,
                    BindingKind::Lexical => self.initialize_bindings(one)?,
                }
            }
        }
        #[cfg(feature = "annex_b")]
        if matches!(
            data.frames.last(),
            Some(AsyncStatementFrame::IterationHead(_))
        ) {
            return self.evaluate_async_iteration_source(data);
        }
        Ok(Step::Complete(Completion::Normal(None)))
    }
}
