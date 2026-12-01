//! IfStatement selection after ordinary or suspended condition evaluation (14.6.2).

use super::{AsyncExecutionData, Step, active_statement, child_statement_id};
use crate::object::async_execution::AsyncStatementFrame;
use crate::{Completion, Error, Realm, Value};
use spite_parser::ast::{StatementChild, StatementKind};

impl Realm {
    pub(super) fn finish_async_if(
        &mut self,
        data: &mut AsyncExecutionData,
        value: Value,
    ) -> Result<Step, Error> {
        let statement = active_statement(&data.body, data.statement.as_ref());
        let StatementKind::If { alternate, .. } = &statement.kind else {
            unreachable!("conditional statement continuation");
        };
        let span = statement.span;
        let child = if self.to_boolean(&value) {
            Some(StatementChild::Consequent)
        } else {
            alternate.as_ref().map(|_| StatementChild::Alternate)
        };
        data.frames.try_reserve(1).map_err(|_| Error::Limit {
            span,
            message: "async conditional continuation allocation failed".into(),
        })?;
        let location = data.statement.take().expect("conditional source location");
        data.frames.push(AsyncStatementFrame::If);
        if let Some(child) = child {
            let location = child_statement_id(&data.body, location, child, span)?;
            debug_assert!(data.next.is_none());
            data.next = Some(location);
            Ok(Step::Continue)
        } else {
            Ok(Step::Complete(Completion::Normal(None)))
        }
    }
}
