//! Port of Symfony\Component\Translation\Extractor\Visitor\VariableResolver.php:
//! variables annotated with the expressions assigned to them earlier in the
//! same scope. A parameter is annotated with its type.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Extractor/Visitor/VariableResolver.php

use std::collections::HashMap;

use crate::extractor::php_ast::{AssignedValue, ExprId, Type};

type Values = HashMap<Vec<u8>, Vec<AssignedValue>>;

/// The function-like (or the file) the walk is in.
#[derive(Debug, Default)]
struct FunctionScope {
    values: Values,
    /// The number of branches the walk is in.
    branch_depth: usize,
}

/// A compound assignment, with the value it gives.
#[derive(Debug, Clone, Copy)]
pub enum CompoundAssign {
    /// `.=`: the concatenation of the variable and the expression.
    Concat(ExprId),
    /// `??=`.
    Coalesce(ExprId),
    /// Operators like `+=` or `|=`, which do not produce strings.
    Other,
}

/// `VariableResolver`.
#[derive(Debug)]
pub struct VariableResolver {
    /// The scope of the file, then those of the function-likes in it.
    scopes: Vec<FunctionScope>,
    /// What the next function-like has from its parent scope.
    inherited: Values,
    /// The variables read until now, with their offsets.
    read: Vec<(u32, Vec<u8>)>,
}

impl Default for VariableResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl VariableResolver {
    /// `beforeTraverse()`.
    pub fn new() -> Self {
        Self {
            scopes: vec![FunctionScope::default()],
            inherited: Values::new(),
            read: Vec::new(),
        }
    }

    fn scope(&mut self) -> &mut FunctionScope {
        if self.scopes.is_empty() {
            self.scopes.push(FunctionScope::default());
        }
        let last = self.scopes.len() - 1;
        &mut self.scopes[last]
    }

    /// `ASSIGNED_VALUES` of a variable read here.
    pub fn assigned_values(&self, name: &[u8]) -> Vec<AssignedValue> {
        self.scopes
            .last()
            .and_then(|scope| scope.values.get(name))
            .cloned()
            .unwrap_or_default()
    }

    /// Arrow functions capture the whole parent scope by value.
    pub fn inherit_all(&mut self) {
        self.inherited = self.scope().values.clone();
    }

    /// Closures only capture the variables listed in their "use" clause.
    pub fn inherit(&mut self, uses: &[&[u8]]) {
        self.inherited = self
            .scope()
            .values
            .iter()
            .filter(|(name, _)| uses.contains(&name.as_slice()))
            .map(|(name, values)| (name.clone(), values.clone()))
            .collect();
    }

    /// `enterNode()` of a function-like with these parameters.
    pub fn enter_function(&mut self, parameters: Vec<(Vec<u8>, Type)>) {
        let mut values = std::mem::take(&mut self.inherited);
        for (name, r#type) in parameters {
            values.insert(name, vec![AssignedValue::Param(r#type)]);
        }
        self.scopes.push(FunctionScope {
            values,
            branch_depth: 0,
        });
    }

    /// `leaveNode()` of a function-like.
    pub fn leave_function(&mut self) {
        self.scopes.pop();
    }

    /// `enterNode()` of a node whose children may not run.
    pub fn enter_branch(&mut self) {
        self.scope().branch_depth += 1;
    }

    /// `leaveNode()` of a node whose children may not run.
    pub fn leave_branch(&mut self) {
        let scope = self.scope();
        scope.branch_depth = scope.branch_depth.saturating_sub(1);
    }

    /// Notes that the variable `name` is at `offset`.
    pub fn read(&mut self, name: &[u8], offset: u32) {
        self.read.push((offset, name.to_vec()));
    }

    /// `leaveNode()` of `$name = $value`, where the value starts at
    /// `start`.
    pub fn assign(&mut self, name: &[u8], value: ExprId, start: u32) {
        // `$this->finder->findFirst($node->expr, ...)`: the variables read
        // last are those of the value
        let reuses = self
            .read
            .iter()
            .rev()
            .take_while(|(offset, _)| *offset >= start)
            .any(|(_, read)| read == name);
        let scope = self.scope();
        if scope.branch_depth == 0 || reuses {
            // an assignment that always runs replaces the previous values; like ".=", one reusing the variable still reaches them through it
            scope
                .values
                .insert(name.to_vec(), vec![AssignedValue::Expr(value)]);
        } else {
            // the variable may still hold its previous values when the assignment is conditional
            scope
                .values
                .entry(name.to_vec())
                .or_default()
                .push(AssignedValue::Expr(value));
        }
    }

    /// `compoundAssign()`: the values a variable may hold after a compound
    /// assignment like `$message .= '.suffix'`.
    pub fn compound_assign(&mut self, name: &[u8], operator: CompoundAssign) {
        let values = self.scope().values.entry(name.to_vec()).or_default();
        match operator {
            // the previous values are replaced, so that partial messages like "app." are not extracted
            CompoundAssign::Concat(concat) => *values = vec![AssignedValue::Expr(concat)],
            CompoundAssign::Coalesce(value) => values.push(AssignedValue::Expr(value)),
            CompoundAssign::Other => values.clear(),
        }
    }
}
