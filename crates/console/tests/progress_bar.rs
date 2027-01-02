//! Port of the `ProgressBar` tests (`time-sensitive`: the clock is mocked).
//!
//! Upstream: symfony/console Tests/Helper/ProgressBarTest.php

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::clock::{self, MockClock};
use php2rs_rustfony_console::env::putenv;
use php2rs_rustfony_console::exception::{ConsoleError, Result};
use php2rs_rustfony_console::formatter::output_formatter::OutputFormatter;
use php2rs_rustfony_console::helper::helper::Helper;
use php2rs_rustfony_console::helper::progress_bar::{self, PlaceholderFormatter, ProgressBar};
use php2rs_rustfony_console::output::console_section_output::{
    ConsoleSectionOutput, Sections, SharedStream,
};
use php2rs_rustfony_console::output::output::{
    OUTPUT_NORMAL, OutputInterface, StreamOutput, VERBOSITY_NORMAL, VERBOSITY_QUIET,
};
use php2rs_rustfony_console::output::shared_output::SharedOutput;
use php2rs_rustfony_console::output::test_output::MemoryStream;
use rstest::rstest;

const DEFAULT: f64 = ProgressBar::DEFAULT_MIN_SECONDS_BETWEEN_REDRAWS;

/// `setUp()`: `COLUMNS=120`, and the `time-sensitive` group's
/// `ClockMock::withClockMock(true)`.
fn time_sensitive() -> MockClock {
    putenv("COLUMNS", Some("120"));
    clock::mock_at(clock::microtime())
}

/// `getOutputStream($decorated, $verbosity)`: a `StreamOutput` on
/// `php://memory`.
struct Stream(Arc<Mutex<StreamOutput<Vec<u8>>>>);

impl Stream {
    fn new(decorated: bool, verbosity: i64) -> Self {
        Self(Arc::new(Mutex::new(StreamOutput::new(
            Vec::new(),
            false,
            verbosity,
            Some(decorated),
            None,
        ))))
    }

    fn shared(&self) -> SharedOutput {
        SharedOutput::error_output_of(self.0.clone())
    }

    /// `rewind(); stream_get_contents()`.
    fn contents(&self) -> String {
        let mut output = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(output.get_stream()).into_owned()
    }

    /// `ftruncate($stream, 0); rewind($stream)`.
    fn truncate(&self) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_stream()
            .clear();
    }

    #[expect(clippy::expect_used, reason = "a failed write is a test failure")]
    fn write(&self, message: &str) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .write(message)
            .expect("write");
    }

    #[expect(clippy::expect_used, reason = "a failed write is a test failure")]
    fn writeln(&self, message: &str) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .writeln(message)
            .expect("writeln");
    }
}

fn get_output_stream() -> Stream {
    Stream::new(true, VERBOSITY_NORMAL)
}

/// A decorated `StreamOutput`'s stream, shared by the sections on it.
struct SectionStream {
    memory: MemoryStream,
    shared: SharedStream,
    sections: Sections,
}

impl SectionStream {
    fn new() -> Self {
        let memory = MemoryStream::default();
        let shared: SharedStream = Arc::new(Mutex::new(memory.clone()));
        Self {
            memory,
            shared,
            sections: Sections::default(),
        }
    }

    /// `new ConsoleSectionOutput($stream->getStream(), $sections,
    /// $stream->getVerbosity(), $stream->isDecorated(), new OutputFormatter())`.
    fn section(&self) -> SharedOutput {
        SharedOutput::new(Arc::new(Mutex::new(ConsoleSectionOutput::new(
            self.shared.clone(),
            &self.sections,
            VERBOSITY_NORMAL,
            true,
            OutputFormatter::new(false, vec![]),
        ))))
    }

    fn contents(&self) -> String {
        String::from_utf8_lossy(&self.memory.contents()).into_owned()
    }
}

/// `generateOutput($expected)`.
fn generate_output(expected: &str) -> String {
    let count = expected.matches('\n').count();
    format!(
        "{}\x1b[1G\x1b[2K{expected}",
        "\x1b[1G\x1b[2K\x1b[1A".repeat(count)
    )
}

/// `osc($state, $percent)`.
fn osc(state: i64, percent: i64) -> String {
    format!("\x1b]9;4;{state};{percent}\x1b\\")
}

fn bar(output: &Stream, max: i64) -> ProgressBar {
    ProgressBar::new(output.shared(), max, 0.0)
}

const FRUITCAKE: &str = "Fruitcake marzipan toffee. Cupcake gummi bears tart dessert ice cream chupa chups cupcake chocolate bar sesame snaps. Croissant halvah cookie jujubes powder macaroon. Fruitcake bear claw bonbon jelly beans oat cake pie muffin Fruitcake marzipan toffee.";

#[rstest]
fn testMultipleStart() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.start(None, 0).expect("start");
    bar.advance(1).expect("advance");
    bar.start(None, 0).expect("start");

    assert_eq!(
        format!(
            "    0 [>---------------------------]{}{}{}",
            osc(3, 0),
            generate_output("    1 [->--------------------------]"),
            generate_output("    0 [>---------------------------]")
        ),
        output.contents()
    );
}

#[rstest]
fn testAdvance() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.start(None, 0).expect("start");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            "    0 [>---------------------------]{}{}",
            osc(3, 0),
            generate_output("    1 [->--------------------------]")
        ),
        output.contents()
    );
}

#[rstest]
fn testResumeNoMax() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.start(None, 15).expect("start");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            "   15 [--------------->------------]{}{}",
            osc(3, 0),
            generate_output("   16 [---------------->-----------]")
        ),
        output.contents()
    );
}

#[rstest]
fn testResumeWithMax() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 5000);
    bar.start(None, 1000).expect("start");

    assert_eq!(
        format!(
            " 1000/5000 [=====>----------------------]  20%{}",
            osc(1, 20)
        ),
        output.contents()
    );
}

#[rstest]
fn testRegularTimeEstimation() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 1_200);
    bar.start(None, 0).expect("start");

    bar.advance(1).expect("advance");
    bar.advance(1).expect("advance");

    clock::sleep(1);

    assert_eq!(600.0, bar.get_estimated());
}

#[rstest]
fn testRegularTimeRemainingWithDifferentStartAtAndCustomDisplay() {
    let _clock = time_sensitive();
    // expectNotToPerformAssertions(): it must not fail.
    ProgressBar::set_format_definition(
        "custom",
        " %current%/%max% [%bar%] %percent:3s%% %remaining% %estimated%",
    );
    let output = get_output_stream();
    let mut bar = bar(&output, 1_200);
    bar.set_format("custom");
    bar.start(Some(1_200), 600).expect("start");
}

#[rstest]
fn testResumedTimeEstimation() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 1_200);
    bar.start(None, 599).expect("start");
    bar.advance(1).expect("advance");

    clock::sleep(1);

    assert_eq!(1_200.0, bar.get_estimated());

    assert_eq!(600.0, bar.get_remaining());
}

#[rstest]
fn testAdvanceWithStep() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.start(None, 0).expect("start");
    bar.advance(5).expect("advance");

    assert_eq!(
        format!(
            "    0 [>---------------------------]{}{}",
            osc(3, 0),
            generate_output("    5 [----->----------------------]")
        ),
        output.contents()
    );
}

#[rstest]
fn testAdvanceMultipleTimes() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.start(None, 0).expect("start");
    bar.advance(3).expect("advance");
    bar.advance(2).expect("advance");

    assert_eq!(
        format!(
            "    0 [>---------------------------]{}{}{}",
            osc(3, 0),
            generate_output("    3 [--->------------------------]"),
            generate_output("    5 [----->----------------------]")
        ),
        output.contents()
    );
}

#[rstest]
fn testAdvanceOverMax() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 10);
    bar.set_progress(9).expect("set_progress");
    bar.advance(1).expect("advance");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            "  9/10 [=========================>--]  90%{}{}{}{}",
            osc(1, 90),
            generate_output(" 10/10 [============================] 100%"),
            osc(1, 100),
            generate_output(" 11/11 [============================] 100%")
        ),
        output.contents()
    );
}

#[rstest]
fn testRegress() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.start(None, 0).expect("start");
    bar.advance(1).expect("advance");
    bar.advance(1).expect("advance");
    bar.advance(-1).expect("advance");

    assert_eq!(
        format!(
            "    0 [>---------------------------]{}{}{}{}",
            osc(3, 0),
            generate_output("    1 [->--------------------------]"),
            generate_output("    2 [-->-------------------------]"),
            generate_output("    1 [->--------------------------]")
        ),
        output.contents()
    );
}

