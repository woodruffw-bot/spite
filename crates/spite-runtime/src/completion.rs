//! Statement completion records and control transfers.

use crate::Value;
use crate::function::TailCall;

#[derive(Debug)]
pub(crate) enum Completion {
    // None is empty, distinct from Some(Value::Undefined).
    Normal(Option<Value>),
    Break {
        target: Option<String>,
        value: Option<Value>,
    },
    Continue {
        target: Option<String>,
        value: Option<Value>,
    },
    Return(Value),
    // Only ordinary function execution can produce a tail transfer.
    TailCall(Box<TailCall>),
}

impl Completion {
    pub(crate) fn is_normal(&self) -> bool {
        matches!(self, Self::Normal(_))
    }

    pub(crate) fn value(&self) -> Option<&Value> {
        match self {
            Self::Normal(value) | Self::Break { value, .. } | Self::Continue { value, .. } => {
                value.as_ref()
            }
            Self::Return(value) => Some(value),
            Self::TailCall(_) => None,
        }
    }

    pub(crate) fn into_value(self) -> Option<Value> {
        match self {
            Self::Normal(value) | Self::Break { value, .. } | Self::Continue { value, .. } => value,
            Self::Return(value) => Some(value),
            Self::TailCall(_) => None,
        }
    }

    // ECMA-262 14.7.1.1 LoopContinues.
    pub(crate) fn loop_continues(&self, has_label: impl FnOnce(&str) -> bool) -> bool {
        match self {
            Self::Normal(_) => true,
            Self::Continue { target, .. } => target.as_deref().is_none_or(has_label),
            _ => false,
        }
    }

    // ECMA-262 14.13.4: loops and switches consume only unlabelled breaks.
    pub(crate) fn consume_unlabelled_break(self) -> Self {
        self.consume_break(None)
    }

    pub(crate) fn consume_break(self, label: Option<&str>) -> Self {
        match self {
            Self::Break { target, value } if target.as_deref() == label => Self::Normal(value),
            completion => completion,
        }
    }

    // ECMA-262 6.2.4.4 UpdateEmpty preserves the completion's kind.
    pub(crate) fn update_empty(mut self, fallback: Option<Value>) -> Self {
        match &mut self {
            Self::Normal(value) | Self::Break { value, .. } | Self::Continue { value, .. } => {
                if value.is_none() {
                    *value = fallback;
                }
            }
            Self::Return(_) | Self::TailCall(_) => {}
        }
        self
    }
}
