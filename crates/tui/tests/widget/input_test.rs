//! Upstream: symfony/tui Tests/Widget/InputTest.php

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use php2rs_rustfony_tui::Tui;
use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::event::{CancelEvent, ChangeEvent, SubmitEvent};
use php2rs_rustfony_tui::render::RenderContext;
use php2rs_rustfony_tui::terminal::{SharedTerminal, VirtualTerminal};
use php2rs_rustfony_tui::widget::{InputCallback, InputWidget, Widget, WidgetRef};
use rstest::rstest;

use crate::support::{assert_contains, assert_not_contains};

fn render(input: &InputWidget, columns: i64) -> Vec<Vec<u8>> {
    input.render(&RenderContext::new(columns, 24)).unwrap()
}

#[test]
fn testRenderEmpty() {
    let input = InputWidget::new();
    let lines = render(&input, 40);

    assert_eq!(1, lines.len());
    assert_contains(">", &lines[0]);
}

#[test]
fn testRenderWithEmptyPrompt() {
    let input = InputWidget::new();
    input.set_prompt("");
    input.set_value("Hello");
    let lines = render(&input, 40);

    assert_eq!(1, lines.len());
    // Full width available for text, no prompt prefix
    assert_eq!(40, AnsiUtils::visible_width(&lines[0]));
    let stripped = AnsiUtils::strip_ansi_codes(&lines[0]);
    assert_not_contains("> ", &stripped[..2.min(stripped.len())]);
}

// Regression: prompt width was calculated with strlen(), which returns
// byte count instead of visible column width, breaking layout for
// multi-byte prompts.
//
// @see https://github.com/fabpot/into-the-void/issues/280
#[rstest]
#[case::plain_text("Email: ", "test@example.com")]
#[case::emoji_multi_byte_width("🔍 ", "search term")]
#[case::ansi_styled("\x1b[1m> \x1b[0m", "styled")]
#[case::cjk_characters("検索: ", "query")]
fn testRenderWithPrompt(#[case] prompt: &str, #[case] value: &str) {
    let input = InputWidget::new();
    input.set_prompt(prompt);
    input.set_value(value);
    let lines = render(&input, 40);

    assert_eq!(1, lines.len());
    assert_eq!(40, AnsiUtils::visible_width(&lines[0]));
    assert_contains(value, AnsiUtils::strip_ansi_codes(&lines[0]));
}

#[test]
fn testRenderWithValue() {
    let input = InputWidget::new();
    input.set_value("Hello");
    let lines = render(&input, 40);

    // The value is rendered with the first char in inverse video (cursor)
    // So we check for "ello" (rest of word) and the line contains the value
    assert_contains("ello", &lines[0]);
}

#[test]
fn testTypeKittyKeypadKeys() {
    let input = InputWidget::new();

    // Keypad 4, 2, a key release, then keypad Home before typing x
    for data in [
        "\x1b[57403u",
        "\x1b[57401u",
        "\x1b[57401;1:3u",
        "\x1b[57423u",
        "x",
    ] {
        input.handle_input(data.as_bytes());
    }

    assert_eq!(b"x42", input.get_value().as_slice());
}

#[test]
fn testTypeKeysInTheXtermFormat() {
    let input = InputWidget::new();

    // Shift+E, ", Shift+A, Shift+Backspace, then Ctrl+A before typing Shift+X
    for data in [
        "\x1b[27;2;69~",
        "\x1b[27;2;34~",
        "\x1b[27;2;65~",
        "\x1b[27;2;127~",
        "\x1b[27;5;97~",
        "\x1b[27;2;88~",
    ] {
        input.handle_input(data.as_bytes());
    }

    assert_eq!(b"XE\"", input.get_value().as_slice());
}

#[test]
fn testTypeCharacter() {
    let input = InputWidget::new();
    input.handle_input(b"H");
    input.handle_input(b"i");

    assert_eq!(b"Hi", input.get_value().as_slice());
}

