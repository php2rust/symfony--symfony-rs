//! Upstream: symfony/tui Tests/Widget/EditorTest.php

use std::cell::RefCell;
use std::rc::Rc;

use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::event::{
    ChangeEvent, PasteCompletedEvent, PasteStartedEvent, SubmitEvent,
};
use php2rs_rustfony_tui::render::{RenderContext, Renderer};
use php2rs_rustfony_tui::style::{Style, StyleSheet, StyleSheetHooks};
use php2rs_rustfony_tui::terminal::{SharedTerminal, VirtualTerminal};
use php2rs_rustfony_tui::widget::editor::PasteMarker;
use php2rs_rustfony_tui::widget::{
    ContainerWidget, EditorWidget, VerticallyExpandableInterface, Widget, WidgetRef,
};
use php2rs_rustfony_tui::{Tui, TuiOptions};
use rstest::rstest;

use crate::support::{assert_contains, assert_not_contains, position};

fn render(editor: &EditorWidget, columns: i64, rows: i64) -> Vec<Vec<u8>> {
    editor.render(&RenderContext::new(columns, rows)).unwrap()
}

#[test]
fn testRenderEmpty() {
    let editor = EditorWidget::new();
    let lines = render(&editor, 40, 24);

    // An empty editor renders a border + the cursor line (top border + content + bottom border)
    assert_eq!(3, lines.len());
}

#[test]
fn testExpandVerticallyTakesTheNamedArgumentOfItsInterface() {
    let editor = EditorWidget::new();
    VerticallyExpandableInterface::expand_vertically(&*editor, true);

    assert!(editor.is_vertically_expanded());
}

#[test]
fn testTypeCharacter() {
    let editor = EditorWidget::new();
    editor.handle_input(b"H");
    editor.handle_input(b"i");

    assert_eq!(b"Hi".as_slice(), editor.get_text());
}

#[test]
fn testBackspace() {
    let editor = EditorWidget::new();
    editor.set_text("Hello");

    // Move cursor to end
    editor.handle_input(b"\x1b[F"); // End key
    editor.handle_input(b"\x7f"); // Backspace

    assert_eq!(b"Hell".as_slice(), editor.get_text());
}

#[rstest]
#[case::alt_backspace_legacy_esc_del("\x1b\x7f", "Alt+Backspace")]
#[case::ctrl_w("\x17", "Ctrl+W")]
#[case::alt_backspace_kitty_protocol("\x1b[127;3u", "Kitty Alt+Backspace")]
fn testDeleteWordBackward(#[case] key_sequence: &str, #[case] description: &str) {
    let editor = EditorWidget::new();
    editor.set_text("hello world");

    editor.handle_input(b"\x1b[F"); // End key
    editor.handle_input(key_sequence.as_bytes());

    assert_eq!(b"hello ".as_slice(), editor.get_text(), "{description}");
}

#[test]
fn testEnterCreatesNewLine() {
    let editor = EditorWidget::new();
    editor.set_text("Hello");
    // Move cursor to end using Ctrl+E
    editor.handle_input(b"\x05");
    // Shift+Enter for new line (using Kitty protocol sequence)
    editor.handle_input(b"\x1b[13;2u");

    assert_contains("\n", editor.get_text());
}

#[test]
fn testOnChangeCallback() {
    let (editor, tui) = createEditorWithTui();

    let changed_text: Rc<RefCell<Option<Vec<u8>>>> = Rc::default();
    let seen = Rc::clone(&changed_text);
    tui.add_listener(
        move |e: &mut ChangeEvent| {
            seen.replace(Some(e.get_value().to_vec()));
        },
        0,
    );

    editor.handle_input(b"X");

    assert_eq!(Some(b"X".to_vec()), changed_text.take());
}

#[test]
fn testPasteLifecycleEventsAreDispatchedWhilePasteIsReceived() {
    let terminal = Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false)));
    let tui = Tui::new(terminal.clone());
    let editor = EditorWidget::new();
    let editor_ref: WidgetRef = editor.clone();
    let events = Rc::new(RefCell::new(Vec::new()));

    tui.add(editor_ref.clone());
    tui.set_focus(Some(&editor_ref));
    let sink = Rc::clone(&events);
    tui.add_listener(
        move |_: &mut PasteStartedEvent| sink.borrow_mut().push("started"),
        0,
    );
    let sink = Rc::clone(&events);
    tui.add_listener(
        move |_: &mut PasteCompletedEvent| sink.borrow_mut().push("completed"),
        0,
    );
    tui.start();

    VirtualTerminal::simulate_input_shared(&terminal, b"\x1b[200~Hello");

    assert_eq!(["started"], **events.borrow());
    assert_eq!(b"", &editor.get_text()[..]);

    VirtualTerminal::simulate_input_shared(&terminal, b" World\x1b[201~");

    assert_eq!(["started", "completed"], **events.borrow());
    assert_eq!(b"Hello World", &editor.get_text()[..]);

    tui.stop();
}

#[test]
fn testFocusable() {
    let editor = EditorWidget::new();

    assert!(!editor.is_focused());

    editor.set_focused(true);
    assert!(editor.is_focused());

    editor.set_focused(false);
    assert!(!editor.is_focused());
}

#[test]
fn testRenderWithinWidth() {
    let editor = EditorWidget::new();
    editor.set_text("Line 1\nLine 2\nLine 3");

    let width = 40;
    let lines = render(&editor, width, 24);

    for (i, line) in lines.iter().enumerate() {
        let line_width = AnsiUtils::visible_width(line);
        assert!(
            line_width <= 40,
            "Line {i} exceeds width: {line_width} > {width}"
        );
    }
}

#[test]
fn testMinVisibleLinesShowsEmptyRows() {
    let editor = EditorWidget::new();
    editor.set_min_visible_lines(4);

    // The borders and 4 rows
    assert_eq!(6, render(&editor, 40, 24).len());
}

#[test]
fn testMinVisibleLinesCountWrappedRows() {
    let editor = EditorWidget::new();
    editor.set_min_visible_lines(3).set_text("x".repeat(30));

    // The borders, the 2 rows of the line and 1 empty row
    assert_eq!(5, render(&editor, 20, 24).len());
}

#[test]
fn testCursorMovement() {
    let editor = EditorWidget::new();
    editor.set_text("Hello");

    // Move to start
    editor.handle_input(b"\x01"); // Ctrl+A (home)

    // Type at start
    editor.handle_input(b"X");

    assert_eq!(b"XHello".as_slice(), editor.get_text());
}

#[test]
fn testDeleteToEnd() {
    let editor = EditorWidget::new();
    editor.set_text("Hello World");

    // Move to start then right 5 times (after "Hello")
    editor.handle_input(b"\x01"); // Start
    for _ in 0..5 {
        editor.handle_input(b"\x1b[C"); // Right arrow
    }

    // Delete to end
    editor.handle_input(b"\x0b"); // Ctrl+K

    assert_eq!(b"Hello".as_slice(), editor.get_text());
}

#[test]
fn testTypeKittyKeypadKeys() {
    let (editor, tui) = createEditorWithTui();
    tui.start();
    let editor_ref: WidgetRef = editor.clone();
    tui.set_focus(Some(&editor_ref));

    // Keypad 1, 2, +, a key release, then Left before typing x
    for data in [
        "\x1b[57400u",
        "\x1b[57401u",
        "\x1b[57413u",
        "\x1b[57413;1:3u",
        "\x1b[57417u",
        "x",
    ] {
        tui.handle_input(data.as_bytes());
    }

    assert_eq!(b"12x+".as_slice(), editor.get_text());

    tui.stop();
}

