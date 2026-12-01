//! The supported syntax tree.

use spite_source::{JsString, Span};
use std::collections::TryReserveError;
use std::fmt;
use std::rc::Rc;

mod statements;
use statements::StatementList;
pub use statements::{StatementChild, StatementId};

#[cfg(feature = "annex_b")]
mod annex_b;

/// A parsed Module body, distinct from Script execution input.
///
/// All Module code is strict. Imports and exports retain module records;
/// runtime linking and evaluation use a distinct Module entry point.
#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    pub(crate) statements: StatementList,
    pub(crate) imports: Vec<ImportDeclaration>,
    pub(crate) exports: Vec<ExportDeclaration>,
}

impl Module {
    /// Returns static export declarations in source order.
    #[must_use]
    pub fn exports(&self) -> &[ExportDeclaration] {
        &self.exports
    }

    /// Returns static import declarations in source order.
    #[must_use]
    pub fn imports(&self) -> &[ImportDeclaration] {
        &self.imports
    }

    /// Returns retained top-level statements in source order.
    #[must_use]
    pub fn statements(&self) -> &[Statement] {
        &self.statements
    }

    /// Returns the strict statement list used by Module execution.
    ///
    /// Function and class static-block bodies share this statement-list storage.
    /// The Module parser has already applied the Module grammar and early errors.
    #[must_use]
    pub fn body(&self) -> FunctionBody {
        FunctionBody {
            statements: self.statements.clone(),
            strict: true,
        }
    }
}

/// Static request and binding records constructed by ParseModule (16.2).
///
/// These entries describe linkage; they do not resolve or execute modules.
#[derive(Clone, Debug, PartialEq)]
pub struct ModuleEntries {
    /// Distinct requests in first source occurrence order.
    pub requested_modules: Vec<ModuleRequest>,
    /// Imported bindings in source and clause order.
    pub import_entries: Vec<ImportEntry>,
    /// Exports bound in this module, including synthetic default bindings.
    pub local_export_entries: Vec<LocalExportEntry>,
    /// Named and namespace exports provided by requested modules.
    pub indirect_export_entries: Vec<IndirectExportEntry>,
    /// Bare star requests, whose exports exclude the default name.
    pub star_export_entries: Vec<ModuleRequest>,
}

/// An ImportEntry Record with a decoded local binding name.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportEntry {
    /// Requested module and canonical attributes.
    pub request: ModuleRequest,
    /// Export name or namespace-object marker.
    pub imported: ImportName,
    /// Local BindingIdentifier StringValue.
    pub local: JsString,
}

/// An ExportEntry Record referring to a binding in this module.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalExportEntry {
    /// Local binding, or the synthetic *default* name.
    pub local: JsString,
    /// Name exposed by this module.
    pub exported: JsString,
}

/// An ExportEntry Record referring to a requested module.
#[derive(Clone, Debug, PartialEq)]
pub struct IndirectExportEntry {
    /// Requested module and canonical attributes.
    pub request: ModuleRequest,
    /// Export name; None is the ~all~ marker requesting the namespace object.
    pub imported: Option<JsString>,
    /// Name exposed by this module.
    pub exported: JsString,
}

/// A static import and its requested module (16.2.2).
#[derive(Clone, Debug, PartialEq)]
pub struct ImportDeclaration {
    /// Decoded module specifier and canonical import attributes.
    pub request: ModuleRequest,
    /// Imported names and their local bindings, in clause order.
    pub bindings: Vec<ImportBinding>,
    /// Complete declaration range, including an explicit semicolon.
    pub span: Span,
}

/// A module request. Attributes are ordered by UTF-16 key values.
#[derive(Clone, Debug, PartialEq)]
pub struct ModuleRequest {
    /// ModuleSpecifier StringValue, without host path interpretation.
    pub specifier: JsString,
    /// Unique key/value entries in canonical key order.
    pub attributes: Vec<ImportAttribute>,
}

/// One string-valued import attribute.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportAttribute {
    /// IdentifierName or StringLiteral key value.
    pub key: JsString,
    /// StringLiteral value.
    pub value: JsString,
}

/// A named export or a namespace import, which has no string import name.
#[derive(Clone, Debug, PartialEq)]
pub enum ImportName {
    /// Export name, including the default export or an arbitrary quoted name.
    Name(JsString),
    /// The namespace-object import marker.
    Namespace,
}

/// One imported binding and its original local-name range.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportBinding {
    /// Export name or namespace-object marker.
    pub imported: ImportName,
    /// Decoded local BindingIdentifier.
    pub local: String,
    /// Local BindingIdentifier source range.
    pub span: Span,
}

/// An IdentifierName or well-formed StringLiteral used as a module export name.
#[derive(Clone, Debug, PartialEq)]
pub struct ModuleExportName {
    /// Decoded StringValue.
    pub value: JsString,
    /// Complete original name range.
    pub span: Span,
    /// Whether the syntax used a StringLiteral rather than an IdentifierName.
    pub quoted: bool,
}

/// One local or indirect named export entry.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportSpecifier {
    /// Local binding or requested module's export name.
    pub name: ModuleExportName,
    /// Name exposed by this module.
    pub exported: ModuleExportName,
}

/// Static export forms retained for Module linking and evaluation.
#[derive(Clone, Debug, PartialEq)]
pub enum ExportKind {
    /// A default declaration or expression retained in Module statements.
    Default {
        /// Named declaration binding; None denotes the synthetic *default* binding.
        local: Option<ModuleExportName>,
        /// The default keyword's range, used for duplicate exported-name errors.
        keyword: Span,
    },
    /// Bound names exported by a declaration retained in Module statements.
    Declaration {
        /// Names in declaration order, including destructuring bindings.
        names: Vec<ModuleExportName>,
    },
    /// Named local exports or named reexports from a module request.
    Named {
        /// Entries in source order.
        specifiers: Vec<ExportSpecifier>,
        /// Present for a reexport's FromClause.
        request: Option<ModuleRequest>,
    },
    /// Star reexports, optionally exposing the namespace under one name.
    Star {
        /// Namespace export name; None means a bare star export.
        exported: Option<ModuleExportName>,
        /// Requested module and canonical import attributes.
        request: ModuleRequest,
    },
}

