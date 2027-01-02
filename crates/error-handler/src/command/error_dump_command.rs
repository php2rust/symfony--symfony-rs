//! Port of Symfony\Component\ErrorHandler\Command\ErrorDumpCommand.php:
//! `error:dump` writes the error page of each status code (all the
//! codes from 400 by default) to `<path>/<code>.html`.
//!
//! The exception rendered is an `HttpException` with the status code
//! ([`HttpStatusException`]: `symfony-http-kernel` depends on this crate).
//! `WebpackEncoreBundle`'s `EntrypointLookupInterface` is
//! [`EntrypointLookupInterface`], as far as the command uses it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler Command/ErrorDumpCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, SUCCESS};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{IS_ARRAY, REQUIRED};
use symfony_console::input::input_option::{Shortcut, VALUE_NONE};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_filesystem::Filesystem;
use symfony_http_foundation::response::STATUS_TEXTS;

use crate::error_renderer::ErrorRendererInterface;
use crate::throwable::Throwable;

/// `HttpException::class`.
pub const HTTP_EXCEPTION: &str = "Symfony\\Component\\HttpKernel\\Exception\\HttpException";

/// `WebpackEncoreBundle`'s `EntrypointLookupInterface`: `reset()`.
pub trait EntrypointLookupInterface: Send + Sync {
    /// `reset()`: the entry points are returned again.
    fn reset(&self);
}

/// `HttpKernel`'s and `DependencyInjection`'s `ServicesResetterInterface`:
/// `reset()` (the crate does not depend on them).
pub trait ServicesResetterInterface: Send + Sync {
    /// `reset()`: resets the services before each page.
    ///
    /// # Errors
    ///
    /// What the reset of a service throws.
    fn reset(&self) -> Result<(), ConsoleError>;
}

/// `new HttpException($statusCode)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HttpStatusException {
    pub status_code: i64,
}

impl Throwable for HttpStatusException {
    fn class(&self) -> String {
        HTTP_EXCEPTION.to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::default()
    }

    fn http_status(&self) -> Option<(i64, PhpArray)> {
        Some((self.status_code, PhpArray::new()))
    }
}

/// `final class ErrorDumpCommand`.
pub struct ErrorDumpCommand {
    filesystem: Filesystem,
    error_renderer: Arc<dyn ErrorRendererInterface + Send + Sync>,
    entrypoint_lookup: Option<Arc<dyn EntrypointLookupInterface>>,
    services_resetter: Option<Arc<dyn ServicesResetterInterface>>,
}

impl ErrorDumpCommand {
    /// `new ErrorDumpCommand($filesystem, $errorRenderer,
    /// $entrypointLookup, $servicesResetter)`.
    pub fn command(
        filesystem: Filesystem,
        error_renderer: Arc<dyn ErrorRendererInterface + Send + Sync>,
        entrypoint_lookup: Option<Arc<dyn EntrypointLookupInterface>>,
        services_resetter: Option<Arc<dyn ServicesResetterInterface>>,
    ) -> Result<Command, ConsoleError> {
        Command::with_handler(
            Self {
                filesystem,
                error_renderer,
                entrypoint_lookup,
                services_resetter,
            },
            None,
        )
    }

    /// `dump($io, $path, $statusCodes, $force)`.
    fn dump(
        &self,
        io: &mut SymfonyStyle<'_>,
        path: &str,
        status_codes: Vec<String>,
        force: bool,
    ) -> Result<(), ConsoleError> {
        let status_codes = if status_codes.is_empty() {
            STATUS_TEXTS
                .iter()
                .filter(|(code, _)| *code >= 400)
                .map(|(code, _)| code.to_string())
                .collect()
        } else {
            status_codes
        };

        let exists = self
            .filesystem
            .exists(&[path.as_bytes()])
            .map_err(filesystem_error)?;
        if force
            || (exists
                && io.confirm(
                    &format!(
                        "The \"{path}\" directory already exists. Do you want to remove it before dumping the error pages?"
                    ),
                    false,
                )?)
        {
            self.filesystem
                .remove(&[path.as_bytes()])
                .map_err(filesystem_error)?;
        }

        for status_code in status_codes {
            // Avoid assets to be included only on the first dumped page
            if let Some(lookup) = &self.entrypoint_lookup {
                lookup.reset();
            }
            if let Some(resetter) = &self.services_resetter {
                resetter.reset()?;
            }

            let exception = HttpStatusException {
                status_code: int_value(&status_code),
            };
            let page = self
                .error_renderer
                .render(&exception)
                .map_err(|e| ConsoleError::Other {
                    class: "Exception".to_owned(),
                    message: e.to_string(),
                })?
                .get_as_string();
            self.filesystem
                .dump_file(
                    format!("{path}{}{status_code}.html", std::path::MAIN_SEPARATOR).as_bytes(),
                    page.as_bytes(),
                )
                .map_err(filesystem_error)?;
        }
        Ok(())
    }
}

impl CommandHandler for ErrorDumpCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\ErrorHandler\\Command\\ErrorDumpCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "error:dump",
            Some(
                "Dump error pages to plain HTML files that can be directly served by a web server",
            ),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<(), ConsoleError> {
        command
            .add_argument(
                "path",
                Some(REQUIRED),
                "Path where to dump the error pages in",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_argument(
                "status-codes",
                Some(IS_ARRAY),
                "Status codes to dump error pages for, all of them by default",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "force",
                Shortcut::One("f"),
                Some(VALUE_NONE),
                "Force directory removal before dumping new error pages",
                Value::Null,
                SuggestedValues::None,
            )?;
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64, ConsoleError> {
        let path = text(&input.get_argument("path")?);
        let status_codes = match input.get_argument("status-codes")? {
            Value::Array(codes) => codes.iter().map(|(_, code)| text(code)).collect(),
            _ => Vec::new(),
        };
        let force = input.get_option("force")?.is_truthy();

        let mut io = SymfonyStyle::new(input, output)?;
        io.title("Dumping error pages")?;

        self.dump(&mut io, &path, status_codes, force)?;
        io.success(&[&format!("Error pages have been dumped in \"{path}\".")])?;

        Ok(SUCCESS)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<(), ConsoleError> {
        if input.must_suggest_argument_values_for("path") {
            suggestions.suggest_directories();
        }
        Ok(())
    }
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value.to_php_string().map_or_else(String::new, |s| {
        String::from_utf8_lossy(s.as_bytes()).into_owned()
    })
}

/// `(int) $statusCode`.
fn int_value(text: &str) -> i64 {
    let digits: String = text
        .trim_start()
        .chars()
        .enumerate()
        .take_while(|(i, c)| c.is_ascii_digit() || (*i == 0 && (*c == '-' || *c == '+')))
        .map(|(_, c)| c)
        .collect();
    digits.parse().unwrap_or(0)
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "used as map_err(filesystem_error)"
)]
fn filesystem_error(error: symfony_filesystem::Error) -> ConsoleError {
    ConsoleError::Other {
        class: error.class().name().to_owned(),
        message: String::from_utf8_lossy(error.message()).into_owned(),
    }
}
