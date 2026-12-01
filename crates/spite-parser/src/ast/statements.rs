//! Statement IDs scoped to one immutable source body.

use super::{Statement, StatementKind};
use std::collections::{HashMap, TryReserveError};
use std::fmt;
use std::ops::Deref;
use std::rc::Rc;
use std::sync::Mutex;

/// Identifies a statement within the function or module body that supplied it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct StatementId(usize);

/// Selects an immediate child statement by its role in the syntax tree.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum StatementChild {
    /// A statement in a block's statement list.
    Block(usize),
    /// The body of a loop, labelled statement, with statement, or try statement.
    Body,
    /// The branch selected by a truthy condition.
    Consequent,
    /// The branch selected by a falsy condition.
    Alternate,
    /// The catch clause's block.
    Catch,
    /// The finally clause's block.
    Finally,
    /// A statement in a switch clause.
    Switch {
        /// The clause's index in source order.
        clause: usize,
        /// The statement's index within that clause.
        statement: usize,
    },
}

impl StatementChild {
    fn select(self, statement: &Statement) -> Option<&Statement> {
        match (self, &statement.kind) {
            (Self::Block(index), StatementKind::Block(statements)) => statements.get(index),
            (Self::Switch { clause, statement }, StatementKind::Switch { clauses, .. }) => {
                clauses.get(clause)?.statements.get(statement)
            }
            (Self::Consequent, StatementKind::If { consequent, .. }) => Some(consequent),
            (Self::Alternate, StatementKind::If { alternate, .. }) => alternate.as_deref(),
            (Self::Catch, StatementKind::Try { handler, .. }) => {
                handler.as_deref().map(|handler| handler.body.as_ref())
            }
            (Self::Finally, StatementKind::Try { finalizer, .. }) => finalizer.as_deref(),
            (
                Self::Body,
                StatementKind::While { body, .. }
                | StatementKind::DoWhile { body, .. }
                | StatementKind::For { body, .. }
                | StatementKind::ForOf { body, .. }
                | StatementKind::ForIn { body, .. }
                | StatementKind::Labelled { body, .. }
                | StatementKind::With { body, .. }
                | StatementKind::Try { body, .. },
            ) => Some(body),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub(crate) struct StatementList(Rc<StatementListData>);

struct StatementListData {
    statements: Box<[Statement]>,
    index: Mutex<Option<StatementIndex>>,
}

#[derive(Default)]
struct StatementIndex {
    paths: Vec<StatementPath>,
    ids: HashMap<(StatementId, StatementChild), StatementId>,
}

struct StatementPath {
    root: usize,
    children: Vec<StatementChild>,
}

impl StatementPath {
    fn resolve<'a>(&self, statements: &'a [Statement]) -> Option<&'a Statement> {
        self.children
            .iter()
            .try_fold(statements.get(self.root)?, |statement, child| {
                child.select(statement)
            })
    }
}

impl StatementList {
    pub(super) fn root_id(&self, index: usize) -> Option<StatementId> {
        (index < self.len()).then_some(StatementId(index))
    }

    pub(super) fn statement(&self, id: StatementId) -> Option<&Statement> {
        if id.0 < self.len() {
            return self.get(id.0);
        }
        let index = self.0.index.lock().expect("statement index");
        index.as_ref()?.paths.get(id.0 - self.len())?.resolve(self)
    }

    pub(super) fn child_id(
        &self,
        parent: StatementId,
        child: StatementChild,
    ) -> Result<Option<StatementId>, TryReserveError> {
        let mut index = self.0.index.lock().expect("statement index");
        let index = index.get_or_insert_with(StatementIndex::default);
        if let Some(&id) = index.ids.get(&(parent, child)) {
            return Ok(Some(id));
        }
        let (root, ancestors, parent_statement) = if parent.0 < self.len() {
            (parent.0, &[][..], &self[parent.0])
        } else {
            let Some(path) = index.paths.get(parent.0 - self.len()) else {
                return Ok(None);
            };
            (
                path.root,
                path.children.as_slice(),
                path.resolve(self).expect("indexed parent"),
            )
        };
        if child.select(parent_statement).is_none() {
            return Ok(None);
        }
        let mut children = Vec::new();
        children.try_reserve_exact(ancestors.len() + 1)?;
        children.extend_from_slice(ancestors);
        children.push(child);
        index.paths.try_reserve(1)?;
        index.ids.try_reserve(1)?;
        let id = StatementId(self.len() + index.paths.len());
        index.paths.push(StatementPath { root, children });
        index.ids.insert((parent, child), id);
        Ok(Some(id))
    }
}

impl From<Vec<Statement>> for StatementList {
    fn from(statements: Vec<Statement>) -> Self {
        Self(Rc::new(StatementListData {
            statements: statements.into_boxed_slice(),
            index: Mutex::default(),
        }))
    }
}

impl Deref for StatementList {
    type Target = [Statement];

    fn deref(&self) -> &[Statement] {
        &self.0.statements
    }
}

impl fmt::Debug for StatementList {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0.statements, formatter)
    }
}

impl PartialEq for StatementList {
    fn eq(&self, other: &Self) -> bool {
        self.0.statements == other.0.statements
    }
}

#[cfg(test)]
mod tests {
    use super::StatementChild;

    #[test]
    fn nested_ids_are_reused_by_clones_of_a_module_body() {
        let module = crate::parse_module("if (true) { while (false) break; }").unwrap();
        let first = module.body();
        let root = first.statement_id(0).unwrap();
        let consequent = first
            .child_statement_id(root, StatementChild::Consequent)
            .unwrap()
            .unwrap();
        let second = module.body();
        assert_eq!(
            second
                .child_statement_id(root, StatementChild::Consequent)
                .unwrap(),
            Some(consequent)
        );
        let loop_id = second
            .child_statement_id(consequent, StatementChild::Block(0))
            .unwrap()
            .unwrap();
        let body_id = first
            .child_statement_id(loop_id, StatementChild::Body)
            .unwrap()
            .unwrap();
        assert!(matches!(
            second.statement(body_id).unwrap().kind,
            super::StatementKind::Break(None)
        ));
        assert_eq!(
            second
                .child_statement_id(root, StatementChild::Alternate)
                .unwrap(),
            None
        );
    }
}
