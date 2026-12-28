//! Upstream: symfony/tui Tests/Render/ScreenWriterTest.php

use std::rc::Rc;

use php2rs_rustfony_tui::Exception;
use php2rs_rustfony_tui::ansi::ansi_utils::{self, SEGMENT_RESET, TAB_WIDTH};
use php2rs_rustfony_tui::event::EventDispatcher;
use php2rs_rustfony_tui::render::{ArrayLineBuffer, ScreenWriter, State};
use php2rs_rustfony_tui::style::CursorShape;
use php2rs_rustfony_tui::terminal::{
    Callback, InputCallback, ScreenBuffer, TerminalInterface, VirtualTerminal,
};
use rstest::rstest;

use super::counting_line_buffer::{CountingLineBuffer, after_transcript};
use crate::support::{assert_contains, assert_not_contains, count};

const SYNC_START: &[u8] = b"\x1b[?2026h";
const SYNC_END: &[u8] = b"\x1b[?2026l";
const CLEAR_SCREEN: &[u8] = b"\x1b[2J\x1b[3J\x1b[H";
const CLEAR_LINE: &[u8] = b"\x1b[2K";
const HIDE_CURSOR: &[u8] = b"\x1b[?25l";
const SHOW_CURSOR: &[u8] = b"\x1b[?25h";

/// `$this->createStub(TerminalInterface::class)` with `getColumns()`,
/// `getRows()`, `isVirtual()` and `write()` configured: writes go to the
/// screen, if there is one, and to the output. The other methods do
/// nothing, as a stub's do.
struct StubTerminal {
    columns: i64,
    rows: i64,
    is_virtual: bool,
    screen: Option<ScreenBuffer>,
    output: Vec<u8>,
}

impl StubTerminal {
    fn new(columns: i64, rows: i64, is_virtual: bool, screen: Option<ScreenBuffer>) -> Self {
        Self {
            columns,
            rows,
            is_virtual,
            screen,
            output: Vec::new(),
        }
    }

    fn screen(&self) -> &ScreenBuffer {
        self.screen.as_ref().expect("a screen")
    }
}

impl TerminalInterface for StubTerminal {
    fn start(&mut self, _: InputCallback, _: Callback, _: Callback) {}

    fn stop(&mut self) {}

    fn write(&mut self, data: &[u8]) {
        if let Some(screen) = &mut self.screen {
            screen.write(data);
        }
        self.output.extend_from_slice(data);
    }

    fn get_columns(&self) -> i64 {
        self.columns
    }

    fn get_rows(&self) -> i64 {
        self.rows
    }

    fn is_kitty_protocol_active(&self) -> bool {
        false
    }

    fn move_by(&mut self, _: i64) {}

    fn hide_cursor(&mut self) {}

    fn show_cursor(&mut self) {}

    fn clear_line(&mut self) {}

    fn clear_from_cursor(&mut self) {}

    fn clear_screen(&mut self) {}

    fn set_title(&mut self, _: &[u8]) {}

    fn bell(&mut self) {}

    fn is_virtual(&self) -> bool {
        self.is_virtual
    }

    fn get_event_dispatcher(&self) -> Rc<EventDispatcher> {
        Rc::default()
    }
}

fn virtual_writer(columns: i64, rows: i64) -> ScreenWriter<VirtualTerminal> {
    ScreenWriter::new(VirtualTerminal::new(columns, rows, false))
}

fn output(writer: &ScreenWriter<VirtualTerminal>) -> Vec<u8> {
    writer.terminal().get_output().to_vec()
}

fn clear_output(writer: &mut ScreenWriter<VirtualTerminal>) {
    writer.terminal_mut().clear_output();
}

fn write<L: AsRef<[u8]>>(writer: &mut ScreenWriter<impl TerminalInterface>, lines: &[L]) {
    write_lines(writer, lines).expect("lines that fit");
}

/// `writeFrame(new ArrayLineBuffer($lines))`.
fn write_lines<L: AsRef<[u8]>>(
    writer: &mut ScreenWriter<impl TerminalInterface>,
    lines: &[L],
) -> php2rs_rustfony_tui::Result<()> {
    let lines = lines.iter().map(|line| line.as_ref().to_vec()).collect();
    writer.write_frame(&ArrayLineBuffer::shared(lines))
}

fn marker() -> Vec<u8> {
    ansi_utils::cursor_marker(CursorShape::Block)
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// `range($from, $to)` as `'L'.$i` lines.
fn l(from: i64, to: i64) -> Vec<Vec<u8>> {
    (from..=to).map(|i| format!("L{i}").into_bytes()).collect()
}

fn lines(lines: &[&str]) -> Vec<Vec<u8>> {
    lines.iter().map(|line| line.as_bytes().to_vec()).collect()
}

/// `rtrim()`.
fn rtrim(line: &[u8]) -> Vec<u8> {
    let end = line
        .iter()
        .rposition(|b| !b" \t\n\r\0\x0B".contains(b))
        .map_or(0, |at| at + 1);
    line[..end].to_vec()
}

fn rtrimmed(lines: &[Vec<u8>]) -> Vec<Vec<u8>> {
    lines.iter().map(|line| rtrim(line)).collect()
}

fn pad(mut lines: Vec<Vec<u8>>, size: usize) -> Vec<Vec<u8>> {
    lines.resize(size.max(lines.len()), Vec::new());
    lines
}

// --- Full render (initial) ---

#[test]
fn testFirstRenderWritesAllLines() {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &["Line 1", "Line 2", "Line 3"]);

    let output = output(&writer);

    // Should use synchronized output
    assert_contains(SYNC_START, &output);
    assert_contains(SYNC_END, &output);

    // Should NOT clear screen on first render
    assert_not_contains(CLEAR_SCREEN, &output);

    // All lines should be present
    assert_contains("Line 1", &output);
    assert_contains("Line 2", &output);
    assert_contains("Line 3", &output);

    // Plain text lines should be separated by \r\n without reset
    assert_contains("Line 1\r\nLine 2", &output);
}