#[test]
fn testTypeKeysInTheXtermFormat() {
    let (editor, tui) = createEditorWithTui();
    tui.start();
    let editor_ref: WidgetRef = editor.clone();
    tui.set_focus(Some(&editor_ref));

    // Shift+E, Shift+Enter, Shift+A, Shift+B, then Shift+Backspace
    for data in [
        "\x1b[27;2;69~",
        "\x1b[27;2;13~",
        "\x1b[27;2;65~",
        "\x1b[27;2;66~",
        "\x1b[27;2;127~",
    ] {
        tui.handle_input(data.as_bytes());
    }

    assert_eq!(b"E\nA".as_slice(), editor.get_text());

    tui.stop();
}

#[rstest]
#[case::legacy(false, "\n")]
#[case::kitty_protocol(true, "\x1b[106;5u")]
fn testCtrlJInsertsANewLine(#[case] kitty: bool, #[case] ctrl_j: &str) {
    let (editor, tui) = createEditorWithTui();
    tui.start();
    let editor_ref: WidgetRef = editor.clone();
    tui.set_focus(Some(&editor_ref));
    editor.get_keybindings().set_kitty_protocol_active(kitty);
    let submitted: Rc<RefCell<Option<Vec<u8>>>> = Rc::default();
    let seen = Rc::clone(&submitted);
    editor.on_submit(move |event: &mut SubmitEvent| {
        seen.replace(Some(event.get_value().to_vec()));
    });

    for data in ["a", ctrl_j, "b"] {
        tui.handle_input(data.as_bytes());
    }

    assert_eq!(b"a\nb".as_slice(), editor.get_text());
    assert_eq!(None, submitted.take());

    tui.stop();
}

#[test]
fn testDeleteLine() {
    let (editor, tui) = createEditorWithTui();
    tui.start();
    editor.set_text("Line 1\nLine 2\nLine 3");

    // Move cursor to line 2
    editor.handle_input(b"\x1b[B"); // Down arrow

    // Delete line (Ctrl+Shift+K)
    editor.handle_input(b"\x1b[107;6u"); // Kitty: Ctrl+Shift+K

    assert_eq!(b"Line 1\nLine 3".as_slice(), editor.get_text());

    tui.stop();
}

#[test]
fn testDeleteLineLastLine() {
    let (editor, tui) = createEditorWithTui();
    tui.start();
    editor.set_text("Line 1\nLine 2");

    // Move to last line
    editor.handle_input(b"\x1b[B"); // Down arrow

    // Delete line
    editor.handle_input(b"\x1b[107;6u"); // Kitty: Ctrl+Shift+K

    assert_eq!(b"Line 1".as_slice(), editor.get_text());

    tui.stop();
}

#[test]
fn testDeleteLineSingleLine() {
    let (editor, tui) = createEditorWithTui();
    tui.start();
    editor.set_text("Only line");

    // Delete line
    editor.handle_input(b"\x1b[107;6u"); // Kitty: Ctrl+Shift+K

    assert_eq!(b"".as_slice(), editor.get_text());

    tui.stop();
}

#[test]
fn testLongLineWrapping() {
    let editor = EditorWidget::new();
    // Create a line that is longer than our test width
    let long_text = "a".repeat(50);
    editor.set_text(long_text);

    // Move cursor to end
    editor.handle_input(b"\x05"); // Ctrl+E

    let width = 30;
    let lines = render(&editor, width, 24);

    // Verify no line exceeds width
    for (i, line) in lines.iter().enumerate() {
        let line_width = AnsiUtils::visible_width(line);
        assert!(
            line_width <= 30,
            "Line {i} exceeds width: {line_width} > {width}"
        );
    }

    // Should have wrapped into multiple content lines (plus borders)
    // With 50 chars and width 30, we expect at least 2 content lines
    assert!(
        lines.len() >= 4,
        "Long line should wrap into multiple display lines"
    );
}

#[test]
fn testLongLineWrappingWithCursorAtEnd() {
    let editor = EditorWidget::new();
    editor.set_focused(true);

    // Create a long line
    let long_text = "x".repeat(100);
    editor.set_text(long_text);

    // Move cursor to end
    editor.handle_input(b"\x05"); // Ctrl+E

    let width = 40;
    let lines = render(&editor, width, 24);

    // Verify no line exceeds width - this was the bug
    for (i, line) in lines.iter().enumerate() {
        let line_width = AnsiUtils::visible_width(line);
        assert!(
            line_width <= 40,
            "Line {i} exceeds width: {line_width} > {width} (cursor at end of long line)"
        );
    }
}

#[test]
fn testCursorAtEndOfFullWidthLine() {
    let editor = EditorWidget::new();
    editor.set_focused(true);

    // Create a line that is exactly at the width limit
    // This tests the edge case where cursor at end would normally add a space
    // but there's no room for it
    let width = 50;
    let text_length = 50; // Exactly the content width
    let long_text = "a".repeat(text_length);
    editor.set_text(long_text);

    // Move cursor to end
    editor.handle_input(b"\x05"); // Ctrl+E

    let lines = render(&editor, width, 24);

    // Verify no line exceeds width - the cursor should highlight the last char
    // instead of adding a space
    for (i, line) in lines.iter().enumerate() {
        let line_width = AnsiUtils::visible_width(line);
        assert!(
            line_width <= 50,
            "Line {i} exceeds width: {line_width} > {width} (cursor at end of exactly full-width line)"
        );
    }
}

// UTF-8 REGRESSION TESTS - Prevent invalid multi-byte character handling.
// These tests ensure that cursor positioning and text manipulation
// always work with complete graphemes, not byte boundaries.
//
// @see https://github.com/fabpot/into-the-void/issues/XXX
#[test]
fn testUtf8CursorLeftMovement() {
    // Regression: moveCursorLeft decremented by 1 byte
    let editor = EditorWidget::new();
    editor.set_text("café");
    editor.handle_input(b"\x1b[F"); // End
    editor.handle_input(b"\x1b[D"); // Left arrow
    editor.handle_input(b"\x7f"); // Backspace

    // Should delete 'f' (char before cursor at 'é')
    assert_eq!("caé".as_bytes(), editor.get_text());
}

#[test]
fn testUtf8CursorRightMovement() {
    // Regression: moveCursorRight incremented by 1 byte
    let editor = EditorWidget::new();
    editor.set_text("café");
    editor.handle_input(b"\x1b[H"); // Home
    editor.handle_input(b"\x1b[C"); // Right arrow
    editor.handle_input(b"\x1b[C"); // Right arrow
    editor.handle_input(b"\x1b[C"); // Right arrow
    editor.handle_input(b"\x1b[C"); // Right arrow - now at 'é'
    editor.handle_input(b"\x1b[C"); // Right arrow - should move past 'é'
    editor.handle_input(b"\x7f"); // Backspace - delete 'é'

    assert_eq!(b"caf".as_slice(), editor.get_text());
}

