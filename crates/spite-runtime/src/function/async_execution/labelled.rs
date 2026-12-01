//! LabelledEvaluation without a lexical environment (14.13).

use super::{AsyncExecutionData, Step, active_statement, child_statement_id};
use crate::object::async_execution::AsyncStatementFrame;
use crate::{Completion, Error, Realm};
use spite_core::Span;
use spite_parser::ast::{StatementChild, StatementKind};

// Only a direct chain of labels belongs to an iteration statement. The caller
// has popped its loop cursor, leaving those label frames immediately below it.
pub(super) fn loop_continues(data: &AsyncExecutionData, completion: &Completion) -> bool {
    completion.loop_continues(|target| has_loop_label(data, target))
}

pub(super) fn has_loop_label(data: &AsyncExecutionData, target: &str) -> bool {
    for frame in data.frames.iter().rev() {
        let AsyncStatementFrame::Label(location) = frame else {
            break;
        };
        let StatementKind::Labelled { label, .. } =
            &active_statement(&data.body, Some(location)).kind
        else {
            unreachable!("loop label source");
        };
        if label.name == target {
            return true;
        }
    }
    false
}

impl Realm {
    pub(super) fn enter_async_label(
        &mut self,
        data: &mut AsyncExecutionData,
        span: Span,
    ) -> Result<Step, Error> {
        data.frames.try_reserve(1).map_err(|_| Error::Limit {
            span,
            message: "async label continuation allocation failed".into(),
        })?;
        let location = data.statement.take().expect("label source location");
        let body = child_statement_id(&data.body, location, StatementChild::Body, span)?;
        data.frames.push(AsyncStatementFrame::Label(location));
        data.next = Some(body);
        Ok(Step::Continue)
    }
}
