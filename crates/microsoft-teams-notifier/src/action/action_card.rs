//! Port of Symfony\Component\Notifier\Bridge\MicrosoftTeams\Action\ActionCard.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier Action/ActionCard.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::action::input::InputInterface;
use crate::action::{ActionCardCompatibleActionInterface, ActionInterface};
use crate::{append, with_type};

/// `final class ActionCard implements ActionInterface`.
#[derive(Debug, Clone, Default)]
pub struct ActionCard {
    options: PhpArray,
}

impl ActionCard {
    /// `new ActionCard()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `name($name)`.
    #[must_use]
    pub fn name(mut self, name: &str) -> Self {
        self.options.insert("name", Value::from(name));
        self
    }

    /// `input($inputAction)`.
    #[must_use]
    pub fn input(mut self, input_action: &dyn InputInterface) -> Self {
        append(
            &mut self.options,
            "inputs",
            Value::Array(input_action.to_array()),
        );
        self
    }

    /// `action($action)`.
    #[must_use]
    pub fn action(mut self, action: &dyn ActionCardCompatibleActionInterface) -> Self {
        append(
            &mut self.options,
            "actions",
            Value::Array(action.to_array()),
        );
        self
    }
}

impl ActionInterface for ActionCard {
    fn to_array(&self) -> PhpArray {
        with_type(&self.options, "ActionCard")
    }
}
