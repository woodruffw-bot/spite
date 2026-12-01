//! Module grammar goal, strict code and retained ordinary items (16.2).

use super::{
    ArrayElement, AssignmentElement, AssignmentPattern, AssignmentPatternKind, AssignmentTarget,
    AwaitContext, BTreeSet, BindingElement, BindingPattern, BindingPatternKind, ChainStepKind,
    Class, ClassElement, ControlContext, Diagnostic, DiagnosticKind, ExportDeclaration, ExportKind,
    ExportSpecifier, Expr, ExprKind, ForBinding, ForInitializer, ImportAttribute, ImportBinding,
    ImportDeclaration, ImportEntry, ImportName, IndirectExportEntry, JsString, Kind, Literal,
    LocalExportEntry, Module, ModuleEntries, ModuleExportName, ModuleRequest, ObjectElement,
    Parser, PropertyName, ScopeKind, Span, Statement, StatementKind, source,
};
use crate::lexer::SourceGoal;
use crate::{directive, validation};
use std::rc::Rc;

mod await_semantics;
mod exports;
mod imports;
mod records;

/// Parses the supported Module body with strict code and top-level Await.
///
/// Static imports and exports retain module records for runtime linking and
/// evaluation. The AST is separate from Script execution input.
pub fn parse_module(source: &str) -> Result<Module, Diagnostic> {
    let mut parser = Parser::try_with_goal(
        Rc::new(source::SourceText::from_str(source)),
        SourceGoal::Module,
    )?;
    let result = contents(&mut parser);
    parser.finish(result)
}

/// Parses a Module with an opted-in UTF-8 source length limit.
pub fn parse_module_with_source_limit(
    source: &str,
    max_bytes: usize,
) -> Result<Module, Diagnostic> {
    if source.len() > max_bytes {
        return Err(Diagnostic::new(
            DiagnosticKind::Limit,
            Span::new(0, source.len()),
            "source size limit exceeded",
        ));
    }
    parse_module(source)
}

/// Parses lossless UTF-16 Module source using the same byte-span convention as Script.
pub fn parse_module_utf16(source: &JsString) -> Result<Module, Diagnostic> {
    let mut parser = Parser::try_with_goal(
        Rc::new(source::SourceText::from_utf16(source)?),
        SourceGoal::Module,
    )?;
    let result = contents(&mut parser);
    parser.finish(result)
}

/// Parses lossless UTF-16 Module source with an opted-in encoded byte limit.
///
/// Scalars use their UTF-8 lengths; each lone surrogate occupies three bytes.
/// The limit is checked before allocating the parser's source representation.
pub fn parse_module_utf16_with_source_limit(
    source: &JsString,
    max_bytes: usize,
) -> Result<Module, Diagnostic> {
    let source = source::SourceText::from_utf16_with_limit(source, Some(max_bytes))?;
    let mut parser = Parser::try_with_goal(Rc::new(source), SourceGoal::Module)?;
    let result = contents(&mut parser);
    parser.finish(result)
}

fn contents(parser: &mut Parser) -> Result<Module, Diagnostic> {
    parser.allow_await_identifier = false;
    parser.await_context = AwaitContext::Body;
    let mut statements = Vec::new();
    let mut imports = Vec::new();
    let mut exports = Vec::new();
    while parser.current().kind != Kind::Eof {
        // Declarations are ModuleItems only at this level. Nested declarations
        // remain Syntax errors; import() and import.meta are expressions.
        if parser.at("export") && !parser.current().escaped {
            let (export, statement) = parser.export_declaration()?;
            exports.push(export);
            if let Some(statement) = statement {
                statements.push(statement);
            }
            continue;
        }
        if parser.at("import")
            && !parser.current().escaped
            && parser
                .token_at(parser.index + 1)
                .is_some_and(|token| !matches!(token.kind, Kind::Punct("(" | ".")))
        {
            imports.push(parser.import_declaration()?);
            continue;
        }
        statements.push(parser.statement(true)?);
    }
    directive::reject_legacy_tokens(&parser.tokens)?;
    validation::validate_scope_with_bindings(
        &statements,
        true,
        ControlContext::default(),
        &mut Vec::new(),
        ScopeKind::Module,
        imports.iter().flat_map(|declaration| {
            declaration
                .bindings
                .iter()
                .map(|binding| (binding.local.as_str(), binding.span))
        }),
    )?;
    exports::validate(&statements, &imports, &exports)?;
    Ok(Module {
        statements: statements.into(),
        imports,
        exports,
    })
}
