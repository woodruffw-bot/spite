//! Scanner context for division tokens that may need a RegExp rescan.

use super::{Diagnostic, Kind, Parser, Token, lexer};

pub(super) struct RegExpCheckpoint {
    index: usize,
    lexer: lexer::Checkpoint,
    template_braces: Vec<usize>,
}

impl Parser {
    pub(super) fn checkpoint_regexp(&mut self, start: lexer::Checkpoint) {
        // A division token leaves template nesting unchanged.
        self.regexp_checkpoints.push(RegExpCheckpoint {
            index: self.tokens.len(),
            lexer: start,
            template_braces: self.template_braces.clone(),
        });
    }

    pub(super) fn cache_next_token(&mut self, regexp: bool) -> Result<(), Diagnostic> {
        match self.scan_token(regexp) {
            Ok(token) => {
                self.tokens.push(token);
                Ok(())
            }
            Err(error) => {
                self.tokens.push(Token {
                    kind: Kind::Eof,
                    span: error.span,
                    newline: false,
                    escaped: false,
                    legacy: false,
                });
                self.lookahead_error = Some(error.clone());
                self.scan_error = Some(error.clone());
                Err(error)
            }
        }
    }

    pub(super) fn rescan_regexp(&mut self) -> Result<(), Diagnostic> {
        // ECMA-262 12 selects RegExp at this primary-expression solidus. Restore
        // trivia and template state before the token, discard the Div-goal
        // suffix, and retain the replacement token in the ordinary cache.
        let checkpoint_index = self
            .regexp_checkpoints
            .binary_search_by_key(&self.index, |checkpoint| checkpoint.index)
            .expect("division token has a RegExp checkpoint");
        self.regexp_checkpoints.truncate(checkpoint_index + 1);
        let checkpoint = self.regexp_checkpoints.pop().expect("RegExp checkpoint");
        self.lexer.restore(checkpoint.lexer);
        self.template_braces = checkpoint.template_braces;
        self.tokens.truncate(self.index);
        if self
            .computed_class_name
            .as_ref()
            .is_some_and(|(_, end, _)| *end > self.index)
        {
            self.computed_class_name = None;
        }
        self.arrow_heads.clear();
        self.pattern_covers.clear();
        self.cache_next_token(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::Literal;
    use spite_source::{DiagnosticKind, JsString};

    #[test]
    fn regexp_rescan_keeps_earlier_checkpoints_and_discards_the_lookahead_suffix() {
        let mut parser = Parser::try_new("1 / 2;\n /=foo/ + 3").unwrap();
        let _ = parser.token_at(100);
        assert_eq!(parser.regexp_checkpoints.len(), 3);
        let division_index = parser.regexp_checkpoints[0].index;
        parser.index = parser.regexp_checkpoints[1].index;
        assert!(parser.at("/="));

        assert_eq!(parser.regexp_diagnostic(), None);
        assert!(parser.current().newline);
        assert_eq!(
            parser.current().kind,
            Kind::RegExp {
                body: JsString::from("=foo"),
                flags: JsString::default(),
            }
        );
        let _ = parser.token_at(100);
        assert_eq!(parser.regexp_checkpoints.len(), 1);
        assert_eq!(parser.regexp_checkpoints[0].index, division_index);
        assert_eq!(parser.tokens[division_index].kind, Kind::Punct("/"));
    }

    #[test]
    fn regexp_rescan_replaces_a_failed_div_suffix_and_preserves_trivia() {
        let mut parser = Parser::try_new("(x =\n /\\)/g)\n+ 1").unwrap();
        let _ = parser.token_at(100);
        assert!(parser.lookahead_error.is_some());
        for _ in 0..3 {
            parser.bump();
        }
        assert_eq!(parser.current().kind, Kind::Punct("/"));
        let diagnostic = parser.regexp_diagnostic();
        assert_eq!(diagnostic, None);
        assert!(parser.current().newline);
        assert!(matches!(parser.current().kind, Kind::RegExp { .. }));
        assert!(parser.lookahead_error.is_none());
        parser.bump();
        assert!(parser.at(")"));
        parser.bump();
        assert!(parser.at("+"));
        assert!(parser.current().newline);
        parser.bump();
        assert!(matches!(
            parser.current().kind,
            Kind::Literal(Literal::Number(1.0))
        ));
        parser.bump();
        assert_eq!(parser.current().kind, Kind::Eof);
        assert!(parser.regexp_checkpoints.is_empty());
        assert!(parser.finish(Ok(())).is_ok());
    }

    #[test]
    fn regexp_rescan_restores_template_nesting_before_cached_literal_contents() {
        let mut parser = Parser::try_new("`outer${ { key: /[}`]/g } }tail` + 1").unwrap();
        while !parser.at("/") {
            parser.bump();
        }
        let index = parser.index;
        let _ = parser.token_at(index + 100);
        let diagnostic = parser.regexp_diagnostic();
        assert_eq!(diagnostic, None);
        assert_eq!(parser.template_braces, [1]);
        parser.bump();
        assert!(parser.at("}"));
        assert_eq!(parser.template_braces, [0]);
        parser.bump();
        let Kind::Template {
            element,
            tail: true,
            continuation: true,
        } = &parser.current().kind
        else {
            panic!("expected outer template tail");
        };
        assert_eq!(element.raw, JsString::from("tail"));
        assert!(parser.template_braces.is_empty());
        parser.bump();
        assert!(parser.at("+"));
        assert!(parser.regexp_checkpoints.is_empty());
        assert!(parser.finish(Ok(())).is_ok());
    }

    #[test]
    fn failed_regexp_rescans_keep_an_authoritative_error_and_eof_sentinel() {
        let mut parser = Parser::try_new("(x = /a\n/)").unwrap();
        let _ = parser.token_at(100);
        for _ in 0..3 {
            parser.bump();
        }
        let error = parser.regexp_diagnostic().unwrap();
        assert_eq!(error.kind, DiagnosticKind::Syntax);
        assert_eq!(parser.current().kind, Kind::Eof);
        assert_eq!(parser.finish(Ok(())).unwrap_err(), error);
        assert!(parser.regexp_checkpoints.is_empty());
    }
}
