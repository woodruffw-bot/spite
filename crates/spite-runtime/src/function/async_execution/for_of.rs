//! Synchronous ForOf iteration with suspended source expressions and bodies.

use super::{AsyncExecutionData, FrameStep, Step, active_statement, child_statement_id};
use crate::object::async_execution::AsyncStatementFrame;
use crate::{Completion, Error, Realm};
use spite_parser::ast::StatementChild;

impl Realm {
    pub(super) fn async_for_of_step(
        &mut self,
        data: &mut AsyncExecutionData,
    ) -> Result<Step, Error> {
        let (next, body, span) = {
            let Some(AsyncStatementFrame::ForOf(cursor)) = data.frames.last_mut() else {
                unreachable!("for-of iterator frame");
            };
            let span = active_statement(&data.body, Some(&cursor.location)).span;
            let next = self.step_for_of(&mut cursor.frame, span)?;
            let body = if next.is_some() {
                Some(child_statement_id(
                    &data.body,
                    cursor.location,
                    StatementChild::Body,
                    span,
                )?)
            } else {
                None
            };
            (next, body, span)
        };
        let Some(value) = next else {
            let Some(AsyncStatementFrame::ForOf(cursor)) = data.frames.pop() else {
                unreachable!("exhausted for-of frame");
            };
            return Ok(Step::Complete(cursor.frame.exhausted()));
        };
        data.next = body;
        self.initialize_async_iteration(data, value, span)
    }

    pub(super) fn advance_async_for_of(
        &mut self,
        data: &mut AsyncExecutionData,
        result: Result<Completion, Error>,
    ) -> FrameStep {
        let Some(AsyncStatementFrame::ForOf(mut cursor)) = data.frames.pop() else {
            unreachable!("for-of completion frame");
        };
        let span = active_statement(&data.body, Some(&cursor.location)).span;
        match self.advance_for_of(
            &mut cursor.frame,
            result,
            |target| super::labelled::has_loop_label(data, target),
            span,
        ) {
            Ok(None) => {
                data.frames.push(AsyncStatementFrame::ForOf(cursor));
                FrameStep::Continue
            }
            Ok(Some(completion)) => FrameStep::Complete(Ok(completion)),
            Err(error) => FrameStep::Complete(Err(error)),
        }
    }
}
