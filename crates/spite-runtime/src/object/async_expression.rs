//! Owned value-expression continuations with safe paths into retained source AST.

use super::async_execution::AsyncAwaitAction;
use crate::environment::EnvironmentHandle;
use crate::function::CallTarget;
use crate::{Reference, Value};
use spite_core::{JsSymbol, Span};
use spite_heap::Handle;
use spite_parser::ast::{BinaryOp, UnaryOp, UpdateOp};

#[derive(Debug)]
pub(crate) struct AsyncClassExpression {
    pub syntax: std::rc::Rc<spite_parser::ast::Class>,
    pub context: crate::function::ClassDefinitionContext,
    pub definition: Option<crate::function::ClassDefinitionState>,
    pub name: Option<spite_core::PropertyKey>,
}

impl AsyncClassExpression {
    pub(super) fn symbol_slots(&self) -> impl Iterator<Item = Option<&JsSymbol>> {
        self.name
            .iter()
            .map(spite_core::PropertyKey::as_symbol)
            .chain(
                self.definition
                    .iter()
                    .flat_map(|state| state.symbol_slots()),
            )
    }
    pub(super) fn environment_slots(&self) -> impl Iterator<Item = Option<&EnvironmentHandle>> {
        std::iter::once(Some(&self.context.environment)).chain(
            self.definition
                .iter()
                .flat_map(|state| state.environment_slots()),
        )
    }
    pub(super) fn object_slots(&self) -> impl Iterator<Item = Option<&Handle>> {
        self.definition
            .iter()
            .flat_map(|state| state.object_slots())
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ExprRoot {
    Arrow,
    Statement,
    ClassHeritage,
    ClassElement { element: usize },
    IfTest,
    WithObject,
    SwitchDiscriminant,
    SwitchSelector,
    LoopTest,
    ForHeader,
    IterationSource,
    IterationTarget,
    IterationPattern,
    BindingDefault,
    BindingKey,
    Binding { element: usize },
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ExprChild {
    Inner,
    Left,
    Right,
    ChainHead,
    ChainRight(usize),
    Test,
    Yes,
    No,
    Callee,
    Argument(usize),
    ImportSpecifier,
    ImportOptions,
    ArrayElement(usize),
    MemberBase,
    MemberKey,
    TemplateSubstitution(usize),
    ObjectKey(usize),
    ObjectValue(usize),
    ObjectSpread(usize),
    ClassHeritage,
    ClassKey(usize),
    AssignmentPattern,
    AssignmentTarget(usize),
    AssignmentDefault(usize),
    AssignmentKey(usize),
    AssignmentRest,
    SuperKey,
    OptionalBase,
    OptionalKey(usize),
    OptionalArgument { step: usize, index: usize },
}

pub(crate) type ExprPath = Vec<ExprChild>;

#[derive(Debug)]
pub(crate) enum InvocationTarget {
    Call(CallTarget),
    Construct(Value),
    Super(crate::super_property::SuperCallTarget),
}

impl InvocationTarget {
    fn values(&self) -> impl Iterator<Item = &Value> {
        let (value, call, super_target) = match self {
            Self::Call(call) => (None, Some(call), None),
            Self::Construct(value) => (Some(value), None, None),
            Self::Super(target) => (None, None, Some(target)),
        };
        value
            .into_iter()
            .chain(call.into_iter().flat_map(CallTarget::values))
            .chain(
                super_target
                    .into_iter()
                    .flat_map(crate::super_property::SuperCallTarget::values),
            )
    }

    fn environment(&self) -> Option<&EnvironmentHandle> {
        match self {
            Self::Super(target) => Some(target.environment()),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub(crate) enum MemberAction {
    IterationAssignment,
    PatternReference,
    Value,
    OptionalBase {
        path: ExprPath,
        action: Box<MemberAction>,
    },
    Update {
        op: UpdateOp,
        prefix: bool,
        span: Span,
        argument_span: Span,
    },
    Assignment {
        path: ExprPath,
        op: Option<BinaryOp>,
        span: Span,
    },
    Call {
        path: ExprPath,
        span: Span,
    },
    Delete {
        span: Span,
    },
}

#[derive(Debug)]
pub(crate) struct OptionalCallCursor {
    pub path: ExprPath,
    pub step: usize,
    pub index: usize,
    pub target: InvocationTarget,
    pub arguments: Vec<Value>,
    pub action: MemberAction,
}

#[derive(Debug)]
pub(crate) enum ExprTask {
    Evaluate(ExprPath),
    PatternNext,
    PatternKey,
    PatternRead,
    PatternWrite,
    PatternReference(Reference<'static>),
    EvaluateNamed {
        path: ExprPath,
        name: Value,
    },
    ClassHeritage {
        path: ExprPath,
    },
    ClassNext {
        path: ExprPath,
        element: usize,
    },
    ClassKey {
        path: ExprPath,
        element: usize,
    },
    IterationTarget(ExprPath),
    #[cfg(feature = "annex_b")]
    RejectCallTarget(Span),
    Unary {
        op: UnaryOp,
        span: Span,
    },
    Await(Span),
    Yield(Span),
    DelegateYield(Span),
    ImportSpecifier {
        path: ExprPath,
        span: Span,
    },
    ImportOptions {
        specifier: Value,
        span: Span,
    },
    BinaryLeft {
        op: BinaryOp,
        right: ExprPath,
        span: Span,
    },
    BinaryApply {
        op: BinaryOp,
        left: Value,
        span: Span,
    },
    ChainNext {
        path: ExprPath,
        index: usize,
    },
    ChainApply {
        op: BinaryOp,
        left: Value,
        span: Span,
        path: ExprPath,
        next: usize,
    },
    Conditional {
        yes: ExprPath,
        no: ExprPath,
        span: Span,
    },
    Callee {
        path: ExprPath,
        span: Span,
    },
    ArgumentNext {
        path: ExprPath,
        index: usize,
        target: InvocationTarget,
        arguments: Vec<Value>,
        span: Span,
    },
    ArgumentAppend {
        path: ExprPath,
        index: usize,
        target: InvocationTarget,
        arguments: Vec<Value>,
        span: Span,
    },
    ArrayNext {
        path: ExprPath,
        element: usize,
        index: u64,
        array: Value,
        span: Span,
    },
    ArrayAppend {
        path: ExprPath,
        element: usize,
        index: u64,
        array: Value,
        span: Span,
    },
    MemberBase {
        path: ExprPath,
        action: MemberAction,
        span: Span,
    },
    MemberKey {
        base: Value,
        action: MemberAction,
        span: Span,
    },
    TemplateNext {
        path: ExprPath,
        index: usize,
        units: Vec<u16>,
    },
    TemplateAppend {
        path: ExprPath,
        index: usize,
        units: Vec<u16>,
    },
    ObjectNext {
        path: ExprPath,
        element: usize,
        object: Value,
    },
    ObjectKey {
        path: ExprPath,
        element: usize,
        object: Value,
    },
    ObjectValue {
        path: ExprPath,
        element: usize,
        object: Value,
        key: Value,
    },
    ObjectSpread {
        path: ExprPath,
        element: usize,
        object: Value,
    },
    OptionalBase {
        path: ExprPath,
        action: MemberAction,
    },
    OptionalKey {
        path: ExprPath,
        step: usize,
        base: Value,
        action: MemberAction,
    },
    OptionalArgumentNext(OptionalCallCursor),
    OptionalArgumentAppend(OptionalCallCursor),
    SuperKey {
        this_value: Value,
        action: MemberAction,
        span: Span,
    },
    PrivateIn(ExprPath),
    DestructureApply(ExprPath),
    AssignmentApply {
        reference: Reference<'static>,
        left: Option<Value>,
        op: Option<BinaryOp>,
        span: Span,
    },
    CheckString(Span),
}

impl ExprTask {
    fn invocation_environment(&self) -> Option<&EnvironmentHandle> {
        match self {
            Self::ArgumentNext { target, .. } | Self::ArgumentAppend { target, .. } => {
                target.environment()
            }
            Self::OptionalArgumentNext(cursor) | Self::OptionalArgumentAppend(cursor) => {
                cursor.target.environment()
            }
            _ => None,
        }
    }

    fn reference(&self) -> Option<&Reference<'static>> {
        match self {
            Self::AssignmentApply { reference, .. } | Self::PatternReference(reference) => {
                Some(reference)
            }
            _ => None,
        }
    }

    fn values(&self) -> impl Iterator<Item = &Value> {
        let (value, target, arguments): (Option<&Value>, Option<&InvocationTarget>, &[Value]) =
            match self {
                Self::EvaluateNamed { name, .. } => (Some(name), None, &[]),
                Self::ImportOptions { specifier, .. } => (Some(specifier), None, &[]),
                Self::BinaryApply { left, .. } | Self::ChainApply { left, .. } => {
                    (Some(left), None, &[])
                }
                Self::ArrayNext { array, .. } | Self::ArrayAppend { array, .. } => {
                    (Some(array), None, &[])
                }
                Self::ObjectNext { object, .. }
                | Self::ObjectKey { object, .. }
                | Self::ObjectValue { object, .. }
                | Self::ObjectSpread { object, .. } => (Some(object), None, &[]),
                Self::MemberKey { base, .. }
                | Self::OptionalKey { base, .. }
                | Self::SuperKey {
                    this_value: base, ..
                } => (Some(base), None, &[]),
                Self::AssignmentApply { left, .. } => (left.as_ref(), None, &[]),
                Self::OptionalArgumentNext(cursor) | Self::OptionalArgumentAppend(cursor) => {
                    (None, Some(&cursor.target), &cursor.arguments)
                }
                Self::ArgumentNext {
                    target, arguments, ..
                }
                | Self::ArgumentAppend {
                    target, arguments, ..
                } => (None, Some(target), arguments),
                _ => (None, None, &[]),
            };
        let key = match self {
            Self::ObjectValue { key, .. } => Some(key),
            _ => None,
        };
        value
            .into_iter()
            .chain(key)
            .chain(target.into_iter().flat_map(InvocationTarget::values))
            .chain(arguments)
            .chain(self.reference().into_iter().flat_map(Reference::values))
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum DelegationOperation {
    Next,
    Return,
    Close,
}

#[derive(Debug)]
pub(crate) struct GeneratorDelegation {
    pub iterator: crate::function::IteratorRecord,
    pub span: Span,
}

/// What to do with the expression's result after any nested suspension.
#[derive(Debug)]
pub(crate) enum ExpressionCompletion {
    Resume(AsyncAwaitAction),
    Binding {
        element: usize,
        target: Option<Reference<'static>>,
    },
    IterationAssignment(Value),
}

impl ExpressionCompletion {
    fn binding_target(&self) -> Option<&Reference<'static>> {
        match self {
            Self::Binding { target, .. } => target.as_ref(),
            Self::Resume(_) | Self::IterationAssignment(_) => None,
        }
    }

    fn values(&self) -> impl Iterator<Item = &Value> {
        let iteration = match self {
            Self::IterationAssignment(value) => Some(value),
            Self::Resume(_) | Self::Binding { .. } => None,
        };
        iteration.into_iter().chain(
            self.binding_target()
                .into_iter()
                .flat_map(Reference::values),
        )
    }
}

#[derive(Debug)]
pub(crate) struct AsyncExpressionData {
    pub root: ExprRoot,
    pub completion: ExpressionCompletion,
    pub tasks: Vec<ExprTask>,
    pub current: Option<Value>,
    pub delegation: Option<GeneratorDelegation>,
}

impl AsyncExpressionData {
    pub(super) fn symbols(&self) -> impl Iterator<Item = &JsSymbol> {
        self.tasks
            .iter()
            .filter_map(ExprTask::reference)
            .chain(self.completion.binding_target())
            .flat_map(Reference::symbols)
    }

    pub(super) fn environments(&self) -> impl Iterator<Item = &EnvironmentHandle> {
        self.tasks
            .iter()
            .filter_map(ExprTask::reference)
            .chain(self.completion.binding_target())
            .filter_map(Reference::environment)
            .chain(
                self.tasks
                    .iter()
                    .filter_map(ExprTask::invocation_environment),
            )
    }

    pub(super) fn objects(&self) -> impl Iterator<Item = &Handle> {
        self.tasks
            .iter()
            .filter_map(ExprTask::reference)
            .chain(self.completion.binding_target())
            .filter_map(Reference::object)
            .chain(
                self.delegation
                    .iter()
                    .map(|state| state.iterator.iterator_handle()),
            )
    }

    pub(super) fn values(&self) -> impl Iterator<Item = &Value> {
        self.current
            .iter()
            .chain(self.completion.values())
            .chain(self.tasks.iter().flat_map(ExprTask::values))
            .chain(
                self.delegation
                    .iter()
                    .map(|state| state.iterator.next_value()),
            )
    }
}
