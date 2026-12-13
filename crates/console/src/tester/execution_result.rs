//! Port of Symfony\Component\Console\Tester\ExecutionResult.php: what one
//! `CommandTester::run()` gives (the input, the status code, and the
//! output, error output and display).
//!
//! Not ported: `dump()` and `dd()` (they print with `dump()` or
//! `var_dump()` and exit).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Tester/ExecutionResult.php

use std::sync::Arc;

use crate::output::test_output::TestOutput;

/// A normalizer (`\Closure(string): string`).
pub type Normalizer = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// `ExecutionResult`.
pub struct ExecutionResult {
    /// `$input`: the input as a string.
    pub input: String,
    /// `$statusCode`.
    pub status_code: i64,
    output: TestOutput,
    normalizers: Vec<Normalizer>,
}

impl std::fmt::Debug for ExecutionResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExecutionResult")
            .field("input", &self.input)
            .field("status_code", &self.status_code)
            .finish_non_exhaustive()
    }
}

impl ExecutionResult {
    /// `new ExecutionResult($input, $statusCode, $output, $normalizers)`.
    pub fn new(
        input: String,
        status_code: i64,
        output: TestOutput,
        normalizers: Vec<Normalizer>,
    ) -> Self {
        Self {
            input,
            status_code,
            output,
            normalizers,
        }
    }

    /// `getDisplay($normalize = true)`: what was written on both the
    /// output and error output.
    pub fn get_display(&self, normalize: bool) -> String {
        self.normalize(self.output.get_display_contents(), normalize)
    }

    /// `getOutput($normalize = false)`.
    pub fn get_output(&self, normalize: bool) -> String {
        self.normalize(self.output.get_output_contents(), normalize)
    }

    /// `getErrorOutput($normalize = false)`.
    pub fn get_error_output(&self, normalize: bool) -> String {
        self.normalize(self.output.get_error_output_contents(), normalize)
    }

    /// `normalize($value, $normalize)`. `PHP_EOL` is `"\n"`, so the last
    /// replacement changes nothing.
    fn normalize(&self, value: String, normalize: bool) -> String {
        if !normalize {
            return value;
        }

        self.normalizers
            .iter()
            .fold(value, |value, normalizer| normalizer(&value))
    }
}
