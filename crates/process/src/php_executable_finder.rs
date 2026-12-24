//! Port of Symfony\Component\Process\PhpExecutableFinder.php: finds the
//! PHP executable from the `PHP_BINARY`, `PHP_PATH`,
//! `PHP_PEAR_PHP_BIN` and `HERD_HOME` environment variables and `PATH`.
//!
//! A Rust program is not a PHP SAPI: PHP's `\PHP_BINARY` and
//! `\PHP_BINDIR` constants of the running interpreter do not exist, so
//! those steps are left out and `findArguments()` is always empty (no
//! `phpdbg`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/process PhpExecutableFinder.php

use php2rs_compatibility_tools::value::path::to_path;

use crate::env;
use crate::executable_finder::{ExecutableFinder, is_executable};

/// `PhpExecutableFinder`.
#[derive(Debug, Clone, Default)]
pub struct PhpExecutableFinder {
    executable_finder: ExecutableFinder,
}

/// `getenv($name)` when it is truthy (not empty and not `"0"`).
fn getenv_truthy(name: &str) -> Option<String> {
    env::getenv(name)
        .filter(|value| !value.is_empty() && value.as_slice() != b"0")
        .map(|value| String::from_utf8_lossy(&value).into_owned())
}

/// `@is_dir($path)`.
fn is_dir(path: &str) -> bool {
    to_path(path.as_bytes()).is_some_and(|p| p.is_dir())
}

impl PhpExecutableFinder {
    pub fn new() -> Self {
        Self::default()
    }

    /// `find($includeArgs)`: the PHP executable, or `None` (PHP's
    /// `false`).
    pub fn find(&self, include_args: bool) -> Option<String> {
        if let Some(php) = getenv_truthy("PHP_BINARY") {
            let php = if is_executable(php.as_bytes()) {
                php
            } else {
                self.executable_finder
                    .find(&php, None, &[])
                    .filter(|found| !found.is_empty() && found != "0")?
            };
            if is_dir(&php) {
                return None;
            }
            return Some(php);
        }

        // Without arguments: findArguments() is empty.
        let _ = include_args;

        if let Some(php) = getenv_truthy("PHP_PATH") {
            if !is_executable(php.as_bytes()) || is_dir(&php) {
                return None;
            }
            return Some(php);
        }

        if let Some(php) = getenv_truthy("PHP_PEAR_PHP_BIN")
            && is_executable(php.as_bytes())
            && !is_dir(&php)
        {
            return Some(php);
        }

        let mut dirs = Vec::new();
        if let Some(herd_path) = getenv_truthy("HERD_HOME") {
            dirs.push(format!("{herd_path}/bin"));
        }
        let dirs: Vec<&str> = dirs.iter().map(String::as_str).collect();
        self.executable_finder.find("php", None, &dirs)
    }

    /// `findArguments()`: `-qrr` under `phpdbg` only, so always empty.
    pub fn find_arguments(&self) -> Vec<String> {
        let _ = self;
        Vec::new()
    }
}
