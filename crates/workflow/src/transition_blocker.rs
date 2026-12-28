//! Port of Symfony\Component\Workflow\TransitionBlocker.php.
//!
//! `createUnknown()` without a message names the class of the code that
//! blocked the transition, which PHP reads from `debug_backtrace()`. Rust
//! has no such frame: the caller passes that class name
//! ([`TransitionBlocker::create_unknown`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow TransitionBlocker.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::marking::Marking;

/// A parameter of a blocker: `'marking' => $marking` or any PHP value.
#[derive(Debug, Clone, PartialEq)]
pub enum Parameter {
    Marking(Marking),
    Value(Value),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionBlocker {
    message: String,
    code: String,
    parameters: Vec<(String, Parameter)>,
}

impl TransitionBlocker {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\TransitionBlocker";
    pub const BLOCKED_BY_MARKING: &'static str = "19beefc8-6b1e-4716-9d07-a39bd6d16e34";
    pub const BLOCKED_BY_EXPRESSION_GUARD_LISTENER: &'static str =
        "326a1e9c-0c12-11e8-ba89-0ed5f89f718b";
    pub const UNKNOWN: &'static str = "e8b5bbb9-5913-4b98-bfa6-65dbd228a82a";

    /// `new TransitionBlocker($message, $code)`.
    pub fn new(message: impl Into<String>, code: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: code.into(),
            parameters: Vec::new(),
        }
    }

    /// `new TransitionBlocker($message, $code, $parameters)`.
    pub fn with_parameters(
        message: impl Into<String>,
        code: impl Into<String>,
        parameters: &PhpArray,
    ) -> Self {
        let mut blocker = Self::new(message, code);
        blocker.parameters = parameters
            .iter()
            .map(|(k, v)| {
                (
                    k.to_value()
                        .to_php_string()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    Parameter::Value(v.clone()),
                )
            })
            .collect();
        blocker
    }

    /// `createBlockedByMarking($marking)`.
    pub fn create_blocked_by_marking(marking: &Marking) -> Self {
        let mut blocker = Self::new(
            "The marking does not enable the transition.",
            Self::BLOCKED_BY_MARKING,
        );
        blocker
            .parameters
            .push(("marking".to_owned(), Parameter::Marking(marking.clone())));
        blocker
    }

    /// `createBlockedByExpressionGuardListener($expression)`.
    pub fn create_blocked_by_expression_guard_listener(expression: &str) -> Self {
        let mut blocker = Self::new(
            "The expression blocks the transition.",
            Self::BLOCKED_BY_EXPRESSION_GUARD_LISTENER,
        );
        blocker.parameters.push((
            "expression".to_owned(),
            Parameter::Value(Value::string(expression)),
        ));
        blocker
    }

    /// `createUnknown($message)`. Without a message, `caller` is the class
    /// PHP finds two frames up (the class of the guard listener's code),
    /// when there is one.
    pub fn create_unknown(message: Option<&str>, caller: Option<&str>) -> Self {
        if let Some(message) = message {
            return Self::new(message, Self::UNKNOWN);
        }
        match caller {
            Some(caller) => Self::new(
                format!("The transition has been blocked by a guard ({caller})."),
                Self::UNKNOWN,
            ),
            None => Self::new("The transition has been blocked by a guard.", Self::UNKNOWN),
        }
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &str {
        &self.message
    }

    /// `getCode()`.
    pub fn get_code(&self) -> &str {
        &self.code
    }

    /// `getParameters()`.
    pub fn get_parameters(&self) -> &[(String, Parameter)] {
        &self.parameters
    }
}
