//! Port of Symfony\Component\Console\Tester\Constraint\CommandFailed.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Tester/Constraint/CommandFailed.php

use super::{Constraint, exit_status_description};
use crate::command::command::{FAILURE, INVALID, SUCCESS};

/// `final class CommandFailed extends Constraint`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CommandFailed;

impl Constraint<i64> for CommandFailed {
    fn to_string(&self) -> String {
        "failed".to_owned()
    }

    fn matches(&self, other: &i64) -> bool {
        FAILURE == *other
    }

    fn failure_description(&self, _other: &i64) -> String {
        format!("the command {}", self.to_string())
    }

    fn additional_failure_description(&self, other: &i64) -> String {
        exit_status_description(
            &[
                (SUCCESS, "Command was successful."),
                (INVALID, "Command was invalid."),
            ],
            *other,
        )
    }
}