#[test]
fn testUtf8MultipleBackspaces() {
    let editor = EditorWidget::new();
    editor.set_text("café");
    editor.handle_input(b"\x1b[F"); // End

    // Delete all characters one by one
    editor.handle_input(b"\x7f");
    assert_eq!(b"caf".as_slice(), editor.get_text());

    editor.handle_input(b"\x7f");
    assert_eq!(b"ca".as_slice(), editor.get_text());

    editor.handle_input(b"\x7f");
    assert_eq!(b"c".as_slice(), editor.get_text());

    editor.handle_input(b"\x7f");
    assert_eq!(b"".as_slice(), editor.get_text());
}

#[test]
fn testUtf8TypeMultibyte() {
    let editor = EditorWidget::new();
    editor.handle_input(b"h");
    editor.handle_input(b"i");
    editor.handle_input("é".as_bytes());
    editor.handle_input(b"s");

    assert_eq!("hiés".as_bytes(), editor.get_text());
}

#[test]
fn testUtf8MultilineWithMultibyte() {
    let editor = EditorWidget::new();
    editor.set_text("café\nté");

    // Move to second line
    editor.handle_input(b"\x1b[F"); // End (of first line)
    editor.handle_input(b"\x1b[B"); // Down
    editor.handle_input(b"\x1b[F"); // End (of second line)
    editor.handle_input(b"\x7f"); // Backspace

    assert_eq!("café\nt".as_bytes(), editor.get_text());
}

#[rstest]
#[case::delete_to_line_end("café naïve", &["\x1b[H", "\x1b[C"], &["\x0b"], "c")]
#[case::delete_to_line_start("café naïve", &["\x1b[F"], &["\x15"], "")]
#[case::word_delete_backward("hello café", &["\x1b[F"], &["\x17"], "hello ")]
#[case::word_delete_forward("café hello", &["\x1b[H"], &["\x1bd"], " hello")]
fn testUtf8Operations(
    #[case] text: &str,
    #[case] setup: &[&str],
    #[case] action: &[&str],
    #[case] expected: &str,
) {
    let editor = EditorWidget::new();
    editor.set_text(text);
    for input in setup {
        editor.handle_input(input.as_bytes());
    }
    for input in action {
        editor.handle_input(input.as_bytes());
    }
    assert_eq!(expected.as_bytes(), editor.get_text());
}

#[rstest]
#[case::latin_accent("café", "caf")]
#[case::multiple_accents("café naïve", "café naïv")]
#[case::emoji("hello👋", "hello")]
#[case::japanese("日本", "日")]
#[case::chinese("中文", "中")]
#[case::korean("한글", "한")]
#[case::mixed_latin_emoji("hi👋bye", "hi👋by")]
#[case::cjk_three_characters("日本語", "日本")]
#[case::mixed_scripts_latin_cjk("café日本", "café日")]
fn testUtf8BackwardDeletion(#[case] input: &str, #[case] expected: &str) {
    let editor = EditorWidget::new();
    editor.set_text(input);
    editor.handle_input(b"\x1b[F"); // End
    editor.handle_input(b"\x7f"); // Backspace
    assert_eq!(expected.as_bytes(), editor.get_text());
    assertValidUtf8(&editor.get_text(), "");
}

#[rstest]
#[case::latin_accent("café", "afé")]
#[case::emoji_in_middle("hello👋world", "ello👋world")]
#[case::japanese("日本語", "本語")]
#[case::mixed_scripts("café🌍hello", "afé🌍hello")]
fn testUtf8ForwardDeletion(#[case] input: &str, #[case] expected: &str) {
    let editor = EditorWidget::new();
    editor.set_text(input);
    editor.handle_input(b"\x1b[H"); // Home
    editor.handle_input(b"\x1b[3~"); // Delete
    assert_eq!(expected.as_bytes(), editor.get_text());
    assertValidUtf8(&editor.get_text(), "");
}

// UTF-8 CURSOR RENDERING TESTS - Ensure cursor rendering through
// multi-byte characters doesn't produce invalid UTF-8 output.
#[rstest]
#[case::single_emoji("📝 Real-time preview", 40)]
#[case::multiple_emojis_multiline(
    "📝 Real-time preview\n🎨 Syntax highlighting\n📂 File loading",
    40
)]
#[case::cursor_at_emoji_start("📝 Hello", 40)]
#[case::emoji_byte_sequence("📝 Hello", 40)]
#[case::latin_accent("café", 40)]
#[case::cjk_characters("日本語テスト", 40)]
#[case::mixed_scripts("Hello café 🌍 日本語", 50)]
#[case::consecutive_emojis("📝🎨📂", 40)]
#[case::emoji_at_wrap_boundary("hello world 📝 this is a test", 20)]
#[case::emoji_at_line_start_after_wrap("12345678901234567890📝test", 21)]
fn testCursorRenderingWithUtf8(#[case] text: &str, #[case] width: i64) {
    let (editor, _tui) = createEditorWithTui();
    editor.set_focused(true);
    editor.set_text(text);

    let lines = render(&editor, width, 24);

    for (i, line) in lines.iter().enumerate() {
        assertValidUtf8(line, &format!("Line {i} should have valid UTF-8"));
        assert!(
            i64::try_from(AnsiUtils::visible_width(line)).unwrap() <= width,
            "Line {i} should not exceed width {width}"
        );
    }
}

#[test]
fn testCursorAfterEmoji() {
    let (editor, _tui) = createEditorWithTui();
    editor.set_focused(true);
    editor.set_text("📝 Hello");

    // Move cursor past the emoji
    editor.handle_input(b"\x1b[C"); // Move right once (on emoji)
    editor.handle_input(b"\x1b[C"); // Move right again (past emoji)
    editor.handle_input(b"\x1b[C"); // Move right once more (on space)

    let lines = render(&editor, 40, 24);

    for line in &lines {
        assertValidUtf8(line, "Line should have valid UTF-8 with cursor after emoji");
    }
}

#[test]
fn testBackspaceWithEmojiThenRender() {
    let (editor, _tui) = createEditorWithTui();
    editor.set_focused(true);
    editor.set_text("hello👋");

    editor.handle_input(b"\x1b[F"); // End
    editor.handle_input(b"\x7f"); // Backspace

    let lines = render(&editor, 40, 24);

    for line in &lines {
        assertValidUtf8(line, "Line should have valid UTF-8 after emoji deletion");
    }
}

#[rstest]
#[case::up_on_first_line_goes_to_start("Hello World", &["\x1b[F"], &["\x1b[A", "X"], "XHello World")]
#[case::down_on_last_line_goes_to_end("Hello World", &["\x1b[H"], &["\x1b[B", "X"], "Hello WorldX")]
#[case::up_on_multiline_moves_up("Line 1\nLine 2", &["\x1b[B", "\x1b[F"], &["\x1b[A", "\x1b[H", "X"], "XLine 1\nLine 2")]
#[case::down_on_multiline_moves_down("Line 1\nLine 2", &[], &["\x1b[B", "\x1b[H", "X"], "Line 1\nXLine 2")]
#[case::up_on_first_line_of_multiline_goes_to_start("Hello World\nLine 2", &["\x1b[F"], &["\x1b[A", "X"], "XHello World\nLine 2")]
#[case::down_on_last_line_of_multiline_goes_to_end("Line 1\nHello World", &["\x1b[B", "\x1b[H"], &["\x1b[B", "X"], "Line 1\nHello WorldX")]
fn testCursorBoundaryBehavior(
    #[case] text: &str,
    #[case] setup: &[&str],
    #[case] action: &[&str],
    #[case] expected: &str,
) {
    let editor = EditorWidget::new();
    editor.set_text(text);
    for input in setup {
        editor.handle_input(input.as_bytes());
    }
    for input in action {
        editor.handle_input(input.as_bytes());
    }
    assert_eq!(expected.as_bytes(), editor.get_text());
}

