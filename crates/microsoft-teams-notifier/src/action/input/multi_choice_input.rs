//! Port of Symfony\Component\Notifier\Bridge\MicrosoftTeams\Action\Input\MultiChoiceInput.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier Action/Input/MultiChoiceInput.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::{Error, Result};

use crate::action::input::abstract_input::input_array;
use crate::action::input::{AbstractInput, InputInterface};
use crate::append;

const STYLES: [&str; 2] = ["expanded", "normal"];

/// `final class MultiChoiceInput extends AbstractInput`.
#[derive(Debug, Clone, Default)]
pub struct MultiChoiceInput {
    parent: PhpArray,
    options: PhpArray,
}

impl MultiChoiceInput {
    /// `new MultiChoiceInput()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `choice($display, $value)`.
    #[must_use]
    pub fn choice(mut self, display: &str, value: &str) -> Self {
        append(
            &mut self.options,
            "choices",
            Value::Array(PhpArray::from_iter([
                ("display", Value::from(display)),
                ("value", Value::from(value)),
            ])),
        );
        self
    }

    /// `isMultiSelect($multiSelect)`.
    #[expect(clippy::wrong_self_convention, reason = "upstream's setter name")]
    #[must_use]
    pub fn is_multi_select(mut self, multi_select: bool) -> Self {
        self.options
            .insert("isMultiSelect", Value::from(multi_select));
        self
    }

    /// `style($style)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an unknown style.
    pub fn style(mut self, style: &str) -> Result<Self> {
        if !STYLES.contains(&style) {
            return Err(Error::invalid_argument(format!(
                "Supported styles for \"{}::style\" method are: \"{}\".",
                "Symfony\\Component\\Notifier\\Bridge\\MicrosoftTeams\\Action\\Input\\MultiChoiceInput",
                STYLES.join("\", \"")
            )));
        }

        self.options.insert("style", Value::from(style));
        Ok(self)
    }
}

impl AbstractInput for MultiChoiceInput {
    fn abstract_input_options_mut(&mut self) -> &mut PhpArray {
        &mut self.parent
    }
}

impl InputInterface for MultiChoiceInput {
    fn to_array(&self) -> PhpArray {
        input_array(&self.parent, &self.options, "MultichoiceInput")
    }
}