#[test]
fn testFirstRenderWithEmptyLines() {
    let mut writer = virtual_writer(80, 24);

    write::<&str>(&mut writer, &[]);

    let output = output(&writer);

    // Synchronized output should still be written
    assert_contains(SYNC_START, &output);
    assert_contains(SYNC_END, &output);
}

#[test]
fn testTabsAreWrittenAsTheSpacesTheLayoutCounted() {
    let mut writer = virtual_writer(80, 24);

    write(
        &mut writer,
        &[
            "a\tb",
            "\x1b[31m\tc\x1b[0m",
            "\x1b]8;;https://example.com/?q=\t\x07\tlink\x1b]8;;\x07",
        ],
    );

    let output = output(&writer);
    let spaces = " ".repeat(TAB_WIDTH);

    assert_contains(format!("a{spaces}b"), &output);
    assert_contains(format!("\x1b[31m{spaces}c"), &output);
    // A tab inside an escape sequence is not the tab of a cell
    assert_contains(
        format!("\x1b]8;;https://example.com/?q=\t\x07{spaces}link"),
        &output,
    );
}

#[test]
fn testUnchangedLinesWithTabsAreNotRewritten() {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &["tab\tline", "\x1b[31m\tred", "Line A"]);
    clear_output(&mut writer);

    write(&mut writer, &["tab\tline", "\x1b[31m\tred", "Line X"]);

    let output = output(&writer);
    assert_contains("Line X", &output);
    assert_not_contains("line", &output);
    assert_not_contains("red", &output);
}

// --- No-op (identical lines produce no output) ---

#[test]
fn testIdenticalLinesProduceNoContentOutput() {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &["Hello", "World"]);

    clear_output(&mut writer);

    // Write the exact same lines again
    write(&mut writer, &["Hello", "World"]);

    let output = output(&writer);

    // Should only contain the hide cursor call, no sync markers or content
    assert_not_contains(SYNC_START, &output);
    assert_not_contains("Hello", &output);
    assert_not_contains("World", &output);
}

// --- Differential render ---

#[test]
fn testFrameDiffDoesNotReadAnUnchangedPrefix() {
    let mut writer = virtual_writer(80, 24);
    let transcript = CountingLineBuffer::new(100);

    writer
        .write_frame(&after_transcript(&transcript, &["footer 1"]))
        .unwrap();
    transcript.reset_read_count();
    clear_output(&mut writer);

    writer
        .write_frame(&after_transcript(&transcript, &["footer 2"]))
        .unwrap();

    assert_eq!(0, transcript.get_read_count());
    assert_contains("footer 2", output(&writer));
    assert_not_contains("transcript", output(&writer));
}

#[test]
fn testOnlyChangedLinesAreRewritten() {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &["Line A", "Line B", "Line C"]);

    clear_output(&mut writer);

    // Change only the middle line
    write(&mut writer, &["Line A", "Line X", "Line C"]);

    let output = output(&writer);

    // Should contain the changed line
    assert_contains("Line X", &output);

    // Should NOT re-write unchanged lines
    assert_not_contains("Line A", &output);
    assert_not_contains("Line C", &output);

    // Should use sync markers
    assert_contains(SYNC_START, &output);
    assert_contains(SYNC_END, &output);
}

#[test]
fn testDifferentialRenderMultipleChangedLines() {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &["A", "B", "C", "D", "E"]);

    clear_output(&mut writer);

    // Change lines B and D
    write(&mut writer, &["A", "X", "C", "Y", "E"]);

    let output = output(&writer);

    assert_contains("X", &output);
    assert_contains("Y", &output);
    assert_not_contains(cat(&[b"A", SEGMENT_RESET]), &output);
    assert_not_contains(cat(&[b"E", SEGMENT_RESET]), &output);
}

// --- Content shrink (deleted lines are cleared) ---

#[test]
fn testContentShrinkClearsExtraLines() {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &["Line 1", "Line 2", "Line 3", "Line 4"]);

    clear_output(&mut writer);

    // Shrink to 2 lines (same first 2 lines)
    write(&mut writer, &["Line 1", "Line 2"]);

    // Should clear the deleted lines
    assert_contains(CLEAR_LINE, output(&writer));
}

#[test]
fn testContentShrinkWithChangedLines() {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &["A", "B", "C", "D"]);

    clear_output(&mut writer);

    // Change B and remove C,D
    write(&mut writer, &["A", "X"]);

    let output = output(&writer);

    assert_contains("X", &output);
    // Extra lines should be cleared
    assert_contains(CLEAR_LINE, &output);
}

#[test]
fn testContentShrinkRewritesShiftedTrailingLines() {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &["A", "B", "C", "D"]);

    clear_output(&mut writer);

    // Removing a middle line shifts the remaining tail upward, so the
    // shifted trailing lines must still be rewritten.
    write(&mut writer, &["A", "C", "D"]);

    let output = output(&writer);

    assert_contains("C", &output);
    assert_contains("D", &output);
    assert_contains(CLEAR_LINE, &output);
}

#[test]
fn testContentShrinkWithOnlyDeletedLines() {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &["A", "B", "C"]);

    clear_output(&mut writer);

    // Keep the same lines but remove last one
    write(&mut writer, &["A", "B"]);

    // The shrink handler should clear the deleted line
    assert_contains(CLEAR_LINE, output(&writer));
}

