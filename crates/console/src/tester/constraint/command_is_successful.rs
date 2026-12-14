//! Port of Symfony\Component\Console\Tester\Constraint\CommandIsSuccessful.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Tester/Constraint/CommandIsSuccessful.php

use super::{Constraint, exit_status_description};
use crate::command::command::{FAILURE, INVALID, SUCCESS};

/// `final class CommandIsSuccessful extends Constraint`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CommandIsSuccessful;

impl Constraint<i64> for CommandIsSuccessful {
    fn to_string(&self) -> String {
        "is successful".to_owned()
    }

    fn matches(&self, other: &i64) -> bool {
        SUCCESS == *other
    }

    fn failure_description(&self, _other: &i64) -> String {
        format!("the command {}", self.to_string())
    }

    fn additional_failure_description(&self, other: &i64) -> String {
        exit_status_description(
            &[
                (FAILURE, "Command failed."),
                (INVALID, "Command was invalid."),
            ],
            *other,
        )
    }
}