#[rstest]
fn testRegressWithStep() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.start(None, 0).expect("start");
    bar.advance(4).expect("advance");
    bar.advance(4).expect("advance");
    bar.advance(-2).expect("advance");

    assert_eq!(
        format!(
            "    0 [>---------------------------]{}{}{}{}",
            osc(3, 0),
            generate_output("    4 [---->-----------------------]"),
            generate_output("    8 [-------->-------------------]"),
            generate_output("    6 [------>---------------------]")
        ),
        output.contents()
    );
}

#[rstest]
fn testRegressMultipleTimes() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.start(None, 0).expect("start");
    bar.advance(3).expect("advance");
    bar.advance(3).expect("advance");
    bar.advance(-1).expect("advance");
    bar.advance(-2).expect("advance");

    assert_eq!(
        format!(
            "    0 [>---------------------------]{}{}{}{}{}",
            osc(3, 0),
            generate_output("    3 [--->------------------------]"),
            generate_output("    6 [------>---------------------]"),
            generate_output("    5 [----->----------------------]"),
            generate_output("    3 [--->------------------------]")
        ),
        output.contents()
    );
}

#[rstest]
fn testRegressBelowMin() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 10);
    bar.set_progress(1).expect("set_progress");
    bar.advance(-1).expect("advance");
    bar.advance(-1).expect("advance");

    assert_eq!(
        format!(
            "  1/10 [==>-------------------------]  10%{}{}{}",
            osc(1, 10),
            generate_output("  0/10 [>---------------------------]   0%"),
            osc(1, 0)
        ),
        output.contents()
    );
}

#[rstest]
fn testFormat() {
    let _clock = time_sensitive();
    let expected = format!(
        "  0/10 [>---------------------------]   0%{}{}{}{}",
        osc(1, 0),
        generate_output(" 10/10 [============================] 100%"),
        osc(1, 100),
        osc(0, 0)
    );

    // max in construct, no format
    let output = get_output_stream();
    let mut bar = bar(&output, 10);
    bar.start(None, 0).expect("start");
    bar.advance(10).expect("advance");
    bar.finish().expect("finish");

    assert_eq!(expected, output.contents());

    // max in start, no format
    let output = get_output_stream();
    let mut bar = self::bar(&output, 0);
    bar.start(Some(10), 0).expect("start");
    bar.advance(10).expect("advance");
    bar.finish().expect("finish");

    assert_eq!(expected, output.contents());

    // max in construct, explicit format before
    let output = get_output_stream();
    let mut bar = self::bar(&output, 10);
    bar.set_format(progress_bar::FORMAT_NORMAL);
    bar.start(None, 0).expect("start");
    bar.advance(10).expect("advance");
    bar.finish().expect("finish");

    assert_eq!(expected, output.contents());

    // max in start, explicit format before
    let output = get_output_stream();
    let mut bar = self::bar(&output, 0);
    bar.set_format(progress_bar::FORMAT_NORMAL);
    bar.start(Some(10), 0).expect("start");
    bar.advance(10).expect("advance");
    bar.finish().expect("finish");

    assert_eq!(expected, output.contents());
}

#[rstest]
fn testCustomizations() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 10);
    bar.set_bar_width(10);
    bar.set_bar_character("_");
    bar.set_empty_bar_character(" ");
    bar.set_progress_character("/");
    bar.set_format(" %current%/%max% [%bar%] %percent:3s%%");
    bar.start(None, 0).expect("start");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            "  0/10 [/         ]   0%{}{}{}",
            osc(1, 0),
            generate_output("  1/10 [_/        ]  10%"),
            osc(1, 10)
        ),
        output.contents()
    );
}

#[rstest]
fn testDisplayWithoutStart() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 50);
    bar.display().expect("display");

    assert_eq!(
        format!("  0/50 [>---------------------------]   0%{}", osc(1, 0)),
        output.contents()
    );
}

#[rstest]
fn testDisplayWithQuietVerbosity() {
    let _clock = time_sensitive();
    let output = Stream::new(true, VERBOSITY_QUIET);
    let mut bar = bar(&output, 50);
    bar.display().expect("display");

    assert_eq!("", output.contents());
}

#[rstest]
fn testFinishWithoutStart() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 50);
    bar.finish().expect("finish");

    assert_eq!(
        format!(
            " 50/50 [============================] 100%{}{}",
            osc(1, 100),
            osc(0, 0)
        ),
        output.contents()
    );
}

#[rstest]
fn testPercent() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 50);
    bar.start(None, 0).expect("start");
    bar.display().expect("display");
    bar.advance(1).expect("advance");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            "  0/50 [>---------------------------]   0%{}{}{}{}{}",
            osc(1, 0),
            generate_output("  1/50 [>---------------------------]   2%"),
            osc(1, 2),
            generate_output("  2/50 [=>--------------------------]   4%"),
            osc(1, 4)
        ),
        output.contents()
    );
}

#[rstest]
fn testOverwriteWithShorterLine() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 50);
    bar.set_format(" %current%/%max% [%bar%] %percent:3s%%");
    bar.start(None, 0).expect("start");
    bar.display().expect("display");
    bar.advance(1).expect("advance");

    // set shorter format
    bar.set_format(" %current%/%max% [%bar%]");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            "  0/50 [>---------------------------]   0%{}{}{}{}{}",
            osc(1, 0),
            generate_output("  1/50 [>---------------------------]   2%"),
            osc(1, 2),
            generate_output("  2/50 [=>--------------------------]"),
            osc(1, 4)
        ),
        output.contents()
    );
}

#[rstest]
fn testOverwriteWithSectionOutput() {
    let _clock = time_sensitive();
    let stream = SectionStream::new();
    let output = stream.section();

    let mut bar = ProgressBar::new(output, 50, 0.0);
    bar.start(None, 0).expect("start");
    bar.display().expect("display");
    bar.advance(1).expect("advance");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            "  0/50 [>---------------------------]   0%\n{}\x1b[1A\x1b[0J  1/50 [>---------------------------]   2%\n{}\x1b[1A\x1b[0J  2/50 [=>--------------------------]   4%\n{}",
            osc(1, 0),
            osc(1, 2),
            osc(1, 4)
        ),
        stream.contents()
    );
}

#[rstest]
fn testOverwriteWithSectionOutputAndEol() {
    let _clock = time_sensitive();
    let stream = SectionStream::new();
    let output = stream.section();

    let mut bar = ProgressBar::new(output, 50, 0.0);
    bar.set_format("[%bar%] %percent:3s%%\n%message%\n");
    bar.set_message("", "message");
    bar.start(None, 0).expect("start");
    bar.display().expect("display");
    bar.set_message("Doing something...", "message");
    bar.advance(1).expect("advance");
    bar.set_message("Doing something foo...", "message");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            "[>---------------------------]   0%\n\n{}\x1b[2A\x1b[0J[>---------------------------]   2%\nDoing something...\n{}\x1b[2A\x1b[0J[=>--------------------------]   4%\nDoing something foo...\n{}",
            osc(1, 0),
            osc(1, 2),
            osc(1, 4)
        ),
        stream.contents()
    );
}

#[rstest]
fn testOverwriteWithSectionOutputAndEolWithEmptyMessage() {
    let _clock = time_sensitive();
    let stream = SectionStream::new();
    let output = stream.section();

    let mut bar = ProgressBar::new(output, 50, 0.0);
    bar.set_format("[%bar%] %percent:3s%%\n%message%");
    bar.set_message("Start", "message");
    bar.start(None, 0).expect("start");
    bar.display().expect("display");
    bar.set_message("", "message");
    bar.advance(1).expect("advance");
    bar.set_message("Doing something...", "message");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            "[>---------------------------]   0%\nStart\n{}\x1b[2A\x1b[0J[>---------------------------]   2%\n{}\x1b[1A\x1b[0J[=>--------------------------]   4%\nDoing something...\n{}",
            osc(1, 0),
            osc(1, 2),
            osc(1, 4)
        ),
        stream.contents()
    );
}

#[rstest]
fn testOverwriteWithSectionOutputAndEolWithEmptyMessageComment() {
    let _clock = time_sensitive();
    let stream = SectionStream::new();
    let output = stream.section();

    let mut bar = ProgressBar::new(output, 50, 0.0);
    bar.set_format("[%bar%] %percent:3s%%\n<comment>%message%</comment>");
    bar.set_message("Start", "message");
    bar.start(None, 0).expect("start");
    bar.display().expect("display");
    bar.set_message("", "message");
    bar.advance(1).expect("advance");
    bar.set_message("Doing something...", "message");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            "[>---------------------------]   0%\n\x1b[33mStart\x1b[39m\n{}\x1b[2A\x1b[0J[>---------------------------]   2%\n{}\x1b[1A\x1b[0J[=>--------------------------]   4%\n\x1b[33mDoing something...\x1b[39m\n{}",
            osc(1, 0),
            osc(1, 2),
            osc(1, 4)
        ),
        stream.contents()
    );
}