#[rstest]
#[case::three_lines_to_empty(&["Line 1", "Line 2", "Line 3"], 3)]
#[case::one_line_to_empty(&["Only line"], 1)]
fn testContentShrinkToEmptyClearsAllLines(
    #[case] initial_lines: &[&str],
    #[case] expected_clears: usize,
) {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, initial_lines);

    clear_output(&mut writer);

    write::<&str>(&mut writer, &[]);

    assert_eq!(count(output(&writer), CLEAR_LINE), expected_clears);
}

#[test]
fn testMassiveShrinkTriggersFullRender() {
    let mut writer = virtual_writer(80, 5); // small terminal

    // Build many lines (more than terminal height)
    let lines: Vec<String> = (0..10).map(|i| format!("Line {i}")).collect();
    write(&mut writer, &lines);

    clear_output(&mut writer);

    // Shrink to just the first line (unchanged) - all changes are in deleted lines
    // Extra lines (9) exceed terminal height (5), triggering full render
    write(&mut writer, &["Line 0"]);

    // Should trigger a full render with clear
    assert_contains(CLEAR_SCREEN, output(&writer));
}

// --- Content grow (new lines are appended) ---

#[test]
fn testContentGrowAppendsNewLines() {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &["A", "B"]);

    clear_output(&mut writer);

    // Add more lines
    write(&mut writer, &["A", "B", "C", "D"]);

    let output = output(&writer);

    // New lines should appear
    assert_contains("C", &output);
    assert_contains("D", &output);
}

// --- Width change triggers full re-render ---

#[test]
fn testWidthChangeTriggersFullReRender() {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &["Hello", "World"]);

    // Simulate resize
    writer.terminal_mut().simulate_resize(100, 24);
    clear_output(&mut writer);

    write(&mut writer, &["Hello", "World"]);

    let output = output(&writer);

    // Width change should trigger full re-render with clear
    assert_contains(CLEAR_SCREEN, &output);
    assert_contains("Hello", &output);
    assert_contains("World", &output);
}

// --- Cursor position extraction ---

#[test]
fn testCursorMarkerIsDetectedAndStripped() {
    let mut writer = virtual_writer(80, 24);

    let marker = marker();
    write(&mut writer, &[cat(&[b"Hello", &marker, b"World"])]);

    let output = output(&writer);

    // Marker should be stripped from the output
    assert_not_contains(&marker, &output);

    // Both parts of the line should be present
    assert_contains("Hello", &output);
    assert_contains("World", &output);
}

#[test]
fn testCursorIsShownWhenContentShrinkMakesItVisible() {
    let mut writer = virtual_writer(80, 2);
    let first = cat(&[&marker(), b"Cursor"]);

    write(&mut writer, &[&first[..], b"Second", b"Third"]);
    clear_output(&mut writer);

    write(&mut writer, &[&first[..], b"Second"]);

    assert_contains(SHOW_CURSOR, output(&writer));
}

#[test]
fn testCursorPositionIsExtractedFromCorrectRow() {
    let mut writer = virtual_writer(80, 24);

    let marker = marker();
    // Place cursor at beginning of second line (row 1, col 0)
    write(
        &mut writer,
        &[b"First line".to_vec(), cat(&[&marker, b"Second line"])],
    );

    let output = output(&writer);

    // Cursor should be positioned - check for column positioning escape
    // The cursor is at col 0, so the sequence is \x1b[1G (1-indexed)
    assert_contains("\x1b[1G", &output);

    // Marker should be stripped
    assert_not_contains(&marker, &output);
}

// --- Cursor positioning (hardware cursor moves to correct position) ---

#[test]
fn testHardwareCursorMovesToCursorPosition() {
    let mut writer = virtual_writer(80, 24);

    let marker = marker();
    // Place cursor in the middle of first line (col = 5)
    write(
        &mut writer,
        &[cat(&[b"Hello", &marker, b"World"]), b"Other".to_vec()],
    );

    // After rendering, cursor should be at row 0, col 5
    // Since hardware cursor ends at row 1 after rendering, it should move UP
    // Column should be 6 (5 + 1 for 1-indexed)
    assert_contains("\x1b[6G", output(&writer));
}

#[test]
fn testNoCursorMarkerHidesCursor() {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &["No cursor here"]);

    // Cursor should be hidden when no marker is present
    assert_contains(HIDE_CURSOR, output(&writer));
}

// --- Show hardware cursor setting ---

#[rstest]
#[case::marker_present_show_hardware_cursor_off(false, true, HIDE_CURSOR)]
#[case::marker_present_show_hardware_cursor_on(true, true, SHOW_CURSOR)]
#[case::no_marker_show_hardware_cursor_on(true, false, HIDE_CURSOR)]
fn testCursorVisibility(
    #[case] show_hardware_cursor: bool,
    #[case] has_marker: bool,
    #[case] expected_visibility: &[u8],
) {
    let mut writer = virtual_writer(80, 24);
    writer.set_show_hardware_cursor(show_hardware_cursor);

    let line = if has_marker {
        cat(&[b"Hello", &marker(), b"World"])
    } else {
        b"No cursor here".to_vec()
    };
    write(&mut writer, &[line]);

    let output = output(&writer);

    assert_contains(cat(&[SYNC_START, HIDE_CURSOR]), &output);
    assert!(output.ends_with(&cat(&[expected_visibility, SYNC_END])));
}

#[test]
fn testDisablingShowHardwareCursorHidesCursorImmediately() {
    let mut writer = virtual_writer(80, 24);
    writer.set_show_hardware_cursor(true);

    clear_output(&mut writer);
    writer.set_show_hardware_cursor(false);

    // Disabling should immediately hide the cursor
    assert_contains(HIDE_CURSOR, output(&writer));
}

// --- Line resets ---

