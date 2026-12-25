//! Port of the `ProgressIndicator` tests (`time-sensitive`: the clock is
//! mocked).
//!
//! Upstream: symfony/console Tests/Helper/ProgressIndicatorTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::clock::{self, MockClock};
use php2rs_rustfony_console::exception::ConsoleError;
use php2rs_rustfony_console::formatter::output_formatter::OutputFormatter;
use php2rs_rustfony_console::helper::progress_indicator::ProgressIndicator;
use php2rs_rustfony_console::output::console_section_output::{
    ConsoleSectionOutput, Sections, SharedStream,
};
use php2rs_rustfony_console::output::output::{StreamOutput, VERBOSITY_NORMAL};
use php2rs_rustfony_console::output::shared_output::SharedOutput;
use php2rs_rustfony_console::output::test_output::MemoryStream;
use rstest::rstest;

/// The `time-sensitive` group's `ClockMock::withClockMock(true)`.
fn time_sensitive() -> MockClock {
    clock::mock_at(clock::microtime())
}

/// `getOutputStream($decorated)`: a `StreamOutput` on `php://memory`.
struct Stream(Arc<Mutex<StreamOutput<Vec<u8>>>>);

impl Stream {
    fn new(decorated: bool) -> Self {
        Self(Arc::new(Mutex::new(StreamOutput::new(
            Vec::new(),
            false,
            VERBOSITY_NORMAL,
            Some(decorated),
            None,
        ))))
    }

    fn shared(&self) -> SharedOutput {
        SharedOutput::error_output_of(self.0.clone())
    }

    fn contents(&self) -> String {
        let mut output = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(output.get_stream()).into_owned()
    }
}

/// `generateOutput($expected)`.
fn generate_output(expected: &str) -> String {
    let count = expected.matches('\n').count();
    let up = if count > 0 {
        format!("\x1b[{count}A")
    } else {
        String::new()
    };
    format!("\x0d\x1b[2K{up}{expected}")
}

