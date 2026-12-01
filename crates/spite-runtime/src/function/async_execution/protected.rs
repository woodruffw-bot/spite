//! Try/Catch/Finally completion transitions across source suspension (14.15.3).

use super::{AsyncExecutionData, FrameStep, Step, active_statement, child_statement_id};
use crate::object::async_execution::{AsyncStatementFrame, AsyncTryCursor};
use crate::try_statement::{TryFrame, TryStep};
use crate::{Completion, Error, Realm};
use spite_core::Span;
use spite_parser::ast::{StatementChild, StatementKind};

fn allocation_error(span: Span) -> Error {
    Error::Limit {
        span,
        message: "async try continuation allocation failed".into(),
    }
}

impl Realm {
    pub(super) fn enter_async_try(
        &mut self,
        data: &mut AsyncExecutionData,
        span: Span,
    ) -> Result<Step, Error> {
        data.frames
            .try_reserve(1)
            .map_err(|_| allocation_error(span))?;
        let location = data.statement.take().expect("try source location");
        let body = child_statement_id(&data.body, location, StatementChild::Body, span)?;
        data.frames.push(AsyncStatementFrame::Try(AsyncTryCursor {
            location,
            frame: TryFrame::Body,
        }));
        debug_assert!(data.next.is_none());
        data.next = Some(body);
        Ok(Step::Continue)
    }

    pub(super) fn advance_async_try(
        &mut self,
        data: &mut AsyncExecutionData,
        result: Result<Completion, Error>,
    ) -> FrameStep {
        let Some(AsyncStatementFrame::Try(mut cursor)) = data.frames.pop() else {
            unreachable!("try completion frame");
        };
        let statement = active_statement(&data.body, Some(&cursor.location));
        let StatementKind::Try {
            handler, finalizer, ..
        } = &statement.kind
        else {
            unreachable!("try source path");
        };
        let span = statement.span;
        match cursor
            .frame
            .advance(result, handler.is_some(), finalizer.is_some())
        {
            TryStep::Catch(error) => {
                let handler = handler.as_ref().expect("catch clause");
                cursor.frame = TryFrame::Catch;
                let body = match child_statement_id(
                    &data.body,
                    cursor.location,
                    StatementChild::Catch,
                    span,
                ) {
                    Ok(body) => body,
                    Err(error) => return FrameStep::Complete(Err(error)),
                };
                data.frames.push(AsyncStatementFrame::Try(cursor));
                let suspended_binding = handler
                    .parameter
                    .as_ref()
                    .is_some_and(super::binding_pattern::has_binding_await);
                if handler.parameter.is_some()
                    && data
                        .frames
                        .try_reserve(if suspended_binding { 2 } else { 1 })
                        .is_err()
                {
                    return FrameStep::Complete(Err(allocation_error(handler.span)));
                }
                match self.prepare_catch_clause(handler, error) {
                    Ok(Some((environment, value))) => {
                        data.frames.push(AsyncStatementFrame::Scope {
                            environment: environment.clone(),
                            span: handler.span,
                            disposable: false,
                        });
                        if suspended_binding {
                            // Initialize on the next execution step so acquisition errors
                            // enter the ordinary binding cleanup and completion path.
                            data.frames
                                .push(AsyncStatementFrame::CatchBinding { environment, value });
                        } else if let Err(error) = self.initialize_pattern(
                            handler.parameter.as_ref().expect("catch parameter"),
                            value,
                            &environment,
                        ) {
                            return FrameStep::Complete(Err(error));
                        }
                    }
                    Ok(None) => (),
                    Err(error) => return FrameStep::Complete(Err(error)),
                }
                data.next = Some(body);
                FrameStep::Continue
            }
            TryStep::Finally(protected) => {
                let body = match child_statement_id(
                    &data.body,
                    cursor.location,
                    StatementChild::Finally,
                    span,
                ) {
                    Ok(body) => body,
                    Err(error) => return FrameStep::Complete(Err(error)),
                };
                cursor.frame = TryFrame::Finally(protected);
                data.frames.push(AsyncStatementFrame::Try(cursor));
                data.next = Some(body);
                FrameStep::Continue
            }
            TryStep::Complete(result) => FrameStep::Complete(result),
        }
    }
}
