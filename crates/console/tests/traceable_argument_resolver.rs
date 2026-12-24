//! Port of Symfony\Component\Console\Tests\ArgumentResolver\TraceableArgumentResolverTest.php.
//!
//! The anonymous inner resolvers are small structs here.
//!
//! Upstream: symfony/console Tests/ArgumentResolver/TraceableArgumentResolverTest.php

#![expect(
    clippy::expect_used,
    reason = "a helper's failed step is a test failure"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::argument_resolver::argument_resolver::ArgumentResolverInterface;
use php2rs_rustfony_console::argument_resolver::traceable_argument_resolver::TraceableArgumentResolver;
use php2rs_rustfony_console::command::invokable_command::Function;
use php2rs_rustfony_console::exception::{ConsoleError, Result};
use php2rs_rustfony_console::input::input::Input;
use symfony_stopwatch::Stopwatch;

use crate::resolver_support::bare_input;

/// `getArguments()` returns `['arg1', 'arg2']`.
struct ArgumentsResolver;

impl ArgumentResolverInterface for ArgumentsResolver {
    fn get_arguments(&self, _input: &Input, _command: &Function) -> Result<Vec<Value>> {
        Ok(vec![Value::from("arg1"), Value::from("arg2")])
    }
}

/// `getArguments()` throws `new \RuntimeException('Test exception')`.
struct ThrowingResolver;

impl ArgumentResolverInterface for ThrowingResolver {
    fn get_arguments(&self, _input: &Input, _command: &Function) -> Result<Vec<Value>> {
        Err(ConsoleError::Other {
            class: "RuntimeException".to_owned(),
            message: "Test exception".to_owned(),
        })
    }
}

/// `static fn () => 0`.
fn command() -> Function {
    Function::closure(Vec::new(), |_| Ok(Value::Int(0)))
}

/// The periods of the stopwatch's `command.get_arguments` event.
fn periods(stopwatch: &Stopwatch) -> usize {
    stopwatch
        .get_event("command.get_arguments")
        .expect("command.get_arguments")
        .get_periods()
        .len()
}

#[test]
fn testTimingsInGetArguments() {
    let stopwatch = Arc::new(Stopwatch::default());
    let resolver =
        TraceableArgumentResolver::new(Arc::new(ArgumentsResolver), Arc::clone(&stopwatch));
    let input = bare_input(PhpArray::new());

    let arguments = resolver
        .get_arguments(&input, &command())
        .expect("getArguments");

    assert_eq!(
        (arguments, periods(&stopwatch)),
        (vec![Value::from("arg1"), Value::from("arg2")], 1)
    );
}

#[test]
fn testTimingsAreRecordedOnException() {
    let stopwatch = Arc::new(Stopwatch::default());
    let resolver =
        TraceableArgumentResolver::new(Arc::new(ThrowingResolver), Arc::clone(&stopwatch));
    let input = bare_input(PhpArray::new());

    let error = resolver
        .get_arguments(&input, &command())
        .expect_err("Expected exception was not thrown");

    assert_eq!(
        (error.class(), error.message(), periods(&stopwatch)),
        ("RuntimeException", "Test exception", 1)
    );
}