#[test]
fn testBackspace() {
    let input = InputWidget::new();
    input.set_value("Hello");
    // Move cursor to end first (Ctrl+E)
    input.handle_input(b"\x05");
    input.handle_input(b"\x7f"); // Backspace

    assert_eq!(b"Hell", input.get_value().as_slice());
}

#[test]
fn testOnSubmitCallback() {
    let (input, tui) = createInputWithTui();

    let submitted: Rc<RefCell<Option<Vec<u8>>>> = Rc::default();
    let seen = Rc::clone(&submitted);
    tui.add_listener(
        move |e: &mut SubmitEvent| {
            seen.replace(Some(e.get_value().to_vec()));
        },
        0,
    );

    input.set_value("test");
    input.handle_input(b"\r"); // Enter

    assert_eq!(Some(b"test".to_vec()), submitted.take());
}

#[test]
fn testOnCancelCallback() {
    let (input, tui) = createInputWithTui();

    let cancelled = Rc::new(Cell::new(false));
    let seen = Rc::clone(&cancelled);
    tui.add_listener(
        move |_: &mut CancelEvent| {
            seen.set(true);
        },
        0,
    );

    input.handle_input(b"\x1b"); // Escape

    assert!(cancelled.get());
}

#[test]
fn testOnInputCallbackConsumesEvent() {
    let input = InputWidget::new();

    let intercepted = Rc::new(Cell::new(false));
    let seen = Rc::clone(&intercepted);
    let callback: InputCallback = Rc::new(move |data: &[u8]| -> bool {
        if b"x" == data {
            seen.set(true);

            return true;
        }

        false
    });
    input.on_input(Some(callback));

    input.handle_input(b"x");
    assert!(intercepted.get());
    assert_eq!(
        b"",
        input.get_value().as_slice(),
        "Consumed input should not be typed"
    );
}

#[test]
fn testOnInputCallbackPassesThrough() {
    let input = InputWidget::new();

    input.on_input(Some(Rc::new(|data: &[u8]| -> bool { b"x" == data })));

    input.handle_input(b"y");
    assert_eq!(
        b"y",
        input.get_value().as_slice(),
        "Non-consumed input should be typed"
    );
}

#[test]
fn testCursorMovement() {
    let input = InputWidget::new();
    input.set_value("Hello");

    // Move to start
    input.handle_input(b"\x01"); // Ctrl+A

    // Type at start
    input.handle_input(b"X");

    assert_eq!(b"XHello", input.get_value().as_slice());
}

#[test]
fn testDeleteWordBackwardWithAltBackspace() {
    let input = InputWidget::new();
    input.set_value("hello world");
    // Move cursor to end
    input.handle_input(b"\x05"); // Ctrl+E
    // Alt+Backspace (legacy: ESC + DEL)
    input.handle_input(b"\x1b\x7f");

    assert_eq!(b"hello ", input.get_value().as_slice());
}

#[test]
fn testDeleteWordBackwardWithCtrlW() {
    let input = InputWidget::new();
    input.set_value("hello world");
    // Move cursor to end
    input.handle_input(b"\x05"); // Ctrl+E
    // Ctrl+W
    input.handle_input(b"\x17");

    assert_eq!(b"hello ", input.get_value().as_slice());
}

#[test]
fn testDeleteToEnd() {
    let input = InputWidget::new();
    input.set_value("Hello World");

    // Move to position 5 (after "Hello")
    input.handle_input(b"\x01"); // Start
    for _ in 0..5 {
        input.handle_input(b"\x1b[C"); // Right arrow
    }

    // Delete to end
    input.handle_input(b"\x0b"); // Ctrl+K

    assert_eq!(b"Hello", input.get_value().as_slice());
}

#[test]
fn testRenderLineWidth() {
    let input = InputWidget::new();
    input.set_value("Some text");
    let width = 40;
    let lines = render(&input, width);

    assert_eq!(40, AnsiUtils::visible_width(&lines[0]));
}