#[rstest]
fn testOverwriteWithAnsiSectionOutput() {
    let _clock = time_sensitive();
    // output has 43 visible characters plus 2 invisible ANSI characters
    putenv("COLUMNS", Some("43"));
    let stream = SectionStream::new();
    let output = stream.section();

    let mut bar = ProgressBar::new(output, 50, 0.0);
    bar.set_format(" \x1b[44;37m%current%/%max%\x1b[0m [%bar%] %percent:3s%%");
    bar.start(None, 0).expect("start");
    bar.display().expect("display");
    bar.advance(1).expect("advance");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            " \x1b[44;37m 0/50\x1b[0m [>---------------------------]   0%\n{}\x1b[1A\x1b[0J \x1b[44;37m 1/50\x1b[0m [>---------------------------]   2%\n{}\x1b[1A\x1b[0J \x1b[44;37m 2/50\x1b[0m [=>--------------------------]   4%\n{}",
            osc(1, 0),
            osc(1, 2),
            osc(1, 4)
        ),
        stream.contents()
    );
    putenv("COLUMNS", Some("120"));
}

#[rstest]
fn testOverwriteMultipleProgressBarsWithSectionOutputs() {
    let _clock = time_sensitive();
    let stream = SectionStream::new();
    let output1 = stream.section();
    let output2 = stream.section();

    let mut progress = ProgressBar::new(output1, 50, 0.0);
    let mut progress2 = ProgressBar::new(output2, 50, 0.0);

    progress.start(None, 0).expect("start");
    progress2.start(None, 0).expect("start");

    progress2.advance(1).expect("advance");
    progress.advance(1).expect("advance");

    assert_eq!(
        format!(
            "  0/50 [>---------------------------]   0%\n{}  0/50 [>---------------------------]   0%\n{}\x1b[1A\x1b[0J  1/50 [>---------------------------]   2%\n\x1b[2A\x1b[0J  1/50 [>---------------------------]   2%\n\x1b[1A\x1b[0J  1/50 [>---------------------------]   2%\n  1/50 [>---------------------------]   2%\n{}",
            osc(1, 0),
            osc(3, 0),
            osc(3, 0)
        ),
        stream.contents()
    );
}

const JABBER_1: &str = "Twas brillig, and the slithy toves. Did gyre and gimble in the wabe: All mimsy were the borogoves, And the mome raths outgrabe.\nBeware the Jabberwock, my son! The jaws that bite, the claws that catch! Beware the Jubjub bird, and shun The frumious Bandersnatch!";
const JABBER_2: &str = "He took his vorpal sword in hand; Long time the manxome foe he sought— So rested he by the Tumtum tree And stood awhile in thought.\nAnd, as in uffish thought he stood, The Jabberwock, with eyes of flame, Came whiffling through the tulgey wood, And burbled as it came!";

#[rstest]
fn testOverwritWithNewlinesInMessage() {
    let _clock = time_sensitive();
    ProgressBar::set_format_definition(
        "test",
        &format!("%current%/%max% [%bar%] %percent:3s%% %message% {FRUITCAKE}"),
    );

    let output = get_output_stream();
    let mut bar = bar(&output, 50);
    bar.set_format("test");
    bar.start(None, 0).expect("start");
    bar.display().expect("display");
    bar.set_message(JABBER_1, "message");
    bar.advance(1).expect("advance");
    bar.set_message(JABBER_2, "message");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            " 0/50 [>]   0% %message% {FRUITCAKE}{}\x1b[1G\x1b[2K 1/50 [>]   2% {JABBER_1} {FRUITCAKE}{}\x1b[1G\x1b[2K\x1b[1A\x1b[1G\x1b[2K 2/50 [>]   4% {JABBER_2} {FRUITCAKE}{}",
            osc(1, 0),
            osc(1, 2),
            osc(1, 4)
        ),
        output.contents()
    );
}

#[rstest]
fn testOverwriteWithSectionOutputWithNewlinesInMessage() {
    let _clock = time_sensitive();
    let stream = SectionStream::new();
    let output = stream.section();

    ProgressBar::set_format_definition(
        "test",
        &format!("%current%/%max% [%bar%] %percent:3s%% %message% {FRUITCAKE}"),
    );

    let mut bar = ProgressBar::new(output, 50, 0.0);
    bar.set_format("test");
    bar.start(None, 0).expect("start");
    bar.display().expect("display");
    bar.set_message(JABBER_1, "message");
    bar.advance(1).expect("advance");
    bar.set_message(JABBER_2, "message");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            " 0/50 [>]   0% %message% {FRUITCAKE}\n{}\x1b[3A\x1b[0J 1/50 [>]   2% {JABBER_1} {FRUITCAKE}\n{}\x1b[6A\x1b[0J 2/50 [>]   4% {JABBER_2} {FRUITCAKE}\n{}",
            osc(1, 0),
            osc(1, 2),
            osc(1, 4)
        ),
        stream.contents()
    );
}

#[rstest]
fn testMultipleSectionsWithCustomFormat() {
    let _clock = time_sensitive();
    let stream = SectionStream::new();
    let output1 = stream.section();
    let output2 = stream.section();

    ProgressBar::set_format_definition(
        "test",
        &format!("%current%/%max% [%bar%] %percent:3s%% {FRUITCAKE}"),
    );

    let mut progress = ProgressBar::new(output1, 50, 0.0);
    let mut progress2 = ProgressBar::new(output2, 50, 0.0);
    progress2.set_format("test");

    progress.start(None, 0).expect("start");
    progress2.start(None, 0).expect("start");

    progress.advance(1).expect("advance");
    progress2.advance(1).expect("advance");

    assert_eq!(
        format!(
            "  0/50 [>---------------------------]   0%\n{} 0/50 [>]   0% {FRUITCAKE}\n{}\x1b[4A\x1b[0J 0/50 [>]   0% {FRUITCAKE}\n\x1b[3A\x1b[0J  1/50 [>---------------------------]   2%\n 0/50 [>]   0% {FRUITCAKE}\n{}\x1b[3A\x1b[0J 1/50 [>]   2% {FRUITCAKE}\n",
            osc(1, 0),
            osc(3, 0),
            osc(3, 0)
        ),
        stream.contents()
    );
}

#[rstest]
fn testStartWithMax() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.set_format("%current%/%max% [%bar%]");
    bar.start(Some(50), 0).expect("start");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            " 0/50 [>---------------------------]{}{}{}",
            osc(1, 0),
            generate_output(" 1/50 [>---------------------------]"),
            osc(1, 2)
        ),
        output.contents()
    );
}

#[rstest]
fn testSetCurrentProgress() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 50);
    bar.start(None, 0).expect("start");
    bar.display().expect("display");
    bar.advance(1).expect("advance");
    bar.set_progress(15).expect("set_progress");
    bar.set_progress(25).expect("set_progress");

    assert_eq!(
        format!(
            "  0/50 [>---------------------------]   0%{}{}{}{}{}{}{}",
            osc(1, 0),
            generate_output("  1/50 [>---------------------------]   2%"),
            osc(1, 2),
            generate_output(" 15/50 [========>-------------------]  30%"),
            osc(1, 30),
            generate_output(" 25/50 [==============>-------------]  50%"),
            osc(1, 50)
        ),
        output.contents()
    );
}

#[rstest]
fn testSetCurrentBeforeStarting() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.set_progress(15).expect("set_progress");
    // assertNotNull(): the start time is always set.
    assert!(bar.get_start_time() > 0);
}

#[rstest]
fn testRedrawFrequency() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 6);
    bar.set_redraw_frequency(Some(2));
    bar.start(None, 0).expect("start");
    bar.set_progress(1).expect("set_progress");
    bar.advance(2).expect("advance");
    bar.advance(2).expect("advance");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            " 0/6 [>---------------------------]   0%{}{}{}{}{}{}{}",
            osc(1, 0),
            generate_output(" 3/6 [==============>-------------]  50%"),
            osc(1, 50),
            generate_output(" 5/6 [=======================>----]  83%"),
            osc(1, 83),
            generate_output(" 6/6 [============================] 100%"),
            osc(1, 100)
        ),
        output.contents()
    );
}

