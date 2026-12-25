//! `CombinedOutputTest`, with upstream's names and assertions. The outputs
//! are borrowed, so they are read once the combined output is gone.
//!
//! Upstream: symfony/console Tests/Output/CombinedOutputTest.php

use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::formatter::output_formatter::OutputFormatter;
use php2rs_rustfony_console::formatter::output_formatter_style::OutputFormatterStyle;
use php2rs_rustfony_console::output::combined_output::CombinedOutput;
use php2rs_rustfony_console::output::output::{
    BufferedOutput, OUTPUT_NORMAL, OUTPUT_RAW, OutputInterface, VERBOSITY_DEBUG, VERBOSITY_NORMAL,
    VERBOSITY_QUIET, VERBOSITY_SILENT, VERBOSITY_VERBOSE, VERBOSITY_VERY_VERBOSE,
};
use rstest::rstest;

type R = Result<(), ConsoleError>;

fn buffered(verbosity: i64) -> BufferedOutput {
    BufferedOutput::new(Some(verbosity), false, None)
}

/// What `write` writes to two buffered outputs of these verbosities.
fn written(
    [first, second]: [i64; 2],
    write: impl FnOnce(&mut CombinedOutput<'_>) -> R,
) -> Result<[String; 2], ConsoleError> {
    let (mut first, mut second) = (buffered(first), buffered(second));
    write(&mut combine(&mut first, &mut second)?)?;
    Ok([first.fetch(), second.fetch()])
}

fn combine<'a>(
    first: &'a mut BufferedOutput,
    second: &'a mut BufferedOutput,
) -> Result<CombinedOutput<'a>, ConsoleError> {
    CombinedOutput::new([first as &mut dyn OutputInterface, second])
}

const NORMAL: [i64; 2] = [VERBOSITY_NORMAL; 2];

#[test]
fn testConstructorRequiresAtLeastOneOutput() {
    let error = CombinedOutput::new([]).expect_err("LogicException");
    assert!(matches!(&error, ConsoleError::Logic(_)), "{error:?}");
    assert_eq!("Expected at least one output.", error.message());
}

#[test]
fn testWriteToAllOutputs() -> R {
    let contents = written(NORMAL, |output| {
        output.write("foo")?;
        output.write_messages(&["bar", "baz"], true, OUTPUT_NORMAL)?;
        output.writeln("qux")
    })?;

    assert_eq!(["foobar\nbaz\nqux\n"; 2], contents);
    Ok(())
}

#[test]
fn testWriteForwardsOptions() -> R {
    let contents = written(NORMAL, |output| {
        output.write_messages(&["<info>foo</info>"], true, OUTPUT_RAW)?;
        output.write_messages(&["<info>bar</info>"], false, OUTPUT_RAW)
    })?;

    assert_eq!(["<info>foo</info>\n<info>bar</info>"; 2], contents);
    Ok(())
}

#[test]
fn testWriteRespectsTheVerbosityOfEachOutput() -> R {
    let contents = written([VERBOSITY_NORMAL, VERBOSITY_VERBOSE], |output| {
        output.writeln("normal")?;
        output.write_messages(&["verbose"], true, VERBOSITY_VERBOSE)
    })?;

    assert_eq!(["normal\n", "normal\nverbose\n"], contents);
    Ok(())
}

