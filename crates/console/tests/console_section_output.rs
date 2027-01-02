//! Port of the `ConsoleSectionOutput` tests.
//!
//! Upstream: symfony/console Tests/Output/ConsoleSectionOutputTest.php

use std::sync::{Arc, Mutex};

use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::env::putenv;
use php2rs_rustfony_console::formatter::output_formatter::OutputFormatter;
use php2rs_rustfony_console::helper::question_helper::QuestionHelper;
use php2rs_rustfony_console::output::console_section_output::{
    ConsoleSectionOutput, Sections, SharedStream,
};
use php2rs_rustfony_console::output::output::{OUTPUT_NORMAL, OutputInterface, VERBOSITY_NORMAL};
use php2rs_rustfony_console::output::test_output::MemoryStream;
use php2rs_rustfony_console::question::question::Question;
use rstest::{fixture, rstest};

use crate::question_helper::{get_input_stream, streamable};

type R = Result<(), ConsoleError>;

/// `setUp()`: `fopen('php://memory', 'r+', false)`.
struct Stream {
    memory: MemoryStream,
    shared: SharedStream,
}

impl Stream {
    /// `rewind(); stream_get_contents()`.
    fn contents(&self) -> String {
        String::from_utf8_lossy(&self.memory.contents()).into_owned()
    }

    /// `new ConsoleSectionOutput($this->stream, $sections, NORMAL, true,
    /// new OutputFormatter())`.
    fn section(&self, sections: &Sections) -> ConsoleSectionOutput {
        ConsoleSectionOutput::new(
            self.shared.clone(),
            sections,
            VERBOSITY_NORMAL,
            true,
            OutputFormatter::new(false, vec![]),
        )
    }
}

#[fixture]
fn stream() -> Stream {
    let memory = MemoryStream::default();
    let shared: SharedStream = Arc::new(Mutex::new(memory.clone()));
    Stream { memory, shared }
}

#[rstest]
fn testClearAll(stream: Stream) {
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.writeln("Foo\nBar").expect("writeln");
    output.clear(None);

    assert_eq!("Foo\nBar\n\x1b[2A\x1b[0J", stream.contents());
}

#[rstest]
fn testClearNumberOfLines(stream: Stream) {
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.writeln("Foo\nBar\nBaz\nFooBar").expect("writeln");
    output.clear(Some(2));

    assert_eq!("Foo\nBar\nBaz\nFooBar\n\x1b[2A\x1b[0J", stream.contents());
}

#[rstest]
fn testMaxHeightAfterClearingMoreLinesThanTheSectionContains(stream: Stream) {
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.writeln("Hello").expect("writeln");
    output.clear(Some(2));
    output.set_max_height(2);
    output.writeln("Line1").expect("writeln");
    output.writeln("Line2").expect("writeln");
    output.writeln("Line3").expect("writeln");

    let expected = "Hello\n\x1b[2A\x1b[0JLine1\nLine2\n\x1b[2A\x1b[0JLine2\nLine3\n";
    assert_eq!(expected, stream.contents());
}

#[rstest]
fn testClearNumberOfLinesWithMultipleSections(stream: Stream) {
    let sections = Sections::default();
    let mut output1 = stream.section(&sections);
    let mut output2 = stream.section(&sections);

    output2.writeln("Foo").expect("writeln");
    output2.writeln("Bar").expect("writeln");
    output2.clear(Some(1));
    output1.writeln("Baz").expect("writeln");

    assert_eq!(
        "Foo\nBar\n\x1b[1A\x1b[0J\x1b[1A\x1b[0JBaz\nFoo\n",
        stream.contents()
    );
}

#[rstest]
fn testClearPreservingEmptyLines(stream: Stream) {
    let sections = Sections::default();
    let mut output1 = stream.section(&sections);
    let mut output2 = stream.section(&sections);

    output2.writeln("\nfoo").expect("writeln");
    output2.clear(Some(1));
    output1.writeln("bar").expect("writeln");

    assert_eq!(
        "\nfoo\n\x1b[1A\x1b[0J\x1b[1A\x1b[0Jbar\n\n",
        stream.contents()
    );
}

#[rstest]
fn testOverwrite(stream: Stream) {
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.writeln("Foo").expect("writeln");
    output.overwrite(&["Bar"]).expect("overwrite");

    assert_eq!("Foo\n\x1b[1A\x1b[0JBar\n", stream.contents());
}