#[rstest]
fn testRedrawFrequencyIsAtLeastOneIfZeroGiven() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.set_redraw_frequency(Some(0));
    bar.start(None, 0).expect("start");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            "    0 [>---------------------------]{}{}",
            osc(3, 0),
            generate_output("    1 [->--------------------------]")
        ),
        output.contents()
    );
}

#[rstest]
fn testRedrawFrequencyIsAtLeastOneIfSmallerOneGiven() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.set_redraw_frequency(Some(0));
    bar.start(None, 0).expect("start");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            "    0 [>---------------------------]{}{}",
            osc(3, 0),
            generate_output("    1 [->--------------------------]")
        ),
        output.contents()
    );
}

#[rstest]
fn testMultiByteSupport() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.start(None, 0).expect("start");
    bar.set_bar_character("■");
    bar.advance(3).expect("advance");

    assert_eq!(
        format!(
            "    0 [>---------------------------]{}{}",
            osc(3, 0),
            generate_output("    3 [■■■>------------------------]")
        ),
        output.contents()
    );
}

#[rstest]
fn testClear() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 50);
    bar.start(None, 0).expect("start");
    bar.set_progress(25).expect("set_progress");
    bar.clear().expect("clear");

    assert_eq!(
        format!(
            "  0/50 [>---------------------------]   0%{}{}{}{}{}",
            osc(1, 0),
            generate_output(" 25/50 [==============>-------------]  50%"),
            osc(1, 50),
            generate_output(""),
            osc(0, 0)
        ),
        output.contents()
    );
}

#[rstest]
fn testPercentNotHundredBeforeComplete() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 200);
    bar.start(None, 0).expect("start");
    bar.display().expect("display");
    bar.advance(199).expect("advance");
    bar.advance(1).expect("advance");

    assert_eq!(
        format!(
            "   0/200 [>---------------------------]   0%{}{}{}{}{}",
            osc(1, 0),
            generate_output(" 199/200 [===========================>]  99%"),
            osc(1, 99),
            generate_output(" 200/200 [============================] 100%"),
            osc(1, 100)
        ),
        output.contents()
    );
}

#[rstest]
fn testNonDecoratedOutput() {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 200);
    bar.start(None, 0).expect("start");

    for _ in 0..200 {
        bar.advance(1).expect("advance");
    }

    bar.finish().expect("finish");

    assert_eq!(
        concat!(
            "   0/200 [>---------------------------]   0%\n",
            "  20/200 [==>-------------------------]  10%\n",
            "  40/200 [=====>----------------------]  20%\n",
            "  60/200 [========>-------------------]  30%\n",
            "  80/200 [===========>----------------]  40%\n",
            " 100/200 [==============>-------------]  50%\n",
            " 120/200 [================>-----------]  60%\n",
            " 140/200 [===================>--------]  70%\n",
            " 160/200 [======================>-----]  80%\n",
            " 180/200 [=========================>--]  90%\n",
            " 200/200 [============================] 100%"
        ),
        output.contents()
    );
}

#[rstest]
fn testNonDecoratedOutputWithClear() {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 50);
    bar.start(None, 0).expect("start");
    bar.set_progress(25).expect("set_progress");
    bar.clear().expect("clear");
    bar.set_progress(50).expect("set_progress");
    bar.finish().expect("finish");

    assert_eq!(
        concat!(
            "  0/50 [>---------------------------]   0%\n",
            " 25/50 [==============>-------------]  50%\n",
            " 50/50 [============================] 100%"
        ),
        output.contents()
    );
}

#[rstest]
fn testNonDecoratedOutputWithoutMax() {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 0);
    bar.start(None, 0).expect("start");
    bar.advance(1).expect("advance");

    assert_eq!(
        concat!(
            "    0 [>---------------------------]\n",
            "    1 [->--------------------------]"
        ),
        output.contents()
    );
}

#[rstest]
fn testParallelBars() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar1 = bar(&output, 2);
    let mut bar2 = bar(&output, 3);
    bar2.set_progress_character("#");
    let mut bar3 = bar(&output, 0);

    bar1.start(None, 0).expect("start");
    output.write("\n");
    bar2.start(None, 0).expect("start");
    output.write("\n");
    bar3.start(None, 0).expect("start");

    for i in 1..=3 {
        // up two lines
        output.write("\x1b[2A");
        if i <= 2 {
            bar1.advance(1).expect("advance");
        }
        output.write("\n");
        bar2.advance(1).expect("advance");
        output.write("\n");
        bar3.advance(1).expect("advance");
    }
    output.write("\x1b[2A");
    output.write("\n");
    output.write("\n");
    bar3.finish().expect("finish");

    let expected = [
        format!(" 0/2 [>---------------------------]   0%{}\n", osc(1, 0)),
        format!(" 0/3 [#---------------------------]   0%{}\n", osc(3, 0)),
        format!(
            "{}{}",
            "    0 [>---------------------------]".trim_end(),
            osc(3, 0)
        ),
        "\x1b[2A".to_owned(),
        format!(
            "{}{}\n",
            generate_output(" 1/2 [==============>-------------]  50%"),
            osc(3, 0)
        ),
        format!(
            "{}\n",
            generate_output(" 1/3 [=========#------------------]  33%")
        ),
        generate_output("    1 [->--------------------------]")
            .trim_end()
            .to_owned(),
        "\x1b[2A".to_owned(),
        format!(
            "{}\n",
            generate_output(" 2/2 [============================] 100%")
        ),
        format!(
            "{}\n",
            generate_output(" 2/3 [==================#---------]  66%")
        ),
        generate_output("    2 [-->-------------------------]")
            .trim_end()
            .to_owned(),
        "\x1b[2A".to_owned(),
        "\n".to_owned(),
        format!(
            "{}\n",
            generate_output(" 3/3 [============================] 100%")
        ),
        generate_output("    3 [--->------------------------]")
            .trim_end()
            .to_owned(),
        "\x1b[2A".to_owned(),
        "\n".to_owned(),
        "\n".to_owned(),
        generate_output("    3 [============================]")
            .trim_end()
            .to_owned(),
    ]
    .concat();
    assert_eq!(expected, output.contents());
}

#[rstest]
fn testWithoutMax() {
    let _clock = time_sensitive();
    let output = get_output_stream();

    let mut bar = bar(&output, 0);
    bar.start(None, 0).expect("start");
    bar.advance(1).expect("advance");
    bar.advance(1).expect("advance");
    bar.advance(1).expect("advance");
    bar.finish().expect("finish");

    assert_eq!(
        [
            "    0 [>---------------------------]".trim_end().to_owned(),
            osc(3, 0),
            generate_output("    1 [->--------------------------]")
                .trim_end()
                .to_owned(),
            generate_output("    2 [-->-------------------------]")
                .trim_end()
                .to_owned(),
            generate_output("    3 [--->------------------------]")
                .trim_end()
                .to_owned(),
            generate_output("    3 [============================]")
                .trim_end()
                .to_owned(),
            osc(1, 100),
            osc(0, 0),
        ]
        .concat(),
        output.contents()
    );
}

#[rstest]
fn testSettingMaxStepsDuringProgressing() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.start(None, 0).expect("start");
    bar.set_progress(2).expect("set_progress");
    bar.set_max_steps(Some(10));
    bar.set_progress(5).expect("set_progress");
    bar.set_max_steps(Some(100));
    bar.set_progress(10).expect("set_progress");
    bar.finish().expect("finish");

    assert_eq!(
        [
            "    0 [>---------------------------]".trim_end().to_owned(),
            osc(3, 0),
            generate_output("    2 [-->-------------------------]")
                .trim_end()
                .to_owned(),
            generate_output("  5/10 [==============>-------------]  50%")
                .trim_end()
                .to_owned(),
            osc(1, 50),
            generate_output("  10/100 [==>-------------------------]  10%")
                .trim_end()
                .to_owned(),
            osc(1, 10),
            generate_output(" 100/100 [============================] 100%")
                .trim_end()
                .to_owned(),
            osc(1, 100),
            osc(0, 0),
        ]
        .concat(),
        output.contents()
    );
}

#[rstest]
fn testWithSmallScreen() {
    let _clock = time_sensitive();
    let output = get_output_stream();

    let mut bar = bar(&output, 0);
    putenv("COLUMNS", Some("12"));
    bar.start(None, 0).expect("start");
    bar.advance(1).expect("advance");
    putenv("COLUMNS", Some("120"));

    assert_eq!(
        format!(
            "    0 [>---]{}{}",
            osc(3, 0),
            generate_output("    1 [->--]")
        ),
        output.contents()
    );
}

