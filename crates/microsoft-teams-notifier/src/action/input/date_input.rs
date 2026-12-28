//! Port of Symfony\Component\Notifier\Bridge\MicrosoftTeams\Action\Input\DateInput.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier Action/Input/DateInput.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::action::input::abstract_input::input_array;
use crate::action::input::{AbstractInput, InputInterface};

/// `final class DateInput extends AbstractInput`.
#[derive(Debug, Clone, Default)]
pub struct DateInput {
    parent: PhpArray,
    options: PhpArray,
}

impl DateInput {
    /// `new DateInput()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `includeTime($includeTime)`.
    #[must_use]
    pub fn include_time(mut self, include_time: bool) -> Self {
        self.options
            .insert("includeTime", Value::from(include_time));
        self
    }
}

impl AbstractInput for DateInput {
    fn abstract_input_options_mut(&mut self) -> &mut PhpArray {
        &mut self.parent
    }
}

impl InputInterface for DateInput {
    fn to_array(&self) -> PhpArray {
        input_array(&self.parent, &self.options, "DateInput")
    }
}
