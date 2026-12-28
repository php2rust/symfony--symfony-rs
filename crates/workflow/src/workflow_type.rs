//! Port of Symfony\Component\Workflow\WorkflowType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow WorkflowType.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Object, Value};

/// `enum WorkflowType: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WorkflowType {
    /// The subject can be in one and only one place at the same time.
    #[default]
    StateMachine,
    /// The subject can be in many places at the same time.
    Workflow,
}

/// The PHP enum cases, in declaration order.
static CASES: LazyLock<Vec<Object>> = LazyLock::new(|| {
    EnumCase::declare(
        WorkflowType::CLASS,
        &[WorkflowType::StateMachine, WorkflowType::Workflow]
            .map(|case| (case.name().to_owned(), Some(Value::from(case.value())))),
    )
    .into_iter()
    .map(EnumCase::object)
    .collect()
});

impl WorkflowType {
    /// `WorkflowType::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\WorkflowType";

    /// The case's `->name`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::StateMachine => "StateMachine",
            Self::Workflow => "Workflow",
        }
    }

    /// The case's `->value`.
    #[must_use]
    pub fn value(self) -> &'static str {
        match self {
            Self::StateMachine => "state_machine",
            Self::Workflow => "workflow",
        }
    }

    /// The case as a PHP object.
    #[must_use]
    pub fn to_value(self) -> Value {
        CASES
            .get(self as usize)
            .map_or(Value::Null, |case| Value::Object(case.clone()))
    }

    /// The case a PHP value is.
    #[must_use]
    pub fn of(value: &Value) -> Option<Self> {
        let case = value.as_object()?.downcast_ref::<EnumCase>()?;
        if !php2rs_compatibility_tools::value::PhpObject::class(case)
            .eq_ignore_ascii_case(Self::CLASS)
        {
            return None;
        }
        [Self::StateMachine, Self::Workflow]
            .into_iter()
            .find(|c| c.name() == case.name())
    }
}