#[rstest]
#[case::forward_to_character("Hello World", &["\x1b[H", "\x1d", "W"], "Hello XWorld")]
#[case::backward_to_character("Hello World", &["\x1b[F", "\x1b\x1d", "H"], "XHello World")]
#[case::forward_skips_current_position("aabaa", &["\x1b[H", "\x1d", "a"], "aXabaa")]
#[case::forward_across_lines("Hello\nWorld", &["\x1b[H", "\x1d", "W"], "Hello\nXWorld")]
#[case::cancelled_by_pressing_again("Hello", &["\x1b[H", "\x1d", "\x1d"], "XHello")]
#[case::no_match_does_not_move_cursor("Hello", &["\x1b[H", "\x1d", "Z"], "XHello")]
#[case::forward_from_multi_byte_character("é_hello", &["\x1b[H", "\x1d", "h"], "é_Xhello")]
#[case::forward_skips_multi_byte_at_current_position("éhéllo", &["\x1b[H", "\x1d", "é"], "éhXéllo")]
#[case::backward_to_multi_byte_character("héllo", &["\x1b[F", "\x1b\x1d", "é"], "hXéllo")]
#[case::forward_to_emoji("😀 hello 😀 world", &["\x1b[H", "\x1d", "😀"], "😀 hello X😀 world")]
#[case::forward_to_a_kitty_keypad_digit("a5b5", &["\x1b[H", "\x1d", "\x1b[57404u"], "aX5b5")]
fn testJumpToCharacter(#[case] text: &str, #[case] inputs: &[&str], #[case] expected: &str) {
    let editor = EditorWidget::new();
    editor.set_text(text);

    for input in inputs {
        editor.handle_input(input.as_bytes());
    }

    editor.handle_input(b"X");
    assert_eq!(expected.as_bytes(), editor.get_text());
}

#[test]
fn testUpAndDownMoveThroughTheRowsOfAWrappedLine() {
    let editor = EditorWidget::new();
    editor.set_text("x\naaa bbb ccc");
    render(&editor, 5, 24);

    editor.handle_input(b"\x1b[B"); // Down
    editor.handle_input(b"\x1b[B"); // Down
    editor.handle_input(b"1");
    assert_eq!(b"x\naaa 1bbb ccc".as_slice(), editor.get_text());

    editor.handle_input(b"\x1b[B"); // Down
    editor.handle_input(b"\x1b[B"); // Down, to the end of the line
    editor.handle_input(b"2");
    assert_eq!(b"x\naaa 1bbb ccc2".as_slice(), editor.get_text());

    for _ in 1..=4 {
        editor.handle_input(b"\x1b[A"); // Up, to the start of the first line in the end
    }
    editor.handle_input(b"3");
    assert_eq!(b"3x\naaa 1bbb ccc2".as_slice(), editor.get_text());
}

#[test]
fn testPageDownShowsEveryWrappedLine() {
    let editor = EditorWidget::new();
    editor.set_text(
        (1..=10)
            .map(|i| format!("L{i} {}", "word ".repeat(12)))
            .collect::<Vec<_>>()
            .join("\n"),
    );

    let mut seen = render(&editor, 20, 24).join(&b"\n"[..]);
    for _ in 1..=9 {
        editor.handle_input(b"\x1b[6~"); // Page Down
        seen.extend(render(&editor, 20, 24).join(&b"\n"[..]));
    }

    for i in 1..=10 {
        assert_contains(format!("L{i} "), &seen);
    }
}

#[test]
fn testPageScrollDown() {
    let (editor, _tui) = createEditorWithTui();
    // Create many lines
    let lines: Vec<String> = (0..50).map(|i| format!("Line {i}")).collect();
    editor.set_text(lines.join("\n"));
    editor.handle_input(b"\x1b[H"); // Home

    // Page down
    editor.handle_input(b"\x1b[6~"); // Page Down

    // Cursor should have moved down (not on first line anymore)
    editor.handle_input(b"\x1b[H"); // Home
    editor.handle_input(b"X");

    let text = editor.get_text();
    // First line should NOT have X - cursor moved down
    assert!(text.starts_with(b"Line 0"));
    assert_contains("X", &text);
}

#[test]
fn testPageScrollUp() {
    let (editor, _tui) = createEditorWithTui();
    // Create many lines
    let lines: Vec<String> = (0..50).map(|i| format!("Line {i}")).collect();
    editor.set_text(lines.join("\n"));

    // Go to last line
    for _ in 0..50 {
        editor.handle_input(b"\x1b[B"); // Down
    }

    // Page up
    editor.handle_input(b"\x1b[5~"); // Page Up

    // Cursor should have moved up from last line
    editor.handle_input(b"\x1b[H"); // Home
    editor.handle_input(b"X");

    let text = editor.get_text();
    // Last line should NOT have X
    let last_line = text.split(|&b| b == b'\n').next_back().unwrap();
    assert!(last_line.starts_with(b"Line 49"));
}

#[rstest]
#[case::ctrl_b_moves_left("Hello", &["\x1b[F"], &["\x02", "X"], "HellXo")]
#[case::ctrl_f_moves_right("Hello", &["\x1b[H"], &["\x06", "X"], "HXello")]
#[case::ctrl_d_deletes_forward("Hello", &["\x1b[H"], &["\x04"], "ello")]
#[case::alt_b_moves_word_left("Hello World", &["\x1b[F"], &["\x1bb", "X"], "Hello XWorld")]
#[case::alt_f_moves_word_right("Hello World", &["\x1b[H"], &["\x1bf", "X"], "HelloX World")]
fn testKeybinding(
    #[case] text: &str,
    #[case] setup: &[&str],
    #[case] action: &[&str],
    #[case] expected: &str,
) {
    let editor = EditorWidget::new();
    editor.set_text(text);
    for input in setup {
        editor.handle_input(input.as_bytes());
    }
    for input in action {
        editor.handle_input(input.as_bytes());
    }
    assert_eq!(expected.as_bytes(), editor.get_text());
}

// Test typing behavior and ensure cursor moves properly.
//
// This is a regression test for the bug where the cursor didn't move
// when typing at the initial position.
#[test]
fn testTypingMovesCursor() {
    let (editor, _tui) = createEditorWithTui();
    editor.set_focused(true);

    // Initially, cursor should be at position 0 on an empty line
    assert_eq!(b"".as_slice(), editor.get_text());

    // Type 'H' - cursor should move to position 1
    editor.handle_input(b"H");
    assert_eq!(b"H".as_slice(), editor.get_text());

    // Render and verify output is valid UTF-8
    let lines = render(&editor, 40, 24);
    for line in &lines {
        assertValidUtf8(line, "Rendered line should be valid UTF-8");
    }

    // Type 'e' - cursor should move to position 2
    editor.handle_input(b"e");
    assert_eq!(b"He".as_slice(), editor.get_text());

    // Type 'l' twice, then 'o'
    editor.handle_input(b"l");
    editor.handle_input(b"l");
    editor.handle_input(b"o");
    assert_eq!(b"Hello".as_slice(), editor.get_text());

    // Final render should still be valid
    let lines = render(&editor, 40, 24);
    for line in &lines {
        assertValidUtf8(line, "Final rendered line should be valid UTF-8");
    }
}

