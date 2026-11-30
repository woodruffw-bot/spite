//! Three-clause, for-in, and synchronous/asynchronous for-of headers (14.7.4–5).

use crate::validation;
use crate::{
    AwaitContext, BindingPatternKind, Diagnostic, Expr, ExprKind, ForBinding, ForInitializer, Kind,
    Parser, Statement, StatementKind, Token,
};

pub(super) enum ForHeader {
    ThreeClause {
        initializer: Option<ForInitializer>,
        test: Option<Expr>,
        update: Option<Expr>,
    },
    Of {
        awaited: bool,
        binding: ForBinding,
        iterable: Expr,
    },
    In {
        binding: ForBinding,
        object: Expr,
    },
}

impl ForHeader {
    pub(super) fn with_body(self, body: Box<Statement>) -> StatementKind {
        match self {
            Self::ThreeClause {
                initializer,
                test,
                update,
            } => StatementKind::For {
                initializer,
                test,
                update,
                body,
            },
            Self::Of {
                awaited,
                binding,
                iterable,
            } => StatementKind::ForOf {
                awaited,
                binding,
                iterable,
                body,
            },
            Self::In { binding, object } => StatementKind::ForIn {
                binding,
                object,
                body,
            },
        }
    }
}

impl Parser {
    // Finish the header before recursively parsing the body. Large temporary AST
    // values must not remain on native frames at every nested statement level.
    pub(super) fn for_header(&mut self) -> Result<Box<ForHeader>, Diagnostic> {
        let await_span = if self.at("await") {
            if !matches!(self.await_context, AwaitContext::Body) {
                return Err(self.error("for-await-of requires an async body"));
            }
            Some(self.bump().span)
        } else {
            None
        };
        let header = self.for_header_inner(await_span.is_some())?;
        if let Some(span) = await_span
            && !matches!(header.as_ref(), ForHeader::Of { .. })
        {
            return Err(validation::early(
                span,
                "for-await-of requires an of header",
            ));
        }
        Ok(header)
    }

    fn for_header_inner(&mut self, awaited: bool) -> Result<Box<ForHeader>, Diagnostic> {
        self.expect("(")?;
        if let Some(cover) = self.pattern_cover()?
            && self.tokens.get(cover.end).is_some_and(|token| {
                !token.escaped
                    && matches!(&token.kind, Kind::Word(name) if name == "in" || name == "of")
            })
        {
            let binding = ForBinding::Pattern(self.consume_pattern_cover(&cover)?);
            let is_of = self.eat("of");
            if !is_of {
                self.expect("in")?;
            }
            let expression = self.expression_with_in(if is_of { 2 } else { 1 }, true)?;
            self.expect(")")?;
            return Ok(Box::new(if is_of {
                ForHeader::Of {
                    binding,
                    iterable: expression,
                    awaited,
                }
            } else {
                ForHeader::In {
                    binding,
                    object: expression,
                }
            }));
        }
        let header_start = self.current().clone();
        let initializer = if self.at(";") {
            None
        } else if self.eat("var") {
            Some(ForInitializer::Var(self.binding_list(false, true, false)?))
        } else if self.at_using_declaration(true) {
            Some(ForInitializer::Using(self.using_bindings(true)?))
        } else if self.at("const") || self.at_let_declaration() {
            let (mutable, bindings) = self.lexical_bindings(true)?;
            Some(ForInitializer::Lexical { mutable, bindings })
        } else {
            Some(ForInitializer::Expression(
                self.expression_with_in(1, false)?,
            ))
        };
        let is_of = self.eat("of");
        if is_of || self.eat("in") {
            let binding = self.iteration_binding(initializer, &header_start, is_of, awaited)?;
            let expression = self.expression_with_in(if is_of { 2 } else { 1 }, true)?;
            self.expect(")")?;
            Ok(Box::new(if is_of {
                ForHeader::Of {
                    binding,
                    iterable: expression,
                    awaited,
                }
            } else {
                ForHeader::In {
                    binding,
                    object: expression,
                }
            }))
        } else {
            // ECMA-262 12.10.1: ASI never supplies either header semicolon.
            self.expect(";")?;
            let test = if self.at(";") {
                None
            } else {
                Some(self.expression(1)?)
            };
            self.expect(";")?;
            let update = if self.at(")") {
                None
            } else {
                Some(self.expression(1)?)
            };
            self.expect(")")?;
            Ok(Box::new(ForHeader::ThreeClause {
                initializer,
                test,
                update,
            }))
        }
    }

    fn iteration_binding(
        &self,
        initializer: Option<ForInitializer>,
        header_start: &Token,
        is_of: bool,
        awaited: bool,
    ) -> Result<ForBinding, Diagnostic> {
        let invalid_target = if is_of {
            "invalid for-of assignment target"
        } else {
            "invalid for-in assignment target"
        };
        let invalid_binding = if is_of {
            "for-of requires one binding without an initializer"
        } else {
            "for-in requires one binding without an initializer"
        };
        match initializer.expect("in/of follows a parsed header") {
            ForInitializer::Expression(expression) => {
                // 14.7.5 grammar excludes leading let and the bare async-of form.
                if (is_of
                    && !header_start.escaped
                    && (matches!(&header_start.kind, Kind::Word(name) if name == "let")
                        || (!awaited
                            && matches!(&expression.kind, ExprKind::Identifier(name) if name == "async"))))
                    || (!validation::assignment_target(&expression)
                        && !expression.is_legacy_call_target())
                {
                    return Err(validation::early(expression.span, invalid_target));
                }
                Ok(ForBinding::Assignment(expression))
            }
            ForInitializer::Var(mut bindings) => {
                if bindings.len() != 1 {
                    return Err(validation::early(bindings[1].pattern.span, invalid_binding));
                }
                if let Some(initializer) = &bindings[0].initializer
                    && (is_of
                        || !matches!(bindings[0].pattern.kind, BindingPatternKind::Identifier(_)))
                {
                    return Err(validation::early(initializer.span, invalid_binding));
                }
                let binding = bindings.pop().expect("one binding");
                Ok(ForBinding::Var(binding))
            }
            ForInitializer::Using(mut bindings) => {
                if !is_of {
                    return Err(validation::early(
                        header_start.span,
                        "using declaration is not allowed in for-in",
                    ));
                }
                if bindings.len() != 1 {
                    return Err(validation::early(bindings[1].pattern.span, invalid_binding));
                }
                if let Some(initializer) = &bindings[0].initializer {
                    return Err(validation::early(initializer.span, invalid_binding));
                }
                Ok(ForBinding::Using(
                    bindings.pop().expect("one binding").pattern,
                ))
            }
            ForInitializer::Lexical {
                mutable,
                mut bindings,
            } => {
                if bindings.len() != 1 {
                    return Err(validation::early(bindings[1].pattern.span, invalid_binding));
                }
                if let Some(initializer) = &bindings[0].initializer {
                    return Err(validation::early(initializer.span, invalid_binding));
                }
                let binding = bindings.pop().expect("one binding").pattern;
                Ok(ForBinding::Lexical { mutable, binding })
            }
        }
    }
}
