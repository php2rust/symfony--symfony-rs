//! Port of Symfony\Component\Notifier\Bridge\MicrosoftTeams\Action\OpenUriAction.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier Action/OpenUriAction.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::{Error, Result};

use crate::action::{ActionCardCompatibleActionInterface, ActionInterface};
use crate::{append, with_type};

const OPERATING_SYSTEMS: [&str; 4] = ["android", "default", "iOS", "windows"];

/// `final class OpenUriAction implements ActionCardCompatibleActionInterface`.
#[derive(Debug, Clone, Default)]
pub struct OpenUriAction {
    options: PhpArray,
}

impl OpenUriAction {
    /// `new OpenUriAction()`.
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

    /// `target($uri, $os)`; upstream's default `$os` is `'default'`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an unknown operating system.
    pub fn target(mut self, uri: &str, os: &str) -> Result<Self> {
        if !OPERATING_SYSTEMS.contains(&os) {
            return Err(Error::invalid_argument(format!(
                "Supported operating systems for \"{}::target\" method are: \"{}\".",
                "Symfony\\Component\\Notifier\\Bridge\\MicrosoftTeams\\Action\\OpenUriAction",
                OPERATING_SYSTEMS.join("\", \"")
            )));
        }

        append(
            &mut self.options,
            "targets",
            Value::Array(PhpArray::from_iter([
                ("os", Value::from(os)),
                ("uri", Value::from(uri)),
            ])),
        );
        Ok(self)
    }
}

impl ActionInterface for OpenUriAction {
    fn to_array(&self) -> PhpArray {
        with_type(&self.options, "OpenUri")
    }
}

impl ActionCardCompatibleActionInterface for OpenUriAction {}