#[test]
fn testCursorPositionAfterTypingSpace() {
    let (editor, _tui) = createEditorWithTui();
    editor.set_focused(true);

    editor.handle_input(b"H");
    editor.handle_input(b"i");
    assert_eq!(b"Hi".as_slice(), editor.get_text());

    // Type a space; cursor must advance past it
    editor.handle_input(b" ");
    assert_eq!(b"Hi ".as_slice(), editor.get_text());

    let lines = render(&editor, 40, 24);

    // The cursor marker should appear after "Hi " (i.e. at column 3),
    // not after "Hi" (column 2). Find the content line (skip border).
    let content_line = &lines[1]; // first content line after top border
    let marker_pos = position(content_line, AnsiUtils::CURSOR_MARKER_PREFIX);
    let marker_pos = marker_pos.expect("Cursor marker should be present");

    let before_marker = &content_line[..marker_pos];
    assert_eq!(
        3,
        AnsiUtils::visible_width(before_marker),
        "Cursor should be at column 3 (after \"Hi \")"
    );
}

#[test]
fn testTypingEmojiDirectly() {
    let (editor, _tui) = createEditorWithTui();
    editor.set_focused(true);

    // Type emoji directly (not via paste); this was previously blocked
    // because StringUtils::hasControlChars() treated UTF-8 continuation bytes
    // in the 0x80-0x9F range as C1 control characters
    editor.handle_input("😀".as_bytes());
    assert_eq!("😀".as_bytes(), editor.get_text());

    // Type more emoji
    editor.handle_input("🎉".as_bytes());
    assert_eq!("😀🎉".as_bytes(), editor.get_text());

    // Mix text and emoji
    editor.handle_input(b" hi");
    assert_eq!("😀🎉 hi".as_bytes(), editor.get_text());
}

#[test]
fn testTypingWithEmojiThenRegularText() {
    let (editor, _tui) = createEditorWithTui();
    editor.set_focused(true);

    // Set text with emoji directly
    editor.set_text("📝 ");
    assert_eq!("📝 ".as_bytes(), editor.get_text());

    // Type regular text after emoji (move cursor to end first)
    editor.handle_input(b"\x05"); // End key
    editor.handle_input(b"H");
    editor.handle_input(b"i");
    assert_eq!("📝 Hi".as_bytes(), editor.get_text());

    // Verify rendering is valid
    let lines = render(&editor, 40, 24);
    for line in &lines {
        assertValidUtf8(line, "");
    }
}

// Regression: typing a space that fills the line to exactly the terminal
// width caused the rendered output to exceed the width by 1.
//
// The bug was in renderLine(): lineVisibleWidth was computed from rtrim'd
// text, so trailing spaces were not counted. When the cursor was at the
// end past a trailing space, the "room for block cursor" check passed
// incorrectly, adding a styled space on top of the full-width content.
#[test]
fn testSpaceAtEndOfFullWidthLineDoesNotExceedWidth() {
    let editor = EditorWidget::new();
    editor.set_focused(true);

    let width = 20;

    // Fill line to width-1 with non-space chars, then type a space
    editor.set_text("a".repeat(19));
    editor.handle_input(b"\x05"); // End
    editor.handle_input(b" ");

    assert_eq!(format!("{} ", "a".repeat(19)).as_bytes(), editor.get_text());

    let lines = render(&editor, width, 24);

    for (i, line) in lines.iter().enumerate() {
        let line_width = AnsiUtils::visible_width(line);
        assert!(
            line_width <= 20,
            "Line {i} exceeds width: {line_width} > {width} (space at end of full-width line)"
        );
    }
}

#[test]
fn testTypingInMiddleOfLine() {
    let (editor, _tui) = createEditorWithTui();
    editor.set_focused(true);

    // Type initial "Hello"
    editor.handle_input(b"H");
    editor.handle_input(b"e");
    editor.handle_input(b"l");
    editor.handle_input(b"l");
    editor.handle_input(b"o");

    // Move to position after 'H' (position 1)
    // First move to home, then right once
    editor.handle_input(b"\x01"); // Home
    editor.handle_input(b"\x1b[C"); // Right once (to position 1)

    // Type 3 characters at position 1 (after 'H', before 'e')
    // "Hello" becomes "Hxyzello"
    editor.handle_input(b"x");
    editor.handle_input(b"y");
    editor.handle_input(b"z");
    assert_eq!(b"Hxyzello".as_slice(), editor.get_text());

    // Verify rendering
    let lines = render(&editor, 40, 24);
    for line in &lines {
        assertValidUtf8(line, "");
    }
}

// Regression: autocomplete stopped working after deleting characters.
//
// When typing "/hx" with no matching slash command, autocomplete closed.
// Then deleting "x" to get "/h" (which has matches) did NOT re-open
// autocomplete because notifyChange() only called refresh() (which
// early-returns when inactive) instead of trying to re-trigger.
#[test]
fn testUndoRestoresPreviousState() {
    let editor = EditorWidget::new();
    editor.handle_input(b"H");
    editor.handle_input(b"i");
    assert_eq!(b"Hi".as_slice(), editor.get_text());

    // Undo (Ctrl+-)
    editor.handle_input(b"\x1f");
    assert_eq!(b"H".as_slice(), editor.get_text());

    editor.handle_input(b"\x1f");
    assert_eq!(b"".as_slice(), editor.get_text());
}

#[test]
fn testRedoRestoresUndoneState() {
    let editor = EditorWidget::new();
    editor.handle_input(b"H");
    editor.handle_input(b"i");
    assert_eq!(b"Hi".as_slice(), editor.get_text());

    // Undo (Ctrl+-)
    editor.handle_input(b"\x1f");
    assert_eq!(b"H".as_slice(), editor.get_text());

    // Redo (Ctrl+Shift+Z)
    editor.handle_input(b"\x1b[122;6u");
    assert_eq!(b"Hi".as_slice(), editor.get_text());
}

#[test]
fn testRedoDoesNothingWhenStackIsEmpty() {
    let editor = EditorWidget::new();
    editor.handle_input(b"H");
    assert_eq!(b"H".as_slice(), editor.get_text());

    // Redo without prior undo does nothing
    editor.handle_input(b"\x1b[122;6u");
    assert_eq!(b"H".as_slice(), editor.get_text());
}

#[test]
fn testRedoStackClearedOnNewEdit() {
    let editor = EditorWidget::new();
    editor.handle_input(b"A");
    editor.handle_input(b"B");
    assert_eq!(b"AB".as_slice(), editor.get_text());

    // Undo
    editor.handle_input(b"\x1f");
    assert_eq!(b"A".as_slice(), editor.get_text());

    // Type something new; redo stack should be cleared
    editor.handle_input(b"C");
    assert_eq!(b"AC".as_slice(), editor.get_text());

    // Redo should do nothing now
    editor.handle_input(b"\x1b[122;6u");
    assert_eq!(b"AC".as_slice(), editor.get_text());
}

