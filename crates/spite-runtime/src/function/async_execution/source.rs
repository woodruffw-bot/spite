//! Statement selection for the resumable evaluator.

use crate::Error;
use spite_core::Span;
use spite_parser::ast::{ArrowBody, Statement, StatementChild, StatementId};

pub(super) fn active_statement<'a>(body: &'a ArrowBody, id: Option<&StatementId>) -> &'a Statement {
    let ArrowBody::Block(body) = body else {
        unreachable!("block statement continuation");
    };
    body.statement(*id.expect("active statement"))
        .expect("statement from this body")
}

pub(super) fn child_statement_id(
    body: &ArrowBody,
    parent: StatementId,
    child: StatementChild,
    span: Span,
) -> Result<StatementId, Error> {
    let ArrowBody::Block(body) = body else {
        unreachable!("block statement continuation");
    };
    body.child_statement_id(parent, child)
        .map(|id| id.expect("validated child statement"))
        .map_err(|_| Error::Limit {
            span,
            message: "async statement location allocation failed".into(),
        })
}
