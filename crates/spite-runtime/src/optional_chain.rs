//! Iterative ChainEvaluation preserving final references and call receivers (13.3.10).

use crate::{Error, Realm, Reference, Value, expression};
use spite_parser::ast::{ChainStep, ChainStepKind, Expr, PropertyName};

impl Realm {
    pub(super) fn optional_chain_reference<'a>(
        &mut self,
        base: &'a Expr,
        steps: &'a [ChainStep],
    ) -> Result<Reference<'a>, Error> {
        Ok(self
            .optional_chain_prefix(base, steps)?
            .unwrap_or(Reference::Value(Value::Undefined)))
    }

    // None preserves short-circuiting for a later tail-position call. An
    // ordinary undefined property must still attempt that call and throw.
    pub(super) fn optional_chain_prefix<'a>(
        &mut self,
        base: &'a Expr,
        steps: &'a [ChainStep],
    ) -> Result<Option<Reference<'a>>, Error> {
        let mut reference = if expression::reference_expression(base) {
            self.reference(base)?
        } else {
            Reference::Value(self.expression(base)?)
        };
        for step in steps {
            self.tick(step.span)?;
            let value = self.get(&mut reference, step.span)?;
            if step.optional && matches!(value, Value::Undefined | Value::Null) {
                // Skip the entire ungrouped suffix, including ordinary calls
                // and properties. Parentheses create a separate outer node.
                return Ok(None);
            }
            reference = match &step.kind {
                ChainStepKind::Property(name) => {
                    let key = match name {
                        PropertyName::Private(name) => {
                            reference = Reference::Private {
                                base: value,
                                name: self.resolve_private_name(&name.name, name.span)?,
                            };
                            continue;
                        }
                        PropertyName::Literal(literal) => self.literal_value(literal, step.span)?,
                        PropertyName::Computed(expression) => self.expression(expression)?,
                    };
                    // Edition 17 defers coercibility and computed key conversion
                    // to GetValue/PutValue/delete. Keep the final reference so
                    // delete never reads the property and calls retain its base.
                    Reference::Property { base: value, key }
                }
                ChainStepKind::Call(arguments) => {
                    let this = reference.call_receiver();
                    let arguments = self.argument_list(arguments)?;
                    Reference::Value(self.call(value, this, arguments, step.span)?)
                }
            };
        }
        Ok(Some(reference))
    }
}