#[test]
fn testMultipleUndoAndRedo() {
    let editor = EditorWidget::new();
    editor.handle_input(b"A");
    editor.handle_input(b"B");
    editor.handle_input(b"C");
    assert_eq!(b"ABC".as_slice(), editor.get_text());

    // Undo 3 times
    editor.handle_input(b"\x1f");
    assert_eq!(b"AB".as_slice(), editor.get_text());
    editor.handle_input(b"\x1f");
    assert_eq!(b"A".as_slice(), editor.get_text());
    editor.handle_input(b"\x1f");
    assert_eq!(b"".as_slice(), editor.get_text());

    // Redo 3 times
    editor.handle_input(b"\x1b[122;6u");
    assert_eq!(b"A".as_slice(), editor.get_text());
    editor.handle_input(b"\x1b[122;6u");
    assert_eq!(b"AB".as_slice(), editor.get_text());
    editor.handle_input(b"\x1b[122;6u");
    assert_eq!(b"ABC".as_slice(), editor.get_text());

    // Extra redo does nothing
    editor.handle_input(b"\x1b[122;6u");
    assert_eq!(b"ABC".as_slice(), editor.get_text());
}

#[test]
fn testUndoRedoWithNewLine() {
    let editor = EditorWidget::new();
    editor.handle_input(b"H");
    editor.handle_input(b"i");
    editor.handle_input(b"\x1b[F"); // End
    editor.handle_input(b"\x1b[13;2u"); // Shift+Enter for new line
    editor.handle_input(b"!");
    assert_eq!(b"Hi\n!".as_slice(), editor.get_text());

    // Undo the '!'
    editor.handle_input(b"\x1f");
    assert_eq!(b"Hi\n".as_slice(), editor.get_text());

    // Redo the '!'
    editor.handle_input(b"\x1b[122;6u");
    assert_eq!(b"Hi\n!".as_slice(), editor.get_text());
}

#[test]
fn testSetTextClearsUndoRedoStacks() {
    let editor = EditorWidget::new();

    // Build up undo history
    editor.handle_input(b"A");
    editor.handle_input(b"B");
    editor.handle_input(b"C");
    assert_eq!(b"ABC".as_slice(), editor.get_text());

    // Undo once to also populate the redo stack
    editor.handle_input(b"\x1f");
    assert_eq!(b"AB".as_slice(), editor.get_text());

    // Programmatically replace all content
    editor.set_text("New content");
    assert_eq!(b"New content".as_slice(), editor.get_text());

    // Undo should do nothing; stack was cleared
    editor.handle_input(b"\x1f");
    assert_eq!(b"New content".as_slice(), editor.get_text());

    // Redo should do nothing; stack was cleared
    editor.handle_input(b"\x1b[122;6u");
    assert_eq!(b"New content".as_slice(), editor.get_text());
}

#[test]
fn testLargePasteCreatesMarkerAndGetTextReturnsFullContent() {
    let editor = EditorWidget::new();
    let content = generateLargeContent(15, "line");

    simulatePaste(&editor, &content);

    // getText() should return the full paste content
    assert_eq!(content.as_bytes(), editor.get_text());

    // A marker should have been created
    let markers = editor.get_paste_markers();
    assert_eq!(1, markers.len());
    assert_eq!(content.as_bytes(), markers[0].content);
}

#[test]
fn testSmallPasteDoesNotCreateMarker() {
    let editor = EditorWidget::new();
    let content = "line 1\nline 2\nline 3";

    simulatePaste(&editor, content);

    assert_eq!(content.as_bytes(), editor.get_text());
    assert_eq!(Vec::<PasteMarker>::new(), editor.get_paste_markers());
}

#[test]
fn testPasteMarkerCollisionWithUserText() {
    let editor = EditorWidget::new();

    // First, do a large paste
    let paste_content = generateLargeContent(15, "line");
    simulatePaste(&editor, &paste_content);

    // Get the marker that was created
    let markers = editor.get_paste_markers();
    assert_eq!(1, markers.len());
    let marker_text = &markers[0].marker;

    // Now create a second editor where user types a string that looks like
    // a paste marker (but without the random ID)
    let editor2 = EditorWidget::new();
    editor2.handle_input(b"[paste #1 +15 lines]");

    // The user-typed text should remain as-is, not be replaced
    assert_eq!(b"[paste #1 +15 lines]".as_slice(), editor2.get_text());

    // The actual marker contains a random hex ID, so it's different
    assert_contains("<", marker_text);
    assert_contains(">", marker_text);
}

#[test]
fn testPasteMarkerUniqueness() {
    let editor = EditorWidget::new();
    let content1 = generateLargeContent(12, "line");
    let content2 = generateLargeContent(12, "line");

    simulatePaste(&editor, &content1);
    simulatePaste(&editor, &content2);

    let markers = editor.get_paste_markers();
    assert_eq!(2, markers.len());

    // Each marker should have a unique string
    assert_ne!(markers[0].marker, markers[1].marker);
}

#[test]
fn testPasteContentContainingMarkerLikeText() {
    let editor = EditorWidget::new();

    // First paste: content that looks like a marker
    let malicious_content = ["[paste #2 +12 lines]"; 12].join("\n");
    simulatePaste(&editor, &malicious_content);

    // Second paste
    let normal_content = generateLargeContent(12, "line");
    simulatePaste(&editor, &normal_content);

    // getText() should correctly expand both markers without chaining
    let text = editor.get_text();
    assert_contains(&malicious_content, &text);
    assert_contains(&normal_content, &text);
}

#[test]
fn testSetTextClearsPasteMarkers() {
    let editor = EditorWidget::new();

    // Create a large paste
    let content = generateLargeContent(15, "line");
    simulatePaste(&editor, &content);
    assert_ne!(Vec::<PasteMarker>::new(), editor.get_paste_markers());

    // setText() should clear paste markers
    editor.set_text("new content");
    assert_eq!(Vec::<PasteMarker>::new(), editor.get_paste_markers());
    assert_eq!(b"new content".as_slice(), editor.get_text());
}

const LEFT: &str = "\x1b[D";
const RIGHT: &str = "\x1b[C";
const WORD_LEFT: &str = "\x1b[1;3D";
const WORD_RIGHT: &str = "\x1b[1;3C";
const HOME: &str = "\x01";
const BACKSPACE: &str = "\x7f";
const DELETE: &str = "\x1b[3~";
const DELETE_WORD_BACKWARD: &str = "\x17";
const DELETE_WORD_FORWARD: &str = "\x1bd";
const UNDO: &str = "\x1f";
const YANK: &str = "\x19";

