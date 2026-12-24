//! `ConsoleOutputTest`, with upstream's names and assertions.
//!
//! PHP's `assertSame()` on formatters (one object) is equality here: a
//! Rust output owns its formatter, so each output holds a copy.
//!
//! Upstream: symfony/console Tests/Output/ConsoleOutputTest.php

use php2rs_rustfony_console::formatter::output_formatter::OutputFormatter;
use php2rs_rustfony_console::output::console_output::ConsoleOutput;
use php2rs_rustfony_console::output::output::{
    OutputInterface, VERBOSITY_QUIET, VERBOSITY_VERBOSE,
};

#[test]
fn testConstructorWithoutFormatter() {
    let mut output = ConsoleOutput::new(VERBOSITY_QUIET, Some(true), None);
    assert_eq!(
        VERBOSITY_QUIET,
        output.get_verbosity(),
        "__construct() takes the verbosity as its first argument"
    );
    // ErrorOutput should use it own formatter
    output.error_output().set_decorated(false);
    assert!(output.get_formatter().is_decorated());
}

#[test]
fn testConstructorWithFormatter() {
    let formatter = OutputFormatter::default();
    let mut output = ConsoleOutput::new(VERBOSITY_QUIET, Some(true), Some(formatter.clone()));
    assert_eq!(
        VERBOSITY_QUIET,
        output.get_verbosity(),
        "__construct() takes the verbosity as its first argument"
    );
    let mut expected = formatter;
    expected.set_decorated(true);
    assert_eq!(&expected, output.get_formatter());
    assert_eq!(
        &expected,
        output.error_output().get_formatter(),
        "ErrorOutput should use an equivalent formatter"
    );
}

#[test]
fn testStdoutAndStderrAreDecoratedIndependently() {
    let mut output = ConsoleOutput::new(
        VERBOSITY_QUIET,
        Some(true),
        Some(OutputFormatter::default()),
    );

    output.error_output().set_decorated(false);

    assert!(output.is_decorated());
    assert!(!output.error_output().is_decorated());
}

#[test]
fn testSetFormatter() {
    let mut output = ConsoleOutput::default();
    let output_formatter = OutputFormatter::default();
    output.set_formatter(output_formatter.clone());
    assert_eq!(&output_formatter, output.get_formatter());
    assert_eq!(&output_formatter, output.error_output().get_formatter());
}

#[test]
fn testSetVerbosity() {
    let mut output = ConsoleOutput::default();
    output.set_verbosity(VERBOSITY_VERBOSE);
    assert_eq!(VERBOSITY_VERBOSE, output.get_verbosity());
}