/// A generator of messages.
fn messages<'a>(messages: &'a [&'a str]) -> impl Iterator<Item = String> + 'a {
    messages.iter().map(|&message| message.to_owned())
}

#[test]
fn testWriteIterableToAllOutputs() -> R {
    let contents = written(NORMAL, |output| {
        output.write_iterable(&mut messages(&["foo", "bar"]), false, OUTPUT_NORMAL)?;
        output.write_iterable(&mut messages(&["foo", "bar"]), true, OUTPUT_NORMAL)
    })?;

    assert_eq!(["foobarfoo\nbar\n"; 2], contents);
    Ok(())
}

#[test]
fn testWriteIterableWithDuplicateKeysToAllOutputs() -> R {
    // an iterator has no keys
    let contents = written(NORMAL, |output| {
        output.write_iterable(&mut messages(&["foo", "bar"]), true, OUTPUT_NORMAL)
    })?;

    assert_eq!(["foo\nbar\n"; 2], contents);
    Ok(())
}

#[test]
fn testWriteDoesNotConsumeIterableWhenNoOutputDisplaysIt() -> R {
    let mut consumed = false;
    let contents = written([VERBOSITY_NORMAL, VERBOSITY_QUIET], |output| {
        let mut messages = messages(&["foo"]).inspect(|_| consumed = true);
        output.write_iterable(&mut messages, true, VERBOSITY_VERBOSE)
    })?;

    assert!(!consumed);
    assert_eq!([""; 2], contents);
    Ok(())
}

#[test]
fn testWriteIterableWithVerbosityDisplayedByOneOutput() -> R {
    let contents = written([VERBOSITY_NORMAL, VERBOSITY_DEBUG], |output| {
        output.write_iterable(&mut messages(&["foo", "bar"]), true, VERBOSITY_DEBUG)
    })?;

    assert_eq!(["", "foo\nbar\n"], contents);
    Ok(())
}

#[test]
fn testSetVerbosityOnAllOutputs() -> R {
    let (mut first, mut second) = (buffered(VERBOSITY_NORMAL), buffered(VERBOSITY_NORMAL));
    let mut output = combine(&mut first, &mut second)?;

    output.set_verbosity(VERBOSITY_DEBUG);

    assert_eq!(VERBOSITY_DEBUG, output.get_verbosity());
    assert_eq!(VERBOSITY_DEBUG, first.get_verbosity());
    assert_eq!(VERBOSITY_DEBUG, second.get_verbosity());
    Ok(())
}

/// The flags: silent, quiet, verbose, very verbose, debug.
#[rstest]
#[case::silent(VERBOSITY_SILENT, [true, false, false, false, false])]
#[case::quiet(VERBOSITY_QUIET, [false, true, false, false, false])]
#[case::verbose(VERBOSITY_VERBOSE, [false, false, true, false, false])]
#[case::very_verbose(VERBOSITY_VERY_VERBOSE, [false, false, true, true, false])]
#[case::debug(VERBOSITY_DEBUG, [false, false, true, true, true])]
fn testVerbosityGettersReadTheFirstOutput(#[case] verbosity: i64, #[case] flags: [bool; 5]) -> R {
    let (mut first, mut second) = (buffered(verbosity), buffered(VERBOSITY_NORMAL));
    let output = combine(&mut first, &mut second)?;

    assert_eq!(verbosity, output.get_verbosity());
    assert_eq!(
        flags,
        [
            output.is_silent(),
            output.is_quiet(),
            output.is_verbose(),
            output.is_very_verbose(),
            output.is_debug(),
        ]
    );
    Ok(())
}

#[test]
fn testSetDecoratedOnAllOutputs() -> R {
    let (mut first, mut second) = (buffered(VERBOSITY_NORMAL), buffered(VERBOSITY_NORMAL));
    let mut output = combine(&mut first, &mut second)?;

    output.set_decorated(true);

    assert!(output.is_decorated());
    assert!(first.is_decorated());
    assert!(second.is_decorated());
    Ok(())
}

#[test]
fn testSetFormatterOnAllOutputs() -> R {
    let (mut first, mut second) = (buffered(VERBOSITY_NORMAL), buffered(VERBOSITY_NORMAL));
    let mut output = combine(&mut first, &mut second)?;

    // assertSame(): each output has a formatter with the style of the one given
    let mut formatter = OutputFormatter::default();
    formatter.set_style("mine", OutputFormatterStyle::empty());
    output.set_formatter(formatter);

    assert!(output.get_formatter().has_style("mine"));
    assert!(first.get_formatter().has_style("mine"));
    assert!(second.get_formatter().has_style("mine"));
    Ok(())
}

#[test]
fn testDecorationAndFormatterGettersReadTheFirstOutput() -> R {
    let mut first = BufferedOutput::new(Some(VERBOSITY_NORMAL), true, None);
    first
        .get_formatter()
        .set_style("first", OutputFormatterStyle::empty());
    let mut second = buffered(VERBOSITY_NORMAL);
    let mut output = combine(&mut first, &mut second)?;

    assert!(output.is_decorated());
    assert!(output.get_formatter().has_style("first"));
    Ok(())
}