#[rstest]
#[case::backspace_after_it("a", "", &[BACKSPACE], "a")]
#[case::delete_before_it("", "b", &[HOME, DELETE], "b")]
#[case::ctrl_w_after_it("a ", "", &[DELETE_WORD_BACKWARD], "a ")]
#[case::ctrl_w_after_it_and_a_space("a ", " ", &[DELETE_WORD_BACKWARD], "a ")]
#[case::ctrl_w_after_punctuation_that_follows_it("", "...", &[DELETE_WORD_BACKWARD], "{paste}")]
#[case::alt_d_before_it("", " b", &[HOME, DELETE_WORD_FORWARD], " b")]
#[case::alt_d_before_a_space_and_it(" ", "b", &[HOME, DELETE_WORD_FORWARD], "b")]
#[case::alt_d_before_punctuation_that_precedes_it("...", "", &[HOME, DELETE_WORD_FORWARD], "{paste}")]
#[case::left_over_it("a", "", &[LEFT, "Z"], "aZ{paste}")]
#[case::right_over_it("", "b", &[HOME, RIGHT, "Z"], "{paste}Zb")]
#[case::left_over_a_combining_character_that_follows_it("a", "\u{301}", &[LEFT, "Z"], "a{paste}Z\u{301}")]
#[case::backspace_after_a_combining_character_that_follows_it("a", "\u{301}", &[BACKSPACE], "a{paste}")]
#[case::alt_left_over_it("a", "", &[WORD_LEFT, "Z"], "aZ{paste}")]
#[case::alt_left_to_it("a", "...", &[WORD_LEFT, "Z"], "a{paste}Z...")]
#[case::alt_right_over_it("", "b", &[HOME, WORD_RIGHT, "Z"], "{paste}Zb")]
#[case::alt_right_to_it("...", "", &[HOME, WORD_RIGHT, "Z"], "...Z{paste}")]
#[case::up_into_it("", "", &["\x1b[13;2u", "abcdefgh", "\x1b[A", "Z"], "Z{paste}\nabcdefgh")]
#[case::backspace_then_undo("a", "", &[BACKSPACE, UNDO], "a{paste}")]
#[case::ctrl_w_then_yank_twice("", "", &[DELETE_WORD_BACKWARD, YANK, YANK], "{paste}{paste}")]
#[case::jump_forward_past_it("", "p", &[HOME, "\x1d", "p", "Z"], "{paste}Zp")]
#[case::jump_backward_past_it("p", "", &["\x1b\x1d", "p", "Z"], "Zp{paste}")]
#[case::jump_without_a_match_outside_it("", "b", &["\x1b\x1d", "p", "Z"], "{paste}bZ")]
fn testPasteMarkerIsEditedAsAWhole(
    #[case] before: &str,
    #[case] after: &str,
    #[case] keys: &[&str],
    #[case] expected: &str,
) {
    let editor = EditorWidget::new();
    let content = generateLargeContent(12, "line");

    if !before.is_empty() {
        editor.handle_input(before.as_bytes());
    }
    simulatePaste(&editor, &content);
    if !after.is_empty() {
        editor.handle_input(after.as_bytes());
    }

    for key in keys {
        editor.handle_input(key.as_bytes());
    }

    assert_eq!(
        expected.replace("{paste}", &content).as_bytes(),
        editor.get_text()
    );
}

#[test]
fn testDeletingOneOfTwoAdjacentPasteMarkersKeepsTheOther() {
    let editor = EditorWidget::new();
    simulatePaste(&editor, &generateLargeContent(12, "alpha"));
    let beta = generateLargeContent(12, "beta");
    simulatePaste(&editor, &beta);

    editor.handle_input(b"\x1b[D");
    editor.handle_input(b"\x7f");

    assert_eq!(beta.as_bytes(), editor.get_text());
}

#[test]
fn testTextThatLooksLikeAPasteMarkerIsEditedByCharacter() {
    let editor = EditorWidget::new();
    editor.handle_input(b"[paste #1 +12 lines <0123456789abcdef>]");
    editor.handle_input(b"\x7f");

    assert_eq!(
        b"[paste #1 +12 lines <0123456789abcdef>".as_slice(),
        editor.get_text()
    );
}

#[test]
fn testMultipleLargePastesExpandCorrectly() {
    let editor = EditorWidget::new();

    let content1 = generateLargeContent(11, "alpha");
    simulatePaste(&editor, &content1);

    // Add a newline between pastes
    editor.handle_input(b"\x1b[13;2u"); // Shift+Enter

    let content2 = generateLargeContent(13, "beta");
    simulatePaste(&editor, &content2);

    let text = editor.get_text();
    assert_contains(&content1, &text);
    assert_contains(&content2, &text);
}

#[rstest]
#[case::windows_r_n("\r\n")]
#[case::old_mac_r("\r")]
fn testLargePasteNormalizesLineEndings(#[case] separator: &str) {
    let editor = EditorWidget::new();

    let lines: Vec<String> = (1..=12).map(|i| format!("line {i}")).collect();
    let content = lines.join(separator);

    simulatePaste(&editor, &content);

    let text = editor.get_text();
    assert_not_contains("\r", &text);
    assert_eq!(lines.join("\n").as_bytes(), text);
}

/// A style sheet that records the element of each `resolveElement()` call.
#[derive(Default)]
struct ElementRecorder {
    calls: RefCell<Vec<String>>,
}

impl StyleSheetHooks for ElementRecorder {
    fn resolve_element(&self, sheet: &StyleSheet, widget: &dyn Widget, element: &str) -> Rc<Style> {
        self.calls.borrow_mut().push(element.to_owned());

        sheet.default_resolve_element(widget, element)
    }
}

#[test]
fn testRenderResolvesElementStylesOncePerPass() {
    let counter = Rc::new(ElementRecorder::default());
    let stylesheet = StyleSheet::default().with_hooks(counter.clone());

    let terminal: SharedTerminal = Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false)));
    let tui = Tui::with(
        terminal,
        TuiOptions {
            style_sheet: Some(stylesheet),
            ..TuiOptions::default()
        },
    )
    .unwrap();
    let editor = EditorWidget::new();
    let editor_ref: WidgetRef = editor.clone();
    tui.add(editor_ref);
    editor.set_focused(true);

    // Set up multiline content with cursor on a line that wraps
    editor.set_text("Line 1\nLine 2\nLine 3\nLine 4\nLine 5");

    // Reset counter after setup
    counter.calls.borrow_mut().clear();

    // Render
    render(&editor, 40, 24);

    // resolveElement should be called exactly twice: once for 'cursor', once for 'frame'
    assert_eq!(vec!["cursor", "frame"], *counter.calls.borrow());
}

#[test]
fn testPageScrollRespectsMaxVisibleLines() {
    let terminal: SharedTerminal = Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false)));
    let tui = Tui::new(terminal);
    let editor = EditorWidget::new();
    tui.add(editor.clone());

    // Set maxVisibleLines to 3
    editor.set_max_visible_lines(Some(3));

    // Create 20 lines
    let lines: Vec<String> = (0..20).map(|i| format!("Line {i}")).collect();
    editor.set_text(lines.join("\n"));
    editor.handle_input(b"\x1b[H"); // Home - cursor at line 0

    // Render so that lastMaxVisibleLines is computed (should be 3)
    render(&editor, 80, 24);

    // Page down should move by maxVisibleLines (3), not 30% of 24 (7)
    editor.handle_input(b"\x1b[6~"); // Page Down

    // Cursor should be at line 3
    editor.handle_input(b"\x1b[H"); // Home
    editor.handle_input(b"X");

    let text = editor.get_text();
    let result_lines: Vec<&[u8]> = text.split(|&b| b == b'\n').collect();
    assert_eq!(b"XLine 3".as_slice(), result_lines[3]);
}

#[test]
fn testPageScrollRespectsVerticallyExpandedMode() {
    let terminal: SharedTerminal = Rc::new(RefCell::new(VirtualTerminal::new(80, 40, false)));
    let tui = Tui::new(terminal);
    let editor = EditorWidget::new();
    tui.add(editor.clone());

    editor.expand_vertically(true);

    // Create 100 lines
    let lines: Vec<String> = (0..100).map(|i| format!("Line {i}")).collect();
    editor.set_text(lines.join("\n"));
    editor.handle_input(b"\x1b[H"); // Home

    // Render with 40 rows context (fill mode: maxVisibleLines = 40 - 2 = 38)
    render(&editor, 80, 40);

    // Page down should move by 38, not 30% of 40 (12)
    editor.handle_input(b"\x1b[6~"); // Page Down

    editor.handle_input(b"\x1b[H"); // Home
    editor.handle_input(b"X");

    let text = editor.get_text();
    let result_lines: Vec<&[u8]> = text.split(|&b| b == b'\n').collect();
    assert_eq!(b"XLine 38".as_slice(), result_lines[38]);
}

