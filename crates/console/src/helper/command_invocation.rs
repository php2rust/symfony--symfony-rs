//! Port of Symfony\Component\Console\Helper\CommandInvocation.php
//! (symfony/console 8.2): command invocations as raw shell text or escaped
//! Console output.
//!
//! The program is the one the command line names (`PHP_SELF` of
//! [`crate::env::server`]). A Rust program is executable, so its
//! invocation has no `php` in front, as for an executable `bin/console`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/CommandInvocation.php

use std::sync::LazyLock;

use fancy_regex::Regex;
use php2rs_compatibility_tools::value::json::decode_object;
use php2rs_compatibility_tools::value::path::realpath;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_process::executable_finder::is_executable;

use crate::application::ApplicationHandle;
use crate::command::command::Command;
use crate::env::server;
use crate::formatter::output_formatter::OutputFormatter;

/// `Command|string|null $command`.
#[derive(Clone, Copy)]
pub enum Invoked<'a> {
    /// The current command.
    Command(&'a Command),
    /// A sibling command's name.
    Name(&'a str),
    /// The launcher alone.
    Launcher,
}

/// `CommandInvocation::format($command, $fallbackScript)`: a command
/// invocation as raw shell text. The fallback script is the one to use
/// when no Symfony CLI console launcher was detected.
#[must_use]
pub fn format(command: Invoked<'_>, fallback_script: Option<&str>) -> String {
    let current_script = server("PHP_SELF").unwrap_or_else(|| "bin/console".to_owned());

    #[expect(
        clippy::useless_let_if_seq,
        reason = "the launcher replaces the script, as upstream"
    )]
    let mut invocation = match fallback_script {
        None if current_script
            .replace(std::path::MAIN_SEPARATOR, "/")
            .contains('/')
            && is_executable(current_script.as_bytes()) =>
        {
            vec![current_script.clone()]
        }
        _ => vec![
            "php".to_owned(),
            fallback_script.unwrap_or(&current_script).to_owned(),
        ],
    };

    if let Some(launcher) = launcher()
        && let Some(script) = server("SYMFONY_CLI_CONSOLE_SCRIPT")
            .filter(|script| !script.is_empty() && !script.contains('\0'))
            .and_then(|script| realpath(script.as_bytes()))
        && Some(script)
            == realpath(
                server("SCRIPT_FILENAME")
                    .unwrap_or(current_script)
                    .as_bytes(),
            )
    {
        invocation = vec![launcher, "console".to_owned()];
    }

    let name = match command {
        Invoked::Command(command) => command
            .get_name()
            .filter(|_| {
                !command
                    .get_application()
                    .is_some_and(ApplicationHandle::is_single_command)
            })
            .map(str::to_owned),
        Invoked::Name(name) => Some(name.to_owned()),
        Invoked::Launcher => None,
    };
    invocation.extend(name);

    invocation
        .iter()
        .map(|argument| escape_shell_argument(argument))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `CommandInvocation::formatEscaped($command, $fallbackScript)`: a command
/// invocation for Console output.
#[must_use]
pub fn format_escaped(command: Invoked<'_>, fallback_script: Option<&str>) -> String {
    OutputFormatter::escape(&format(command, fallback_script))
}

/// The program of `$_SERVER['SYMFONY_CLI_CONSOLE_COMMAND']`: a JSON list of
/// the program and `console`.
fn launcher() -> Option<String> {
    let launcher = server("SYMFONY_CLI_CONSOLE_COMMAND")?;
    let launcher = decode_object(launcher.as_bytes(), 512, false).ok()?;
    let values: Vec<&Value> = launcher.as_array().map(PhpArray::values)?.collect();
    let [Value::String(program), Value::String(console)] = values.as_slice() else {
        return None;
    };
    (!program.is_empty() && !program.contains(&0) && console.as_bytes() == b"console")
        .then(|| program.to_string_lossy().into_owned())
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|e| unreachable!("constant pattern {pattern}: {e}"))
}

/// `escapeShellArgument($argument)`.
fn escape_shell_argument(argument: &str) -> String {
    static SPECIAL: LazyLock<Regex> = LazyLock::new(|| regex(r#"[()%!^"<>&|\s\[\]=;*?'$]"#));

    if argument.is_empty() {
        return "\"\"".to_owned();
    }
    if !cfg!(windows) {
        let plain = argument
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_./:@+-".contains(&b));
        return if plain {
            argument.to_owned()
        } else {
            format!("'{}'", argument.replace('\'', r"'\''"))
        };
    }
    if !SPECIAL.is_match(argument).unwrap_or(true) {
        return argument.to_owned();
    }
    // The backslashes before a quote, and those at the end, are doubled.
    let mut escaped = String::from("\"");
    let mut backslashes = 0;
    for c in argument.chars() {
        if c == '\\' {
            backslashes += 1;
        } else {
            if c == '"' {
                escaped.push_str(&"\\".repeat(backslashes + 1));
            }
            backslashes = 0;
        }
        escaped.push(c);
    }
    escaped.push_str(&"\\".repeat(backslashes));
    escaped.push('"');
    escaped
}