#[test]
fn testFocusable() {
    let input = InputWidget::new();

    assert!(!input.is_focused());

    input.set_focused(true);
    assert!(input.is_focused());

    input.set_focused(false);
    assert!(!input.is_focused());
}

#[test]
fn testOnChangeCallback() {
    let (input, tui) = createInputWithTui();

    let changed_value: Rc<RefCell<Option<Vec<u8>>>> = Rc::default();
    let seen = Rc::clone(&changed_value);
    tui.add_listener(
        move |e: &mut ChangeEvent| {
            seen.replace(Some(e.get_value().to_vec()));
        },
        0,
    );

    input.handle_input(b"X");

    assert_eq!(Some(b"X".to_vec()), changed_value.take());
}

// UTF-8 REGRESSION TESTS - Prevent invalid multi-byte character handling.
// These tests ensure that cursor positioning and text manipulation
// always work with complete graphemes, not byte boundaries.
//
// @see https://github.com/fabpot/into-the-void/issues/XXX
#[test]
fn testUtf8BackspaceAfterSetValue() {
    // Regression: setValue() was using min() for cursor, keeping it at 0
    let input = InputWidget::new();
    input.set_value("café");
    input.handle_input(b"\x7f"); // Backspace

    assert_eq!(b"caf", input.get_value().as_slice());
    // Verify no invalid UTF-8
    assertValidUtf8(&input.get_value(), "Value should be valid UTF-8");
}

#[test]
fn testUtf8CursorMovementLeft() {
    // Regression: moveCursorLeft used byte decrement, could land mid-character
    let input = InputWidget::new();
    input.set_value("café");
    input.handle_input(b"\x1b[D"); // Left arrow
    input.handle_input(b"\x7f"); // Backspace (delete char before cursor)

    assert_eq!("caé".as_bytes(), input.get_value().as_slice());
}

#[test]
fn testUtf8MultipleBackspaces() {
    let input = InputWidget::new();
    input.set_value("café");

    // Delete all characters one by one
    input.handle_input(b"\x7f");
    assert_eq!(b"caf", input.get_value().as_slice());

    input.handle_input(b"\x7f");
    assert_eq!(b"ca", input.get_value().as_slice());

    input.handle_input(b"\x7f");
    assert_eq!(b"c", input.get_value().as_slice());

    input.handle_input(b"\x7f");
    assert_eq!(b"", input.get_value().as_slice());
}

#[test]
fn testUtf8TypeMultibyte() {
    let input = InputWidget::new();
    input.handle_input(b"h");
    input.handle_input(b"i");
    input.handle_input("é".as_bytes());
    input.handle_input(b"s");

    assert_eq!("hiés".as_bytes(), input.get_value().as_slice());
}

/// `utf8DeleteRangeProvider()`.
#[rstest]
#[case::delete_to_start_from_middle(&["\x01", "\x1b[C", "\x1b[C", "\x15"], "fé")]
#[case::delete_to_end_from_start(&["\x01", "\x0b"], "")]
fn testUtf8DeleteRange(#[case] inputs: &[&str], #[case] expected: &str) {
    let input = InputWidget::new();
    input.set_value("café");

    for key in inputs {
        input.handle_input(key.as_bytes());
    }

    assert_eq!(expected.as_bytes(), input.get_value().as_slice());
}

#[test]
fn testUtf8WordMovement() {
    let input = InputWidget::new();
    input.set_value("hello café");
    // Move to end
    input.handle_input(b"\x05"); // Ctrl+E (end)

    // Delete to start should delete everything
    input.handle_input(b"\x15"); // Ctrl+U (delete to start)
    assert_eq!(b"", input.get_value().as_slice());
}

#[test]
fn testUtf8ControlCharactersIgnored() {
    // Verify that only printable characters are inserted
    let input = InputWidget::new();
    input.handle_input(b"h");
    input.handle_input(b"e");
    input.handle_input(b"\x00"); // NULL byte - should be ignored
    input.handle_input(b"l");

    assert_eq!(b"hel", input.get_value().as_slice());
}

