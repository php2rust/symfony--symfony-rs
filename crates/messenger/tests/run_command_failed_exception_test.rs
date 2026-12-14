//! Port of `RunCommandFailedExceptionTest` (symfony/console).
//!
//! Upstream: symfony/console Tests/Exception/RunCommandFailedExceptionTest.php

use std::sync::Arc;

use php_value::{Thrown, Value};
use symfony_console::command::command::FAILURE;
use symfony_messenger::exception::Throwable;
use symfony_messenger::run_command::{
    FailedWith, RunCommandContext, RunCommandFailedException, RunCommandMessage,
};

/// `createException($inner)`.
fn create_exception(inner: Throwable) -> RunCommandFailedException {
    RunCommandFailedException::new(
        FailedWith::Throwable(inner),
        RunCommandContext::new(RunCommandMessage::command("foo"), FAILURE, "bar".to_owned()),
    )
}

#[test]
fn testDefaultExceptionProvidesCode() {
    let exception = create_exception(Arc::new(Thrown::new("Exception", "Boom!", 42)));

    assert_eq!(42, exception.get_code());
}

/// `new class extends \Exception { protected $code = 'non-integer-code'; }`.
#[test]
fn testNonIntegerCodeProvidesZero() {
    let exception = create_exception(Arc::new(
        Thrown::new("Exception@anonymous", "", 0)
            .with_property("code", Value::from("non-integer-code")),
    ));

    assert_eq!(0, exception.get_code());
}