/// A static export declaration and its complete source range.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportDeclaration {
    /// Static export metadata.
    pub kind: ExportKind,
    /// Complete declaration range, including an explicit semicolon.
    pub span: Span,
}

/// A parsed and validated Script. Constructed only by the parser.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    pub(crate) statements: Vec<Statement>,
    pub(crate) strict: bool,
}

impl Script {
    /// Returns top-level statements in source order.
    #[must_use]
    pub fn statements(&self) -> &[Statement] {
        &self.statements
    }
    /// Returns whether a Use Strict Directive enables strict mode.
    #[must_use]
    pub fn is_strict(&self) -> bool {
        self.strict
    }
    /// Returns direct function declarations in source order, including repeats.
    #[must_use]
    pub fn function_declarations(&self) -> Vec<&Function> {
        functions_in(&self.statements)
    }
    /// Returns Script-scoped var names in source order, including repeats.
    #[must_use]
    pub fn var_declarations(&self) -> Vec<BoundName<'_>> {
        let mut declarations = Vec::new();
        for statement in &self.statements {
            statement.collect_var_declarations(&mut declarations);
        }
        declarations
    }

    /// Returns Annex B.3.2 candidates whose var replacement passes early errors.
    #[cfg(feature = "annex_b")]
    #[must_use]
    pub fn annex_b_function_aliases(&self) -> Vec<BoundName<'_>> {
        annex_b::function_aliases(self.statements())
    }
}

/// A function's optional binding name and its source range.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionName {
    /// Decoded binding identifier.
    pub name: String,
    /// Original identifier range.
    pub span: Span,
}

/// A class definition with its ordered elements.
#[derive(Clone, Debug, PartialEq)]
pub struct Class {
    /// Internal class binding, also the declaration binding when present.
    pub name: Option<FunctionName>,
    /// Superclass expression, absent for a base class.
    pub heritage: Option<Expr>,
    /// Whether the constructor body was synthesized for an omitted constructor.
    pub default_constructor: bool,
    /// Explicit constructor, or an empty default constructor body.
    pub constructor: Rc<Function>,
    /// Non-constructor methods, accessors, fields, and static blocks in source order.
    pub elements: Vec<ClassElement>,
    /// Complete class definition source text.
    pub source: FunctionSource,
}

/// An instance or static ordinary method/accessor or public field.
#[derive(Clone, Debug, PartialEq)]
pub enum ClassElement {
    /// Ordinary method or accessor syntax.
    Method {
        /// Whether the property is defined on the constructor.
        is_static: bool,
        /// Method syntax and key; kind is Method, Getter, or Setter.
        property: ObjectProperty,
    },
    /// Public field syntax; an absent initializer supplies undefined.
    Field {
        /// Whether the field is initialized on the constructor.
        is_static: bool,
        /// Literal or computed field name.
        name: PropertyName,
        /// AssignmentExpression evaluated in a fresh initializer context.
        initializer: Option<Rc<Expr>>,
        /// Complete field range, including its semicolon when present.
        span: Span,
    },
    /// Static initialization statements with their own function scope.
    StaticBlock {
        /// Statement list with no top-level return.
        body: FunctionBody,
        /// Complete static block range, including the modifier and braces.
        span: Span,
    },
}

impl ClassElement {
    /// Whether this element belongs to the constructor rather than instances.
    #[must_use]
    pub fn is_static(&self) -> bool {
        match self {
            Self::Method { is_static, .. } | Self::Field { is_static, .. } => *is_static,
            Self::StaticBlock { .. } => true,
        }
    }

    /// Element name, or `None` for a static initialization block.
    #[must_use]
    pub fn name(&self) -> Option<&PropertyName> {
        match self {
            Self::Method { property, .. } => Some(&property.name),
            Self::Field { name, .. } => Some(name),
            Self::StaticBlock { .. } => None,
        }
    }

    /// Complete element range.
    #[must_use]
    pub fn span(&self) -> Span {
        match self {
            Self::Method { property, .. } => property.span,
            Self::Field { span, .. } => *span,
            Self::StaticBlock { span, .. } => *span,
        }
    }
}

/// The supported ordinary, asynchronous and generator function grammar forms.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FunctionKind {
    /// An ordinary function, method or accessor.
    Ordinary,
    /// An async function or arrow.
    Async,
    /// A synchronous generator function.
    Generator,
    /// An asynchronous generator function or method.
    AsyncGenerator,
}

impl FunctionKind {
    pub(crate) fn is_async(self) -> bool {
        matches!(self, Self::Async | Self::AsyncGenerator)
    }

    pub(crate) fn is_generator(self) -> bool {
        matches!(self, Self::Generator | Self::AsyncGenerator)
    }
}

/// Shared syntax for a function, method, or accessor body.
#[derive(Clone, Debug, PartialEq)]
pub struct Function {
    /// Function grammar and evaluation kind.
    pub kind: FunctionKind,
    /// Binding name, absent for anonymous expressions, methods, and accessors.
    pub name: Option<FunctionName>,
    /// Binding parameters, including defaults and an optional final rest pattern.
    pub parameters: Rc<[Parameter]>,
    /// Shared function body syntax.
    pub body: FunctionBody,
    /// Exact function source text.
    pub source: FunctionSource,
}

/// A shared statement list for functions, class static blocks and Modules.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionBody {
    pub(crate) statements: StatementList,
    pub(crate) strict: bool,
}

impl FunctionBody {
    /// Returns the function's top-level statements.
    #[must_use]
    pub fn statements(&self) -> &[Statement] {
        &self.statements
    }
    /// Returns the ID of a top-level statement in source order.
    #[must_use]
    pub fn statement_id(&self, index: usize) -> Option<StatementId> {
        self.statements.root_id(index)
    }

