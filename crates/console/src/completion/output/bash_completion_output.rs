//! Port of Symfony\Component\Console\Completion\Output\BashCompletionOutput.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Completion/Output/BashCompletionOutput.php

use super::completion_output_interface::CompletionOutputInterface;
use crate::completion::suggestion::CompletionSuggestions;
use crate::exception::Result;
use crate::output::output::OutputInterface;

/// `BashCompletionOutput`.
#[derive(Debug, Clone, Copy, Default)]
pub struct BashCompletionOutput;

impl CompletionOutputInterface for BashCompletionOutput {
    fn write(
        &self,
        suggestions: &CompletionSuggestions,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        let mut values: Vec<String> = suggestions
            .get_value_suggestions()
            .iter()
            .map(ToString::to_string)
            .collect();
        for option in suggestions.get_option_suggestions() {
            values.push(format!("--{}", option.get_name()));
            if option.is_negatable() {
                values.push(format!("--no-{}", option.get_name()));
            }
        }
        output.writeln(&values.join("\n"))
    }
}
