//! Arrow cover grammar for identifier parameters and concise bodies (15.3).

use super::{
    ArrowBody, AwaitContext, Diagnostic, DiagnosticKind, Expr, ExprKind, FunctionKind,
    FunctionSource, Kind, Parameter, Parser, Span, YieldContext, cover,
};
use crate::validation;

pub(super) type Head = std::rc::Rc<cover::Probe<std::rc::Rc<[Parameter]>>>;

impl Parser {
    // Refine the parameter grammar before deciding whether this is an arrow.
    // Defaults use the ordinary expression grammar and select their own goals.
    fn arrow_head(&mut self, start: usize) -> Result<Option<Head>, Diagnostic> {
        match self.token_at(start).map(|token| &token.kind) {
            Some(Kind::Word(_)) => {
                if !self
                    .token_at(start + 1)
                    .is_some_and(|token| token.kind == Kind::Punct("=>"))
                {
                    return Ok(None);
                }
            }
            Some(Kind::Punct("(")) => {}
            _ => return Ok(None),
        }
        let key = self.cover_key(start);
        if let Some(head) = self.arrow_heads.get(&key) {
            return Ok(head.clone());
        }
        // ArrowParameters may not contain AwaitExpression (15.3.1).
        // Restore this context after the probe: a parenthesized expression that
        // is not an arrow still uses its enclosing +Await grammar.
        let previous_context = self.await_context;
        let previous_yield = self.yield_context;
        if matches!(self.yield_context, YieldContext::Body) {
            self.yield_context = YieldContext::Parameters;
        }
        if matches!(self.await_context, AwaitContext::Body) {
            self.await_context = AwaitContext::Parameters;
        }
        let probe = self.probe_cover(|parser| {
            parser.index = start;
            let parameters = if parser.at("(") {
                parser.formal_parameters("invalid arrow binding identifier")?
            } else {
                vec![Parameter::Ordinary(parser.formal_parameter(
                    "invalid arrow binding identifier",
                    false,
                )?)]
                .into()
            };
            if !parser.at("=>") {
                return Err(parser.error("not an arrow head"));
            }
            Ok(parameters)
        });
        self.await_context = previous_context;
        self.yield_context = previous_yield;
        let head = match probe {
            Ok(head) => Some(head),
            Err(error) if error.kind == DiagnosticKind::Syntax => None,
            Err(error) => return Err(error),
        };
        self.arrow_heads.insert(key, head.clone());
        Ok(head)
    }

    pub(super) fn arrow_expression(&mut self) -> Result<Option<Expr>, Diagnostic> {
        let start = self.current().span.start;
        let async_head = if self.at("async")
            && self
                .token_at(self.index + 1)
                .is_some_and(|token| !token.newline)
        {
            let previous_await = self.allow_await_identifier;
            let previous_context = self.await_context;
            let previous_yield = self.yield_context;
            self.allow_await_identifier = false;
            self.await_context = AwaitContext::Parameters;
            let result = self.arrow_head(self.index + 1);
            self.allow_await_identifier = previous_await;
            self.await_context = previous_context;
            self.yield_context = previous_yield;
            result?
        } else {
            None
        };
        let (head, kind) = if let Some(head) = async_head {
            (head, FunctionKind::Async)
        } else {
            let Some(head) = self.arrow_head(self.index)? else {
                return Ok(None);
            };
            (head, FunctionKind::Ordinary)
        };
        if self.tokens[head.end].newline {
            return Err(validation::early(
                self.tokens[head.end].span,
                "line terminator before arrow",
            ));
        }
        self.consume_cover(&head)?;
        let parameters = head.value.clone();
        self.expect("=>")?;
        // Ordinary arrows use ~Await bodies; async arrows use +Await in
        // both parameters and bodies (15.3, 15.9). Other lexical context stays.
        let previous_await = self.allow_await_identifier;
        let previous_context = self.await_context;
        let previous_yield = self.yield_context;
        self.yield_context = YieldContext::None;
        self.allow_await_identifier = kind == FunctionKind::Ordinary;
        self.await_context = if kind == FunctionKind::Async {
            AwaitContext::Body
        } else {
            AwaitContext::None
        };
        let result = (|| {
            Ok(if self.at("{") {
                let body = self.function_body()?;
                (ArrowBody::Block(body), self.tokens[self.index - 1].span.end)
            } else {
                let body = self.expression(2)?;
                let end = body.span.end;
                (ArrowBody::Expression(std::rc::Rc::new(body)), end)
            })
        })();
        self.allow_await_identifier = previous_await;
        self.await_context = previous_context;
        self.yield_context = previous_yield;
        let (body, end) = result?;
        let span = Span::new(start, end);
        let source = FunctionSource {
            text: self.source.clone(),
            span,
        };
        self.make_expr(
            ExprKind::Arrow {
                kind,
                parameters,
                body,
                source,
            },
            span,
        )
        .map(Some)
    }
}
