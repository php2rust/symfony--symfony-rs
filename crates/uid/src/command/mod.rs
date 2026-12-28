//! The `uuid:*` and `ulid:*` commands, behind the `console` feature.
//!
//! Upstream: none

pub mod generate_ulid_command;
pub mod generate_uuid_command;
pub mod inspect_ulid_command;
pub mod inspect_uuid_command;

use php2rs_compatibility_tools::value::Value;
use symfony_console::ConsoleError;
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// `getAvailableFormatOptions()`.
const FORMATS: [&str; 3] = ["base32", "base58", "rfc4122"];

/// `$io->error($message)` on `new SymfonyStyle($input, $output instanceof
/// ConsoleOutputInterface ? $output->getErrorOutput() : $output)`; then
/// `return 1`.
fn error(input: &Input, output: &mut dyn OutputInterface, message: &str) -> Result<i64> {
    let has_error_output = output.get_error_output().is_some();
    let target: &mut dyn OutputInterface = if has_error_output {
        match output.get_error_output() {
            Some(error_output) => error_output,
            None => return Ok(1),
        }
    } else {
        output
    };
    SymfonyStyle::new(input, target)?.error(&[message])?;
    Ok(1)
}

/// An option or argument value as a string (`null` is `None`).
fn string_of(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        other => Some(
            other
                .to_php_string()
                .map_or_default(|s| s.to_string_lossy().into_owned()),
        ),
    }
}

/// `str_replace('DateTimeImmutable::__construct(): ', '', $e->getMessage())`.
fn date_message(e: &php2rs_compatibility_tools::date::DateError) -> String {
    e.message()
        .replace("DateTimeImmutable::__construct(): ", "")
}

/// `(int) $input->getOption('count')`: the leading integer of a string.
fn int_of(value: &Value) -> i64 {
    match value {
        Value::Int(n) => *n,
        other => {
            let text = string_of(other).unwrap_or_default();
            let text = text.trim_start();
            let end = text
                .char_indices()
                .find(|&(i, c)| !(c.is_ascii_digit() || (i == 0 && (c == '-' || c == '+'))))
                .map_or(text.len(), |(i, _)| i);
            text[..end].parse().unwrap_or(0)
        }
    }
}