    /// Looks up a statement by an ID from this body or one of its clones.
    #[must_use]
    pub fn statement(&self, id: StatementId) -> Option<&Statement> {
        self.statements.statement(id)
    }

    /// Returns the stable ID of an immediate child, indexing it on first use.
    pub fn child_statement_id(
        &self,
        parent: StatementId,
        child: StatementChild,
    ) -> Result<Option<StatementId>, TryReserveError> {
        self.statements.child_id(parent, child)
    }

    /// Returns the strictness recorded for this statement list.
    #[must_use]
    pub fn is_strict(&self) -> bool {
        self.strict
    }
    /// Returns direct function declarations, excluding nested blocks/functions.
    #[must_use]
    pub fn function_declarations(&self) -> Vec<&Function> {
        self.declared_functions().collect()
    }

    /// Iterates over direct function declarations in source order.
    pub fn declared_functions(
        &self,
    ) -> impl DoubleEndedIterator<Item = &Function> + ExactSizeIterator {
        self.statements.declarations().functions(self.statements())
    }

    /// Returns function-scoped var names, excluding nested functions.
    #[must_use]
    pub fn var_declarations(&self) -> Vec<BoundName<'_>> {
        self.declared_var_names().collect()
    }

    /// Iterates over function-scoped var names in source order.
    pub fn declared_var_names(&self) -> impl ExactSizeIterator<Item = BoundName<'_>> {
        self.statements.declarations().variables()
    }

    /// Whether the body contains a direct lexical declaration.
    #[must_use]
    pub fn has_lexical_declarations(&self) -> bool {
        self.statements.declarations().has_lexical_declarations
    }

    /// Returns Annex B.3.2 candidates before checking formal parameter names.
    #[cfg(feature = "annex_b")]
    #[must_use]
    pub fn annex_b_function_aliases(&self) -> Vec<BoundName<'_>> {
        self.annex_b_alias_candidates().collect()
    }

    /// Iterates over Annex B.3.2 candidates before checking formal parameters.
    #[cfg(feature = "annex_b")]
    pub fn annex_b_alias_candidates(&self) -> impl ExactSizeIterator<Item = BoundName<'_>> {
        self.statements
            .declarations()
            .annex_b_aliases(self.statements())
    }
}

/// The two concise-body forms of an arrow.
#[derive(Clone, Debug, PartialEq)]
pub enum ArrowBody {
    /// An assignment expression whose value is returned.
    Expression(Rc<Expr>),
    /// A function body requiring an explicit return to produce a value.
    Block(FunctionBody),
}

fn functions_in(statements: &[Statement]) -> Vec<&Function> {
    statements
        .iter()
        .filter_map(Statement::top_level_function_declaration)
        .collect()
}

/// A statement with its source range.
#[derive(Clone, Debug, PartialEq)]
pub struct Statement {
    /// Statement form.
    pub kind: StatementKind,
    /// Source range.
    pub span: Span,
}

impl Statement {
    /// Returns the var-scoped declaration in a Script or function statement list.
    #[must_use]
    pub fn top_level_function_declaration(&self) -> Option<&Function> {
        let mut statement = self;
        while let StatementKind::Labelled { body, .. } = &statement.kind {
            statement = body;
        }
        statement.function_declaration()
    }

    /// Returns the function declaration contributed to a Block or CaseBlock.
    #[must_use]
    pub fn block_function_declaration(&self) -> Option<&Function> {
        match &self.kind {
            StatementKind::Labelled { body, .. } => body.function_declaration(),
            _ => self.function_declaration(),
        }
    }

    fn function_declaration(&self) -> Option<&Function> {
        match &self.kind {
            StatementKind::Function(function) => Some(function),
            _ => None,
        }
    }

    pub(crate) fn collect_var_declarations<'a>(&'a self, declarations: &mut Vec<BoundName<'a>>) {
        match &self.kind {
            StatementKind::Var(bindings) => declarations.extend(variable_names(bindings)),
            StatementKind::Block(body) => {
                for statement in body {
                    statement.collect_var_declarations(declarations);
                }
            }
            StatementKind::If {
                consequent,
                alternate,
                ..
            } => {
                consequent.collect_var_declarations(declarations);
                if let Some(alternate) = alternate {
                    alternate.collect_var_declarations(declarations);
                }
            }
            StatementKind::While { body, .. }
            | StatementKind::DoWhile { body, .. }
            | StatementKind::With { body, .. }
            | StatementKind::Labelled { body, .. } => body.collect_var_declarations(declarations),
            StatementKind::For {
                initializer, body, ..
            } => {
                if let Some(ForInitializer::Var(bindings)) = initializer {
                    declarations.extend(variable_names(bindings));
                }
                body.collect_var_declarations(declarations);
            }
            StatementKind::ForOf { binding, body, .. }
            | StatementKind::ForIn { binding, body, .. } => {
                if let ForBinding::Var(binding) = binding {
                    declarations.extend(variable_names(std::slice::from_ref(binding)));
                }
                body.collect_var_declarations(declarations);
            }
            StatementKind::Switch { clauses, .. } => {
                for statement in clauses.iter().flat_map(|c| &c.statements) {
                    statement.collect_var_declarations(declarations);
                }
            }
            StatementKind::Try {
                body,
                handler,
                finalizer,
            } => {
                body.collect_var_declarations(declarations);
                if let Some(handler) = handler {
                    handler.body.collect_var_declarations(declarations);
                }
                if let Some(finalizer) = finalizer {
                    finalizer.collect_var_declarations(declarations);
                }
            }
            StatementKind::Empty
            | StatementKind::Debugger
            | StatementKind::Expression(_)
            | StatementKind::Lexical { .. }
            | StatementKind::Using(_)
            | StatementKind::Break(_)
            | StatementKind::Continue(_)
            | StatementKind::Throw(_)
            | StatementKind::Return(_)
            | StatementKind::Function(_)
            | StatementKind::Class(_) => {}
        }
    }
}

