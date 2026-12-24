//! `CursorTest`, with upstream's names and assertions.
//!
//! Upstream: symfony/console Tests/CursorTest.php

#![expect(
    clippy::expect_used,
    reason = "a helper's failed step is a test failure"
)]

use std::io::IsTerminal;

use php2rs_rustfony_console::cursor::Cursor;
use php2rs_rustfony_console::exception::Result;
use php2rs_rustfony_console::output::output::{StreamOutput, VERBOSITY_NORMAL};

use crate::question_helper::{Output, contents};

/// `getOutputStream()`.
fn get_output_stream() -> Output {
    StreamOutput::new(Vec::new(), false, VERBOSITY_NORMAL, None, None)
}

#[track_caller]
fn check(expected: &str, act: impl FnOnce(&mut Cursor<'_>) -> Result<()>) {
    let mut output = get_output_stream();
    let mut cursor = Cursor::new(&mut output, None);
    act(&mut cursor).expect("cursor");
    assert_eq!(expected, contents(&mut output));
}

#[test]
fn testMoveUpOneLine() {
    check("\x1b[1A", |c| c.move_up(1).map(|_| ()));
}

#[test]
fn testMoveUpMultipleLines() {
    check("\x1b[12A", |c| c.move_up(12).map(|_| ()));
}

#[test]
fn testMoveDownOneLine() {
    check("\x1b[1B", |c| c.move_down(1).map(|_| ()));
}

#[test]
fn testMoveDownMultipleLines() {
    check("\x1b[12B", |c| c.move_down(12).map(|_| ()));
}

#[test]
fn testMoveLeftOneLine() {
    check("\x1b[1D", |c| c.move_left(1).map(|_| ()));
}

#[test]
fn testMoveLeftMultipleLines() {
    check("\x1b[12D", |c| c.move_left(12).map(|_| ()));
}

#[test]
fn testMoveRightOneLine() {
    check("\x1b[1C", |c| c.move_right(1).map(|_| ()));
}

#[test]
fn testMoveRightMultipleLines() {
    check("\x1b[12C", |c| c.move_right(12).map(|_| ()));
}

#[test]
fn testMoveToColumn() {
    check("\x1b[6G", |c| c.move_to_column(6).map(|_| ()));
}

#[test]
fn testMoveToPosition() {
    check("\x1b[17;18H", |c| c.move_to_position(18, 16).map(|_| ()));
}

#[test]
fn testClearLine() {
    check("\x1b[2K", |c| c.clear_line().map(|_| ()));
}

#[test]
fn testSavePosition() {
    check("\x1b7", |c| c.save_position().map(|_| ()));
}

#[test]
fn testHide() {
    check("\x1b[?25l", |c| c.hide().map(|_| ()));
}

#[test]
fn testShow() {
    check("\x1b[?25h\x1b[?0c", |c| c.show().map(|_| ()));
}

#[test]
fn testRestorePosition() {
    check("\x1b8", |c| c.restore_position().map(|_| ()));
}

#[test]
fn testClearOutput() {
    check("\x1b[0J", |c| c.clear_output().map(|_| ()));
}

#[test]
fn testGetCurrentPosition() {
    let mut output = get_output_stream();
    let mut cursor = Cursor::new(&mut output, None);

    cursor.move_to_position(10, 10).expect("move");
    let position = cursor.get_current_position().expect("position");

    assert_eq!("\x1b[11;10H", contents(&mut output));

    // (bool) @proc_open('echo 1 >/dev/null', [/dev/tty ...])
    let is_tty_supported = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .is_ok();
    let is_stream_tty_supported = cfg!(unix) && std::io::stdout().is_terminal();

    if is_tty_supported != is_stream_tty_supported {
        eprintln!("skipped: TTY probing is inconsistent in this environment.");
        return;
    }

    if is_tty_supported {
        // When tty is supported, we can't validate the exact cursor position since it depends where the cursor is when the test runs.
        // Instead we just make sure that it doesn't return 1,1
        assert_ne!([1, 1], position);
    } else {
        assert_eq!([1, 1], position);
    }
}
