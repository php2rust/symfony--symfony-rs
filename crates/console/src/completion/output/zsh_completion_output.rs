//! Port of Symfony\Component\Console\Completion\Output\ZshCompletionOutput.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Completion/Output/ZshCompletionOutput.php

use super::completion_output_interface::CompletionOutputInterface;
use super::described_lines;
use crate::completion::suggestion::CompletionSuggestions;
use crate::exception::Result;
use crate::output::output::OutputInterface;

/// `ZshCompletionOutput`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ZshCompletionOutput;

impl CompletionOutputInterface for ZshCompletionOutput {
    fn write(
        &self,
        suggestions: &CompletionSuggestions,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        output.write(&(described_lines(suggestions).join("\n") + "\n"))
    }
}