/// Supported statements and declarations.
#[derive(Clone, Debug, PartialEq)]
pub enum StatementKind {
    /// An empty statement.
    Empty,
    /// A debugger statement.
    Debugger,
    /// An expression statement.
    Expression(Expr),
    /// A function declaration; default exports permit anonymous declarations.
    Function(Rc<Function>),
    /// A class declaration with a mutable lexical declaration binding.
    Class(Rc<Class>),
    /// A variable declaration in the surrounding variable environment.
    Var(Vec<BindingElement>),
    /// A lexical declaration.
    Lexical {
        /// Whether bindings may be reassigned.
        mutable: bool,
        /// Bindings in source order.
        bindings: Vec<BindingElement>,
    },
    /// Immutable resource bindings disposed when their lexical scope exits.
    Using(Vec<BindingElement>),
    /// A block with its own lexical environment.
    Block(Vec<Statement>),
    /// A non-strict statement whose object supplies additional identifier bindings.
    With {
        /// Value converted to the binding object.
        object: Expr,
        /// Statement evaluated inside the object environment.
        body: Box<Statement>,
    },
    /// A try statement with a catch clause, a finally clause, or both.
    Try {
        /// Protected block.
        body: Box<Statement>,
        /// Catch clause, when present.
        handler: Option<Box<CatchClause>>,
        /// Block evaluated after the protected block or catch completes.
        finalizer: Option<Box<Statement>>,
    },
    /// A switch statement with a shared lexical scope for its clauses.
    Switch {
        /// Value matched against case expressions.
        discriminant: Expr,
        /// Case and default clauses in source order.
        clauses: Vec<SwitchClause>,
    },
    /// A conditional statement.
    If {
        /// Condition.
        test: Expr,
        /// Selected when the condition is truthy.
        consequent: Box<Statement>,
        /// Selected when the condition is falsy.
        alternate: Option<Box<Statement>>,
    },
    /// A loop that tests its condition before each iteration.
    While {
        /// Condition.
        test: Expr,
        /// Repeated statement.
        body: Box<Statement>,
    },
    /// A loop that tests its condition after each iteration.
    DoWhile {
        /// Repeated statement, evaluated at least once.
        body: Box<Statement>,
        /// Condition.
        test: Expr,
    },
    /// A three-clause for loop.
    For {
        /// Evaluated once before the first condition.
        initializer: Option<ForInitializer>,
        /// Condition, or an unconditional loop when absent.
        test: Option<Expr>,
        /// Evaluated after each completed or continued iteration.
        update: Option<Expr>,
        /// Repeated statement.
        body: Box<Statement>,
    },
    /// A synchronous or asynchronous loop over an iterable.
    ForOf {
        /// Whether iteration awaits next results (`for await...of`).
        awaited: bool,
        /// Assignment target or single declaration initialized per iteration.
        binding: ForBinding,
        /// Iterable expression evaluated once before iterator acquisition.
        iterable: Expr,
        /// Repeated statement.
        body: Box<Statement>,
    },
    /// A loop over enumerable string keys of an object and its prototypes.
    ForIn {
        /// Assignment target or single declaration initialized per iteration.
        binding: ForBinding,
        /// Object expression evaluated once before enumeration.
        object: Expr,
        /// Repeated statement.
        body: Box<Statement>,
    },
    /// A statement with a control-flow label.
    Labelled {
        /// Declared label.
        label: Label,
        /// Labelled statement.
        body: Box<Statement>,
    },
    /// Exit the target label, or the nearest loop or switch when absent.
    Break(Option<Label>),
    /// Continue the target loop, or the nearest loop when absent.
    Continue(Option<Label>),
    /// Throw a language value.
    Throw(Expr),
    /// Return from the current function, with undefined when the expression is absent.
    Return(Option<Expr>),
}

/// A catch clause with an optional binding identifier or pattern.
#[derive(Clone, Debug, PartialEq)]
pub struct CatchClause {
    /// The catch binding identifier or pattern, without a top-level initializer.
    pub parameter: Option<BindingPattern>,
    /// Catch block, with its own lexical environment inside the parameter's scope.
    pub body: Box<Statement>,
    /// Source range including the catch keyword, parameter, and block.
    pub span: Span,
}

/// A binding identifier or destructuring binding pattern.
#[derive(Clone, Debug, PartialEq)]
pub struct BindingPattern {
    /// Binding syntax.
    pub kind: BindingPatternKind,
    /// Source range of the identifier or complete pattern.
    pub span: Span,
}

impl BindingPattern {
    /// Iterates over bound identifier names and spans in source order.
    #[inline]
    pub fn iter_bound_names(&self) -> impl Iterator<Item = (&str, Span)> {
        match &self.kind {
            BindingPatternKind::Identifier(name) => Some((name.as_str(), self.span))
                .into_iter()
                .chain(Vec::new()),
            _ => None.into_iter().chain(self.bound_names()),
        }
    }

    /// Collects bound identifier names and their source ranges in source order.
    #[must_use]
    pub fn bound_names(&self) -> Vec<(&str, Span)> {
        if let BindingPatternKind::Identifier(name) = &self.kind {
            return vec![(name.as_str(), self.span)];
        }
        let mut pending = vec![self];
        let mut names = Vec::new();
        while let Some(pattern) = pending.pop() {
            match &pattern.kind {
                BindingPatternKind::Identifier(name) => names.push((name.as_str(), pattern.span)),
                BindingPatternKind::Object { properties, rest } => {
                    if let Some(rest) = rest {
                        pending.push(rest);
                    }
                    pending.extend(
                        properties
                            .iter()
                            .rev()
                            .map(|property| &property.element.pattern),
                    );
                }
                BindingPatternKind::Array { elements, rest } => {
                    if let Some(rest) = rest {
                        pending.push(rest);
                    }
                    pending.extend(
                        elements
                            .iter()
                            .rev()
                            .flatten()
                            .map(|element| &element.pattern),
                    );
                }
            }
        }
        names
    }

