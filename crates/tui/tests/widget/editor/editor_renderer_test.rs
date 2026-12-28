//! Upstream: symfony/tui Tests/Widget/Editor/EditorRendererTest.php

use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::style::{CursorShape, Style};
use php2rs_rustfony_tui::widget::editor::editor_renderer::EditorRenderer;
use php2rs_rustfony_tui::widget::editor::editor_viewport::Viewport;

use crate::support::assert_contains;

#[test]
fn testRenderEmptyDocument() {
    let lines = render_simple(&[""], 0, 0, 40, 10, false, false);

    // Top border + 1 content line + bottom border
    assert_eq!(3, lines.len());
}

#[test]
fn testRenderMultipleLines() {
    let lines = render_simple(&["Line 1", "Line 2", "Line 3"], 0, 0, 40, 10, false, false);

    // Top border + 3 content lines + bottom border
    assert_eq!(5, lines.len());
}

#[test]
fn testRenderLinesDoNotExceedWidth() {
    let width = 30;
    let lines = render_simple(
        &["Hello World", "Second line"],
        0,
        5,
        width,
        10,
        false,
        false,
    );

    for (i, line) in lines.iter().enumerate() {
        let line_width = AnsiUtils::visible_width(line);
        assert!(
            line_width <= usize::try_from(width).unwrap(),
            "Line {i} exceeds width: {line_width} > {width}",
        );
    }
}

#[test]
fn testRenderScrollIndicatorAbove() {
    let lines = render_with_viewport(
        &["Line 0", "Line 1", "Line 2"],
        viewport(1, 2, 1, 0),
        1,
        0,
        40,
        10,
        false,
        false,
    );

    let top_border = AnsiUtils::strip_ansi_codes(&lines[0]);
    assert_contains("↑", &top_border);
    assert_contains("1 more", &top_border);
}

#[test]
fn testRenderScrollIndicatorBelow() {
    let lines = render_with_viewport(
        &["Line 0", "Line 1", "Line 2"],
        viewport(0, 2, 0, 1),
        0,
        0,
        40,
        10,
        false,
        false,
    );

    let bottom_border = AnsiUtils::strip_ansi_codes(&lines[lines.len() - 1]);
    assert_contains("↓", &bottom_border);
    assert_contains("1 more", &bottom_border);
}

#[test]
fn testRenderPadsInFillMode() {
    let max_display_rows = 10;
    let lines = render_simple(
        &["Line 1", "Line 2"],
        0,
        0,
        40,
        max_display_rows,
        true,
        false,
    );

    // Top border + maxDisplayRows content rows + bottom border
    assert_eq!(max_display_rows + 2, lines.len());
}

#[test]
fn testRenderWrappedLineDoesNotExceedWidth() {
    let width = 20;
    let long_line = "x".repeat(50);
    let lines = render_simple(&[long_line.as_str()], 0, 0, width, 10, false, false);

    for (i, line) in lines.iter().enumerate() {
        let line_width = AnsiUtils::visible_width(line);
        assert!(
            line_width <= usize::try_from(width).unwrap(),
            "Line {i} exceeds width: {line_width} > {width}",
        );
    }
}

#[test]
fn testRenderCursorAtEndProducesValidUtf8() {
    let lines = render_simple(&["café"], 0, "café".len(), 40, 10, false, true);

    for line in &lines {
        assert!(
            std::str::from_utf8(line).is_ok(),
            "Line should be valid UTF-8"
        );
    }
}

#[test]
fn testCursorAtTheEndOfAFullLineSitsOnItsLastCharacterThatTakesAColumn() {
    let lines = render_simple(
        &["abcd\u{2069}"],
        0,
        "abcd\u{2069}".len(),
        4,
        10,
        false,
        true,
    );

    assert_eq!(
        [
            b"abc".as_slice(),
            &AnsiUtils::cursor_marker(CursorShape::Block),
            "d\u{2069}".as_bytes()
        ]
        .concat(),
        lines[1]
    );
}

#[test]
fn testRenderEmojiProducesValidUtf8() {
    let lines = render_simple(&["📝 Hello"], 0, 0, 40, 10, false, true);

    for line in &lines {
        assert!(
            std::str::from_utf8(line).is_ok(),
            "Line should be valid UTF-8"
        );
    }
}

/// A grapheme cannot be split, so the wrapper hands back a chunk wider
/// than the width whenever one character does not fit in the whole box.
#[test]
fn testACharacterWiderThanTheBoxDoesNotOverflowTheLine() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";

    for doc_lines in [
        vec!["日本".to_owned()],
        vec![format!("x{family}y")],
        vec![family.to_owned()],
    ] {
        let doc_lines: Vec<&str> = doc_lines.iter().map(String::as_str).collect();
        for columns in [1, 2, 3, 4] {
            for line in render_simple(&doc_lines, 0, 0, columns, 10, false, false) {
                assert!(
                    AnsiUtils::visible_width(&line) <= usize::try_from(columns).unwrap(),
                    "Every rendered row fits in {columns} columns.",
                );
            }
        }
    }
}

