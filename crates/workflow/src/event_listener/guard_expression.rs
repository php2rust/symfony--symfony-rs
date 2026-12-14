//! Port of Symfony\Component\Workflow\EventListener\GuardExpression.php:
//! a guard expression for one transition.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow EventListener/GuardExpression.php

use std::sync::Arc;

use crate::transition::Transition;

#[derive(Debug, Clone)]
pub struct GuardExpression {
    transition: Arc<Transition>,
    expression: String,
}

impl GuardExpression {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\EventListener\\GuardExpression";

    /// `new GuardExpression($transition, $expression)`.
    pub fn new(transition: Arc<Transition>, expression: impl Into<String>) -> Self {
        Self {
            transition,
            expression: expression.into(),
        }
    }

    /// `getTransition()`.
    pub fn get_transition(&self) -> &Arc<Transition> {
        &self.transition
    }

    /// `getExpression()`.
    pub fn get_expression(&self) -> &str {
        &self.expression
    }
}