/// `static fn (ProgressBar $bar) => $bar->getMaxSteps() - $bar->getProgress()`.
fn remaining_steps() -> PlaceholderFormatter {
    Arc::new(|bar: &ProgressBar, _: &mut dyn OutputInterface| {
        Ok((bar.get_max_steps() - bar.get_progress()).to_string())
    })
}

#[rstest]
fn testAddingPlaceholderFormatter() {
    let _clock = time_sensitive();
    ProgressBar::set_placeholder_formatter_definition("remaining_steps", remaining_steps());
    let output = get_output_stream();
    let mut bar = bar(&output, 3);
    bar.set_format(" %remaining_steps% [%bar%]");

    bar.start(None, 0).expect("start");
    bar.advance(1).expect("advance");
    bar.finish().expect("finish");

    assert_eq!(
        format!(
            " 3 [>---------------------------]{}{}{}{}{}{}",
            osc(1, 0),
            generate_output(" 2 [=========>------------------]"),
            osc(1, 33),
            generate_output(" 0 [============================]"),
            osc(1, 100),
            osc(0, 0)
        ),
        output.contents()
    );
}

#[rstest]
fn testAddingInstancePlaceholderFormatter() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 3);
    bar.set_format(" %countdown% [%bar%]");
    let function = remaining_steps();
    bar.set_placeholder_formatter("countdown", function.clone());

    assert!(Arc::ptr_eq(
        &function,
        &bar.get_placeholder_formatter("countdown")
            .expect("formatter")
    ));

    bar.start(None, 0).expect("start");
    bar.advance(1).expect("advance");
    bar.finish().expect("finish");

    assert_eq!(
        format!(
            " 3 [>---------------------------]{}{}{}{}{}{}",
            osc(1, 0),
            generate_output(" 2 [=========>------------------]"),
            osc(1, 33),
            generate_output(" 0 [============================]"),
            osc(1, 100),
            osc(0, 0)
        ),
        output.contents()
    );
}

#[rstest]
fn testMultilineFormat() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 3);
    bar.set_format("%bar%\nfoobar");

    bar.start(None, 0).expect("start");
    bar.advance(1).expect("advance");
    bar.clear().expect("clear");
    bar.finish().expect("finish");

    assert_eq!(
        format!(
            ">---------------------------\nfoobar{}{}{}\x1b[1G\x1b[2K\x1b[1A{}{}{}\nfoobar{}{}",
            osc(1, 0),
            generate_output("=========>------------------\nfoobar"),
            osc(1, 33),
            generate_output(""),
            osc(0, 0),
            generate_output("============================"),
            osc(1, 100),
            osc(0, 0)
        ),
        output.contents()
    );
}

#[rstest]
fn testAnsiColorsAndEmojis() {
    let _clock = time_sensitive();
    putenv("COLUMNS", Some("156"));

    let output = get_output_stream();
    let mut bar = bar(&output, 15);
    // static $i = 0;
    let i = AtomicI64::new(0);
    ProgressBar::set_placeholder_formatter_definition(
        "memory",
        Arc::new(move |_: &ProgressBar, _: &mut dyn OutputInterface| {
            let current = i.fetch_add(1, Ordering::Relaxed);
            let mem = 100_000 * current;
            let colors = if current != 0 { "41;37" } else { "44;37" };

            Ok(format!(
                "\x1b[{colors}m {} \x1b[0m",
                Helper::format_memory(mem)
            ))
        }),
    );
    bar.set_format(
        " \x1b[44;37m %title:-37s% \x1b[0m\n %current%/%max% %bar% %percent:3s%%\n 🏁  %remaining:-10s% %memory:37s%",
    );
    let done = "\x1b[32m●\x1b[0m";
    let empty = "\x1b[31m●\x1b[0m";
    let progress = "\x1b[32m➤ \x1b[0m";
    bar.set_bar_character(done);
    bar.set_empty_bar_character(empty);
    bar.set_progress_character(progress);

    bar.set_message("Starting the demo... fingers crossed", "title");
    bar.start(None, 0).expect("start");

    assert_eq!(
        format!(
            " \x1b[44;37m Starting the demo... fingers crossed  \x1b[0m\n  0/15 {progress}{}   0%\n \u{1f3c1}  < 1 ms                         \x1b[44;37m 0 B \x1b[0m{}",
            empty.repeat(26),
            osc(1, 0)
        ),
        output.contents()
    );
    output.truncate();

    bar.set_message("Looks good to me...", "title");
    bar.advance(4).expect("advance");

    assert_eq!(
        format!(
            "{}{}",
            generate_output(&format!(
                " \x1b[44;37m Looks good to me...                   \x1b[0m\n  4/15 {}{progress}{}  26%\n \u{1f3c1}  < 1 ms                      \x1b[41;37m 97 KiB \x1b[0m",
                done.repeat(7),
                empty.repeat(19)
            )),
            osc(1, 26)
        ),
        output.contents()
    );
    output.truncate();

    bar.set_message("Thanks, bye", "title");
    bar.finish().expect("finish");

    assert_eq!(
        format!(
            "{}{}{}",
            generate_output(&format!(
                " \x1b[44;37m Thanks, bye                           \x1b[0m\n 15/15 {} 100%\n \u{1f3c1}  < 1 ms                     \x1b[41;37m 195 KiB \x1b[0m",
                done.repeat(28)
            )),
            osc(1, 100),
            osc(0, 0)
        ),
        output.contents()
    );
    putenv("COLUMNS", Some("120"));
}

#[rstest]
fn testSetFormat() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.set_format(progress_bar::FORMAT_NORMAL);
    bar.start(None, 0).expect("start");
    assert_eq!(
        format!("    0 [>---------------------------]{}", osc(3, 0)),
        output.contents()
    );

    // `$bar = new ProgressBar(...)` frees the first bar.
    let output = get_output_stream();
    bar = self::bar(&output, 10);
    bar.set_format(progress_bar::FORMAT_NORMAL);
    bar.start(None, 0).expect("start");
    assert_eq!(
        format!("  0/10 [>---------------------------]   0%{}", osc(1, 0)),
        output.contents()
    );
}

#[rstest]
fn testSetFormatWithTimes() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 15);
    bar.set_format(
        "%current%/%max% [%bar%] %percent:3s%% %elapsed:6s%/%estimated:-6s%/%remaining:-6s%",
    );
    bar.start(None, 0).expect("start");
    assert_eq!(
        format!(
            " 0/15 [>---------------------------]   0% < 1 ms/< 1 ms/< 1 ms{}",
            osc(1, 0)
        ),
        output.contents()
    );
}

#[rstest]
fn testUnicode() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 10);
    ProgressBar::set_format_definition(
        "test",
        &format!("%current%/%max% [%bar%] %percent:3s%% %message% {FRUITCAKE}"),
    );
    bar.set_format("test");
    bar.set_progress_character("💧");
    bar.start(None, 0).expect("start");
    assert!(output.contents().contains(" 0/10 [💧]   0%"));
    bar.finish().expect("finish");
}

#[rstest]
fn testMultiCharProgressCharacterNearCompletion() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 28);
    bar.set_progress_character("=>");
    bar.start(None, 0).expect("start");
    bar.set_progress(27).expect("set_progress");

    assert!(
        output
            .contents()
            .contains(" 27/28 [============================>]  96%")
    );
}

#[rstest]
#[case::normal("normal")]
#[case::verbose("verbose")]
#[case::very_verbose("very_verbose")]
#[case::debug("debug")]
fn testFormatsWithoutMax(#[case] format: &str) {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.set_format(format);
    bar.start(None, 0).expect("start");

    assert_ne!("", output.contents());
}

#[rstest]
fn testIterate() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);

    assert_eq!(
        vec![1, 2],
        bar.iterate(vec![1, 2], None)
            .collect::<Result<Vec<_>>>()
            .expect("iterate")
    );

    assert_eq!(
        format!(
            " 0/2 [>---------------------------]   0%{}{}{}{}{}{}",
            osc(1, 0),
            generate_output(" 1/2 [==============>-------------]  50%"),
            osc(1, 50),
            generate_output(" 2/2 [============================] 100%"),
            osc(1, 100),
            osc(0, 0)
        ),
        output.contents()
    );
}

