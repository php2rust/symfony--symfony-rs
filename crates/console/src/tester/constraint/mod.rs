//! `Symfony\Component\Console\Tester\Constraint`, and [`Constraint`]: what
//! these classes use of PHPUnit's `Constraint` (`evaluate()`, which fails
//! with "Failed asserting that ...", and the additional failure
//! description on the next line).
//!
//! Upstream: none

pub mod command_failed;
pub mod command_is_invalid;
pub mod command_is_successful;

use std::fmt;

pub use command_failed::CommandFailed;
pub use command_is_invalid::CommandIsInvalid;
pub use command_is_successful::CommandIsSuccessful;

/// PHPUnit's `ExpectationFailedException`, with its message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectationFailed(pub String);

impl fmt::Display for ExpectationFailed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ExpectationFailed {}

/// A PHPUnit constraint on a `T` (an exit code).
pub trait Constraint<T: ?Sized> {
    /// `toString()`.
    fn to_string(&self) -> String;

    /// `matches($other)`.
    fn matches(&self, other: &T) -> bool;

    /// `failureDescription($other)`.
    fn failure_description(&self, other: &T) -> String;

    /// `additionalFailureDescription($other)`: PHPUnit's is `''`.
    fn additional_failure_description(&self, _other: &T) -> String {
        String::new()
    }

    /// `evaluate($other, $description, $returnResult)`: with
    /// `return_result`, whether it matches; else `Ok(true)` or
    /// [`ExpectationFailed`].
    ///
    /// # Errors
    ///
    /// `other` does not match, without `return_result`.
    fn evaluate(
        &self,
        other: &T,
        description: &str,
        return_result: bool,
    ) -> Result<bool, ExpectationFailed> {
        let success = self.matches(other);
        if return_result || success {
            return Ok(success);
        }
        let mut message = format!("Failed asserting that {}.", self.failure_description(other));
        let additional = self.additional_failure_description(other);
        if !additional.is_empty() {
            message.push('\n');
            message.push_str(&additional);
        }
        if !description.is_empty() {
            message = format!("{description}\n{message}");
        }
        Err(ExpectationFailed(message))
    }
}

/// `$mapping[$other] ?? sprintf('Command returned exit status %d.', $other)`.
fn exit_status_description(mapping: &[(i64, &str)], other: i64) -> String {
    mapping.iter().find(|(code, _)| *code == other).map_or_else(
        || format!("Command returned exit status {other}."),
        |(_, text)| (*text).to_owned(),
    )
}