    fn expression_depth(&self) -> usize {
        if matches!(&self.kind, BindingPatternKind::Identifier(_)) {
            return 0;
        }
        let mut pending = vec![self];
        let mut depth = 0;
        while let Some(pattern) = pending.pop() {
            match &pattern.kind {
                BindingPatternKind::Identifier(_) => {}
                BindingPatternKind::Object { properties, rest } => {
                    for property in properties {
                        if let PropertyName::Computed(expression) = &property.key {
                            depth = depth.max(expression.depth);
                        }
                        if let Some(expression) = &property.element.initializer {
                            depth = depth.max(expression.depth);
                        }
                        pending.push(&property.element.pattern);
                    }
                    pending.extend(rest.as_deref());
                }
                BindingPatternKind::Array { elements, rest } => {
                    for element in elements.iter().flatten() {
                        if let Some(expression) = &element.initializer {
                            depth = depth.max(expression.depth);
                        }
                        pending.push(&element.pattern);
                    }
                    pending.extend(rest.as_deref());
                }
            }
        }
        depth
    }
}

/// The syntax of a binding identifier or pattern.
#[derive(Clone, Debug, PartialEq)]
pub enum BindingPatternKind {
    /// A decoded identifier name.
    Identifier(String),
    /// Ordered object properties and an optional final rest identifier.
    Object {
        /// Properties in source order, including shorthand entries.
        properties: Vec<BindingProperty>,
        /// Rest binding, whose kind is always Identifier.
        rest: Option<Box<BindingPattern>>,
    },
    /// Ordered iterator elements, elisions, and an optional final rest target.
    Array {
        /// Elements in source order; None consumes an iterator step as an elision.
        elements: Vec<Option<BindingElement>>,
        /// Rest identifier or nested pattern.
        rest: Option<Box<BindingPattern>>,
    },
}

/// One object binding property.
#[derive(Clone, Debug, PartialEq)]
pub struct BindingProperty {
    /// Literal or computed property key.
    pub key: PropertyName,
    /// Bound target and optional default initializer.
    pub element: BindingElement,
}

/// A binding target with an optional default initializer.
#[derive(Clone, Debug, PartialEq)]
pub struct BindingElement {
    /// Bound identifier or nested pattern.
    pub pattern: BindingPattern,
    /// Evaluated only when the corresponding value is undefined.
    pub initializer: Option<Expr>,
}

/// An object or array destructuring assignment pattern (13.15.5).
#[derive(Clone, Debug, PartialEq)]
pub struct AssignmentPattern {
    /// Ordered assignment operations.
    pub kind: AssignmentPatternKind,
    /// Source range of the complete pattern.
    pub span: Span,
}

/// Destructuring assignment operations, retaining elisions and final rest targets.
#[derive(Clone, Debug, PartialEq)]
pub enum AssignmentPatternKind {
    /// Ordered property reads and an optional final rest reference.
    Object {
        /// Properties in source order.
        properties: Vec<AssignmentProperty>,
        /// Reference receiving a fresh ordinary object.
        rest: Option<Box<Expr>>,
    },
    /// Ordered iterator elements and an optional final rest reference or pattern.
    Array {
        /// None consumes an iterator step without reading its value.
        elements: Vec<Option<AssignmentElement>>,
        /// Target receiving a fresh intrinsic Array.
        rest: Option<AssignmentTarget>,
    },
}

/// A reference or nested pattern receiving a destructured value.
#[derive(Clone, Debug, PartialEq)]
pub enum AssignmentTarget {
    /// Identifier or property reference, with parentheses retained.
    Reference(Box<Expr>),
    /// A nested object or array assignment pattern.
    Pattern(Box<AssignmentPattern>),
}

impl AssignmentTarget {
    /// Source range of the reference or nested pattern.
    #[must_use]
    pub fn span(&self) -> Span {
        match self {
            Self::Reference(expression) => expression.span,
            Self::Pattern(pattern) => pattern.span,
        }
    }
}

/// One destructuring assignment target and its optional default expression.
#[derive(Clone, Debug, PartialEq)]
pub struct AssignmentElement {
    /// Target evaluated before reading the source value unless it is a pattern.
    pub target: AssignmentTarget,
    /// Evaluated only when the corresponding value is undefined.
    pub initializer: Option<Expr>,
}

/// One property in an object assignment pattern.
#[derive(Clone, Debug, PartialEq)]
pub struct AssignmentProperty {
    /// Literal or computed property key.
    pub key: PropertyName,
    /// Target and optional default expression.
    pub element: AssignmentElement,
}

impl AssignmentPattern {
    pub(crate) fn expression_depth(&self) -> usize {
        fn target_depth<'a>(
            target: &'a AssignmentTarget,
            offset: usize,
            depth: &mut usize,
            pending: &mut Vec<(&'a AssignmentPattern, usize)>,
        ) {
            match target {
                AssignmentTarget::Reference(expression) => {
                    *depth = (*depth).max(offset + expression.depth);
                }
                AssignmentTarget::Pattern(pattern) => pending.push((pattern.as_ref(), offset + 1)),
            }
        }
        let mut pending = vec![(self, 0)];
        let mut depth = 0;
        while let Some((pattern, offset)) = pending.pop() {
            match &pattern.kind {
                AssignmentPatternKind::Object { properties, rest } => {
                    for property in properties {
                        target_depth(&property.element.target, offset, &mut depth, &mut pending);
                    }
                    if let Some(rest) = rest {
                        depth = depth.max(offset + rest.depth);
                    }
                    for property in properties {
                        if let PropertyName::Computed(key) = &property.key {
                            depth = depth.max(offset + key.depth);
                        }
                        if let Some(initializer) = &property.element.initializer {
                            depth = depth.max(offset + initializer.depth);
                        }
                    }
                }
                AssignmentPatternKind::Array { elements, rest } => {
                    for element in elements.iter().flatten() {
                        target_depth(&element.target, offset, &mut depth, &mut pending);
                    }
                    if let Some(rest) = rest {
                        target_depth(rest, offset, &mut depth, &mut pending);
                    }
                    for element in elements.iter().flatten() {
                        if let Some(initializer) = &element.initializer {
                            depth = depth.max(offset + initializer.depth);
                        }
                    }
                }
            }
        }
        depth
    }
}