#[test]
fn testPlainTextLinesDoNotGetReset() {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &["Plain text line"]);

    let output = output(&writer);

    // Plain text lines (no ANSI) should NOT have any reset appended
    assert_not_contains("Plain text line\x1b[0m", &output);
    assert_not_contains(cat(&[b"Plain text line", SEGMENT_RESET]), &output);
    assert_contains("Plain text line", &output);
}

#[test]
fn testStyledLinesGetSgrReset() {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &["\x1b[31mRed text\x1b[0m"]);

    let output = output(&writer);

    // Lines with ANSI styling should get SGR reset appended
    assert_contains("\x1b[31mRed text\x1b[0m\x1b[0m", &output);
    // But NOT the full SEGMENT_RESET (no OSC 8 hyperlink reset)
    assert_not_contains(cat(&[b"\x1b[31mRed text\x1b[0m", SEGMENT_RESET]), &output);
}

#[test]
fn testHyperlinkLinesGetFullSegmentReset() {
    let mut writer = virtual_writer(80, 24);

    write(
        &mut writer,
        &["\x1b]8;;https://example.com\x07Link\x1b]8;;\x07"],
    );

    // Lines with hyperlinks should get the full SEGMENT_RESET
    assert_contains(cat(&[b"\x1b]8;;\x07", SEGMENT_RESET]), output(&writer));
}

#[rstest]
#[case::kitty_protocol("prefix\x1b_Gsome-image-data\x1b\\suffix")]
#[case::iterm2_protocol("\x1b]1337;File=inline=1:data\x07")]
fn testImageLinesDoNotGetReset(#[case] image_line: &str) {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &[image_line]);

    let output = output(&writer);

    assert_not_contains(cat(&[image_line.as_bytes(), SEGMENT_RESET]), &output);
    assert_contains(image_line, &output);
}

// --- reset() clears all state ---

#[test]
fn testResetForcesFullReRender() {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &["First", "Second"]);

    writer.reset();
    clear_output(&mut writer);

    // After reset, even identical lines should trigger a full re-render
    write(&mut writer, &["First", "Second"]);

    let output = output(&writer);

    // Reset sets previousWidth to -1, which triggers widthChanged
    assert_contains(CLEAR_SCREEN, &output);
    assert_contains("First", &output);
    assert_contains("Second", &output);
}

#[test]
fn testResetKeepsTheStateOfTheScreenUntilTheNextWrite() {
    let mut writer = virtual_writer(80, 24);

    write(&mut writer, &["A", "B", "C"]);

    let state = writer.get_state();
    assert_eq!(state.line_count, 3);

    writer.reset();
    writer.reset();

    assert_eq!(
        writer.get_state(),
        State {
            line_count: 3,
            cursor_row: 2
        }
    );

    write::<&str>(&mut writer, &[]);

    assert_eq!(
        writer.get_state(),
        State {
            line_count: 0,
            cursor_row: 0
        }
    );
}

// --- RenderException tests (pre-existing) ---

#[test]
fn testRenderExceptionLeavesTheTerminalUsable() {
    let mut screen_writer = virtual_writer(20, 24);

    // First render: short lines that fit
    write(&mut screen_writer, &["Hello", "World"]);

    clear_output(&mut screen_writer);

    // Second render triggers differential path with a line that exceeds width
    match write_lines(&mut screen_writer, &["Hello".to_owned(), "X".repeat(30)]) {
        Err(Exception::Render(e)) => {
            assert_eq!(e.get_line_number(), 1);
            assert_eq!(e.get_line_width(), 30);
            assert_eq!(e.get_terminal_width(), 20);
        }
        other => panic!("Expected RenderException was not thrown: {other:?}"),
    }

    // The terminal must be left usable: the cursor restored, since painting hides
    // it, and synchronized output ended
    assert!(output(&screen_writer).ends_with(&cat(&[SHOW_CURSOR, SYNC_END])));
}

#[test]
fn testScreenWriterCanRenderAfterRenderException() {
    let mut screen_writer = virtual_writer(20, 24);

    // First render
    write(&mut screen_writer, &["Hello", "World"]);

    // Trigger exception with oversized line
    let result = write_lines(&mut screen_writer, &["Hello".to_owned(), "X".repeat(30)]);
    assert!(matches!(result, Err(Exception::Render(_))));

    clear_output(&mut screen_writer);

    // ScreenWriter should recover with a full screen-clearing re-render
    write(&mut screen_writer, &["Hello", "Fixed"]);

    let output = output(&screen_writer);
    assert_contains("Fixed", &output);
    // Verify the screen was cleared (full re-render with clear)
    assert_contains("\x1b[2J", &output);
}

#[rstest]
#[case::line_inside_the_frame(&["A", "B", "C"], vec!["A".to_owned(), "X".repeat(30), "C".to_owned()], State { line_count: 3, cursor_row: 1 })]
#[case::line_below_the_frame(&["A"], vec!["A".to_owned(), "B".to_owned(), "X".repeat(30)], State { line_count: 3, cursor_row: 2 })]
fn testStateAfterRenderExceptionDescribesTheScreen(
    #[case] previous_lines: &[&str],
    #[case] lines: Vec<String>,
    #[case] state: State,
) {
    let mut screen_writer = virtual_writer(20, 24);
    write(&mut screen_writer, previous_lines);

    let result = write_lines(&mut screen_writer, &lines);
    assert!(
        matches!(result, Err(Exception::Render(_))),
        "Expected RenderException was not thrown"
    );

    assert_eq!(screen_writer.get_state(), state);
}