#[rstest]
fn testMaxHeight(stream: Stream) {
    let mut expected = String::new();
    let sections = Sections::default();
    let mut output = stream.section(&sections);
    output.set_max_height(3);

    // fill the section
    output
        .write_messages(&["One", "Two", "Three"], true, OUTPUT_NORMAL)
        .expect("writeln");
    expected.push_str("One\nTwo\nThree\n");

    // cause overflow (redraw whole section, without first line)
    output.writeln("Four").expect("writeln");
    expected.push_str("\x1b[3A\x1b[0J");
    expected.push_str("Two\nThree\nFour\n");

    // cause overflow with multiple new lines at once
    output.writeln("Five\nSix").expect("writeln");
    expected.push_str("\x1b[3A\x1b[0J");
    expected.push_str("Four\nFive\nSix\n");

    // reset line height (redraw whole section, displaying all lines)
    output.set_max_height(0);
    expected.push_str("\x1b[3A\x1b[0J");
    expected.push_str("One\nTwo\nThree\nFour\nFive\nSix\n");

    assert_eq!(expected, stream.contents());
}

#[rstest]
fn testMaxHeightMultipleSections(stream: Stream) {
    let mut expected = String::new();
    let sections = Sections::default();

    let mut first_section = stream.section(&sections);
    first_section.set_max_height(3);

    let mut second_section = stream.section(&sections);
    second_section.set_max_height(3);

    // fill the first section
    first_section
        .write_messages(&["One", "Two", "Three"], true, OUTPUT_NORMAL)
        .expect("writeln");
    expected.push_str("One\nTwo\nThree\n");

    // fill the second section
    second_section
        .write_messages(&["One", "Two", "Three"], true, OUTPUT_NORMAL)
        .expect("writeln");
    expected.push_str("One\nTwo\nThree\n");

    // cause overflow of second section (redraw whole section, without first line)
    second_section.writeln("Four").expect("writeln");
    expected.push_str("\x1b[3A\x1b[0J");
    expected.push_str("Two\nThree\nFour\n");

    // cause overflow of first section (redraw whole section, without first line)
    first_section.writeln("Four\nFive\nSix").expect("writeln");
    expected.push_str("\x1b[6A\x1b[0J");
    expected.push_str("Four\nFive\nSix\n");
    expected.push_str("Two\nThree\nFour\n");

    assert_eq!(expected, stream.contents());
}

#[rstest]
fn testMaxHeightWithoutNewLine(stream: Stream) {
    let mut expected = String::new();
    let sections = Sections::default();
    let mut output = stream.section(&sections);
    output.set_max_height(3);

    // fill the section
    output
        .write_messages(&["One", "Two"], true, OUTPUT_NORMAL)
        .expect("writeln");
    output.write("Three").expect("write");
    expected.push_str("One\nTwo\nThree\n");

    // append text to the last line
    output.write(" and Four").expect("write");
    expected.push_str("\x1b[1A\x1b[0JThree and Four\n");

    assert_eq!(expected, stream.contents());
}

#[rstest]
fn testOverwriteFormatsMessage(stream: Stream) {
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.writeln("Foo").expect("writeln");
    output.overwrite(&["<info>Bar</>"]).expect("overwrite");

    assert_eq!(
        "Foo\n\x1b[1A\x1b[0J\x1b[32mBar\x1b[39m\n",
        stream.contents()
    );
}

#[rstest]
fn testOverwriteMultipleLines(stream: Stream) {
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.writeln("Foo\nBar\nBaz").expect("writeln");
    output.overwrite(&["Bar"]).expect("overwrite");

    assert_eq!("Foo\nBar\nBaz\n\x1b[3A\x1b[0JBar\n", stream.contents());
}

#[rstest]
fn testOverwriteWithMaxHeightOverflow(stream: Stream) {
    let sections = Sections::default();
    let mut output = stream.section(&sections);
    output.set_max_height(2);

    output
        .write_messages(&["One", "Two"], true, OUTPUT_NORMAL)
        .expect("writeln");
    // overwrite with more lines than the max height: only the last lines stay visible
    output.overwrite(&["A\nB\nC"]).expect("overwrite");

    assert_eq!("One\nTwo\n\x1b[2A\x1b[0JB\nC\n", stream.contents());
}

