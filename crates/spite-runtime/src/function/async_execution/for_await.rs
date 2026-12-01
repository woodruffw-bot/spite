//! Async ForIn/OfBodyEvaluation and AsyncIteratorClose (14.7.5, 7.4).

use super::{
    AsyncAwaitAction, AsyncExecutionData, FrameStep, Step, active_statement, child_statement_id,
};
use crate::error::{LanguageException, language_result};
use crate::function::IteratorRecord;
use crate::object::async_execution::{AsyncForAwaitPhase, AsyncStatementFrame};
use crate::{Completion, Error, ExceptionKind, Realm, Value};
use spite_core::{JsString, Span, WellKnownSymbol};
use spite_parser::ast::StatementChild;

impl Realm {
    pub(super) fn get_async_iterator(
        &mut self,
        value: Value,
        span: Span,
    ) -> Result<IteratorRecord, Error> {
        if let Some(method) =
            self.get_method(&value, &WellKnownSymbol::AsyncIterator.symbol(), span)?
        {
            return self.get_iterator_from_method(value, method, span);
        }
        let method = self
            .get_method(&value, &WellKnownSymbol::Iterator.symbol(), span)?
            .ok_or_else(|| {
                Self::exception(
                    ExceptionKind::TypeError,
                    span,
                    "async iteration value is not iterable",
                )
            })?;
        let record = self.get_iterator_from_method(value, method, span)?;
        self.create_async_from_sync_iterator(record, span)
    }

    pub(super) fn async_for_await_step(
        &mut self,
        data: &mut AsyncExecutionData,
    ) -> Result<Step, Error> {
        let Some(AsyncStatementFrame::ForAwait(cursor)) = data.frames.last() else {
            unreachable!("async iterator cursor")
        };
        let span = active_statement(&data.body, Some(&cursor.location)).span;
        self.tick(span)?;
        let iterator = Value::Object(cursor.iterator.iterator_handle().clone());
        match &cursor.phase {
            AsyncForAwaitPhase::Next => {
                let next = cursor.iterator.next_value().clone();
                let result = self.call(next, iterator, Vec::new(), span)?;
                Ok(Step::Await(result, AsyncAwaitAction::ForAwaitNext, span))
            }
            AsyncForAwaitPhase::Close(_) => {
                let Some(method) = self.get_method(&iterator, &JsString::from("return"), span)?
                else {
                    return self
                        .finish_async_for_await_close(data, None)
                        .map(Step::Complete);
                };
                let result = self.call(method, iterator, Vec::new(), span)?;
                Ok(Step::Await(result, AsyncAwaitAction::ForAwaitClose, span))
            }
            AsyncForAwaitPhase::Body => {
                unreachable!("active async iterator body completes before advancing")
            }
        }
    }

    pub(super) fn finish_async_for_await_next(
        &mut self,
        data: &mut AsyncExecutionData,
        value: Value,
    ) -> Result<Step, Error> {
        let Some(AsyncStatementFrame::ForAwait(cursor)) = data.frames.last() else {
            unreachable!("async next cursor")
        };
        let statement = active_statement(&data.body, Some(&cursor.location));
        let span = statement.span;
        let Value::Object(result) = value else {
            return Err(Self::exception(
                ExceptionKind::TypeError,
                span,
                "async iterator result is not an object",
            ));
        };
        let value = self.get_property(&result, &JsString::from("done"), span)?;
        if self.to_boolean(&value) {
            let Some(AsyncStatementFrame::ForAwait(cursor)) = data.frames.pop() else {
                unreachable!("exhausted async iterator cursor")
            };
            return Ok(Step::Complete(Completion::Normal(Some(cursor.value))));
        }
        // Async iterator values are raw. Only the sync adapter unwraps values.
        let value = self.get_property(&result, &JsString::from("value"), span)?;
        let body = child_statement_id(&data.body, cursor.location, StatementChild::Body, span)?;
        let Some(AsyncStatementFrame::ForAwait(cursor)) = data.frames.last_mut() else {
            unreachable!("async binding cursor")
        };
        // Binding failures close, unlike next/done/value failures.
        cursor.phase = AsyncForAwaitPhase::Body;
        data.next = Some(body);
        self.initialize_async_iteration(data, value, span)
    }

    pub(super) fn advance_async_for_await(
        &mut self,
        data: &mut AsyncExecutionData,
        result: Result<Completion, Error>,
    ) -> FrameStep {
        let Some(AsyncStatementFrame::ForAwait(mut cursor)) = data.frames.pop() else {
            unreachable!("async iterator completion cursor")
        };
        match cursor.phase {
            AsyncForAwaitPhase::Next => FrameStep::Complete(result),
            AsyncForAwaitPhase::Close(pending) => {
                let Err(error) = result else {
                    unreachable!("close synchronous errors")
                };
                let span = active_statement(&data.body, Some(&cursor.location)).span;
                FrameStep::Complete(self.complete_async_iterator_close(
                    pending,
                    Some(Err(error)),
                    span,
                ))
            }
            AsyncForAwaitPhase::Body => {
                let result = match language_result(result) {
                    Ok(result) => result,
                    Err(error) => return FrameStep::Complete(Err(error)),
                };
                let result = result.map(|completion| {
                    completion
                        .update_empty(Some(std::mem::replace(&mut cursor.value, Value::Undefined)))
                });
                cursor.phase = match result {
                    Ok(completion) if super::labelled::loop_continues(data, &completion) => {
                        cursor.value = completion.into_value().expect("async loop value");
                        AsyncForAwaitPhase::Next
                    }
                    result => {
                        cursor.value = Value::Undefined;
                        AsyncForAwaitPhase::Close(result)
                    }
                };
                data.frames.push(AsyncStatementFrame::ForAwait(cursor));
                FrameStep::Continue
            }
        }
    }

    pub(super) fn finish_async_for_await_close(
        &mut self,
        data: &mut AsyncExecutionData,
        result: Option<Result<Value, Error>>,
    ) -> Result<Completion, Error> {
        let Some(AsyncStatementFrame::ForAwait(cursor)) = data.frames.pop() else {
            unreachable!("async iterator close cursor")
        };
        let span = active_statement(&data.body, Some(&cursor.location)).span;
        let AsyncForAwaitPhase::Close(pending) = cursor.phase else {
            unreachable!("pending async iterator completion");
        };
        self.complete_async_iterator_close(pending, result, span)
    }

    fn complete_async_iterator_close(
        &mut self,
        pending: Result<Completion, LanguageException>,
        result: Option<Result<Value, Error>>,
        span: Span,
    ) -> Result<Completion, Error> {
        let result = match result {
            Some(Err(error)) if !error.is_language_exception() => return Err(error),
            result => result,
        };
        // Original throws dominate closing language failures, including getters.
        let pending = pending.map_err(LanguageException::into_error)?;
        if let Some(result) = result
            && !matches!(result?, Value::Object(_))
        {
            return Err(Self::exception(
                ExceptionKind::TypeError,
                span,
                "async iterator return result is not an object",
            ));
        }
        Ok(pending.consume_unlabelled_break())
    }
}