#[test]
fn testRenderExceptionOnFirstChangedLine() {
    let mut screen_writer = virtual_writer(20, 24);

    // First render
    write(&mut screen_writer, &["Hello", "World"]);

    // The first changed line itself is oversized
    match write_lines(&mut screen_writer, &["X".repeat(30), "World".to_owned()]) {
        Err(Exception::Render(e)) => assert_eq!(e.get_line_number(), 0),
        other => panic!("Expected RenderException was not thrown: {other:?}"),
    }

    clear_output(&mut screen_writer);

    // ScreenWriter should recover with a full screen-clearing re-render
    write(&mut screen_writer, &["Recovered", "OK"]);

    let output = output(&screen_writer);
    assert_contains("Recovered", &output);
    assert_contains("OK", &output);
    assert_contains("\x1b[2J", &output);
}

#[rstest]
#[case::one_trailing_line_removed(&["A", "B", "C", "D", "E", "F"])]
#[case::three_trailing_lines_removed(&["A", "B", "C", "D"])]
#[case::two_leading_lines_removed(&["C", "D", "E", "F", "G"])]
#[case::all_but_one_line_removed(&["A"])]
fn testShrinkingOverflowingContentKeepsTheViewportAtTheBottom(#[case] shrunk: &[&str]) {
    let transcript: Vec<Vec<u8>> = (0..100)
        .map(|i| format!("transcript {i}").into_bytes())
        .collect();

    let mut writer = ScreenWriter::new(StubTerminal::new(
        20,
        5,
        false,
        Some(ScreenBuffer::new(20, 5)),
    ));

    write(
        &mut writer,
        &[
            transcript.clone(),
            lines(&["A", "B", "C", "D", "E", "F", "G"]),
        ]
        .concat(),
    );
    let scrollback = writer.terminal().screen().get_scrollback();
    writer.terminal_mut().output.clear();
    let all = [transcript, lines(shrunk)].concat();
    write(&mut writer, &all);

    // The terminal shows the last 5 lines of the content, whatever the shrink removed
    let terminal = writer.terminal();
    assert_eq!(
        rtrimmed(&terminal.screen().get_lines()),
        all[all.len() - 5..].to_vec()
    );
    assert_eq!(terminal.screen().get_scrollback(), scrollback);
    // Scrollback should be preserved
    assert_not_contains("\x1b[3J", &terminal.output);
    // Some terminals move a cleared screen into the scrollback
    assert_not_contains("\x1b[2J", &terminal.output);
    assert!(
        terminal
            .output
            .starts_with(&cat(&[SYNC_START, HIDE_CURSOR]))
    );
    assert!(terminal.output.ends_with(SYNC_END));
}

#[rstest]
#[case::three_lines_left_then_one_appended(&["L0", "L1", "L2"], &["L0", "L1", "L2", "L3"])]
#[case::one_line_left_then_edited(&["L0"], &["L0x"])]
#[case::nothing_left_then_two_lines(&[], &["M0", "M1"])]
fn testShrinkingOverflowingContentBelowTheScreenHeightKeepsTheRemainingLinesOnScreen(
    #[case] shrunk: &[&str],
    #[case] next: &[&str],
) {
    let mut writer = ScreenWriter::new(StubTerminal::new(
        20,
        5,
        false,
        Some(ScreenBuffer::new(20, 5)),
    ));
    write(&mut writer, &["L0", "L1", "L2", "L3", "L4", "L5", "L6"]);
    write(&mut writer, shrunk);

    assert_eq!(
        rtrimmed(&writer.terminal().screen().get_lines()),
        pad(lines(shrunk), 5)
    );

    write(&mut writer, next);

    let screen = writer.terminal().screen();
    assert_eq!(rtrimmed(&screen.get_lines()), pad(lines(next), 5));
    assert_eq!(rtrimmed(&screen.get_scrollback()), lines(&["L0", "L1"]));
}

#[rstest]
#[case::full_render(vec![], vec![cat(&[b"a", &marker(), b"b"])])]
#[case::differential_render(lines(&["ab", "cd"]), vec![b"ab".to_vec(), cat(&[b"c", &marker(), b"e"])])]
#[case::trailing_lines_deleted(lines(&["ab", "cd", "ef"]), vec![cat(&[b"a", &marker(), b"b"])])]
#[case::overheight_redraw(lines(&["a", "b", "c", "d", "e", "f"]), [lines(&["a", "b", "c", "d", "e"]), vec![cat(&[b"f", &marker(), b"g"])]].concat())]
fn testRestoresTheCursorBeforeEndingSynchronizedOutput(
    #[case] first: Vec<Vec<u8>>,
    #[case] second: Vec<Vec<u8>>,
) {
    let mut writer = virtual_writer(20, 5);
    write(&mut writer, &first);

    clear_output(&mut writer);
    write(&mut writer, &second);

    let output = output(&writer);

    assert!(output.starts_with(&cat(&[SYNC_START, HIDE_CURSOR])));
    assert!(output.ends_with(&cat(&[SHOW_CURSOR, SYNC_END])));
    assert_eq!(count(&output, SYNC_END), 1);
}

#[test]
fn testShrinkingOverflowingContentDoesNotReadUnchangedPrefix() {
    assert_unchanged_prefix_is_not_read(
        &["A", "B", "C", "D", "E", "F", "G"],
        &["A", "B", "C", "D", "E", "F"],
    );
}

#[test]
fn testGrowingOverflowingContentDoesNotReadUnchangedPrefix() {
    assert_unchanged_prefix_is_not_read(
        &["A", "B", "C", "D", "E", "F"],
        &["A", "B", "C", "D", "E", "F", "G"],
    );
}