#[rstest]
fn testIterateUncountable() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);

    // A generator: its size is not known.
    let mut next = 0;
    let generator = std::iter::from_fn(move || {
        next += 1;
        (next <= 2).then_some(next)
    });
    assert_eq!(
        vec![1, 2],
        bar.iterate(generator, None)
            .collect::<Result<Vec<_>>>()
            .expect("iterate")
    );

    assert_eq!(
        format!(
            "    0 [>---------------------------]{}{}{}{}{}{}",
            osc(3, 0),
            generate_output("    1 [->--------------------------]"),
            generate_output("    2 [-->-------------------------]"),
            generate_output("    2 [============================]"),
            osc(1, 100),
            osc(0, 0)
        ),
        output.contents()
    );
}

#[rstest]
fn testEmptyInputWithDebugFormat() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = ProgressBar::new(output.shared(), 0, DEFAULT);
    bar.set_format("%current%/%max% [%bar%] %percent:3s%% %elapsed:6s%/%estimated:-6s%");

    assert_eq!(
        Vec::<i64>::new(),
        bar.iterate(Vec::<i64>::new(), None)
            .collect::<Result<Vec<_>>>()
            .expect("iterate")
    );

    assert_eq!(
        format!(
            " 0/0 [============================] 100% < 1 ms/< 1 ms{}{}",
            osc(1, 100),
            osc(0, 0)
        ),
        output.contents()
    );
}

#[rstest]
fn testBarWidthWithMultilineFormat() {
    let _clock = time_sensitive();
    putenv("COLUMNS", Some("10"));

    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.set_format("%bar%\n0123456789");

    // before starting
    bar.set_bar_width(5);
    assert_eq!(5, bar.get_bar_width());

    // after starting
    bar.start(None, 0).expect("start");
    assert_eq!(5, bar.get_bar_width(), "{}", output.contents());
    putenv("COLUMNS", Some("120"));
}

#[rstest]
fn testMinAndMaxSecondsBetweenRedraws() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = ProgressBar::new(output.shared(), 0, DEFAULT);
    bar.set_redraw_frequency(Some(1));
    bar.min_seconds_between_redraws(5.0);
    bar.max_seconds_between_redraws(10.0);

    bar.start(None, 0).expect("start");
    bar.set_progress(1).expect("set_progress");
    clock::sleep(10);
    bar.set_progress(2).expect("set_progress");
    clock::sleep(20);
    bar.set_progress(3).expect("set_progress");

    assert_eq!(
        format!(
            "    0 [>---------------------------]{}{}{}",
            osc(3, 0),
            generate_output("    2 [-->-------------------------]"),
            generate_output("    3 [--->------------------------]")
        ),
        output.contents()
    );
}

#[rstest]
fn testMaxSecondsBetweenRedraws() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.set_redraw_frequency(Some(4)); // disable step based redraws
    bar.start(None, 0).expect("start");

    bar.set_progress(1).expect("set_progress"); // No threshold hit, no redraw
    bar.max_seconds_between_redraws(2.0);
    clock::sleep(1);
    bar.set_progress(2).expect("set_progress"); // Still no redraw because it takes 2 seconds for a redraw
    clock::sleep(1);
    bar.set_progress(3).expect("set_progress"); // 1+1 = 2 -> redraw finally
    bar.set_progress(4).expect("set_progress"); // step based redraw freq hit, redraw even without sleep
    bar.set_progress(5).expect("set_progress"); // No threshold hit, no redraw
    bar.max_seconds_between_redraws(3.0);
    clock::sleep(2);
    bar.set_progress(6).expect("set_progress"); // No redraw even though 2 seconds passed. Throttling has priority
    bar.max_seconds_between_redraws(2.0);
    bar.set_progress(7).expect("set_progress"); // Throttling relaxed, draw

    assert_eq!(
        format!(
            "    0 [>---------------------------]{}{}{}{}",
            osc(3, 0),
            generate_output("    3 [--->------------------------]"),
            generate_output("    4 [---->-----------------------]"),
            generate_output("    7 [------->--------------------]")
        ),
        output.contents()
    );
}

#[rstest]
fn testOscProgressDeterminate() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 100);
    bar.start(None, 0).expect("start");
    bar.set_progress(50).expect("set_progress");

    let contents = output.contents();

    assert!(contents.contains("\x1b]9;4;1;0\x1b\\"));
    assert!(contents.contains("\x1b]9;4;1;50\x1b\\"));
}

#[rstest]
fn testOscProgressIndeterminate() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.start(None, 0).expect("start");
    bar.advance(1).expect("advance");

    let contents = output.contents();

    assert!(contents.contains("\x1b]9;4;3;0\x1b\\"));
}

#[rstest]
fn testOscProgressResetOnFinish() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 3);
    bar.start(None, 0).expect("start");
    bar.finish().expect("finish");

    let contents = output.contents();

    assert!(contents.contains("\x1b]9;4;1;0\x1b\\"));
    assert!(contents.contains("\x1b]9;4;1;100\x1b\\"));
    assert!(contents.contains("\x1b]9;4;0;0\x1b\\"));
}

#[rstest]
fn testOscProgressTreatsZeroMaxAsComplete() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, -5);
    bar.start(None, 0).expect("start");
    bar.finish().expect("finish");

    let contents = output.contents();

    assert!(contents.contains("\x1b]9;4;1;0\x1b\\"));
    assert!(contents.contains("\x1b]9;4;1;100\x1b\\"));
}

#[rstest]
fn testOscProgressNotEmittedWhenOutputIsNotDecorated() {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 10);
    bar.start(None, 0).expect("start");
    bar.set_progress(5).expect("set_progress");
    bar.finish().expect("finish");

    let contents = output.contents();

    assert!(!contents.contains("\x1b]9;4;"));
}

#[rstest]
fn testOscProgressMultipleBarsCollapseToIndeterminate() {
    let _clock = time_sensitive();
    let output1 = get_output_stream();
    let mut bar1 = bar(&output1, 100);
    let output2 = get_output_stream();
    let mut bar2 = bar(&output2, 100);

    bar1.start(None, 0).expect("start");
    bar2.start(None, 0).expect("start");
    bar1.set_progress(50).expect("set_progress");
    bar2.finish().expect("finish");

    let mut rewound = output1.contents();
    rewound.push_str(&output2.contents());

    // First bar emits state=1 alone, then state=3 once second bar joins.
    assert!(rewound.contains("\x1b]9;4;1;0\x1b\\"));
    assert!(rewound.contains("\x1b]9;4;3;0\x1b\\"));
    // Second bar's finish leaves the first one alone again, transitioning back to state=1.
    assert!(rewound.contains("\x1b]9;4;1;50\x1b\\"));
}

#[rstest]
fn testOscProgressPauseResume() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 100);
    bar.start(None, 0).expect("start");
    bar.set_progress(40).expect("set_progress");

    ProgressBar::pause_all().expect("pause_all");
    ProgressBar::resume_all().expect("resume_all");

    bar.finish().expect("finish");

    let contents = output.contents();

    assert!(contents.contains("\x1b]9;4;1;40\x1b\\"));
    assert!(contents.contains("\x1b]9;4;4;40\x1b\\"));
    // After resume, the bar returns to state=1.
    assert!(contents.contains("\x1b]9;4;1;100\x1b\\"));
    assert!(contents.contains("\x1b]9;4;0;0\x1b\\"));
}

#[rstest]
fn testOscProgressPauseAllIsReentrant() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 100);
    bar.start(None, 0).expect("start");

    ProgressBar::pause_all().expect("pause_all");
    ProgressBar::pause_all().expect("pause_all");
    ProgressBar::resume_all().expect("resume_all");
    bar.set_progress(20).expect("set_progress");
    ProgressBar::resume_all().expect("resume_all");

    bar.finish().expect("finish");

    let contents = output.contents();

    // Still paused after the inner pair, so progress emits state=4.
    assert!(contents.contains("\x1b]9;4;4;20\x1b\\"));
    // Once both pauses are resumed, the bar's state=1 returns.
    assert!(contents.contains("\x1b]9;4;1;20\x1b\\"));
}

#[rstest]
fn testMinSecondsBetweenRedraws() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.set_redraw_frequency(Some(1));
    bar.min_seconds_between_redraws(1.0);
    bar.start(None, 0).expect("start");
    bar.set_progress(1).expect("set_progress"); // Too fast, should not draw
    clock::sleep(1);
    bar.set_progress(2).expect("set_progress"); // 1 second passed, draw
    bar.min_seconds_between_redraws(2.0);
    clock::sleep(1);
    bar.set_progress(3).expect("set_progress"); // 1 second passed but we changed threshold, should not draw
    clock::sleep(1);
    bar.set_progress(4).expect("set_progress"); // 1+1 seconds = 2 seconds passed which conforms threshold, draw
    bar.set_progress(5).expect("set_progress"); // No threshold hit, no redraw

    assert_eq!(
        format!(
            "    0 [>---------------------------]{}{}{}",
            osc(3, 0),
            generate_output("    2 [-->-------------------------]"),
            generate_output("    4 [---->-----------------------]")
        ),
        output.contents()
    );
}