/// A switch clause and its statement list.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchClause {
    /// Case expression, or None for the default clause.
    pub test: Option<Expr>,
    /// Statements executed when the clause is reached.
    pub statements: Vec<Statement>,
    /// Source range, including the case or default keyword.
    pub span: Span,
}

/// The initialization clause of a three-clause for loop.
#[derive(Clone, Debug, PartialEq)]
pub enum ForInitializer {
    /// An expression whose value is discarded.
    Expression(Expr),
    /// Variable declarations in the surrounding variable environment.
    Var(Vec<BindingElement>),
    /// Immutable resource declarations retained for the lifetime of the loop.
    Using(Vec<BindingElement>),
    /// A declaration in a new loop scope.
    Lexical {
        /// Whether bindings may be reassigned and are copied per iteration.
        mutable: bool,
        /// Bindings in source order.
        bindings: Vec<BindingElement>,
    },
}

/// The supported binding forms of for-in and synchronous for-of loops (14.7.5).
#[derive(Clone, Debug, PartialEq)]
pub enum ForBinding {
    /// A reference evaluated anew after each iterator value is read.
    Assignment(Expr),
    /// A destructuring assignment evaluated anew for each iteration value.
    Pattern(AssignmentPattern),
    /// A var binding in the surrounding variable environment, without initializer.
    Var(BindingElement),
    /// A fresh immutable resource binding disposed after each for-of iteration.
    Using(BindingPattern),
    /// A fresh lexical binding for each iteration, without initializer.
    Lexical {
        /// Whether the iteration binding may be reassigned.
        mutable: bool,
        /// Binding identifier or pattern, without a top-level initializer.
        binding: BindingPattern,
    },
}

/// A decoded label identifier and its source range.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    /// Identifier name.
    pub name: String,
    /// Identifier source range.
    pub span: Span,
}

/// One decoded name from a declaration's BoundNames, retaining its source range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoundName<'a> {
    /// Identifier borrowed from its binding pattern.
    pub name: &'a str,
    /// Original identifier source range.
    pub span: Span,
}

fn variable_names(bindings: &[BindingElement]) -> impl Iterator<Item = BoundName<'_>> {
    bindings
        .iter()
        .flat_map(|binding| binding.pattern.iter_bound_names())
        .map(|(name, span)| BoundName { name, span })
}

/// A formal parameter with an identifier or destructuring binding pattern (15.1).
#[derive(Clone, Debug, PartialEq)]
pub enum Parameter {
    /// A parameter with an optional default initializer.
    Ordinary(BindingElement),
    /// The final parameter, collecting remaining arguments without an initializer.
    Rest(BindingElement),
}

impl Parameter {
    /// Returns the parameter's binding target and any top-level initializer.
    #[must_use]
    pub fn binding(&self) -> &BindingElement {
        match self {
            Self::Ordinary(binding) | Self::Rest(binding) => binding,
        }
    }

    /// Whether this is an ordinary identifier without a default initializer.
    #[must_use]
    pub fn is_simple(&self) -> bool {
        matches!(self, Self::Ordinary(binding) if binding.initializer.is_none()
            && matches!(binding.pattern.kind, BindingPatternKind::Identifier(_)))
    }

    /// Whether this parameter has a default or computed key anywhere in its pattern.
    #[must_use]
    pub fn contains_expression(&self) -> bool {
        self.expression_depth() != 0
    }

    /// Whether this parameter contributes to length before the first default or rest.
    #[must_use]
    pub fn counts_toward_length(&self) -> bool {
        matches!(self, Self::Ordinary(binding) if binding.initializer.is_none())
    }

    pub(crate) fn expression_depth(&self) -> usize {
        let binding = self.binding();
        binding.pattern.expression_depth().max(
            binding
                .initializer
                .as_ref()
                .map_or(0, |expression| expression.depth),
        )
    }
}

/// An expression with its source range.
#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub(crate) depth: usize,
    /// Expression form.
    pub kind: ExprKind,
    /// Source range.
    pub span: Span,
}

impl Expr {
    /// Returns whether this is a call covered by Annex B.3.9.
    #[must_use]
    pub fn is_legacy_call_target(&self) -> bool {
        let mut expression = self;
        while let ExprKind::Parenthesized(inner) = &expression.kind {
            expression = inner;
        }
        cfg!(feature = "annex_b") && matches!(expression.kind, ExprKind::Call { .. })
    }
}

/// Exact function source text retained for Function.prototype.toString.
///
/// Multiple functions share the original source allocation. The selected range
/// includes function parameters/body but excludes surrounding parentheses.
#[derive(Clone, PartialEq)]
pub struct FunctionSource {
    pub(crate) text: Rc<crate::source::SourceText>,
    pub(crate) span: Span,
}

impl FunctionSource {
    /// Returns the original encoded byte range of this definition.
    #[must_use]
    pub fn span(&self) -> Span {
        self.span
    }

    /// Returns original UTF-8 source, or `None` if it contains lone surrogates.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        self.text.as_utf8(self.span.start..self.span.end)
    }

    /// Returns the exact original UTF-16 source, including lone surrogates.
    #[must_use]
    pub fn to_js_string(&self) -> JsString {
        self.text.to_js_string(self.span.start..self.span.end)
    }

    /// Returns the encoded byte length; each lone surrogate occupies three bytes.
    #[must_use]
    pub fn byte_len(&self) -> usize {
        self.span.end - self.span.start
    }
}

impl fmt::Debug for FunctionSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut tuple = f.debug_tuple("FunctionSource");
        match self.as_str() {
            Some(source) => tuple.field(&source),
            None => tuple.field(&self.to_js_string()),
        };
        tuple.finish()
    }
}