fn values(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

#[expect(clippy::expect_used, reason = "a failed constructor is a test failure")]
fn indicator(output: &Stream) -> ProgressIndicator {
    ProgressIndicator::new(output.shared(), None, 100, None, None).expect("indicator")
}

#[rstest]
fn testDefaultIndicator() {
    let _clock = time_sensitive();
    let output = Stream::new(true);
    let mut bar = indicator(&output);
    bar.start("Starting...").expect("start");
    clock::usleep(101_000);
    bar.advance().expect("advance");
    clock::usleep(101_000);
    bar.advance().expect("advance");
    clock::usleep(101_000);
    bar.advance().expect("advance");
    clock::usleep(101_000);
    bar.advance().expect("advance");
    clock::usleep(101_000);
    bar.advance().expect("advance");
    clock::usleep(101_000);
    bar.set_message(Some("Advancing...")).expect("set_message");
    bar.advance().expect("advance");
    bar.finish("Done...", None).expect("finish");
    bar.start("Starting Again...").expect("start");
    clock::usleep(101_000);
    bar.advance().expect("advance");
    bar.finish("Done Again...", None).expect("finish");

    assert_eq!(
        [
            generate_output(" - Starting..."),
            generate_output(" \\ Starting..."),
            generate_output(" | Starting..."),
            generate_output(" / Starting..."),
            generate_output(" - Starting..."),
            generate_output(" \\ Starting..."),
            generate_output(" \\ Advancing..."),
            generate_output(" | Advancing..."),
            generate_output(" ✔ Done..."),
            "\n".to_owned(),
            generate_output(" - Starting Again..."),
            generate_output(" \\ Starting Again..."),
            generate_output(" ✔ Done Again..."),
            "\n".to_owned(),
        ]
        .concat(),
        output.contents()
    );
}

#[rstest]
fn testNonDecoratedOutput() {
    let _clock = time_sensitive();
    let output = Stream::new(false);
    let mut bar = indicator(&output);

    bar.start("Starting...").expect("start");
    bar.advance().expect("advance");
    bar.advance().expect("advance");
    bar.set_message(Some("Midway...")).expect("set_message");
    bar.advance().expect("advance");
    bar.advance().expect("advance");
    bar.finish("Done...", None).expect("finish");

    assert_eq!(" Starting...\n Midway...\n Done...\n\n", output.contents());
}

#[rstest]
fn testCustomIndicatorValues() {
    let _clock = time_sensitive();
    let output = Stream::new(true);
    let mut bar = ProgressIndicator::new(
        output.shared(),
        None,
        100,
        Some(values(&["a", "b", "c"])),
        None,
    )
    .expect("indicator");

    bar.start("Starting...").expect("start");
    clock::usleep(101_000);
    bar.advance().expect("advance");
    clock::usleep(101_000);
    bar.advance().expect("advance");
    clock::usleep(101_000);
    bar.advance().expect("advance");

    assert_eq!(
        [
            generate_output(" a Starting..."),
            generate_output(" b Starting..."),
            generate_output(" c Starting..."),
            generate_output(" a Starting..."),
        ]
        .concat(),
        output.contents()
    );
}

#[rstest]
fn testCustomFinishedIndicatorValue() {
    let _clock = time_sensitive();
    let output = Stream::new(true);
    let mut bar = ProgressIndicator::new(
        output.shared(),
        None,
        100,
        Some(values(&["a", "b"])),
        Some("✅"),
    )
    .expect("indicator");

    bar.start("Starting...").expect("start");
    clock::usleep(101_000);
    bar.finish("Done", None).expect("finish");

    assert_eq!(
        format!(
            "{}{}\n",
            generate_output(" a Starting..."),
            generate_output(" ✅ Done")
        ),
        output.contents()
    );
}

#[rstest]
fn testCustomFinishedIndicatorWhenFinishingProcess() {
    let _clock = time_sensitive();
    let output = Stream::new(true);
    let mut bar =
        ProgressIndicator::new(output.shared(), None, 100, Some(values(&["a", "b"])), None)
            .expect("indicator");

    bar.start("Starting...").expect("start");
    bar.finish("Process failed", Some("❌")).expect("finish");

    assert_eq!(
        format!(
            "{}{}\n",
            generate_output(" a Starting..."),
            generate_output(" ❌ Process failed")
        ),
        output.contents()
    );
}

#[rstest]
fn testCannotSetInvalidIndicatorCharacters() {
    let _clock = time_sensitive();
    let output = Stream::new(true);
    let error = ProgressIndicator::new(output.shared(), None, 100, Some(values(&["1"])), None)
        .expect_err("InvalidArgumentException");
    assert!(matches!(error, ConsoleError::InvalidArgument(_)));
    assert_eq!(
        "Must have at least 2 indicator value characters.",
        error.to_string()
    );
}

#[rstest]
fn testCannotStartAlreadyStartedIndicator() {
    let _clock = time_sensitive();
    let output = Stream::new(true);
    let mut bar = indicator(&output);
    bar.start("Starting...").expect("start");

    let error = bar.start("Starting Again.").expect_err("LogicException");
    assert!(matches!(error, ConsoleError::Logic(_)));
    assert_eq!("Progress indicator already started.", error.to_string());
}

#[rstest]
fn testCannotAdvanceUnstartedIndicator() {
    let _clock = time_sensitive();
    let output = Stream::new(true);
    let mut bar = indicator(&output);
    let error = bar.advance().expect_err("LogicException");
    assert!(matches!(error, ConsoleError::Logic(_)));
    assert_eq!(
        "Progress indicator has not yet been started.",
        error.to_string()
    );
}

#[rstest]
fn testCannotFinishUnstartedIndicator() {
    let _clock = time_sensitive();
    let output = Stream::new(true);
    let mut bar = indicator(&output);
    let error = bar.finish("Finished", None).expect_err("LogicException");
    assert!(matches!(error, ConsoleError::Logic(_)));
    assert_eq!(
        "Progress indicator has not yet been started.",
        error.to_string()
    );
}

#[rstest]
#[case::normal("normal")]
#[case::verbose("verbose")]
#[case::very_verbose("very_verbose")]
#[case::debug("debug")]
fn testFormats(#[case] format: &str) {
    let _clock = time_sensitive();
    let output = Stream::new(true);
    let mut bar =
        ProgressIndicator::new(output.shared(), Some(format), 100, None, None).expect("indicator");
    bar.start("Starting...").expect("start");
    bar.advance().expect("advance");

    assert_ne!("", output.contents());
}

/// `new ConsoleSectionOutput($stream, $sections, NORMAL, true, $formatter)`.
fn section(stream: &SharedStream, sections: &Sections) -> SharedOutput {
    SharedOutput::new(Arc::new(Mutex::new(ConsoleSectionOutput::new(
        stream.clone(),
        sections,
        VERBOSITY_NORMAL,
        true,
        OutputFormatter::new(false, vec![]),
    ))))
}

fn dashes() -> Vec<String> {
    values(&["-", "\\", "|", "/"])
}

#[rstest]
fn testWithConsoleSectionOutput() {
    let _clock = time_sensitive();
    let memory = MemoryStream::default();
    let stream: SharedStream = Arc::new(Mutex::new(memory.clone()));
    let sections = Sections::default();
    let output = section(&stream, &sections);

    let mut bar =
        ProgressIndicator::new(output, None, 100, Some(dashes()), None).expect("indicator");
    bar.start("Starting...").expect("start");
    clock::usleep(101_000);
    bar.advance().expect("advance");
    bar.finish("Done...", None).expect("finish");

    let content = String::from_utf8_lossy(&memory.contents()).into_owned();

    // Must not use raw ANSI line-clear sequences — those corrupt ConsoleSectionOutput's internal line tracking
    assert!(!content.contains("\x0d\x1b[2K"));

    // finish() must not add an extra trailing newline — ConsoleSectionOutput::overwrite() already ends with writeln()
    assert!(content.ends_with(" ✔ Done...\n"));
}

#[rstest]
fn testMultipleSectionsWithProgressIndicators() {
    let _clock = time_sensitive();
    let memory = MemoryStream::default();
    let stream: SharedStream = Arc::new(Mutex::new(memory.clone()));
    let sections = Sections::default();
    let section1 = section(&stream, &sections);
    let section2 = section(&stream, &sections);

    let mut bar1 =
        ProgressIndicator::new(section1, None, 100, Some(dashes()), None).expect("indicator");
    let mut bar2 =
        ProgressIndicator::new(section2, None, 100, Some(dashes()), None).expect("indicator");

    bar1.start("Project 1...").expect("start");
    bar2.start("Project 2...").expect("start");
    clock::usleep(101_000);
    bar1.advance().expect("advance");
    bar2.advance().expect("advance");
    bar1.finish("Project 1 Done.", None).expect("finish");
    bar2.finish("Project 2 Done.", None).expect("finish");

    let content = String::from_utf8_lossy(&memory.contents()).into_owned();

    // Must not use raw ANSI line-clear sequences
    assert!(!content.contains("\x0d\x1b[2K"));

    // Both finished messages must appear in the output
    assert!(content.contains("Project 1 Done."));
    assert!(content.contains("Project 2 Done."));
}

#[rstest]
#[case(true)]
#[case(false)]
fn testSetMessageDoesNotDisplayInactiveIndicator(#[case] decorated: bool) {
    let _clock = time_sensitive();
    let output = Stream::new(decorated);
    let mut bar = indicator(&output);
    bar.set_message(Some("Before starting"))
        .expect("setMessage");

    assert_eq!("", output.contents());

    bar.start("Starting...").expect("start");
    bar.set_message(Some("Working...")).expect("setMessage");
    bar.finish("Done...", None).expect("finish");
    bar.set_message(Some("After finishing"))
        .expect("setMessage");

    let expected = if decorated {
        [
            generate_output(" - Starting..."),
            generate_output(" - Working..."),
            generate_output(" ✔ Done..."),
            "\n".to_owned(),
        ]
        .concat()
    } else {
        " Starting...\n Working...\n Done...\n\n".to_owned()
    };
    assert_eq!(expected, output.contents());
}