/// Draws `before` then `after` below a transcript that must not be read
/// for the second frame.
fn assert_unchanged_prefix_is_not_read(before: &[&str], after: &[&str]) {
    let transcript = CountingLineBuffer::new(100);
    let mut writer = ScreenWriter::new(StubTerminal::new(20, 5, false, None));

    writer
        .write_frame(&after_transcript(&transcript, before))
        .unwrap();
    transcript.reset_read_count();
    writer
        .write_frame(&after_transcript(&transcript, after))
        .unwrap();

    assert_eq!(0, transcript.get_read_count());
}

#[rstest]
#[case::one_line_appended(l(0, 5), l(0, 6))]
#[case::two_lines_appended(l(0, 5), l(0, 7))]
#[case::last_line_edited(l(0, 6), [l(0, 5), lines(&["L6x"])].concat())]
fn testOverheightFrameKeepsTheViewportInSync(
    #[case] previous: Vec<Vec<u8>>,
    #[case] frame: Vec<Vec<u8>>,
) {
    let mut writer = ScreenWriter::new(StubTerminal::new(
        40,
        5,
        false,
        Some(ScreenBuffer::new(40, 5)),
    ));
    write(&mut writer, &previous);
    write(&mut writer, &frame);

    let expected = pad(frame[frame.len().saturating_sub(5)..].to_vec(), 5);

    assert_eq!(rtrimmed(&writer.terminal().screen().get_lines()), expected);
}

#[rstest]
#[case::grown_past_the_screen_at_once(vec![l(0, 4), l(0, 8)], l(0, 3), l(4, 8))]
#[case::grown_one_line_at_a_time(vec![l(0, 4), l(0, 5), l(0, 6), l(0, 7)], l(0, 2), l(3, 7))]
#[case::grown_by_more_than_a_screen(vec![l(0, 4), l(0, 14)], l(0, 9), l(10, 14))]
#[case::last_line_edited_while_growing(vec![l(0, 4), [l(0, 3), lines(&["L4x", "L5", "L6"])].concat()], lines(&["L0", "L1"]), lines(&["L2", "L3", "L4x", "L5", "L6"]))]
#[case::grown_while_already_overflowing(vec![l(0, 8), l(0, 10)], l(0, 5), l(6, 10))]
#[case::shrunk_and_regrown_repeatedly(vec![l(0, 6), l(0, 5), l(0, 6), l(0, 5), l(0, 6)], l(0, 1), l(2, 6))]
#[case::regrown_past_the_lines_already_in_the_scrollback(vec![l(0, 8), l(0, 6), l(0, 10)], l(0, 5), l(6, 10))]
#[case::grown_further_after_regrowing(vec![l(0, 6), l(0, 5), l(0, 6), l(0, 7)], l(0, 2), l(3, 7))]
#[case::shrunk_after_regrowing_past_the_lines_already_in_the_scrollback(vec![l(0, 8), l(0, 6), l(0, 10), l(0, 9)], l(0, 5), l(5, 9))]
#[case::shrunk_after_growing_while_overflowing(vec![l(0, 6), l(0, 8), l(0, 7)], l(0, 3), l(3, 7))]
#[case::regrown_after_shrinking_below_the_screen_height(vec![l(0, 6), l(0, 2), l(0, 6)], l(0, 1), l(2, 6))]
#[case::regrown_one_line_at_a_time_after_shrinking_below_the_screen_height(vec![l(0, 6), l(0, 2), l(0, 3), l(0, 4), l(0, 5), l(0, 6)], l(0, 1), l(2, 6))]
#[case::line_edited_after_coming_back_from_the_scrollback_then_regrown(vec![l(0, 6), l(0, 5), [lines(&["L0", "L1x"]), l(2, 6)].concat()], lines(&["L0", "L1", "L1x"]), l(2, 6))]
#[case::lines_removed_from_the_scrollback_then_others_appended(vec![l(0, 8), l(0, 1), lines(&["L0", "L1", "M2", "M3", "M4", "M5", "M6", "M7", "M8"])], [l(0, 3), lines(&["M2", "M3"])].concat(), lines(&["M4", "M5", "M6", "M7", "M8"]))]
#[case::line_edited_above_the_viewport_while_shrinking(vec![l(0, 8), [lines(&["L0x"]), l(1, 7)].concat()], [l(0, 3), lines(&["L0x", "L1", "L2"])].concat(), l(3, 7))]
fn testGrowingContentScrollsTheLinesLeavingTheViewportIntoTheScrollback(
    #[case] frames: Vec<Vec<Vec<u8>>>,
    #[case] expected_scrollback: Vec<Vec<u8>>,
    #[case] expected_screen: Vec<Vec<u8>>,
) {
    let mut writer = ScreenWriter::new(StubTerminal::new(
        20,
        5,
        false,
        Some(ScreenBuffer::new(20, 5)),
    ));
    for frame in &frames {
        write(&mut writer, frame);
    }

    let screen = writer.terminal().screen();
    assert_eq!(rtrimmed(&screen.get_scrollback()), expected_scrollback);
    assert_eq!(rtrimmed(&screen.get_lines()), expected_screen);
}

#[test]
fn testGrowingContentAfterAResetScrollsTheLinesLeavingTheViewportIntoTheScrollback() {
    let mut writer = ScreenWriter::new(StubTerminal::new(
        20,
        5,
        false,
        Some(ScreenBuffer::new(20, 5)),
    ));
    write(&mut writer, &l(0, 8));
    write(&mut writer, &l(0, 6));
    writer.reset();
    write(&mut writer, &l(0, 6));
    write(&mut writer, &l(0, 8));

    let screen = writer.terminal().screen();
    assert_eq!(rtrimmed(&screen.get_scrollback()), l(0, 3));
    assert_eq!(rtrimmed(&screen.get_lines()), l(4, 8));
}