#[test]
fn testInvalidUtf8BytesAreIgnored() {
    let changes = Rc::new(Cell::new(0));
    let input = InputWidget::new();
    let seen = Rc::clone(&changes);
    input.on_change(move |_| {
        seen.set(seen.get() + 1);
    });
    input.handle_input(b"a");
    input.handle_input(b"\xff");
    input.handle_input(b"\xc3");
    input.handle_input(b"\xe9b");

    assert_eq!(b"ab", input.get_value().as_slice());
    assert_eq!(2, changes.get());
}

/// `utf8DeletionProvider()`.
#[rstest]
#[case::latin_accent("café", "caf")]
#[case::multiple_accents("café naïve", "café naïv")]
#[case::emoji("hello👋", "hello")]
#[case::japanese("日本", "日")]
#[case::chinese("中文", "中")]
#[case::korean("한글", "한")]
#[case::mixed_latin_emoji("hi👋bye", "hi👋by")]
#[case::mixed_scripts("café日本", "café日")]
fn testUtf8Deletion(#[case] initial: &str, #[case] expected: &str) {
    let widget = InputWidget::new();
    widget.set_value(initial);
    widget.handle_input(b"\x7f");
    assert_eq!(expected.as_bytes(), widget.get_value().as_slice());
    assertValidUtf8(&widget.get_value(), "");
}

// Regression: render() used single-byte array access to extract the cursor
// character, splitting multi-byte UTF-8 characters.
//
// @see https://github.com/fabpot/into-the-void/issues/268
#[test]
fn testRenderDoesNotSplitMultiByteCharacterAtCursor() {
    let input = InputWidget::new();
    input.set_value("café");

    // Cursor is at end (byte offset 5), move left to land on 'é'
    input.handle_input(b"\x1b[D"); // Left arrow

    let lines = render(&input, 40);
    let stripped = AnsiUtils::strip_ansi_codes(&lines[0]);

    // The rendered line must contain valid UTF-8 (no broken bytes)
    assertValidUtf8(&stripped, "Rendered line contains invalid UTF-8");
    // 'é' should appear intact, not split into broken bytes
    assert_contains("é", &stripped);
}

// @see https://github.com/fabpot/into-the-void/issues/268
#[test]
fn testRenderDoesNotSplitEmojiAtCursor() {
    let input = InputWidget::new();
    input.set_value("hi👋");

    // Cursor is at end, move left to land on the emoji
    input.handle_input(b"\x1b[D"); // Left arrow

    let lines = render(&input, 40);
    let stripped = AnsiUtils::strip_ansi_codes(&lines[0]);

    assertValidUtf8(&stripped, "Rendered line contains invalid UTF-8");
    assert_contains("👋", &stripped);
}

#[test]
fn testRenderScrollingWithCJKCharacters() {
    let input = InputWidget::new();
    // CJK characters are 2 columns wide each; 10 chars = 20 columns display width
    input.set_value("日本語漢字中文韓國語言");

    // Render with width 12 (prompt "> " = 2 cols, available = 10)
    // Only 5 CJK chars fit (5 × 2 = 10 columns)
    let lines = render(&input, 12);
    let stripped = AnsiUtils::strip_ansi_codes(&lines[0]);

    assertValidUtf8(&stripped, "Rendered line contains invalid UTF-8");
    assert_eq!(12, AnsiUtils::visible_width(&lines[0]));
}

#[test]
fn testRenderWithPromptWiderThanAvailableColumns() {
    // When prompt is wider than available columns, it should be truncated
    // to the column width, not returned verbatim.
    let input = InputWidget::new();
    input.set_prompt("This prompt is way too long to fit: ");
    input.set_value("hidden");

    let columns = 10;
    let lines = render(&input, columns);

    assert_eq!(1, lines.len());
    assert_eq!(10, AnsiUtils::visible_width(&lines[0]));
    // The truncated prompt should be a prefix of the original
    let stripped = AnsiUtils::strip_ansi_codes(&lines[0]);
    assert!(
        stripped.starts_with(b"This"),
        "{}",
        String::from_utf8_lossy(&stripped)
    );
}

