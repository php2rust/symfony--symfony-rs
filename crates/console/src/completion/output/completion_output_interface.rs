//! Port of Symfony\Component\Console\Completion\Output\CompletionOutputInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Completion/Output/CompletionOutputInterface.php

use crate::completion::suggestion::CompletionSuggestions;
use crate::exception::Result;
use crate::output::output::OutputInterface;

/// Transforms the completion suggestions into the shell's format.
pub trait CompletionOutputInterface {
    /// `write($suggestions, $output)`.
    fn write(
        &self,
        suggestions: &CompletionSuggestions,
        output: &mut dyn OutputInterface,
    ) -> Result<()>;
}
