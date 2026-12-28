//! Port of Symfony\Component\Notifier\Bridge\MicrosoftTeams\Action\Input\TextInput.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier Action/Input/TextInput.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::action::input::abstract_input::input_array;
use crate::action::input::{AbstractInput, InputInterface};

/// `final class TextInput extends AbstractInput`.
#[derive(Debug, Clone, Default)]
pub struct TextInput {
    parent: PhpArray,
    options: PhpArray,
}

impl TextInput {
    /// `new TextInput()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `isMultiline($multiline)`.
    #[expect(clippy::wrong_self_convention, reason = "upstream's setter name")]
    #[must_use]
    pub fn is_multiline(mut self, multiline: bool) -> Self {
        self.options.insert("isMultiline", Value::from(multiline));
        self
    }

    /// `maxLength($maxLength)`.
    #[must_use]
    pub fn max_length(mut self, max_length: i64) -> Self {
        self.options.insert("maxLength", Value::Int(max_length));
        self
    }
}

impl AbstractInput for TextInput {
    fn abstract_input_options_mut(&mut self) -> &mut PhpArray {
        &mut self.parent
    }
}

impl InputInterface for TextInput {
    fn to_array(&self) -> PhpArray {
        input_array(&self.parent, &self.options, "TextInput")
    }
}
