//! Object data properties and ordinary method/accessor definitions (13.2.5, 15.4).

use super::{
    AwaitContext, Diagnostic, Expr, ExprKind, Function, FunctionKind, FunctionSource, JsString,
    Kind, Literal, ObjectElement, ObjectProperty, Parameter, Parser, PropertyKind, PropertyName,
    Span, Token, YieldContext,
};
use crate::validation;
use std::rc::Rc;

impl Parser {
    pub(super) fn object_literal(&mut self, start: usize) -> Result<Expr, Diagnostic> {
        let mut properties = Vec::new();
        let mut prototype_seen = false;
        while !self.at("}") {
            if self.eat("...") {
                properties.push(ObjectElement::Spread(self.expression_with_in(2, true)?));
                if !self.eat(",") {
                    break;
                }
                continue;
            }
            let property_start = self.current().span.start;
            let generator = self.eat("*");
            let token = self.bump();
            let shorthand = match &token.kind {
                Kind::Word(name) => Some(name.clone()),
                _ => None,
            };
            let mut name = self.object_property_name(token.clone())?;
            let (kind, value) = if generator {
                (
                    PropertyKind::Method,
                    self.method_definition(
                        property_start,
                        PropertyKind::Method,
                        FunctionKind::Generator,
                        false,
                    )?,
                )
            } else if self.eat(":") {
                let prototype = matches!(&name, PropertyName::Literal(Literal::String(name)) if name == &JsString::from("__proto__"));
                if prototype && prototype_seen {
                    return Err(validation::early(
                        token.span,
                        "duplicate prototype setter in object literal",
                    ));
                }
                prototype_seen |= prototype;
                (
                    if prototype {
                        PropertyKind::Prototype
                    } else {
                        PropertyKind::Data
                    },
                    self.expression_with_in(2, true)?,
                )
            } else if self.at("(") {
                (
                    PropertyKind::Method,
                    self.object_method(property_start, PropertyKind::Method)?,
                )
            } else {
                if self.at("=") {
                    return Err(
                        self.error("initialized shorthand is not allowed in an object literal")
                    );
                }
                if !token.escaped
                    && !self.at(",")
                    && !self.at("}")
                    && shorthand
                        .as_deref()
                        .is_some_and(|name| matches!(name, "get" | "set"))
                {
                    let kind = if shorthand.as_deref() == Some("get") {
                        PropertyKind::Getter
                    } else {
                        PropertyKind::Setter
                    };
                    let name_token = self.bump();
                    name = self.object_property_name(name_token)?;
                    (kind, self.object_method(property_start, kind)?)
                } else if !token.escaped
                    && shorthand.as_deref() == Some("async")
                    && !self.at(",")
                    && !self.at("}")
                {
                    if self.current().newline {
                        return Err(self.error("line terminator after async method prefix"));
                    }
                    let function_kind = if self.eat("*") {
                        FunctionKind::AsyncGenerator
                    } else {
                        FunctionKind::Async
                    };
                    let name_token = self.bump();
                    name = self.object_property_name(name_token)?;
                    (
                        PropertyKind::Method,
                        self.method_definition(
                            property_start,
                            PropertyKind::Method,
                            function_kind,
                            false,
                        )?,
                    )
                } else {
                    let Some(identifier) = shorthand.filter(|name| !validation::reserved(name))
                    else {
                        return Err(validation::early(
                            token.span,
                            "expected a colon after property name",
                        ));
                    };
                    (
                        PropertyKind::Shorthand,
                        self.make_expr(ExprKind::Identifier(identifier), token.span)?,
                    )
                }
            };
            let span = Span::new(property_start, value.span.end);
            properties.push(ObjectElement::Property(ObjectProperty {
                name,
                value,
                kind,
                span,
            }));
            if !self.eat(",") {
                break;
            }
        }
        self.expect("}")?;
        let end = self.tokens[self.index - 1].span.end;
        self.make_expr(ExprKind::Object(properties), Span::new(start, end))
    }