#[rstest]
fn testNoWriteWhenMessageIsSame() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = ProgressBar::new(output.shared(), 2, DEFAULT);
    bar.start(None, 0).expect("start");
    bar.advance(1).expect("advance");
    bar.display().expect("display");
    assert_eq!(
        format!(
            " 0/2 [>---------------------------]   0%{}{}{}",
            osc(1, 0),
            generate_output(" 1/2 [==============>-------------]  50%"),
            osc(1, 50)
        ),
        output.contents()
    );
}

#[rstest]
fn testMultiLineFormatIsFullyCleared() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = ProgressBar::new(output.shared(), 3, DEFAULT);
    bar.set_format("%current%/%max%\n%message%\nFoo");

    bar.set_message("1234567890", "message");
    bar.start(None, 0).expect("start");
    bar.display().expect("display");

    bar.set_message("ABC", "message");
    bar.advance(1).expect("advance");
    bar.display().expect("display");

    bar.set_message("A", "message");
    bar.advance(1).expect("advance");
    bar.display().expect("display");

    bar.finish().expect("finish");

    assert_eq!(
        format!(
            "0/3\n1234567890\nFoo{}{}{}{}{}{}{}{}",
            osc(1, 0),
            generate_output("1/3\nABC\nFoo"),
            osc(1, 33),
            generate_output("2/3\nA\nFoo"),
            osc(1, 66),
            generate_output("3/3\nA\nFoo"),
            osc(1, 100),
            osc(0, 0)
        ),
        output.contents()
    );
}

#[rstest]
fn testMultiLineFormatIsFullyCorrectlyWithManuallyCleanup() {
    let _clock = time_sensitive();
    ProgressBar::set_format_definition("normal_nomax", "[%bar%]\n%message%");
    let output = get_output_stream();
    let mut bar = ProgressBar::new(output.shared(), 0, DEFAULT);
    bar.set_message("Processing \"foobar\"...", "message");
    bar.start(None, 0).expect("start");
    bar.clear().expect("clear");
    output.writeln("Foo!");
    bar.display().expect("display");
    bar.finish().expect("finish");

    assert_eq!(
        format!(
            "[>---------------------------]\nProcessing \"foobar\"...{}\x1b[1G\x1b[2K\x1b[1A{}{}Foo!\n{}\nProcessing \"foobar\"...{}{}{}{}",
            osc(3, 0),
            generate_output(""),
            osc(0, 0),
            generate_output("[--->------------------------]"),
            osc(3, 0),
            generate_output("[============================]\nProcessing \"foobar\"..."),
            osc(1, 100),
            osc(0, 0)
        ),
        output.contents()
    );
}

#[rstest]
fn testGetNotSetMessage() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let progress_bar = ProgressBar::new(output.shared(), 0, DEFAULT);

    assert_eq!(None, progress_bar.get_message("message"));
}

#[rstest]
fn testRemainingWithoutMaxThrowsLogicException() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = ProgressBar::new(output.shared(), 0, DEFAULT);
    bar.set_format("%remaining%");
    let result = bar.start(None, 0).and_then(|()| bar.advance(1));

    assert!(matches!(result, Err(ConsoleError::Logic(_))));
}

#[rstest]
fn testEstimatedWithoutMaxThrowsLogicException() {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = ProgressBar::new(output.shared(), 0, DEFAULT);
    bar.set_format("%estimated%");
    let result = bar.start(None, 0).and_then(|()| bar.advance(1));

    assert!(matches!(result, Err(ConsoleError::Logic(_))));
}

/// A generator of `1` to `last`: its size is not known.
fn generator(last: i64) -> impl Iterator<Item = i64> {
    let mut next = 0;
    std::iter::from_fn(move || {
        next += 1;
        (next <= last).then_some(next)
    })
}

/// `iterator_to_array($bar->iterate($iterable, $max))`.
fn iterated(
    bar: &mut ProgressBar,
    iterable: impl IntoIterator<Item = i64>,
    max: Option<i64>,
) -> Result<Vec<i64>> {
    bar.iterate(iterable, max).collect()
}

