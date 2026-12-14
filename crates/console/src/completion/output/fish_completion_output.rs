//! Port of Symfony\Component\Console\Completion\Output\FishCompletionOutput.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Completion/Output/FishCompletionOutput.php

use super::completion_output_interface::CompletionOutputInterface;
use super::described_lines;
use crate::completion::suggestion::CompletionSuggestions;
use crate::exception::Result;
use crate::output::output::OutputInterface;

/// `FishCompletionOutput`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FishCompletionOutput;

impl CompletionOutputInterface for FishCompletionOutput {
    fn write(
        &self,
        suggestions: &CompletionSuggestions,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        output.write(&described_lines(suggestions).join("\n"))
    }
}