    pub(super) fn object_property_name(
        &mut self,
        token: Token,
    ) -> Result<PropertyName, Diagnostic> {
        if token.kind == Kind::Punct("[")
            && self
                .computed_class_name
                .as_ref()
                .is_some_and(|(start, _, _)| *start + 1 == self.index)
        {
            let (_, end, name) = self
                .computed_class_name
                .take()
                .expect("cached computed class name");
            self.index = end;
            return Ok(name);
        }
        Ok(match token.kind {
            Kind::Word(name) => {
                PropertyName::Literal(Literal::String(JsString::from(name.as_str())))
            }
            Kind::Literal(Literal::Null) => {
                PropertyName::Literal(Literal::String(JsString::from("null")))
            }
            Kind::Literal(Literal::Boolean(value)) => {
                PropertyName::Literal(Literal::String(JsString::from(if value {
                    "true"
                } else {
                    "false"
                })))
            }
            Kind::Literal(literal) => PropertyName::Literal(literal),
            Kind::Punct("[") => {
                let key = self.expression_with_in(2, true)?;
                self.expect("]")?;
                PropertyName::Computed(Box::new(key))
            }
            _ => {
                return Err(validation::early(
                    token.span,
                    "expected an object property name",
                ));
            }
        })
    }

    pub(super) fn object_method(
        &mut self,
        start: usize,
        kind: PropertyKind,
    ) -> Result<Expr, Diagnostic> {
        self.method_definition(start, kind, FunctionKind::Ordinary, false)
    }

    pub(super) fn method_definition(
        &mut self,
        start: usize,
        kind: PropertyKind,
        function_kind: FunctionKind,
        allow_super_call: bool,
    ) -> Result<Expr, Diagnostic> {
        self.enter()?;
        let previous = self.allow_new_target;
        let previous_super = self.allow_super_property;
        let previous_super_call = self.allow_super_call;
        let previous_arguments = self.allow_arguments;
        let previous_await = self.allow_await_identifier;
        let previous_context = self.await_context;
        let previous_yield = self.yield_context;
        self.yield_context = if function_kind.is_generator() {
            YieldContext::Parameters
        } else {
            YieldContext::None
        };
        self.allow_new_target = true;
        self.allow_super_property = true;
        self.allow_super_call = allow_super_call;
        self.allow_arguments = true;
        self.allow_await_identifier = !function_kind.is_async();
        self.await_context = if function_kind.is_async() {
            AwaitContext::Parameters
        } else {
            AwaitContext::None
        };
        let result = (|| {
            let parameters = match kind {
                PropertyKind::Getter => {
                    self.expect("(")?;
                    self.expect(")")?;
                    Rc::from([])
                }
                PropertyKind::Setter => {
                    self.expect("(")?;
                    if self.at("...") {
                        return Err(self.error("a setter cannot have a rest parameter"));
                    }
                    let parameter =
                        self.formal_parameter("invalid setter parameter identifier", true)?;
                    // PropertySetParameterList is a single FormalParameter: unlike
                    // FormalParameters, it does not permit a trailing comma.
                    self.expect(")")?;
                    Rc::from([Parameter::Ordinary(parameter)])
                }
                PropertyKind::Method => {
                    self.formal_parameters("invalid method parameter identifier")?
                }
                _ => unreachable!("method property kind"),
            };
            self.await_context = if function_kind.is_async() {
                AwaitContext::Body
            } else {
                AwaitContext::None
            };
            self.yield_context = if function_kind.is_generator() {
                YieldContext::Body
            } else {
                YieldContext::None
            };
            let body = self.function_body()?;
            let span = Span::new(start, self.tokens[self.index - 1].span.end);
            let source = FunctionSource {
                text: self.source.clone(),
                span,
            };
            self.make_expr(
                ExprKind::Function(Rc::new(Function {
                    kind: function_kind,
                    name: None,
                    parameters,
                    body,
                    source,
                })),
                span,
            )
        })();
        self.allow_new_target = previous;
        self.allow_super_property = previous_super;
        self.allow_super_call = previous_super_call;
        self.allow_arguments = previous_arguments;
        self.allow_await_identifier = previous_await;
        self.await_context = previous_context;
        self.yield_context = previous_yield;
        self.depth -= 1;
        result
    }
}