#[rstest]
fn testAddingMultipleSections(stream: Stream) {
    let sections = Sections::default();
    stream.section(&sections);
    stream.section(&sections);

    assert_eq!(2, sections.count());
}

#[rstest]
fn testMultipleSectionsOutput(stream: Stream) {
    let sections = Sections::default();
    let mut output1 = stream.section(&sections);
    let mut output2 = stream.section(&sections);

    output1.writeln("Foo").expect("writeln");
    output2.writeln("Bar").expect("writeln");

    output1.overwrite(&["Baz"]).expect("overwrite");
    output2.overwrite(&["Foobar"]).expect("overwrite");

    assert_eq!(
        "Foo\nBar\n\x1b[2A\x1b[0JBaz\nBar\n\x1b[1A\x1b[0JFoobar\n",
        stream.contents()
    );
}

#[rstest]
fn testMultipleSectionsOutputWithoutNewline(stream: Stream) {
    let mut expected = String::new();
    let sections = Sections::default();
    let mut output1 = stream.section(&sections);
    let mut output2 = stream.section(&sections);

    output1.write("Foo").expect("write");
    expected.push_str("Foo\n");
    output2.writeln("Bar").expect("writeln");
    expected.push_str("Bar\n");

    output1.writeln(" is not foo.").expect("writeln");
    expected.push_str("\x1b[2A\x1b[0JFoo is not foo.\nBar\n");

    output2.write("Baz").expect("write");
    expected.push_str("Baz\n");
    output2.write("bar").expect("write");
    expected.push_str("\x1b[1A\x1b[0JBazbar\n");
    output2.writeln("").expect("writeln");
    expected.push_str("\x1b[1A\x1b[0JBazbar\n");
    output2.writeln("").expect("writeln");
    expected.push('\n');
    output2.writeln("Done.").expect("writeln");
    expected.push_str("Done.\n");

    assert_eq!(expected, stream.contents());
}

#[rstest]
fn testClearAfterOverwriteClearsCorrectNumberOfLines(stream: Stream) {
    let mut expected = String::new();
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.overwrite(&["foo"]).expect("overwrite");
    expected.push_str("foo\n");
    output.clear(None);
    expected.push_str("\x1b[1A\x1b[0J");

    assert_eq!(expected, stream.contents());
}

#[rstest]
fn testClearSectionContainingQuestion(stream: Stream) {
    let input_stream = get_input_stream("Batman & Robin\n");
    let input = streamable(&input_stream);

    let sections = Sections::default();
    let mut output = stream.section(&sections);

    QuestionHelper::new()
        .ask(
            &input,
            &mut output,
            &Question::new("What's your favorite super hero?", ""),
        )
        .expect("ask");
    output.clear(None);

    assert_eq!(
        "What's your favorite super hero?\n\x1b[2A\x1b[0J",
        stream.contents()
    );
}

#[rstest]
fn testWriteWithoutNewLine(stream: Stream) {
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.write("Foo\n").expect("write");
    output.write("Bar").expect("write");

    assert_eq!("Foo\nBar\n", stream.contents());
}

#[rstest]
fn testEscapedTagsAreNotFormattedAgain(stream: Stream) -> R {
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.writeln(&OutputFormatter::escape("<fg=red>Foo"))?;
    output.writeln(&OutputFormatter::escape("Bar</info>"))?;
    output.writeln("Baz")?;

    assert_eq!("<fg=red>Foo\nBar</info>\nBaz\n", stream.contents());
    Ok(())
}

#[rstest]
fn testClearNumberOfLinesWithMaxHeightRedrawsHiddenLines(stream: Stream) -> R {
    let sections = Sections::default();
    let mut output = stream.section(&sections);
    output.set_max_height(2);

    output.writeln("One")?;
    output.writeln("Two")?;
    output.writeln("Three")?;
    output.clear(Some(1));

    let expected = "One\nTwo\n\u{1b}[2A\u{1b}[0JTwo\nThree\n\u{1b}[2A\u{1b}[0JOne\nTwo\n";

    assert_eq!(expected, stream.contents());
    Ok(())
}

#[rstest]
fn testClearLineAsWideAsTheTerminal(stream: Stream) -> R {
    putenv("COLUMNS", Some("10"));
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.writeln("0123456789")?;
    output.clear(None);

    assert_eq!("0123456789\n\u{1b}[1A\u{1b}[0J", stream.contents());
    Ok(())
}