#[test]
fn testRenderWithPromptWiderThanAvailableColumnsEmptyPrompt() {
    let input = InputWidget::new();
    input.set_prompt("");
    input.set_value("hello");

    let lines = render(&input, 5);

    assert_eq!(1, lines.len());
    assert_eq!(5, AnsiUtils::visible_width(&lines[0]));
}

#[test]
fn testRenderScrollingWithMixedWidthCharacters() {
    let input = InputWidget::new();
    // Mix of ASCII (1 col), accented (1 col), CJK (2 col), emoji (2 col)
    input.set_value("café日本👋hello世界🎉test");

    // Move cursor to middle
    input.handle_input(b"\x01"); // Home
    for _ in 0..6 {
        input.handle_input(b"\x1b[C"); // Right arrow
    }

    let lines = render(&input, 15);
    let stripped = AnsiUtils::strip_ansi_codes(&lines[0]);

    assertValidUtf8(&stripped, "Rendered line contains invalid UTF-8");
    assert!(AnsiUtils::visible_width(&lines[0]) <= 15);
}

#[test]
fn testPastedEscapeSequencesAreStripped() {
    let input = InputWidget::new();
    input.handle_input(b"\x1b[200~before\x1b]0;title\x07\x1b[31mafter\x1b[201~");

    assert_eq!(b"before]0;title[31mafter", input.get_value().as_slice());
    assert_not_contains("\x1b", input.get_value());
    assert_not_contains("\x07", input.get_value());
    assert_not_contains("\x1b", &render(&input, 80)[0]);
}

#[test]
fn testPastedCtrlLetterKeysAreDecodedBeforeBeingRemoved() {
    let input = InputWidget::new();
    input.handle_input(b"\x1b[200~a\x1b[106;5ub\x1b[201~");

    assert_eq!(b"ab", input.get_value().as_slice());
}

#[test]
fn testPastedNewlinesAndControlBytesAreRemoved() {
    let input = InputWidget::new();
    input.handle_input(b"\x1b[200~a\r\nb\x00c\x1b[201~");

    assert_eq!(b"abc", input.get_value().as_slice());
}

#[test]
fn testSetValueRemovesNewlines() {
    let input = InputWidget::new();
    input.set_value("a\nb\r\nc\rd");

    assert_eq!(b"abcd", input.get_value().as_slice());
    assert_eq!(1, render(&input, 80).len());
}

#[test]
fn testPasteThatSanitizesToNothingIsIgnored() {
    let changes = Rc::new(Cell::new(0));
    let input = InputWidget::new();
    let seen = Rc::clone(&changes);
    input.on_change(move |_| {
        seen.set(seen.get() + 1);
    });
    input.handle_input(b"\x1b[200~\x1b[201~");
    input.handle_input(b"\x1b[200~\n\x1b[201~");

    assert_eq!(b"", input.get_value().as_slice());
    assert_eq!(0, changes.get());
}

#[test]
fn testEmptyInputChunkIsIgnored() {
    let changes = Rc::new(Cell::new(0));
    let input = InputWidget::new();
    input.set_value("hello");
    let seen = Rc::clone(&changes);
    input.on_change(move |_| {
        seen.set(seen.get() + 1);
    });

    input.handle_input(b"");

    assert_eq!(b"hello", input.get_value().as_slice());
    assert_eq!(0, changes.get(), "An empty chunk is not a keystroke.");
}

fn assertValidUtf8(value: &[u8], message: &str) {
    assert!(
        std::str::from_utf8(value).is_ok(),
        "{}",
        if message.is_empty() {
            "Value should be valid UTF-8"
        } else {
            message
        }
    );
}

fn createInputWithTui() -> (Rc<InputWidget>, Rc<Tui>) {
    let terminal: SharedTerminal = Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false)));
    let tui = Tui::new(terminal);
    let input = InputWidget::new();
    let widget: WidgetRef = input.clone();
    tui.add(widget);

    (input, tui)
}