#[rstest]
#[case::windows_r_n("Line 1\r\nLine 2\r\nLine 3", "Line 1\nLine 2\nLine 3")]
#[case::old_mac_r("Line 1\rLine 2\rLine 3", "Line 1\nLine 2\nLine 3")]
#[case::mixed_endings("Line 1\r\nLine 2\rLine 3\nLine 4", "Line 1\nLine 2\nLine 3\nLine 4")]
fn testSetTextNormalizesLineEndings(#[case] input: &str, #[case] expected: &str) {
    let editor = EditorWidget::new();
    editor.set_text(input);

    assert_eq!(expected.as_bytes(), editor.get_text());
}

#[test]
fn testTypingAfterSetTextWithCarriageReturn() {
    let editor = EditorWidget::new();
    editor.set_text("Hello\r\nWorld");

    // Move to end of first line and type
    editor.handle_input(b"\x1b[F"); // End
    editor.handle_input(b"!");

    assert_eq!(b"Hello!\nWorld".as_slice(), editor.get_text());
}

#[test]
fn testPasteDecodesCtrlLetterKeys() {
    let editor = EditorWidget::new();
    editor.handle_input(b"\x1b[200~line1\x1b[106;5uline2\x1b[74;5uline3\x1b[201~");

    assert_eq!(b"line1\nline2\nline3".as_slice(), editor.get_text());
}

#[rstest]
#[case::windows_r_n("Line 1\r\nLine 2\r\nLine 3")]
#[case::old_mac_r("Line 1\rLine 2\rLine 3")]
fn testPasteNormalizesLineEndings(#[case] paste_content: &str) {
    let editor = EditorWidget::new();
    editor.handle_input(format!("\x1b[200~{paste_content}\x1b[201~").as_bytes());

    assert_eq!(b"Line 1\nLine 2\nLine 3".as_slice(), editor.get_text());
}

#[test]
fn testPageScrollFallsBackBeforeFirstRender() {
    let terminal: SharedTerminal = Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false)));
    let tui = Tui::new(terminal);
    let editor = EditorWidget::new();
    tui.add(editor.clone());

    // Create 50 lines
    let lines: Vec<String> = (0..50).map(|i| format!("Line {i}")).collect();
    editor.set_text(lines.join("\n"));
    editor.handle_input(b"\x1b[H"); // Home

    // Page down WITHOUT rendering first; should use fallback (30% of 24 = 7)
    editor.handle_input(b"\x1b[6~"); // Page Down

    editor.handle_input(b"\x1b[H"); // Home
    editor.handle_input(b"X");

    let text = editor.get_text();
    let result_lines: Vec<&[u8]> = text.split(|&b| b == b'\n').collect();
    assert_eq!(b"XLine 7".as_slice(), result_lines[7]);
}

#[test]
fn testRenderWithWrappingLinesRespectsDisplayRowBudget() {
    let editor = EditorWidget::new();
    editor.expand_vertically(true);

    // Create lines that each wrap to 2 display rows in 30 columns
    let content: Vec<String> = (0..20)
        .map(|i| format!("Line {i}: This is a long line that will definitely wrap."))
        .collect();
    editor.set_text(content.join("\n"));

    // Render with 12 rows available (10 display rows for content + 2 borders)
    let lines = render(&editor, 30, 12);

    // Total output should not exceed 12 rows (the allocated context height)
    assert!(
        lines.len() <= 12,
        "Editor must not exceed allocated display rows when lines wrap"
    );

    // Should have top border + content + bottom border
    let first_line = AnsiUtils::strip_ansi_codes(&lines[0]);
    let last_line = AnsiUtils::strip_ansi_codes(&lines[lines.len() - 1]);
    assert_contains("─", &first_line);
    assert_contains("─", &last_line);

    // The bottom border should show "more" indicator since we can't fit all 20 lines
    assert_contains("more", &last_line);
}

#[test]
fn testScrollWithWrappingLinesKeepsCursorVisible() {
    let terminal = Rc::new(RefCell::new(VirtualTerminal::new(50, 15, false)));
    let renderer = Renderer::new();
    let tui = Tui::with(
        terminal.clone(),
        TuiOptions {
            renderer: Some(Rc::clone(&renderer)),
            ..TuiOptions::default()
        },
    )
    .unwrap();

    let editor = EditorWidget::new();
    editor.expand_vertically(true);

    // Lines that wrap in 48 columns (50 - 2 padding)
    let content: Vec<String> = (0..20)
        .map(|i| format!("Line {i}: This text is long enough to wrap in the editor."))
        .collect();
    editor.set_text(content.join("\n"));
    let editor_ref: WidgetRef = editor.clone();
    tui.add(editor_ref.clone());
    tui.set_focus(Some(&editor_ref));
    tui.start();
    tui.process_render().unwrap();

    // Navigate down past the visible area, over the 2 rows of each line
    for _ in 0..20 {
        VirtualTerminal::simulate_input_shared(&terminal, b"\x1b[B"); // Down arrow
        tui.process_render().unwrap();
    }

    // Type a marker to verify cursor is at logical line 10
    editor.handle_input(b"X");
    let text = editor.get_text();
    let lines: Vec<&[u8]> = text.split(|&b| b == b'\n').collect();
    assert!(
        lines[10].starts_with(b"XLine 10:"),
        "Cursor should be at the beginning of line 10"
    );
    // Undo the marker to restore original state
    editor.handle_input(b"\x1f");

    // Render and verify scrolling happened (Line 0 should not be visible)
    let root = ContainerWidget::new();
    root.add(editor_ref);
    editor.base().invalidate();
    let result = renderer
        .render_frame(&(root as WidgetRef), 50, 15)
        .unwrap()
        .to_array();
    let all_content = result.join(&b"\n"[..]);
    assert_not_contains("Line 0:", &all_content);

    // Verify the rendered output doesn't exceed the allocated height
    assert!(
        result.len() <= 15,
        "Total render should not exceed terminal height"
    );

    tui.stop();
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

fn createEditorWithTui() -> (Rc<EditorWidget>, Rc<Tui>) {
    let terminal: SharedTerminal = Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false)));
    let tui = Tui::new(terminal);
    let editor = EditorWidget::new();
    let widget: WidgetRef = editor.clone();
    tui.add(widget);

    (editor, tui)
}

/// Helper to simulate a bracketed paste into the editor.
fn simulatePaste(editor: &EditorWidget, content: &str) {
    editor.handle_input(format!("\x1b[200~{content}\x1b[201~").as_bytes());
}

/// Generate a large paste content with the given number of lines.
fn generateLargeContent(line_count: usize, prefix: &str) -> String {
    (1..=line_count)
        .map(|i| format!("{prefix} {i} content"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn testEmptyInputChunkWhileWaitingForAJumpTarget() {
    let editor = EditorWidget::new();
    editor.set_text("hello world");
    editor.handle_input(b"\x1d"); // ctrl+] starts character jump mode

    // PHP's warnings: a Rust panic would fail the test.
    editor.handle_input(b"");

    assert_eq!(b"hello world".as_slice(), editor.get_text());
}