/// The scroll indicator is thirteen columns of its own before any frame is
/// drawn around it, and a pane can be narrower than that.
#[test]
fn testTheScrollIndicatorIsCutToTheWidth() {
    let doc_lines = ["one", "two", "three", "four", "five", "six"];
    let viewport = viewport(2, 2, 2, 2);

    for columns in [40, 14, 13, 12, 8, 5, 1] {
        for line in render_with_viewport(&doc_lines, viewport, 2, 0, columns, 10, false, false) {
            assert!(
                AnsiUtils::visible_width(&line) <= usize::try_from(columns).unwrap(),
                "Every row fits in {columns} columns.",
            );
        }
    }
}

#[test]
fn testTheScrollIndicatorStillFillsTheFrameWhenItFits() {
    let doc_lines = ["one", "two", "three", "four"];
    let viewport = viewport(1, 1, 1, 2);

    let lines = render_with_viewport(&doc_lines, viewport, 1, 0, 20, 10, false, false);

    assert_eq!(
        "─── ↑ 1 more ───────".as_bytes(),
        AnsiUtils::strip_ansi_codes(&lines[0])
    );
    assert_eq!(
        "─── ↓ 2 more ───────".as_bytes(),
        AnsiUtils::strip_ansi_codes(&lines[lines.len() - 1])
    );
}

/// The viewport measures in logical lines and keeps at least one so the
/// cursor line is drawn; a single line can wrap to more rows than the
/// editor has.
#[test]
fn testAWrappedLineDoesNotRenderMoreRowsThanTheEditorHas() {
    let first = "word ".repeat(40);
    let doc_lines = [first.as_str(), "second line", "third line"];

    for columns in [40, 20, 10, 6] {
        for max_display_rows in [1, 3, 5] {
            let viewport = viewport(0, 1, 0, 2);

            let lines = render_with_viewport(
                &doc_lines,
                viewport,
                0,
                0,
                columns,
                max_display_rows,
                false,
                false,
            );

            // Two frame rows on top of the content.
            assert!(
                lines.len() <= max_display_rows + 2,
                "{columns} columns, {max_display_rows} rows allowed.",
            );
        }
    }
}

#[test]
fn testTheCursorStaysOnScreenWhenItsLineIsCutDown() {
    let first = "word ".repeat(40);
    let doc_lines = [first.as_str()];
    let viewport = viewport(0, 1, 0, 0);

    // The cursor sits at the very end, which wraps far past the third row.
    let lines = render_with_viewport(
        &doc_lines,
        viewport,
        0,
        doc_lines[0].len() - 1,
        10,
        3,
        false,
        true,
    );

    assert_eq!(5, lines.len());
    assert!(
        crate::support::contains(lines.concat(), AnsiUtils::CURSOR_MARKER_PREFIX),
        "The window follows the cursor instead of showing the top of the line."
    );
}

/// PHP's `['scroll_offset' => .., 'visible_line_count' => .., 'lines_above'
/// => .., 'lines_below' => ..]`.
fn viewport(
    scroll_offset: usize,
    visible_line_count: usize,
    lines_above: usize,
    lines_below: usize,
) -> Viewport {
    Viewport {
        scroll_offset,
        visible_line_count,
        lines_above,
        lines_below,
    }
}

#[expect(clippy::fn_params_excessive_bools, reason = "upstream's helper")]
fn render_simple(
    doc_lines: &[&str],
    cursor_line: usize,
    cursor_col: usize,
    columns: i64,
    max_display_rows: usize,
    vertically_expanded: bool,
    focused: bool,
) -> Vec<Vec<u8>> {
    let viewport = viewport(0, doc_lines.len(), 0, 0);

    render_with_viewport(
        doc_lines,
        viewport,
        cursor_line,
        cursor_col,
        columns,
        max_display_rows,
        vertically_expanded,
        focused,
    )
}

#[expect(clippy::too_many_arguments, reason = "upstream's helper")]
#[expect(clippy::fn_params_excessive_bools, reason = "upstream's helper")]
fn render_with_viewport(
    doc_lines: &[&str],
    viewport: Viewport,
    cursor_line: usize,
    cursor_col: usize,
    columns: i64,
    max_display_rows: usize,
    vertically_expanded: bool,
    focused: bool,
) -> Vec<Vec<u8>> {
    EditorRenderer::new().render(
        doc_lines,
        &viewport,
        cursor_line,
        cursor_col,
        columns,
        max_display_rows,
        vertically_expanded,
        focused,
        CursorShape::Block,
        &Style::new(),
    )
}
