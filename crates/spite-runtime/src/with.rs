//! WithStatement and its Object Environment Record (14.11, 9.1.1.2).

use crate::environment::EnvironmentHandle;
use crate::{Completion, Error, ObjectHandle, Realm, Value};
use spite_core::{JsString, Span, WellKnownSymbol};
use spite_parser::ast::{Expr, Statement};

impl Realm {
    pub(super) fn with_statement(
        &mut self,
        expression: &Expr,
        body: &Statement,
        span: Span,
    ) -> Result<Completion, Error> {
        let value = self.expression(expression)?;
        self.enter_with_environment(value, expression.span, span)?;
        // 14.11.2 restores the old environment on every completion, including
        // host failures that bypass JavaScript catch/finally.
        let result = self.statement(body);
        self.execution.scopes.pop();
        result.map(|completion| completion.update_empty(Some(Value::Undefined)))
    }

    pub(crate) fn enter_with_environment(
        &mut self,
        value: Value,
        expression_span: Span,
        span: Span,
    ) -> Result<EnvironmentHandle, Error> {
        let Value::Object(object) = self.box_primitive(value, expression_span)? else {
            unreachable!("ToObject returns an object");
        };
        let outer = self.execution.scopes.last().cloned();
        let environment = self.object_work(span, |objects, budget| {
            objects.create_with_environment(outer, object, budget)
        })?;
        self.execution.scopes.push(environment.clone());
        Ok(environment)
    }

    pub(super) fn with_has_binding(
        &mut self,
        object: &ObjectHandle,
        name: &str,
        span: Span,
    ) -> Result<bool, Error> {
        // 9.1.1.2.1: absent properties do not consult unscopables. Ordinary
        // property reads retain the binding object / unscopables receiver.
        if !self.has_property(object, &JsString::from(name), span)? {
            return Ok(false);
        }
        let unscopables =
            self.get_property(object, &WellKnownSymbol::Unscopables.symbol(), span)?;
        if let Value::Object(unscopables) = unscopables {
            let blocked = self.get_property(&unscopables, &JsString::from(name), span)?;
            if self.to_boolean(&blocked) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