#[test]
fn testCursorMarkerAboveTheViewportDoesNotMoveTheCursorOffTheScreen() {
    let mut lines_ = l(0, 9);
    lines_[2].extend(marker());

    let mut writer = ScreenWriter::new(StubTerminal::new(
        20,
        5,
        false,
        Some(ScreenBuffer::new(20, 5)),
    ));
    write(&mut writer, &lines_);
    lines_[9] = b"L9x".to_vec();
    write(&mut writer, &lines_);

    assert_eq!(
        rtrimmed(&writer.terminal().screen().get_lines()),
        lines(&["L5", "L6", "L7", "L8", "L9x"])
    );
}

/// `preg_replace('/\x1b\[[0-9;?]*[A-Za-z]|[\r\n]/', '', $output)`.
fn strip_controls(output: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < output.len() {
        if output[i..].starts_with(b"\x1b[") {
            let params = output[i + 2..]
                .iter()
                .take_while(|b| b.is_ascii_digit() || **b == b';' || **b == b'?')
                .count();
            if output
                .get(i + 2 + params)
                .is_some_and(u8::is_ascii_alphabetic)
            {
                i += 2 + params + 1;
                continue;
            }
        }
        if output[i] != b'\r' && output[i] != b'\n' {
            out.push(output[i]);
        }
        i += 1;
    }
    out
}

#[rstest]
#[case::grown(false, vec![l(0, 6), l(0, 7)], "L7")]
#[case::grown_on_a_virtual_terminal(true, vec![l(0, 6), l(0, 7)], "L7")]
#[case::last_line_edited_after_shrinking(false, vec![l(0, 6), l(0, 5), [l(0, 4), lines(&["L5x"])].concat()], "L5x")]
fn testChangingOverflowingContentOnlyWritesTheChangedLines(
    #[case] is_virtual: bool,
    #[case] frames: Vec<Vec<Vec<u8>>>,
    #[case] written: &str,
) {
    let mut writer = ScreenWriter::new(StubTerminal::new(20, 5, is_virtual, None));
    for frame in &frames {
        writer.terminal_mut().output.clear();
        write(&mut writer, frame);
    }

    assert_eq!(
        strip_controls(&writer.terminal().output),
        written.as_bytes()
    );
}

/// A step of `testFollowsTheRowsTermuxMovesOnAHeightChange()`: a frame, a
/// height change, or two height changes reported by a single SIGWINCH.
enum Step {
    Lines(Vec<Vec<u8>>),
    Rows(i64),
    Coalesced(i64, i64),
}

/// `trim()`.
fn is_blank(line: &[u8]) -> bool {
    line.iter().all(|b| b" \t\n\r\0\x0B".contains(b))
}

fn resize_like_termux(screen: &ScreenBuffer, width: i64, rows: i64) -> ScreenBuffer {
    let lines: Vec<Vec<u8>> = screen
        .get_scrollback()
        .iter()
        .map(|line| ansi_utils::strip_ansi_codes(line))
        .chain(screen.get_lines())
        .collect();
    let height = screen.get_height();
    let line_count = i64::try_from(lines.len()).expect("a count");
    let top = line_count - height;
    let cursor_row = screen.get_cursor_row();

    let mut shift = height - rows;
    if shift > 0 {
        let mut row = height - 1;
        while row > cursor_row {
            let line = &lines[usize::try_from(top + row).expect("a row")];
            if is_blank(line) {
                shift -= 1;
                if shift == 0 {
                    break;
                }
            }
            row -= 1;
        }
    } else {
        shift = -(rows - height).min(top);
    }

    let kept = usize::try_from(top + shift + rows).expect("a count");
    let mut resized = ScreenBuffer::new(width, rows);
    let mut content = lines.into_iter().take(kept).collect::<Vec<_>>();
    content.resize(kept, Vec::new());
    resized.write(&content.join(&b"\r\n"[..]));
    resized.write(format!("\x1b[{};1H", (cursor_row - shift).max(0) + 1).as_bytes());

    resized
}