#[rstest]
fn testResumeWithNewMax() -> Result<()> {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.start(Some(200), 50)?;

    assert_eq!(
        ["  50/200 [=======>--------------------]  25%", &osc(1, 25)].concat(),
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testResumeWithNewMaxAfterSmallerMax() -> Result<()> {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 10);
    bar.start(Some(100), 50)?;

    assert_eq!(
        ["  50/100 [==============>-------------]  50%", &osc(1, 50)].concat(),
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testResumeBeyondNewMax() -> Result<()> {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.start(Some(10), 50)?;

    assert_eq!(50, bar.get_max_steps());
    assert_eq!(
        [" 50/50 [============================] 100%", &osc(1, 100)].concat(),
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testResumeWithNonDecoratedOutput() -> Result<()> {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 200);
    bar.start(None, 50)?;
    bar.advance(20)?;

    assert_eq!(
        "  50/200 [=======>--------------------]  25%\n  70/200 [=========>------------------]  35%",
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testResumeNoMaxWithNonDecoratedOutput() -> Result<()> {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 0);
    bar.start(None, 15)?;

    assert_eq!("   15 [>---------------------------]", output.contents());
    Ok(())
}

#[rstest]
fn testRestartWithNonDecoratedOutput() -> Result<()> {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 2);
    bar.start(None, 0)?;
    bar.finish()?;
    bar.start(None, 0)?;

    assert_eq!(
        " 0/2 [>---------------------------]   0%\n 2/2 [============================] 100%\n 0/2 [>---------------------------]   0%",
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testRestartNoMaxAfterFinish() -> Result<()> {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.start(None, 0)?;
    bar.advance(3)?;
    bar.finish()?;
    bar.start(None, 0)?;
    bar.advance(5)?;

    assert_eq!(0, bar.get_max_steps());
    assert_eq!(
        [
            "    0 [>---------------------------]",
            &osc(3, 0),
            &generate_output("    3 [--->------------------------]"),
            &generate_output("    3 [============================]"),
            &osc(1, 100),
            &osc(0, 0),
            &generate_output("    0 [>---------------------------]"),
            &osc(3, 0),
            &generate_output("    5 [----->----------------------]")
        ]
        .concat(),
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testRestartWithMaxSetAfterFinishWithoutMax() -> Result<()> {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.start(None, 0)?;
    bar.advance(3)?;
    bar.finish()?;
    bar.set_max_steps(Some(10));
    bar.start(None, 0)?;

    assert_eq!(10, bar.get_max_steps());
    Ok(())
}

#[rstest]
fn testResumeAtNegativeStep() -> Result<()> {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);
    bar.start(None, -5)?;
    bar.start(Some(100), -5)?;

    assert_eq!(0, bar.get_progress());
    assert_eq!(
        [
            "    0 [>---------------------------]",
            &osc(3, 0),
            &generate_output("   0/100 [>---------------------------]   0%"),
            &osc(1, 0)
        ]
        .concat(),
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testOverwriteWithSectionOutputAndMessageTwiceAsWideAsTheTerminal() -> Result<()> {
    let _clock = time_sensitive();
    putenv("COLUMNS", Some("20"));
    let stream = SectionStream::new();

    let mut bar = ProgressBar::new(stream.section(), 50, 0.0);
    bar.set_format("%message%");
    bar.set_message(&"x".repeat(40), "message");
    bar.start(None, 0)?;
    bar.set_message(&"y".repeat(40), "message");
    bar.advance(1)?;

    let contents = stream.contents();
    let expected = format!("\x1b[2A\x1b[0J{}", "y".repeat(40));
    assert!(contents.contains(&expected), "{contents:?}");
    Ok(())
}

#[rstest]
fn testFinishNonDecoratedOutputWithoutMaxWhenLastStepIsNotDrawnYet() -> Result<()> {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = ProgressBar::new(output.shared(), 0, 10.0);
    bar.start(None, 0)?;
    bar.advance(15)?;
    bar.finish()?;

    assert_eq!(
        "    0 [>---------------------------]\n   15 [============================]",
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testFinishNonDecoratedOutputWithoutMaxWhenLastStepIsAlreadyDrawn() -> Result<()> {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 0);
    bar.start(None, 0)?;
    bar.advance(15)?;
    bar.finish()?;

    assert_eq!(
        "    0 [>---------------------------]\n   15 [->--------------------------]",
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testFinishTwiceNonDecoratedOutputWithoutMax() -> Result<()> {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 0);
    bar.start(None, 0)?;
    bar.advance(15)?;
    bar.finish()?;
    bar.finish()?;

    assert_eq!(
        "    0 [>---------------------------]\n   15 [->--------------------------]",
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testDisplayAfterFinishNonDecoratedOutputWithoutMax() -> Result<()> {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 0);
    bar.start(None, 0)?;
    bar.advance(15)?;
    bar.finish()?;

    assert!((bar.get_progress_percent() - 1.0).abs() < f64::EPSILON);

    bar.display()?;

    assert_eq!(
        "    0 [>---------------------------]\n   15 [->--------------------------]\n   15 [============================]",
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testFinishEmptyNonDecoratedOutputWithoutMax() -> Result<()> {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 0);
    bar.start(None, 0)?;
    bar.finish()?;

    assert_eq!("    0 [>---------------------------]", output.contents());
    Ok(())
}

#[rstest]
fn testFinishUnstartedNonDecoratedOutputWithoutMax() -> Result<()> {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 0);
    bar.finish()?;

    assert_eq!("", output.contents());
    Ok(())
}

#[rstest]
fn testFinishNonDecoratedOutputAfterSettingMaxStepsToCurrentStep() -> Result<()> {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 100);
    bar.start(None, 0)?;
    bar.set_progress(50)?;
    bar.set_max_steps(Some(50));
    bar.finish()?;

    assert_eq!(
        "   0/100 [>---------------------------]   0%\n  50/100 [==============>-------------]  50%\n 50/50 [============================] 100%",
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testFinishNonDecoratedOutputWithoutMaxAfterSettingMaxStepsToCurrentStep() -> Result<()> {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 0);
    bar.start(None, 0)?;
    bar.set_progress(15)?;
    bar.set_max_steps(Some(15));
    bar.finish()?;

    assert_eq!(
        "    0 [>---------------------------]\n   15 [->--------------------------]\n 15/15 [============================] 100%",
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testFinishNonDecoratedOutputAfterReachingMax() -> Result<()> {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 2);
    bar.set_format("verbose");
    bar.start(None, 0)?;
    bar.advance(2)?;
    clock::sleep(1);
    bar.finish()?;

    assert_eq!(
        " 0/2 [>---------------------------]   0% < 1 ms\n 2/2 [============================] 100% < 1 ms",
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testFinishNonDecoratedOutputAgainAfterRemovingMax() -> Result<()> {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 10);
    bar.start(None, 0)?;
    bar.finish()?;
    bar.set_max_steps(Some(0));
    bar.finish()?;

    assert_eq!(
        "  0/10 [>---------------------------]   0%\n 10/10 [============================] 100%",
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testSettingMaxStepsUpdatesPercent() -> Result<()> {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 100);
    bar.start(None, 0)?;
    bar.set_progress(50)?;
    bar.set_max_steps(Some(200));
    bar.display()?;
    bar.set_max_steps(Some(10));
    bar.display()?;

    assert_eq!(
        [
            "   0/100 [>---------------------------]   0%",
            &osc(1, 0),
            &generate_output("  50/100 [==============>-------------]  50%"),
            &osc(1, 50),
            &generate_output("  50/200 [=======>--------------------]  25%"),
            &osc(1, 25),
            &generate_output(" 50/10 [============================] 100%"),
            &osc(1, 100)
        ]
        .concat(),
        output.contents()
    );

    bar.set_max_steps(Some(0));
    assert!((bar.get_progress_percent() - 0.0).abs() < f64::EPSILON);
    Ok(())
}

#[rstest]
fn testFinishAfterSettingMaxStepsBelowProgress() -> Result<()> {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 100);
    bar.start(None, 0)?;
    bar.set_progress(80)?;
    bar.set_max_steps(Some(50));
    bar.finish()?;

    assert_eq!(80, bar.get_progress());
    assert_eq!(
        [
            "   0/100 [>---------------------------]   0%",
            &osc(1, 0),
            &generate_output("  80/100 [======================>-----]  80%"),
            &osc(1, 80),
            &generate_output(" 80/80 [============================] 100%"),
            &osc(1, 100),
            &osc(0, 0)
        ]
        .concat(),
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testFinishNonDecoratedOutputAfterDrawingMaxStepsBelowProgress() -> Result<()> {
    let _clock = time_sensitive();
    let output = Stream::new(false, VERBOSITY_NORMAL);
    let mut bar = bar(&output, 100);
    bar.start(None, 0)?;
    bar.set_progress(80)?;
    bar.set_max_steps(Some(50));
    bar.display()?;
    bar.finish()?;

    assert_eq!(
        "   0/100 [>---------------------------]   0%\n  80/100 [======================>-----]  80%\n 80/50 [============================] 100%\n 80/80 [============================] 100%",
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testIterateUncountableAfterCountable() -> Result<()> {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);

    assert_eq!([1, 2], *iterated(&mut bar, [1, 2], None)?);
    assert_eq!([1, 2, 3], *iterated(&mut bar, generator(3), None)?);

    assert_eq!(
        [
            " 0/2 [>---------------------------]   0%",
            &osc(1, 0),
            &generate_output(" 1/2 [==============>-------------]  50%"),
            &osc(1, 50),
            &generate_output(" 2/2 [============================] 100%"),
            &osc(1, 100),
            &osc(0, 0),
            &generate_output("    0 [>---------------------------]"),
            &osc(3, 0),
            &generate_output("    1 [->--------------------------]"),
            &generate_output("    2 [-->-------------------------]"),
            &generate_output("    3 [--->------------------------]"),
            &generate_output("    3 [============================]"),
            &osc(1, 100),
            &osc(0, 0)
        ]
        .concat(),
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testIterateUncountableAfterEmpty() -> Result<()> {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 0);

    assert_eq!(Vec::<i64>::new(), iterated(&mut bar, [], None)?);
    assert_eq!([1, 2], *iterated(&mut bar, generator(2), None)?);

    assert_eq!(
        [
            "  0 [============================]",
            &osc(1, 100),
            &osc(0, 0),
            &generate_output("    0 [>---------------------------]"),
            &osc(3, 0),
            &generate_output("    1 [->--------------------------]"),
            &generate_output("    2 [-->-------------------------]"),
            &generate_output("    2 [============================]"),
            &osc(1, 100),
            &osc(0, 0)
        ]
        .concat(),
        output.contents()
    );
    Ok(())
}

#[rstest]
fn testIterateUncountableKeepsMaxSetByUser() -> Result<()> {
    let _clock = time_sensitive();
    let output = get_output_stream();
    let mut bar = bar(&output, 10);

    assert_eq!([1, 2], *iterated(&mut bar, generator(2), None)?);

    assert_eq!(
        [
            "  0/10 [>---------------------------]   0%",
            &osc(1, 0),
            &generate_output("  1/10 [==>-------------------------]  10%"),
            &osc(1, 10),
            &generate_output("  2/10 [=====>----------------------]  20%"),
            &osc(1, 20),
            &generate_output(" 10/10 [============================] 100%"),
            &osc(1, 100),
            &osc(0, 0)
        ]
        .concat(),
        output.contents()
    );

    iterated(&mut bar, generator(2), None)?;
    assert_eq!(10, bar.get_max_steps());

    iterated(&mut bar, [1, 2], None)?;
    bar.set_max_steps(Some(5));
    iterated(&mut bar, generator(2), None)?;
    assert_eq!(5, bar.get_max_steps());

    iterated(&mut bar, [1, 2], Some(3))?;
    iterated(&mut bar, generator(2), None)?;
    assert_eq!(3, bar.get_max_steps());
    Ok(())
}

#[rstest]
fn testClearAndDisplayWithSectionOutputPreservesSurroundingLines() {
    let _clock = time_sensitive();
    let stream = SectionStream::new();
    let section = Arc::new(Mutex::new(ConsoleSectionOutput::new(
        stream.shared.clone(),
        &stream.sections,
        VERBOSITY_NORMAL,
        true,
        OutputFormatter::new(false, vec![]),
    )));
    let write = |line: &str| {
        section
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .write_messages(&[line], true, OUTPUT_NORMAL)
            .expect("writeln");
    };

    write("Header line");
    let mut bar = ProgressBar::new(SharedOutput::new(section.clone()), 10, 0.0);
    bar.start(None, 0).expect("start");
    bar.clear().expect("clear");
    write("Log line");
    bar.display().expect("display");

    assert_eq!(
        "Header line\nLog line\n  0/10 [>---------------------------]   0%",
        section
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_content()
    );
}