#[rstest]
fn testClearNumberOfLinesWiderThanTheTerminal(stream: Stream) -> R {
    putenv("COLUMNS", Some("10"));
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.writeln("Foo")?;
    output.writeln("0123456789abcde")?;
    output.clear(Some(1));
    output.clear(None);

    assert_eq!(
        "Foo\n0123456789abcde\n\u{1b}[2A\u{1b}[0J\u{1b}[1A\u{1b}[0J",
        stream.contents()
    );
    Ok(())
}

#[rstest]
fn testClearLineWithWideCharacters(stream: Stream) -> R {
    putenv("COLUMNS", Some("5"));
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.writeln("Foo")?;
    output.writeln("中中中中中")?;
    output.clear(Some(1));
    output.clear(None);

    assert_eq!(
        "Foo\n中中中中中\n\u{1b}[3A\u{1b}[0J\u{1b}[1A\u{1b}[0J",
        stream.contents()
    );
    Ok(())
}

#[rstest]
fn testClearLineWithEscapedTag(stream: Stream) -> R {
    putenv("COLUMNS", Some("10"));
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.writeln(&["", &OutputFormatter::escape("<info>"), "xxxxxxx"].concat())?;
    output.clear(None);
    output.writeln("Foo")?;

    assert_eq!("<info>xxxxxxx\n\u{1b}[2A\u{1b}[0JFoo\n", stream.contents());
    Ok(())
}

#[rstest]
fn testClearLineWithTab(stream: Stream) -> R {
    putenv("COLUMNS", Some("12"));
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.writeln("Foo")?;
    output.writeln("abc\tdefg")?;
    output.clear(None);

    assert_eq!("Foo\nabc\tdefg\n\u{1b}[2A\u{1b}[0J", stream.contents());
    Ok(())
}

#[rstest]
fn testClearWithZeroColumns(stream: Stream) -> R {
    putenv("COLUMNS", Some("0"));
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.writeln("Foo")?;
    output.writeln("0123456789abcde")?;
    output.clear(None);

    assert_eq!(
        "Foo\n0123456789abcde\n\u{1b}[2A\u{1b}[0J",
        stream.contents()
    );
    Ok(())
}

#[rstest]
fn testMaxHeightWithSeveralLinesInOneWrite(stream: Stream) -> R {
    let sections = Sections::default();
    let mut output = stream.section(&sections);
    output.set_max_height(3);

    output.writeln("One")?;
    output.writeln("Two\nThree\nFour\nFive")?;

    assert_eq!(
        "One\n\u{1b}[1A\u{1b}[0JThree\nFour\nFive\n",
        stream.contents()
    );
    Ok(())
}

#[rstest]
fn testSetMaxHeightAfterWriteWithoutNewLine(stream: Stream) -> R {
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.write("One")?;
    output.set_max_height(2);
    output.writeln("Two")?;

    assert_eq!(
        "One\n\u{1b}[1A\u{1b}[0JOne\n\u{1b}[1A\u{1b}[0JOneTwo\n",
        stream.contents()
    );
    Ok(())
}

#[rstest]
fn testWriteWithoutNewLineContinuesLastLine(stream: Stream) -> R {
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.writeln("Foo")?;
    output.write("Bar")?;
    output.write("Baz")?;
    output.writeln("Qux")?;

    assert_eq!("Foo\nBarBazQux\n", output.get_content());
    Ok(())
}

#[rstest]
fn testWriteWithoutNewLineContinuesWrappedLine(stream: Stream) -> R {
    putenv("COLUMNS", Some("10"));
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.write("012345678901234")?;
    output.write("5")?;

    assert_eq!(
        "012345678901234\n\u{1b}[2A\u{1b}[0J0123456789012345\n",
        stream.contents()
    );
    Ok(())
}

#[rstest]
fn testWriteEmptyString(stream: Stream) -> R {
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.write("")?;
    output.overwrite(&["One"])?;

    assert_eq!("One\n", stream.contents());
    Ok(())
}

#[rstest]
fn testClearZeroOrNegativeLinesDoesNothing(stream: Stream) -> R {
    let sections = Sections::default();
    let mut output = stream.section(&sections);

    output.writeln("First")?;
    output.writeln("Second")?;
    output.clear(Some(0));
    output.clear(Some(-2));

    assert_eq!("First\nSecond\n", output.get_content());
    assert_eq!("First\nSecond\n", stream.contents());
    Ok(())
}