/// A Termux case: its name, the steps, whether the last render is
/// coalesced, the expected scrollback and the expected screen.
type TermuxCase = (&'static str, Vec<Step>, bool, Vec<Vec<u8>>, Vec<Vec<u8>>);

#[expect(
    clippy::too_many_lines,
    reason = "the data provider of upstream's Termux test, one case per row"
)]
fn termux_steps() -> Vec<TermuxCase> {
    use Step::{Coalesced, Lines, Rows};
    let cursor = |line: &str| cat(&[line.as_bytes(), &marker()]);
    let blank = || vec![Vec::new()];

    vec![
        (
            "line removed while the screen is shorter",
            vec![Lines(l(1, 15)), Rows(12), Lines(l(1, 14)), Rows(20)],
            true,
            vec![],
            pad(l(1, 14), 20),
        ),
        (
            "content taller than the screen",
            vec![
                Lines(l(0, 29)),
                Rows(12),
                Rows(20),
                Lines(l(0, 30)),
                Rows(12),
                Lines([l(0, 27), lines(&["L28x"]), l(29, 30)].concat()),
                Rows(20),
                Lines(l(0, 28)),
                Rows(12),
                Rows(20),
            ],
            true,
            l(0, 8),
            l(9, 28),
        ),
        (
            "content taller than the screen shrunk while the screen is shorter",
            vec![
                Lines(l(0, 29)),
                Rows(12),
                Lines(l(0, 24)),
                Rows(20),
                Lines(l(0, 25)),
            ],
            true,
            l(0, 5),
            l(6, 25),
        ),
        (
            "blank rows below the cursor dropped on shrink",
            vec![
                Lines([l(0, 23), blank(), l(25, 29)].concat()),
                Rows(12),
                Lines([l(0, 23), blank(), l(25, 28), lines(&["L29x"])].concat()),
                Rows(20),
                Lines([l(0, 23), blank(), l(25, 30)].concat()),
            ],
            false,
            l(0, 10),
            [l(11, 23), blank(), l(25, 30)].concat(),
        ),
        (
            "blank row between non-blank rows below the cursor marker",
            vec![
                Lines([l(0, 19), vec![cursor("L20")], l(21, 23), blank(), l(25, 29)].concat()),
                Rows(12),
                Lines(
                    [
                        l(0, 19),
                        vec![cursor("L20")],
                        l(21, 23),
                        blank(),
                        l(25, 28),
                        lines(&["L29x"]),
                    ]
                    .concat(),
                ),
                Rows(20),
                Lines([l(0, 19), vec![cursor("L20")], l(21, 23), blank(), l(25, 30)].concat()),
            ],
            true,
            l(0, 10),
            [l(11, 23), blank(), l(25, 30)].concat(),
        ),
        (
            "cursor pushed above the screen on shrink",
            vec![
                Lines([lines(&["L0"]), vec![cursor("L1")], l(2, 19)].concat()),
                Rows(12),
                Lines(
                    [
                        lines(&["L0"]),
                        vec![cursor("L1")],
                        l(2, 18),
                        lines(&["L19x"]),
                    ]
                    .concat(),
                ),
            ],
            false,
            l(0, 7),
            [l(8, 18), lines(&["L19x"])].concat(),
        ),
        (
            "coalesced shrinks with a blank row between non-blank rows below the cursor marker",
            vec![
                Lines([l(0, 19), vec![cursor("L20")], l(21, 23), blank(), l(25, 29)].concat()),
                Coalesced(16, 12),
                Lines(
                    [
                        l(0, 19),
                        vec![cursor("L20")],
                        l(21, 23),
                        blank(),
                        l(25, 28),
                        lines(&["L29x"]),
                    ]
                    .concat(),
                ),
                Rows(20),
            ],
            true,
            l(0, 9),
            [l(10, 23), blank(), l(25, 28), lines(&["L29x"])].concat(),
        ),
        (
            "coalesced shrinks with blank rows at the bottom only",
            vec![
                Lines([l(0, 25), vec![cursor("L26")], blank(), blank(), blank()].concat()),
                Coalesced(16, 12),
                Lines([l(0, 25), vec![cursor("L26x")], blank(), blank(), blank()].concat()),
                Rows(20),
            ],
            false,
            l(0, 9),
            [l(10, 25), lines(&["L26x", "", "", ""])].concat(),
        ),
        (
            "content drawn after an empty frame",
            vec![
                Lines(l(1, 15)),
                Rows(12),
                Lines(l(1, 30)),
                Lines(vec![]),
                Lines(lines(&["M1", "M2", "M3", "M4", "M5"])),
                Rows(20),
            ],
            true,
            vec![],
            pad(lines(&["M1", "M2", "M3", "M4", "M5"]), 20),
        ),
    ]
}

#[rstest]
#[case::line_removed_while_the_screen_is_shorter(0)]
#[case::content_taller_than_the_screen(1)]
#[case::content_taller_than_the_screen_shrunk_while_the_screen_is_shorter(2)]
#[case::blank_rows_below_the_cursor_dropped_on_shrink(3)]
#[case::blank_row_between_non_blank_rows_below_the_cursor_marker(4)]
#[case::cursor_pushed_above_the_screen_on_shrink(5)]
#[case::coalesced_shrinks_with_a_blank_row_between_non_blank_rows_below_the_cursor_marker(6)]
#[case::coalesced_shrinks_with_blank_rows_at_the_bottom_only(7)]
#[case::content_drawn_after_an_empty_frame(8)]
fn testFollowsTheRowsTermuxMovesOnAHeightChange(#[case] case: usize) {
    let cases = termux_steps();
    assert_eq!(cases.len(), 9);
    {
        let (name, steps, repaints, expected_scrollback, expected_screen) =
            cases.into_iter().nth(case).expect("a case");
        let mut steps = steps.into_iter();
        let Some(Step::Lines(mut lines_)) = steps.next() else {
            panic!("{name}: the first step is a frame");
        };

        let mut writer = ScreenWriter::new(StubTerminal::new(
            20,
            20,
            false,
            Some(ScreenBuffer::new(20, 20)),
        ));
        write(&mut writer, &lines_);
        writer.terminal_mut().output.clear();
        for step in steps {
            match step {
                Step::Rows(rows) => {
                    let terminal = writer.terminal_mut();
                    terminal.screen = Some(resize_like_termux(terminal.screen(), 20, rows));
                    let previous_rows = terminal.rows;
                    writer.follow_termux_height_change(previous_rows, rows);
                    writer.terminal_mut().rows = rows;
                }
                // Two height changes, "16>12", reported by a single SIGWINCH
                Step::Coalesced(intermediate, rows) => {
                    let terminal = writer.terminal_mut();
                    let screen = resize_like_termux(terminal.screen(), 20, intermediate);
                    terminal.screen = Some(resize_like_termux(&screen, 20, rows));
                    let previous_rows = terminal.rows;
                    writer.follow_termux_height_change(previous_rows, rows);
                    writer.terminal_mut().rows = rows;
                }
                Step::Lines(frame) => lines_ = frame,
            }
            write(&mut writer, &lines_);
        }

        let terminal = writer.terminal();
        assert_eq!(
            crate::support::contains(&terminal.output, "\x1b[2J"),
            repaints,
            "{name}"
        );
        assert_eq!(
            rtrimmed(&terminal.screen().get_scrollback()),
            expected_scrollback,
            "{name}"
        );
        assert_eq!(
            rtrimmed(&terminal.screen().get_lines()),
            expected_screen,
            "{name}"
        );
    }
}
