//! Port of Symfony\Component\HttpKernel\Command\ExpressionLintCommand.php:
//! lints the expressions of controller attributes and the ones listed in
//! the configuration.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Command/ExpressionLintCommand.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::Result;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_expression_language::parser::IGNORE_UNKNOWN_VARIABLES;

use crate::cache_warmer::expression_collector::ExpressionCollector;

/// `ExpressionLintCommand::class`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\Command\\ExpressionLintCommand";

const HELP: &str = "The <info>%command.name%</info> command checks the syntax of the expressions held by the attributes of controllers, such as <info>#[IsGranted]</info> or <info>#[Cache]</info>, and of the ones listed in the configuration, such as the <info>allow_if</info> option of <info>access_control</info> rules.

It also reports the functions that do not exist and, when the expression language tells which ones it provides, the variables that do not exist:

  <info>%command.invocation%</info>";

/// `ExpressionLintCommand`.
pub struct ExpressionLintCommand {
    expression_languages: Vec<(String, Arc<ExpressionLanguage>)>,
    collector: Arc<ExpressionCollector>,
}

impl fmt::Debug for ExpressionLintCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExpressionLintCommand")
            .finish_non_exhaustive()
    }
}

impl ExpressionLintCommand {
    /// `new ExpressionLintCommand($expressionLanguages, $collector)`: the
    /// expression languages by their service id.
    ///
    /// # Errors
    ///
    /// What the constructor of `Command` throws.
    pub fn command(
        expression_languages: Vec<(String, Arc<ExpressionLanguage>)>,
        collector: Arc<ExpressionCollector>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                expression_languages,
                collector,
            },
            None,
        )
    }
}

impl CommandHandler for ExpressionLintCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "lint:expressions",
            Some(
                "Lint the expressions of controller attributes and the ones listed in the configuration",
            ),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_help(HELP);
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let mut io = SymfonyStyle::new(input, output)?;
        let mut count = 0;
        let mut errors: Vec<(String, String)> = Vec::new();

        for (id, expression_language) in &self.expression_languages {
            let expressions = self
                .collector
                .get_attribute_expressions(id)
                .into_iter()
                .chain(self.collector.get_listed_expressions(id));
            for collected in expressions {
                count += 1;

                let flags = if collected.variables.is_none() {
                    IGNORE_UNKNOWN_VARIABLES
                } else {
                    0
                };
                let names = PhpArray::list(
                    collected
                        .variables
                        .iter()
                        .flatten()
                        .map(|name| Value::from(name.as_str())),
                );
                if let Err(e) = expression_language.lint(collected.text(), &names, flags) {
                    errors.push((collected.source, e.message().to_string_lossy().into_owned()));
                }
            }
        }

        for (source, error) in self.collector.get_errors() {
            errors.push((source.clone(), error.message()));
        }

        for (source, error) in &errors {
            io.text(&[&format!(
                "<error> ERROR </error> in {}",
                OutputFormatter::escape(source)
            )])?;
            io.text(&[&format!(
                "<error> >> {}</error>",
                OutputFormatter::escape(error)
            )])?;
        }

        if errors.is_empty() {
            io.success(&[&format!("All {count} expressions are valid.")])?;

            return Ok(SUCCESS);
        }

        io.error(&[&format!(
            "Found {} error{} while linting {count} expressions.",
            errors.len(),
            if errors.len() == 1 { "" } else { "s" }
        )])?;

        Ok(FAILURE)
    }
}
