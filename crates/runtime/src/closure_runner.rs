//! Port of Symfony\Component\Runtime\Runner\ClosureRunner.php: runs a
//! closure; a string it returns is echoed (exit status 0), an int is the
//! exit status, `null` is 0, anything else is a `\TypeError`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/runtime Runner/ClosureRunner.php

use php2rs_compatibility_tools::value::Value;
use symfony_http_foundation::php::{OutputCall, with_output};

use crate::runtime_interface::{
    RunnerClosure, RunnerInterface, Throwable, get_debug_type, throwable,
};

/// `ClosureRunner`.
pub struct ClosureRunner {
    closure: RunnerClosure,
}

impl ClosureRunner {
    /// `new ClosureRunner($closure)`.
    pub const fn new(closure: RunnerClosure) -> Self {
        Self { closure }
    }
}

impl RunnerInterface for ClosureRunner {
    fn run(&mut self) -> Result<i64, Throwable> {
        match self.closure.call()? {
            Value::String(text) => {
                with_output(|o| o.calls.push(OutputCall::Echo(text)));
                Ok(0)
            }
            Value::Int(status) => Ok(status),
            Value::Null => Ok(0),
            other => Err(throwable(
                "TypeError",
                format!(
                    "Unexpected value of type \"{}\" returned, \"string|int|null\" expected from \"{}\" on line \"{}\".",
                    get_debug_type(&other),
                    self.closure.file,
                    self.closure.line
                ),
            )),
        }
    }
}