/// An Array initializer element (13.2.4).
#[derive(Clone, Debug, PartialEq)]
pub enum ArrayElement {
    /// An elision, which grows length without defining an indexed property.
    Elision,
    /// A single evaluated element, without inferred function names.
    Expression(Expr),
    /// An iterable whose yielded values become individual elements.
    Spread(Expr),
}

impl ArrayElement {
    /// Returns the expression evaluated for this element, absent for an elision.
    #[must_use]
    pub fn expression(&self) -> Option<&Expr> {
        match self {
            Self::Elision => None,
            Self::Expression(expression) | Self::Spread(expression) => Some(expression),
        }
    }
}

/// An ordinary or spread call/construction argument (13.3.8.1).
#[derive(Clone, Debug, PartialEq)]
pub enum Argument {
    /// A single value evaluated in source order.
    Expression(Expr),
    /// Values yielded by a synchronously acquired iterator.
    Spread(Expr),
}

impl Argument {
    /// Returns the expression evaluated for this argument.
    #[must_use]
    pub fn expression(&self) -> &Expr {
        match self {
            Self::Expression(expression) | Self::Spread(expression) => expression,
        }
    }
}

/// Supported expression forms.
#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    /// A primitive literal.
    Literal(Literal),
    /// An Array initializer in source order, including elisions and spread.
    Array(Vec<ArrayElement>),
    /// An ordinary object initializer, in source property order.
    Object(Vec<ObjectElement>),
    /// An untagged template literal. There is one more element than substitution.
    Template {
        /// Cooked and raw components in source order.
        elements: Vec<TemplateElement>,
        /// Expressions interpolated between elements.
        substitutions: Vec<Expr>,
    },
    /// A tagged template call with unconverted substitution arguments.
    TaggedTemplate {
        /// Expression whose value is called with the template and substitutions.
        tag: Box<Expr>,
        /// Shared components identify this template site across syntax clones.
        elements: Rc<[TemplateElement]>,
        /// Expressions evaluated between components, in source order.
        substitutions: Vec<Expr>,
    },
    /// A property/call chain with lazy nullish checks and an ungrouped suffix.
    OptionalChain {
        /// Value or reference evaluated before the first optional step.
        base: Box<Expr>,
        /// Ordered optional and non-optional operations, evaluated iteratively.
        steps: Vec<ChainStep>,
    },
    /// The this binding of the current lexical environment.
    This,
    /// The nearest non-arrow function environment's newTarget binding.
    NewTarget,
    /// Module-context import.meta; the module host supplies its runtime object.
    ImportMeta,
    /// An identifier reference.
    Identifier(String),
    /// A private brand check, whose right operand is a ShiftExpression (13.10).
    PrivateIn {
        /// Private identifier resolved in the enclosing class scope.
        name: PrivateIdentifier,
        /// Value checked for the private element.
        value: Box<Expr>,
    },
    /// A parenthesized expression. Retained for grammar restrictions.
    Parenthesized(Box<Expr>),
    /// A dotted, computed, or private property reference.
    Member(Box<Expr>, PropertyName),
    /// A property reference through the enclosing method's home-object prototype.
    SuperProperty(PropertyName),
    /// A derived constructor's super call, also permitted in its arrows/eval.
    SuperCall(Vec<Argument>),
    /// A call with an ordered list of ordinary and spread arguments.
    Call {
        /// Expression whose value is called; references retain their receiver.
        callee: Box<Expr>,
        /// Argument expressions in source order.
        arguments: Vec<Argument>,
    },
    /// A dynamic import with a specifier and optional import options (13.3.10).
    ImportCall {
        /// Module specifier expression, evaluated before options.
        specifier: Box<Expr>,
        /// Optional second expression, including explicit undefined.
        options: Option<Box<Expr>>,
    },
    /// Construction with optional parentheses and ordered ordinary/spread arguments.
    New {
        /// Expression whose value must be a constructor at runtime.
        callee: Box<Expr>,
        /// None for the bare new form; Some includes explicit empty parentheses.
        arguments: Option<Vec<Argument>>,
    },
    /// An ordinary function expression with optional local name.
    Function(Rc<Function>),
    /// A base class expression, with an optional immutable internal binding.
    Class(Rc<Class>),
    /// An assignment whose value is the original RHS after destructuring writes.
    DestructuringAssign {
        /// Object or array assignment pattern.
        pattern: Box<AssignmentPattern>,
        /// Evaluated before any target reference, key, or default.
        value: Box<Expr>,
    },
    /// An ordinary or async arrow with binding parameters and optional defaults.
    Arrow {
        /// Ordinary or asynchronous evaluation, with lexical this/arguments.
        kind: FunctionKind,
        /// Parameters in source order, with optional default-value initializers.
        parameters: Rc<[Parameter]>,
        /// Shared body syntax, evaluated when the function is called.
        body: ArrowBody,
        /// Exact retained source for standard function stringification.
        source: FunctionSource,
    },
    /// A prefix unary expression.
    Unary(UnaryOp, Box<Expr>),
    /// AwaitExpression with a UnaryExpression operand (13.3.9).
    Await(Box<Expr>),
    /// YieldExpression, retaining delegation and an optional operand.
    Yield {
        /// Whether the operand delegates through an iterator.
        delegated: bool,
        /// Absent for bare yield.
        argument: Option<Box<Expr>>,
    },
    /// An increment or decrement of a reference.
    Update {
        /// Increment or decrement.
        op: UpdateOp,
        /// Assignment target.
        argument: Box<Expr>,
        /// Whether the operator precedes its argument.
        prefix: bool,
    },
    /// A binary expression, including short-circuit operators.
    Binary(BinaryOp, Box<Expr>, Box<Expr>),
    /// Two or more left-associated operations evaluated without native recursion.
    BinaryChain {
        /// Value evaluated before the first operation.
        head: Box<Expr>,
        /// Operations and right operands in their original evaluation order.
        steps: Vec<BinaryStep>,
    },
    /// A simple assignment to a validated reference expression.
    Assign(Box<Expr>, Box<Expr>),
    /// A compound assignment to a validated reference, including logical assignment.
    CompoundAssign(BinaryOp, Box<Expr>, Box<Expr>),
    /// A conditional expression.
    Conditional(Box<Expr>, Box<Expr>, Box<Expr>),
}

