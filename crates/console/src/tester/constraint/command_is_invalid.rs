//! Port of Symfony\Component\Console\Tester\Constraint\CommandIsInvalid.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Tester/Constraint/CommandIsInvalid.php

use super::{Constraint, exit_status_description};
use crate::command::command::{FAILURE, INVALID, SUCCESS};

/// `final class CommandIsInvalid extends Constraint`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CommandIsInvalid;

impl Constraint<i64> for CommandIsInvalid {
    fn to_string(&self) -> String {
        "is invalid".to_owned()
    }

    fn matches(&self, other: &i64) -> bool {
        INVALID == *other
    }

    fn failure_description(&self, _other: &i64) -> String {
        format!("the command {}", self.to_string())
    }

    fn additional_failure_description(&self, other: &i64) -> String {
        exit_status_description(
            &[
                (SUCCESS, "Command was successful."),
                (FAILURE, "Command failed."),
            ],
            *other,
        )
    }
}
