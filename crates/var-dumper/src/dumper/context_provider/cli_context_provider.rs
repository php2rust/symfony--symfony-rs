//! Port of Symfony\Component\VarDumper\Dumper\ContextProvider\CliContextProvider.php.
//!
//! A Rust program is always a CLI program here (`PHP_SAPI` is `cli`):
//! the command line is the process's arguments, and
//! `$_SERVER['REQUEST_TIME_FLOAT']` the time the first context was asked
//! for.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Dumper/ContextProvider/CliContextProvider.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::ContextProviderInterface;

static REQUEST_TIME_FLOAT: LazyLock<f64> =
    LazyLock::new(php2rs_compatibility_tools::value::clock::microtime);

/// `$_SERVER['REQUEST_TIME_FLOAT']`: when the process first asked.
pub fn request_time_float() -> f64 {
    *REQUEST_TIME_FLOAT
}

/// `hash('xxh128', $data)`.
pub fn xxh128(data: &[u8]) -> String {
    format!("{:032x}", twox_hash::XxHash3_128::oneshot(data))
}

/// `(string) $float`.
pub fn float_string(f: f64) -> String {
    String::from_utf8_lossy(
        &php2rs_compatibility_tools::value::ops::to_string(&Value::Float(f)).unwrap_or_default(),
    )
    .into_owned()
}

/// `CliContextProvider`.
#[derive(Debug, Default, Clone, Copy)]
pub struct CliContextProvider;

impl ContextProviderInterface for CliContextProvider {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\VarDumper\\Dumper\\ContextProvider\\CliContextProvider"
    }

    fn get_context(&self) -> Option<PhpArray> {
        let command_line = std::env::args().collect::<Vec<_>>().join(" ");
        let identifier =
            xxh128(format!("{command_line}@{}", float_string(request_time_float())).as_bytes());
        let mut context = PhpArray::new();
        context.insert("command_line", Value::from(command_line.as_str()));
        context.insert("identifier", Value::from(identifier.as_str()));
        Some(context)
    }
}
