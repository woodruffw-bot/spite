//! Static eligibility for Annex B.3.2 block-level function aliases.

use super::{BoundName, ForBinding, ForInitializer, FunctionKind, Statement, StatementKind};
use crate::validation::block_lexical_names;
use std::collections::BTreeMap;

pub(super) fn function_aliases(statements: &[Statement]) -> Vec<BoundName<'_>> {
    let mut inventory = Inventory {
        lexical_names: BTreeMap::new(),
        eligible: Vec::new(),
    };
    inventory.statement_list(statements.iter(), false);
    inventory.eligible
}

struct Inventory<'a> {
    lexical_names: BTreeMap<&'a str, usize>,
    eligible: Vec<BoundName<'a>>,
}

impl<'a> Inventory<'a> {
    fn count(&mut self, name: &'a str) {
        *self.lexical_names.entry(name).or_default() += 1;
    }

    fn forget(&mut self, name: &'a str) {
        let count = self.lexical_names.get_mut(name).expect("counted name");
        *count -= 1;
        if *count == 0 {
            self.lexical_names.remove(name);
        }
    }

    fn statement_list(
        &mut self,
        statements: impl Iterator<Item = &'a Statement> + Clone,
        block: bool,
    ) {
        // Replacing a block function with var removes its own lexical name.
        // Any remaining lexical declaration of that name along the path would
        // make the hypothetical var declaration an early error.
        let bindings = || {
            statements
                .clone()
                .filter(|statement| block || statement.block_function_declaration().is_none())
                .flat_map(block_lexical_names)
        };
        for (name, _) in bindings() {
            self.count(name);
        }
        for statement in statements.clone() {
            if let StatementKind::Function(function) = &statement.kind
                && block
                && function.kind == FunctionKind::Ordinary
            {
                let name = function.name.as_ref().expect("named declaration");
                if self.lexical_names.get(name.name.as_str()) == Some(&1) {
                    self.eligible.push(BoundName {
                        name: &name.name,
                        span: name.span,
                    });
                }
            } else {
                self.statement(statement);
            }
        }
        for (name, _) in bindings() {
            self.forget(name);
        }
    }

    fn statement(&mut self, statement: &'a Statement) {
        match &statement.kind {
            StatementKind::Block(statements) => self.statement_list(statements.iter(), true),
            StatementKind::Switch { clauses, .. } => {
                self.statement_list(clauses.iter().flat_map(|clause| &clause.statements), true);
            }
            StatementKind::If {
                consequent,
                alternate,
                ..
            } => {
                self.statement(consequent);
                if let Some(alternate) = alternate {
                    self.statement(alternate);
                }
            }
            StatementKind::Try {
                body,
                handler,
                finalizer,
            } => {
                self.statement(body);
                if let Some(handler) = handler {
                    let names: Vec<_> = handler
                        .parameter
                        .iter()
                        .filter(|param| {
                            !matches!(param.kind, super::BindingPatternKind::Identifier(_))
                        })
                        .flat_map(|param| param.bound_names())
                        .collect();
                    self.nested(&handler.body, &names);
                }
                if let Some(finalizer) = finalizer {
                    self.statement(finalizer);
                }
            }
            StatementKind::For {
                initializer:
                    Some(ForInitializer::Lexical { bindings, .. } | ForInitializer::Using(bindings)),
                body,
                ..
            } => {
                let names: Vec<_> = bindings
                    .iter()
                    .flat_map(|binding| binding.pattern.bound_names())
                    .collect();
                self.nested(body, &names);
            }
            StatementKind::ForIn { binding, body, .. }
            | StatementKind::ForOf { binding, body, .. } => match binding {
                ForBinding::Lexical { binding, .. } | ForBinding::Using(binding) => {
                    self.nested(body, &binding.bound_names());
                }
                _ => self.statement(body),
            },
            StatementKind::With { body, .. }
            | StatementKind::Labelled { body, .. }
            | StatementKind::While { body, .. }
            | StatementKind::DoWhile { body, .. }
            | StatementKind::For { body, .. } => self.statement(body),
            _ => {}
        }
    }

    fn nested(&mut self, statement: &'a Statement, names: &[(&'a str, spite_source::Span)]) {
        for &(name, _) in names {
            self.count(name);
        }
        self.statement(statement);
        for &(name, _) in names {
            self.forget(name);
        }
    }
}
