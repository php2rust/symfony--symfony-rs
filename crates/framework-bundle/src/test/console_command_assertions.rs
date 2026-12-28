//! Port of Symfony\Bundle\FrameworkBundle\Test\ConsoleCommandAssertionsTrait.php:
//! `runCommand()`, which runs a command of the booted kernel's
//! application in a `CommandTester` and gives its `ExecutionResult`.
//!
//! Its assertions on the status code use symfony/console's PHPUnit
//! constraints (`Tester/Constraint/`), here on [`Constraint`].
//! `assertCommandResultEquals()` is not ported: a test compares the
//! result's values itself.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Test/ConsoleCommandAssertionsTrait.php
//! Upstream: symfony/console Tester/Constraint/CommandIsSuccessful.php Tester/Constraint/CommandFailed.php Tester/Constraint/CommandIsInvalid.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::tester::command_tester::{CommandTester, RunOptions};
use symfony_console::tester::execution_result::ExecutionResult;
use symfony_console_dependency_injection::services::ArgumentResolverObject;
use symfony_dependency_injection::container_interface::InvalidBehavior;

use super::kernel_test_case::{KernelTestCase, KernelTestCaseHooks};
use super::phpunit::{AssertionError, Constraint, Exported, assert_that};
use crate::console::Application;
use crate::console::application::console_error;

impl<H: KernelTestCaseHooks> KernelTestCase<H> {
    /// `runCommand($name, $input, $interactiveInputs, $interactive,
    /// $decorated, $verbosity, $normalizers)`.
    ///
    /// The application's kernel is the test's kernel, which is the
    /// container's `kernel` service.
    ///
    /// # Errors
    ///
    /// The kernel does not boot, the command is not found, or its run
    /// throws.
    pub fn run_command(
        &self,
        name: &str,
        input: PhpArray,
        options: RunOptions,
    ) -> Result<ExecutionResult> {
        let container = self.get_container().map_err(|e| console_error(&e))?;
        let container =
            super::TestContainer::from_value(&container).ok_or_else(|| ConsoleError::Other {
                class: "Error".to_owned(),
                message: format!(
                    "Call to a member function get() on {}",
                    container.debug_type()
                ),
            })?;
        let kernel = self.kernel().ok_or_else(|| ConsoleError::Other {
            class: "LogicException".to_owned(),
            message: "The kernel is not set.".to_owned(),
        })?;
        let mut application = Application::new(kernel)?;

        if container
            .has("console.argument_resolver")
            .map_err(|e| console_error(&e))?
        {
            let resolver = container
                .get("console.argument_resolver", InvalidBehavior::Exception)
                .map_err(|e| console_error(&e))?
                .unwrap_or_default();
            let argument_resolver = ArgumentResolverObject::of(&resolver).ok_or_else(|| {
                ConsoleError::Thrown(php2rs_compatibility_tools::value::Thrown::new(
                    "TypeError",
                    format!(
                        "Symfony\\Component\\Console\\Application::setArgumentResolver(): Argument #1 ($argumentResolver) must be of type Symfony\\Component\\Console\\ArgumentResolver\\ArgumentResolverInterface, {} given",
                        resolver.value_name()
                    ),
                    0,
                ))
            })?;
            application.set_argument_resolver(argument_resolver);
        }

        let command = application.find(name)?;
        let command_tester = CommandTester::new(command);

        command_tester.run(input, options)
    }
}

/// `Command::SUCCESS`, `Command::FAILURE`, `Command::INVALID`.
const SUCCESS: i64 = 0;
const FAILURE: i64 = 1;
const INVALID: i64 = 2;

/// A command's exit status, which PHPUnit exports as the integer.
struct StatusCode(i64);

impl Exported for StatusCode {
    fn export(&self) -> String {
        self.0.to_string()
    }
}

/// `additionalFailureDescription($other)` of the constraints: what the
/// status means, except the one `expected` is.
fn status_description(status: i64, skip: i64) -> String {
    match status {
        SUCCESS if skip != SUCCESS => "Command was successful.".to_owned(),
        FAILURE if skip != FAILURE => "Command failed.".to_owned(),
        INVALID if skip != INVALID => "Command was invalid.".to_owned(),
        other => format!("Command returned exit status {other}."),
    }
}

/// `CommandIsSuccessful`, `CommandFailed` or `CommandIsInvalid`: the
/// status code is `expected` (`toString()` is `text`).
struct CommandStatus {
    expected: i64,
    text: &'static str,
}

impl Constraint<StatusCode> for CommandStatus {
    fn to_string(&mut self) -> String {
        self.text.to_owned()
    }

    fn matches(&mut self, other: &mut StatusCode) -> std::result::Result<bool, AssertionError> {
        Ok(self.expected == other.0)
    }

    fn failure_description(
        &mut self,
        _other: &mut StatusCode,
    ) -> std::result::Result<String, AssertionError> {
        Ok(format!("the command {}", self.text))
    }

    fn additional_failure_description(&mut self, other: &mut StatusCode) -> String {
        status_description(other.0, self.expected)
    }
}

/// `assertThat($result->statusCode, $constraint, $message)`.
fn assert_status(
    result: &ExecutionResult,
    expected: i64,
    text: &'static str,
    message: &str,
) -> std::result::Result<(), AssertionError> {
    assert_that(
        &mut StatusCode(result.status_code),
        &mut CommandStatus { expected, text },
        message,
    )
}

/// `assertCommandIsSuccessful($result, $message)`.
///
/// # Errors
///
/// The status code is not `Command::SUCCESS`.
pub fn assert_command_is_successful(
    result: &ExecutionResult,
    message: &str,
) -> std::result::Result<(), AssertionError> {
    assert_status(result, SUCCESS, "is successful", message)
}

/// `assertCommandFailed($result, $message)`.
///
/// # Errors
///
/// The status code is not `Command::FAILURE`.
pub fn assert_command_failed(
    result: &ExecutionResult,
    message: &str,
) -> std::result::Result<(), AssertionError> {
    assert_status(result, FAILURE, "failed", message)
}

/// `assertCommandIsInvalid($result, $message)`.
///
/// # Errors
///
/// The status code is not `Command::INVALID`.
pub fn assert_command_is_invalid(
    result: &ExecutionResult,
    message: &str,
) -> std::result::Result<(), AssertionError> {
    assert_status(result, INVALID, "is invalid", message)
}