/// One operation in an ordered left-associated binary expression chain.
#[derive(Clone, Debug, PartialEq)]
pub struct BinaryStep {
    /// Operator applied to the previous accumulated value and this operand.
    pub op: BinaryOp,
    /// Operand whose grouping and precedence are retained independently.
    pub right: Expr,
    /// Complete original binary-expression prefix range.
    pub span: Span,
}

/// An object initializer element (13.2.5), evaluated in source order.
#[derive(Clone, Debug, PartialEq)]
pub enum ObjectElement {
    /// A named data, prototype, method, or accessor definition.
    Property(ObjectProperty),
    /// An expression whose enumerable own properties are copied.
    Spread(Expr),
}

/// A property definition in an object initializer.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectProperty {
    /// The literal or computed property name.
    pub name: PropertyName,
    /// Initializer, shorthand reference, or Function expression for a method/accessor.
    pub value: Expr,
    /// The property definition's evaluation form.
    pub kind: PropertyKind,
    /// Source range of the entire definition.
    pub span: Span,
}

/// Implemented object-initializer property forms.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PropertyKind {
    /// A colon-separated ordinary data property.
    Data,
    /// An identifier reference used as both name and value.
    Shorthand,
    /// A non-computed `__proto__` colon definition.
    Prototype,
    /// A concise ordinary method, without a Construct internal method.
    Method,
    /// A getter with no formal parameters.
    Getter,
    /// A setter with exactly one formal parameter.
    Setter,
}

/// A property name before runtime ToPropertyKey conversion.
#[derive(Clone, Debug, PartialEq)]
pub enum PropertyName {
    /// A String, Number, or BigInt literal. Identifier names become strings.
    Literal(Literal),
    /// A bracketed assignment expression.
    Computed(Box<Expr>),
    /// A private class element or property reference, never an ordinary key.
    Private(PrivateIdentifier),
}

/// A decoded PrivateIdentifier, retaining the complete original token range.
#[derive(Clone, Debug, PartialEq)]
pub struct PrivateIdentifier {
    /// StringValue including the initial hash, independent of source escapes.
    pub name: String,
    /// Hash and IdentifierName source range.
    pub span: Span,
}

/// One property access or call within an optional chain (13.3.10).
#[derive(Clone, Debug, PartialEq)]
pub struct ChainStep {
    /// Short-circuit the whole chain when this step's base is null or undefined.
    pub optional: bool,
    /// Property or argument syntax evaluated only after its nullish check.
    pub kind: ChainStepKind,
    /// Source range for this operation.
    pub span: Span,
}

/// An optional-chain operation, preserving property references for later calls.
#[derive(Clone, Debug, PartialEq)]
pub enum ChainStepKind {
    /// Property access with an identifier or computed name.
    Property(PropertyName),
    /// A call with ordinary or spread arguments.
    Call(Vec<Argument>),
}

/// A template literal component, excluding its delimiters.
#[derive(Clone, Debug, PartialEq)]
pub struct TemplateElement {
    /// Text with escapes interpreted, or None for an invalid escape sequence.
    pub cooked: Option<JsString>,
    /// Text with escapes preserved and CR/CRLF normalized to LF.
    pub raw: JsString,
    /// Source range excluding delimiters.
    pub span: Span,
}

/// Literal syntax values.
#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    /// The null value.
    Null,
    /// A Boolean value.
    Boolean(bool),
    /// An IEEE 754 binary64 value.
    Number(f64),
    /// An exact unsigned integer, converted under the evaluator's resource budget.
    BigInt {
        /// Validated digits with separators, prefix, and suffix removed.
        digits: String,
        /// The source radix: 2, 8, 10, or 16.
        radix: u32,
    },
    /// UTF-16 code units, including lone surrogates.
    String(JsString),
    /// A validated RegExp Pattern and its original flag characters.
    RegExp {
        /// Pattern text without literal delimiters.
        body: JsString,
        /// Validated original flags, preserving their source order.
        flags: JsString,
    },
}

/// Increment and decrement operators.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpdateOp {
    /// Add one to the numeric value.
    Increment,
    /// Subtract one from the numeric value.
    Decrement,
}

/// Prefix operators.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnaryOp {
    /// Numeric conversion.
    Plus,
    /// Numeric negation.
    Minus,
    /// Boolean negation.
    Not,
    /// Bitwise complement.
    BitNot,
    /// The void operator.
    Void,
    /// The typeof operator.
    Typeof,
    /// Delete a reference, or evaluate and discard a non-reference.
    Delete,
}

/// Binary operators, ordered independently of precedence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BinaryOp {
    /// Addition or string concatenation.
    Add,
    /// Subtraction.
    Subtract,
    /// Multiplication.
    Multiply,
    /// Division.
    Divide,
    /// Remainder.
    Remainder,
    /// Exponentiation.
    Exponentiate,
    /// Abstract equality.
    Equal,
    /// Negated abstract equality.
    NotEqual,
    /// Strict equality.
    StrictEqual,
    /// Negated strict equality.
    StrictNotEqual,
    /// Less than.
    Less,
    /// Less than or equal.
    LessEqual,
    /// Greater than.
    Greater,
    /// Greater than or equal.
    GreaterEqual,
    /// Whether an object has an own or inherited property.
    In,
    /// Whether a value is an instance of the right-hand function/object.
    Instanceof,
    /// Logical conjunction.
    And,
    /// Logical disjunction.
    Or,
    /// Nullish coalescing.
    Nullish,
    /// Bitwise conjunction.
    BitAnd,
    /// Bitwise disjunction.
    BitOr,
    /// Bitwise exclusive disjunction.
    BitXor,
    /// Signed left shift.
    LeftShift,
    /// Signed right shift.
    RightShift,
    /// Unsigned right shift.
    UnsignedRightShift,
    /// Evaluate both operands and return the second.
    Comma,
}
