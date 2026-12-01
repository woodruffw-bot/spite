//! Shared TryStatement completion frames (14.15.3).

use crate::error::{LanguageException, language_result};
use crate::{Completion, Error, Realm, Value};
use spite_parser::ast::{CatchClause, Statement};

#[derive(Debug)]
pub(crate) enum TryFrame {
    Body,
    Catch,
    Finally(Result<Completion, LanguageException>),
}

pub(crate) enum TryStep {
    Catch(LanguageException),
    Finally(Result<Completion, LanguageException>),
    Complete(Result<Completion, Error>),
}

impl TryFrame {
    pub(crate) fn advance(
        self,
        result: Result<Completion, Error>,
        has_catch: bool,
        has_finally: bool,
    ) -> TryStep {
        // Host failures bypass JavaScript catch and finally (14.15.3 applies
        // to language completions).
        let result = match language_result(result) {
            Ok(result) => result,
            Err(failure) => return TryStep::Complete(Err(failure)),
        };
        let result = match self {
            Self::Body if has_catch => match result {
                Err(error) => return TryStep::Catch(error),
                result => result,
            },
            Self::Finally(protected) => {
                let result = match result {
                    Ok(Completion::Normal(_)) => protected,
                    result => result,
                };
                return Self::complete(result);
            }
            Self::Body | Self::Catch => result,
        };
        if has_finally {
            TryStep::Finally(result)
        } else {
            Self::complete(result)
        }
    }

    pub(crate) fn retained_value(&self) -> Option<&Value> {
        match self {
            Self::Finally(Ok(completion)) => completion.value(),
            Self::Finally(Err(exception)) => exception.value(),
            _ => None,
        }
    }

    fn complete(result: Result<Completion, LanguageException>) -> TryStep {
        TryStep::Complete(
            result
                .map(|completion| completion.update_empty(Some(Value::Undefined)))
                .map_err(LanguageException::into_error),
        )
    }
}

impl Realm {
    pub(crate) fn try_statement(
        &mut self,
        body: &Statement,
        handler: Option<&CatchClause>,
        finalizer: Option<&Statement>,
    ) -> Result<Completion, Error> {
        // Calls in the protected body must return to its handler or finalizer.
        // A catch without finally and the finalizer itself allow tail calls
        // in tail position (15.10.2).
        let tail_scope = self.agent.tail_scope.take();
        let mut frame = TryFrame::Body;
        let mut result = self.statement(body);
        loop {
            match frame.advance(result, handler.is_some(), finalizer.is_some()) {
                TryStep::Catch(error) => {
                    if finalizer.is_none() {
                        self.agent.tail_scope = tail_scope;
                    }
                    result = self.catch_clause(handler.expect("catch clause"), error);
                    frame = TryFrame::Catch;
                }
                TryStep::Finally(protected) => {
                    self.agent.tail_scope = tail_scope;
                    result = self.statement(finalizer.expect("finalizer"));
                    frame = TryFrame::Finally(protected);
                }
                TryStep::Complete(result) => {
                    self.agent.tail_scope = tail_scope;
                    return result;
                }
            }
        }
    }
}
