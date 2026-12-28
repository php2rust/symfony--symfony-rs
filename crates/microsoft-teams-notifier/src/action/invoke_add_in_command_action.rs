//! Port of Symfony\Component\Notifier\Bridge\MicrosoftTeams\Action\InvokeAddInCommandAction.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier Action/InvokeAddInCommandAction.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::action::ActionInterface;
use crate::with_type;

/// `final class InvokeAddInCommandAction implements ActionInterface`.
#[derive(Debug, Clone, Default)]
pub struct InvokeAddInCommandAction {
    options: PhpArray,
}

impl InvokeAddInCommandAction {
    /// `new InvokeAddInCommandAction()`.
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

    /// `addInId($addInId)`.
    #[must_use]
    pub fn add_in_id(mut self, add_in_id: &str) -> Self {
        self.options.insert("addInId", Value::from(add_in_id));
        self
    }

    /// `desktopCommandId($desktopCommandId)`.
    #[must_use]
    pub fn desktop_command_id(mut self, desktop_command_id: &str) -> Self {
        self.options
            .insert("desktopCommandId", Value::from(desktop_command_id));
        self
    }

    /// `initializationContext($context)`.
    #[must_use]
    pub fn initialization_context(mut self, context: PhpArray) -> Self {
        self.options
            .insert("initializationContext", Value::Array(context));
        self
    }
}

impl ActionInterface for InvokeAddInCommandAction {
    fn to_array(&self) -> PhpArray {
        with_type(&self.options, "InvokeAddInCommand")
    }
}
