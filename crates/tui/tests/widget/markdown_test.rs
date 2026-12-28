//! Upstream: symfony/tui Tests/Widget/MarkdownTest.php

use std::cell::RefCell;
use std::rc::Rc;

use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::render::{RenderContext, Renderer, WidgetRendererInterface};
use php2rs_rustfony_tui::style::{Style, StyleSheet};
use php2rs_rustfony_tui::terminal::{ScreenBuffer, VirtualTerminal};
use php2rs_rustfony_tui::widget::{MarkdownWidget, Widget, WidgetRef};
use php2rs_rustfony_tui::{Tui, TuiOptions};
use rstest::rstest;

use crate::support::{assert_contains, assert_not_contains, count, show};

/// A `MarkdownWidget` attached to a Tui context so stylesheet sub-element
/// resolution (`::bold`, `::italic`, etc.) works; the Tui is kept with it.
fn create_markdown(text: &str) -> (Rc<Tui>, Rc<MarkdownWidget>) {
    let terminal = Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false)));
    let tui = Tui::new(terminal);
    let md = MarkdownWidget::new(text);
    tui.add(md.clone());
    (tui, md)
}

/// A `MarkdownWidget` in a Tui whose style sheet gives `::code` a blue
/// background.
fn create_markdown_with_blue_code(text: &str) -> (Rc<Tui>, Rc<MarkdownWidget>) {
    let terminal = Rc::new(RefCell::new(VirtualTerminal::new(30, 24, false)));
    let tui = Tui::with(
        terminal,
        TuiOptions {
            style_sheet: Some(StyleSheet::new([(
                format!("{}::code", MarkdownWidget::CLASS),
                Style::new().with_background("blue").unwrap(),
            )])),
            ..TuiOptions::default()
        },
    )
    .unwrap();
    let md = MarkdownWidget::new(text);
    tui.add(md.clone());
    (tui, md)
}

fn render(md: &MarkdownWidget, columns: i64, rows: i64) -> Vec<Vec<u8>> {
    md.render(&RenderContext::new(columns, rows)).unwrap()
}

/// Render a widget through the Renderer pipeline to get full chrome
/// applied.
fn render_through_renderer(widget: &Rc<MarkdownWidget>, columns: i64, rows: i64) -> Vec<Vec<u8>> {
    let renderer = Renderer::new();
    let widget: WidgetRef = widget.clone();
    renderer
        .render_widget_lines(&widget, &RenderContext::new(columns, rows))
        .unwrap()
        .to_array()
}

fn set_style(md: &MarkdownWidget, style: Style) {
    md.base().set_style(Some(Rc::new(style)));
}

/// `array_map(rtrim(...), array_map(AnsiUtils::stripAnsiCodes(...), $lines))`.
fn plain(lines: &[Vec<u8>]) -> Vec<String> {
    lines
        .iter()
        .map(|line| {
            show(AnsiUtils::strip_ansi_codes(line))
                .trim_end()
                .to_owned()
        })
        .collect()
}

/// `implode("\n", $lines)`.
fn joined(lines: &[Vec<u8>]) -> Vec<u8> {
    lines.join(&b'\n')
}

/// The cells of a screen that the lines are written to, one line per row.
fn cells(lines: &[Vec<u8>], columns: i64) -> ScreenBuffer {
    let mut screen = ScreenBuffer::new(columns, i64::try_from(lines.len()).unwrap().max(1));
    screen.write(&lines.join(&b"\r\n"[..]));
    screen
}

/// `implode('', array_column($cells, 'char'))`.
fn row_chars(screen: &ScreenBuffer, row: usize) -> String {
    screen.get_cells()[row]
        .values()
        .map(|cell| show(&cell.char))
        .collect()
}

/// The style of a cell.
fn style_at(screen: &ScreenBuffer, row: usize, column: usize) -> Vec<u8> {
    screen.get_cells()[row][&i64::try_from(column).unwrap()]
        .style
        .clone()
}

/// The style of the first cell holding `char` on the row.
fn style_of(screen: &ScreenBuffer, row: usize, char: &str) -> Vec<u8> {
    screen.get_cells()[row]
        .values()
        .find(|cell| cell.char == char.as_bytes())
        .unwrap()
        .style
        .clone()
}

#[test]
fn testRenderEmpty() {
    let (_tui, md) = create_markdown("");
    let lines = render(&md, 40, 24);

    assert_eq!(Vec::<Vec<u8>>::new(), lines);
}

#[rstest]
#[case::plain_text("Hello World", 40, &["Hello World"])]
#[case::heading("# Heading", 40, &["Heading"])]
#[case::bold_ansi_code("This is **bold** text", 60, &["\x1b[1m", "bold"])]
#[case::italic_ansi_code("This is *italic* text", 60, &["\x1b[3m"])]
#[case::inline_code("Use `code` here", 60, &["code"])]
#[case::code_block("```php\necho 'hello';\n```", 40, &["echo"])]
#[case::blockquote("> This is a quote", 40, &["This is a quote"])]
#[case::unordered_list("- Item 1\n- Item 2", 40, &["Item 1", "Item 2"])]
#[case::horizontal_rule("---", 40, &["─"])]
#[case::table("| A | B |\n| - | - |\n| 1 | 2 |", 40, &["A", "1", "┌"])]
#[case::link("[Click here](https://example.com)", 60, &["Click here", "example.com"])]
fn testRenderElement(
    #[case] markdown: &str,
    #[case] width: i64,
    #[case] expected_substrings: &[&str],
) {
    let (_tui, md) = create_markdown(markdown);
    let content = joined(&render(&md, width, 24));

    for expected in expected_substrings {
        assert_contains(expected, &content);
    }
}

#[rstest]
#[case::bare_url("See https://example.com for more", "See https://example.com for more")]
#[case::url_in_angle_brackets(
    "See <https://example.com> for more",
    "See https://example.com for more"
)]
#[case::bare_email("Ask me@example.com for more", "Ask me@example.com for more")]
#[case::email_in_angle_brackets("Ask <me@example.com> for more", "Ask me@example.com for more")]
#[case::text_equal_to_the_url("[https://example.com](https://example.com)", "https://example.com")]
#[case::styled_text_equal_to_the_url(
    "[https://**example**.com](https://example.com)",
    "https://example.com"
)]
#[case::other_text(
    "[Click here](https://example.com)",
    "Click here (https://example.com)"
)]
#[case::other_url_as_text(
    "[https://example.com](https://example.org)",
    "https://example.com (https://example.org)"
)]
#[case::bare_domain("See www.example.com", "See www.example.com (http://www.example.com)")]
fn testLinkUrlIsShownOnce(#[case] markdown: &str, #[case] expected: &str) {
    let (_tui, md) = create_markdown(markdown);
    let lines = render(&md, 80, 24);

    let stripped: Vec<String> = lines
        .iter()
        .map(|line| show(AnsiUtils::strip_ansi_codes(line)))
        .collect();
    assert_eq!(vec![expected.to_owned()], stripped);
}

#[test]
fn testRenderUnattachedUsesDefaultElementStyles() {
    let md = MarkdownWidget::new("# Hello\n\nsome **bold** and *italic* text");
    let content = joined(&render(&md, 60, 24));

    assert_contains(b"\x1b[1m", &content);
    assert_contains(b"\x1b[3m", &content);
    assert_contains("Hello", &content);
    assert_not_contains("# Hello", AnsiUtils::strip_ansi_codes(&content));
}

#[test]
fn testRenderWithPadding() {
    let (_tui, md) = create_markdown("Hello");
    set_style(&md, Style::new().with_padding_array(&[1, 2]).unwrap());
    let lines = render_through_renderer(&md, 40, 24);

    // Should have top + content + bottom = 3 lines
    assert_eq!(3, lines.len());
}

/// `assertLessThanOrEqual($width, AnsiUtils::visibleWidth($line))` for
/// each line.
#[track_caller]
fn assert_lines_fit(lines: &[Vec<u8>], width: usize) {
    for (i, line) in lines.iter().enumerate() {
        let line_width = AnsiUtils::visible_width(line);
        assert!(
            line_width <= width,
            "Line {i} exceeds width: {line_width} > {width}"
        );
    }
}

#[test]
fn testAllLinesRespectWidth() {
    let text = "# Heading\n\nThis is a paragraph with **bold** and *italic* text.\n\n- List item 1\n- List item 2\n\n| A | B |\n| - | - |\n| 1 | 2 |\n\n> Blockquote";
    let (_tui, md) = create_markdown(text);
    set_style(&md, Style::new().with_padding_array(&[0, 1]).unwrap());
    let lines = render_through_renderer(&md, 50, 24);

    assert_lines_fit(&lines, 50);
}

#[test]
fn testSetTextSanitizesInvalidUtf8() {
    // "\x80" is an invalid UTF-8 continuation byte on its own
    let md = MarkdownWidget::new(b"Hello \x80World");
    assert_eq!(b"Hello World".to_vec(), md.get_text());

    // Also via setText()
    md.set_text(b"Foo \xC0\xC1 Bar");
    assert_eq!(b"Foo  Bar".to_vec(), md.get_text());

    // "crème café" in ISO-8859-1
    md.set_text(b"cr\xE8me caf\xE9");
    assert_eq!(b"crme caf".to_vec(), md.get_text());
}

#[test]
fn testSetTextPreservesValidUtf8() {
    let text = "Hello 😀 World; café";
    let (_tui, md) = create_markdown(text);
    assert_eq!(text.as_bytes().to_vec(), md.get_text());
}

#[test]
fn testGetTextIsStableAcrossRenders() {
    let md = MarkdownWidget::new(b"Hello \x80World");
    let text_before = md.get_text();
    render(&md, 40, 24);
    assert_eq!(text_before, md.get_text());
}

#[test]
fn testCacheInvalidation() {
    let (_tui, md) = create_markdown("Hello");
    let lines1 = render(&md, 40, 24);

    md.set_text("World");
    let lines2 = render(&md, 40, 24);

    assert_contains("Hello", &lines1[0]);
    assert_contains("World", &lines2[0]);
}

#[rstest]
#[case::decimal("a &#27;]0;title&#7; b")]
#[case::hexadecimal("a &#x1b;]0;title&#x7; b")]
#[case::C1("a &#x9d;]0;title&#x9c; b")]
#[case::heading("# &#27;]0;title&#7;")]
#[case::link_text("[&#27;]0;title&#7;](https://example.com)")]
#[case::image_text("![&#27;]0;title&#7;](https://example.com)")]
#[case::table_cell("| a |\n|---|\n| &#27;]0;title&#7; |")]
fn testControlCharactersWrittenAsEntitiesAreStripped(#[case] markdown: &str) {
    let (_tui, md) = create_markdown(markdown);
    let content = joined(&render(&md, 60, 24));

    assert_contains("]0;title", &content);
    // assertDoesNotMatchRegularExpression("/\x1b\\]|\x07|\xc2[\x80-\x9f]/")
    assert_not_contains(b"\x1b]", &content);
    assert_not_contains(b"\x07", &content);
    assert!(
        !content
            .windows(2)
            .any(|w| w[0] == 0xc2 && (0x80..=0x9f).contains(&w[1])),
        "{:?} holds a C1 control",
        show(&content)
    );
}

#[test]
fn testRenderRawHtmlTags() {
    let (_tui, md) = create_markdown("Hello <b>world</b> and <system-reminder> test");
    let content = render(&md, 60, 24).concat();

    assert_contains("<b>", &content);
    assert_contains("</b>", &content);
    assert_contains("<system-reminder>", &content);
    assert_contains("world", &content);
}

#[test]
fn testRenderRawHtmlBlocksWithoutDroppingSurroundingText() {
    let (_tui, md) = create_markdown("before\n<div>inside</div>\nafter");
    let content = joined(&render(&md, 60, 24));

    assert_contains("before", &content);
    assert_contains("<div>inside</div>", &content);
    assert_contains("after", &content);
}

#[test]
fn testLongLinesAreWrapped() {
    // Test that very long lines are properly wrapped to fit within width
    let (_tui, md) = create_markdown(&"word ".repeat(100));
    set_style(&md, Style::new().with_padding_array(&[0, 1]).unwrap());
    let lines = render_through_renderer(&md, 80, 24);

    assert_lines_fit(&lines, 80);
}

#[test]
fn testCodeBlockWithLongLines() {
    // Test that code blocks with very long lines don't exceed width
    let text = format!("```\n{}\n```", "x".repeat(200));
    let (_tui, md) = create_markdown(&text);
    set_style(&md, Style::new().with_padding_array(&[0, 1]).unwrap());
    let lines = render_through_renderer(&md, 100, 24);

    assert_lines_fit(&lines, 100);
}

#[rstest]
#[case::fenced("```\ncomposer require symfony/tui\n```", 20, &["  composer require", "  symfony/tui"])]
#[case::highlighted("```php\n$total = $price + $shipping;\n```", 20, &["  $total = $price +", "  $shipping;"])]
#[case::indented("    composer require symfony/tui", 20, &["  composer require", "  symfony/tui"])]
#[case::longer_than_the_width("```\nabcdefghijklmno\n```", 12, &["  abcdefghij", "  klmno"])]
#[case::wide_characters("```\n日本語日本語\n```", 9, &["  日本語", "  日本語"])]
#[case::indentation_and_empty_lines("```\na\n\n    b\n```", 20, &["  a", "", "      b"])]
fn testLongCodeLineIsWrapped(
    #[case] markdown: &str,
    #[case] columns: i64,
    #[case] expected: &[&str],
) {
    let (_tui, md) = create_markdown(markdown);
    let lines = render(&md, columns, 24);

    for line in &lines {
        assert_eq!(
            usize::try_from(columns).unwrap(),
            AnsiUtils::visible_width(line)
        );
    }

    assert_eq!(expected, plain(&lines[1..lines.len() - 1]));
}

#[rstest]
#[case::docblock("/**\n * Docblock line two\n */", 2, "D")]
#[case::block_comment("/* one\n   two */", 2, "t")]
#[case::docblock_after_a_tag(DOCBLOCK, 4, "v")]
#[case::docblock_on_the_line_after_a_tag(DOCBLOCK, 5, "m")]
fn testHighlightedTokenKeepsItsColorOnItsNextLines(
    #[case] code: &str,
    #[case] next_row: usize,
    #[case] next_row_char: &str,
) {
    let lines = render(&MarkdownWidget::new(format!("```php\n{code}\n```")), 40, 24);

    let mut styles = Vec::new();
    for (row, char) in [(1, "/"), (next_row, next_row_char)] {
        let mut screen = ScreenBuffer::new(40, 1);
        screen.write(&lines[row]);
        styles.push(style_of(&screen, 0, char));
    }

    assert_ne!(Vec::<u8>::new(), styles[0]);
    assert_eq!(show(&styles[0]), show(&styles[1]));
}

/// The docblock of `multiLineTokenProvider()`'s last two cases.
const DOCBLOCK: &str = "/**\n * Summary\n *\n * @param int $x the x value\n * more text\n */";

#[test]
fn testRenderTaskListCheckboxes() {
    let (_tui, md) =
        create_markdown("- [x] done\n- [ ] todo that wraps onto a second line\n1. [x] first");
    let lines = render(&md, 24, 24);

    assert_eq!(
        [
            "• [x] done",
            "• [ ] todo that wraps",
            "      onto a second line",
            "",
            "1. [x] first",
        ],
        plain(&lines)[..]
    );
}

#[test]
fn testRenderSingleTildesAsText() {
    let (_tui, md) = create_markdown("range 5~10 and 20~30 ok, ~~gone~~");
    let line = render(&md, 60, 24).swap_remove(0);

    assert_eq!(
        "range 5~10 and 20~30 ok, gone",
        show(AnsiUtils::strip_ansi_codes(&line))
    );
    assert_eq!(
        1,
        count(&line, b"\x1b[9m"),
        "Only the double tilde strikes text through"
    );
    assert_contains(b"\x1b[9mgone", &line);
}

#[test]
fn testStrikethroughThatWrapsDoesNotGoOnIntoThePadding() {
    let (_tui, md) = create_markdown("~~strikethrough text that wraps~~");
    set_style(
        &md,
        Style::new()
            .with_padding_array(&[0, 1])
            .unwrap()
            .with_background("blue")
            .unwrap(),
    );

    assert_eq!(
        vec![
            b"\x1b[44m \x1b[9mstrikethroug\x1b[29m \x1b[49m".to_vec(),
            b"\x1b[44m \x1b[9mh text that\x1b[29m  \x1b[49m".to_vec(),
            b"\x1b[44m \x1b[9mwraps\x1b[29m\x1b[44m        \x1b[49m".to_vec(),
        ],
        render_through_renderer(&md, 14, 24)
    );
}

#[rstest]
#[case::heading_color_after_inline_code("# Use `foo` now", "w", b"\x1b[1;36m")]
#[case::heading_bold_after_strong("# **A** b", "b", b"\x1b[1;36m")]
#[case::quote_italic_after_emphasis("> a *b* c", "c", b"\x1b[3m")]
fn testBlockStyleIsRestoredAfterAnInlineStyle(
    #[case] markdown: &str,
    #[case] char: &str,
    #[case] block_style: &[u8],
) {
    let lines = render(&MarkdownWidget::new(markdown), 40, 24);
    let mut screen = ScreenBuffer::new(40, 3);
    screen.write(&lines[0]);

    assert_eq!(show(block_style), show(style_of(&screen, 0, char)));
}

#[test]
fn testWrappedTableCellStyleDoesNotLeakIntoTheRestOfTheRow() {
    let lines = render(
        &MarkdownWidget::new("| a | b |\n|---|---|\n| **bold text that wraps a lot here** | x |"),
        30,
        24,
    );
    let screen = cells(&lines, 30);

    assert_eq!("│ bold text that wraps a │ x │", row_chars(&screen, 3));
    assert_eq!(
        b"\x1b[1m".to_vec(),
        style_at(&screen, 3, 2),
        "The wrapped text is bold"
    );
    assert_eq!(
        Vec::<u8>::new(),
        style_at(&screen, 3, 24),
        "The padding is not bold"
    );
    assert_eq!(
        Vec::<u8>::new(),
        style_at(&screen, 3, 25),
        "The border is not bold"
    );
    assert_eq!(
        Vec::<u8>::new(),
        style_at(&screen, 3, 27),
        "The next cell is not bold"
    );
}

#[test]
fn testWrappedCodeBackgroundDoesNotGoOnIntoThePadding() {
    let (_tui, md) = create_markdown_with_blue_code("see `code text that wraps` end");
    set_style(&md, Style::new().with_padding_array(&[0, 1]).unwrap());

    assert_eq!(
        vec![
            b" see \x1b[44mcode\x1b[49m     ".to_vec(),
            b" \x1b[44mtext that\x1b[49m    ".to_vec(),
            b" \x1b[44mwraps\x1b[49m end    ".to_vec(),
        ],
        render_through_renderer(&md, 14, 24)
    );
}

#[test]
fn testWrappedTableCellBackgroundDoesNotLeakIntoTheRestOfTheRow() {
    let (_tui, md) = create_markdown_with_blue_code(
        "| a | b |\n|---|---|\n| `code text that wraps a lot here` | x |",
    );
    let lines = render(&md, 30, 24);
    let screen = cells(&lines, 30);

    assert_eq!("│ code text that wraps a │ x │", row_chars(&screen, 3));
    assert_eq!(
        b"\x1b[44m".to_vec(),
        style_at(&screen, 3, 2),
        "The wrapped code has a background"
    );
    assert_eq!(
        Vec::<u8>::new(),
        style_at(&screen, 3, 24),
        "The padding has no background"
    );
    assert_eq!(
        Vec::<u8>::new(),
        style_at(&screen, 3, 27),
        "The next cell has no background"
    );
    assert_eq!(
        Vec::<u8>::new(),
        style_at(&screen, 4, 0),
        "The next line has no background"
    );
}

#[test]
fn testWrappedTableCellInABlockquoteKeepsTheQuoteStyleForTheRestOfTheRow() {
    let lines = render(
        &MarkdownWidget::new(
            "> | a | b |\n> |---|---|\n> | **bold text that wraps a lot here** | x |",
        ),
        30,
        24,
    );
    let screen = cells(&lines, 30);

    assert_eq!("│ │ bold text that wraps │ x │", row_chars(&screen, 3));
    assert_eq!(
        b"\x1b[1;3m".to_vec(),
        style_at(&screen, 3, 4),
        "The wrapped text is bold and in the quote style"
    );
    assert_eq!(
        b"\x1b[3m".to_vec(),
        style_at(&screen, 3, 25),
        "The border is in the quote style"
    );
    assert_eq!(
        b"\x1b[3m".to_vec(),
        style_at(&screen, 3, 27),
        "The next cell is in the quote style"
    );
}

/// The lines of the text rendered unattached, without styles and
/// trailing spaces.
fn render_plain(text: &str, columns: i64) -> Vec<String> {
    plain(&render(&MarkdownWidget::new(text), columns, 24))
}

/// While the text is streamed, the closing fence of a code block arrives
/// one character at a time.
#[rstest]
#[case::one_backtick("```\necho 1;\n`", "```\necho 1;\n```")]
#[case::two_backticks("```php\necho 1;\n``", "```php\necho 1;\n```")]
#[case::tildes("~~~~\nx\n~~~", "~~~~\nx\n~~~~")]
#[case::in_a_list_item("- a\n\n  ```\n  x\n  ``", "- a\n\n  ```\n  x\n  ```")]
#[case::in_a_blockquote("> ```\n> x\n> ``", "> ```\n> x\n> ```")]
fn testPartialClosingFenceIsNotRenderedAsCode(#[case] markdown: &str, #[case] complete: &str) {
    assert_eq!(render_plain(complete, 20), render_plain(markdown, 20));
}

#[rstest]
#[case::closed_followed_by_a_paragraph("```\nx\n``\n```\n\nafter", "  ``")]
#[case::closed_last_block("```\nx\n``\n```", "  ``")]
#[case::closed_by_a_longer_fence("```\nx\n``\n````", "  ``")]
#[case::shorter_fence_in_a_longer_one("````md\n```php\necho 1;\n```\n````", "  ```")]
#[case::closed_tildes("~~~\nx\n~~\n~~~", "  ~~")]
#[case::closed_in_a_list_item("- a\n\n  ```\n  x\n  ``\n  ```", "    ``")]
#[case::followed_by_a_link_reference_definition(
    "```\nx\n``\n```\n\n[a]: https://example.com",
    "  ``"
)]
#[case::unclosed_line_complete("```\nx\n``\n", "  ``")]
fn testCodeEndingWithFenceCharactersIsKept(#[case] markdown: &str, #[case] last_code_line: &str) {
    let lines = render_plain(markdown, 20);

    assert!(
        lines.iter().any(|line| line == last_code_line),
        "{lines:?} does not contain {last_code_line:?}"
    );
}

#[rstest]
#[case::tight_list("- a\n- b", &["• a", "• b"])]
#[case::loose_list("- a\n\n- b\n- c", &["• a", "", "• b", "", "• c"])]
#[case::loose_ordered_list("1. a\n\n2. b", &["1. a", "", "2. b"])]
#[case::paragraphs_in_a_loose_list_item("1. a\n\n   b\n\n   c\n2. d", &["1. a", "", "   b", "", "   c", "", "2. d"])]
#[case::code_block_in_a_loose_list_item("- a\n\n  ```\n  x\n  ```", &["• a", "", "  ──────────────────", "    x", "  ──────────────────"])]
#[case::nested_list_in_a_loose_list_item("- a\n\n  - b\n  - c", &["• a", "", "  • b", "  • c"])]
#[case::paragraphs_in_a_tight_list_item("- a\n  b", &["• a", "  b"])]
#[case::nested_list_in_a_tight_list_item("- a\n  - b", &["• a", "  • b"])]
#[case::empty_list_item("1. a\n2.\n3. c", &["1. a", "2.", "3. c"])]
#[case::empty_first_and_last_list_items("-\n- b\n-", &["•", "• b", "•"])]
#[case::empty_loose_list_item("- a\n\n-\n\n- c", &["• a", "", "•", "", "• c"])]
#[case::empty_nested_list_item("- a\n  - b\n  -\n  - c", &["• a", "  • b", "  •", "  • c"])]
#[case::empty_list_item_in_a_blockquote("> - a\n> -", &["│ • a", "│ •"])]
fn testLooseListItemsAreSeparatedByABlankLine(#[case] markdown: &str, #[case] expected: &[&str]) {
    assert_eq!(expected, render_plain(markdown, 20));
}

#[rstest]
#[case::block_and_inline(
    "## [1.0.0]\n\n<!-- release-notes:start -->\nFixed a bug.\n\nSee <!-- todo: link --> the docs.",
    "## [1.0.0]\n\nFixed a bug.\n\nSee the docs."
)]
#[case::comment_only_blocks(
    "<!-- start -->\n\n## [1.0.0]\n\n<!-- a -->\n\n- item\n\n<!-- b -->\n\n## [0.9.0]\n\n<!-- end -->",
    "## [1.0.0]\n\n- item\n\n## [0.9.0]"
)]
#[case::multi_line("<!--\nmulti\nline\n-->\ntext", "text")]
#[case::unclosed_while_streaming("text\n\n<!-- streaming", "text")]
#[case::in_blockquotes_and_list_items(
    "> q\n>\n> <!-- c -->\n>\n> r\n\n- a\n\n  <!-- c -->\n\n  b\n- <!-- c --> item",
    "> q\n>\n> r\n\n- a\n\n  b\n- item"
)]
#[case::blockquote_holding_only_a_comment("a\n\n> <!-- c -->\n\nb", "a\n\nb")]
#[case::in_a_heading("# <!-- c --> Title", "# Title")]
#[case::inline_no_space_after("a <!-- c -->b", "a b")]
#[case::inline_no_space_before("a<!-- c --> b", "a b")]
#[case::two_inline_comments("a <!-- x --> <!-- y --> b", "a b")]
#[case::list_item_holding_only_a_comment("1. a\n2. <!-- c -->\n3. b", "1. a\n2. b")]
#[case::loose_list_item_holding_only_a_comment("- a\n\n- <!-- c -->\n\n- b", "- a\n\n- b")]
fn testHtmlCommentsAreHidden(#[case] markdown: &str, #[case] without_comments: &str) {
    assert_eq!(
        render_plain(without_comments, 60),
        render_plain(markdown, 60)
    );
}

#[rstest]
#[case::inline_tag("with <tag> markers", &["with <tag> markers"])]
#[case::text_after_a_comment("<!-- c --> trailing text", &["trailing text"])]
#[case::HTML_block("<div>\n<!-- c -->a</div>", &["<div>", "a</div>"])]
#[case::unclosed_comment_in_an_attribute("<div title=\"<!--\">\nhello\n</div>", &["<div title=\"<!--\">", "hello", "</div>"])]
#[case::script("<script>\nif (a <!--b) x();\n</script>", &["<script>", "if (a <!--b) x();", "</script>"])]
#[case::comment_in_a_script("<script>\nx = '<!-- c -->';\n</script>", &["<script>", "x = '<!-- c -->';", "</script>"])]
fn testHtmlIsKeptWithoutItsComments(#[case] markdown: &str, #[case] expected: &[&str]) {
    assert_eq!(expected, render_plain(markdown, 60));
}

/// A two-digit marker is four columns wide, so the item's text has four
/// fewer columns to wrap into and its continuation lines line up under
/// it.
#[test]
fn testOrderedListWithTwoDigitMarkers() {
    let mut markdown = String::new();
    for i in 1..=11 {
        markdown.push_str(&i.to_string());
        markdown.push_str(". item text that is fairly long here\n");
    }

    let (_tui, md) = create_markdown(&markdown);
    let lines: Vec<String> = render(&md, 20, 60)
        .iter()
        .map(|line| show(AnsiUtils::strip_ansi_codes(line)))
        .collect();

    for line in &lines {
        assert!(AnsiUtils::visible_width(line.as_bytes()) <= 20);
    }

    let tenth = lines.iter().position(|line| line == "10. item text that");
    let tenth = tenth.unwrap_or_else(|| {
        panic!(
            "The tenth item starts a line of its own: {}",
            lines.join(" / ")
        )
    });
    assert!(
        lines[tenth + 1].starts_with("    "),
        "Continuation lines are indented under the text, not under the marker."
    );
}

/// The borders are drawn from the computed column widths, so those widths
/// have to add up to the space the table was given.
#[test]
fn testTableWithOneVeryWideColumnStaysInsideTheWidth() {
    let markdown = format!(
        "| {} | b | c |\n|---|---|---|\n| {} | y | z |\n",
        "W".repeat(60),
        "X".repeat(60)
    );

    let (_tui, md) = create_markdown(&markdown);

    for columns in [14, 16, 20, 30] {
        let lines = render(&md, columns, 60);
        assert!(show(AnsiUtils::strip_ansi_codes(&lines[0])).starts_with('┌'));
        for line in &lines {
            assert_eq!(
                usize::try_from(columns).unwrap(),
                AnsiUtils::visible_width(line),
                "Every table row fills exactly {columns} columns."
            );
        }
    }
}

#[rstest]
#[case::short_word_next_to_a_long_text("| Id | Description |\n|---|---|\n| alpha | the first letter of the greek alphabet |", 34, &[
    "┌───────┬────────────────────────┐",
    "│ Id    │ Description            │",
    "├───────┼────────────────────────┤",
    "│ alpha │ the first letter of    │",
    "│       │ the greek alphabet     │",
    "└───────┴────────────────────────┘",
])]
#[case::styled_word("| Id | Text |\n|---|---|\n| **alpha** | one two three four |", 22, &[
    "┌───────┬────────────┐",
    "│ Id    │ Text       │",
    "├───────┼────────────┤",
    "│ alpha │ one two    │",
    "│       │ three four │",
    "└───────┴────────────┘",
])]
#[case::wide_character_next_to_a_word_that_does_not_fit("| Flag | 值 |\n|---|---|\n| ENABLE_EXPERIMENTAL_FEATURE | 否 |", 24, &[
    "┌─────────────────┬────┐",
    "│ Flag            │ 值 │",
    "├─────────────────┼────┤",
    "│ ENABLE_EXPERIME │ 否 │",
    "│ NTAL_FEATURE    │    │",
    "└─────────────────┴────┘",
])]
#[case::no_break_space("| Id | Text |\n|---|---|\n| 10\u{a0}km | one two three four |", 22, &[
    "┌───────┬────────────┐",
    "│ Id    │ Text       │",
    "├───────┼────────────┤",
    "│ 10\u{a0}km │ one two    │",
    "│       │ three four │",
    "└───────┴────────────┘",
])]
#[case::words_next_to_a_URL_that_does_not_fit("| Link | Text |\n|---|---|\n| https://example.com/some/long/path | some configuration |", 33, &[
    "┌───────────────┬───────────────┐",
    "│ Link          │ Text          │",
    "├───────────────┼───────────────┤",
    "│ https://examp │ some          │",
    "│ le.com/some/l │ configuration │",
    "│ ong/path      │               │",
    "└───────────────┴───────────────┘",
])]
#[case::text_that_breaks_between_any_two_characters("| Id | 説明 |\n|---|---|\n| alpha | 日本語の長い説明 |", 20, &[
    "┌───────┬──────────┐",
    "│ Id    │ 説明     │",
    "├───────┼──────────┤",
    "│ alpha │ 日本語の │",
    "│       │ 長い説明 │",
    "└───────┴──────────┘",
])]
#[case::words_next_to_text_that_breaks_between_any_two_characters("| Id | 説明 |\n|---|---|\n| alpha beta gamma | 日本語の長い説明 |", 27, &[
    "┌─────────────┬───────────┐",
    "│ Id          │ 説明      │",
    "├─────────────┼───────────┤",
    "│ alpha beta  │ 日本語の  │",
    "│ gamma       │ 長い説明  │",
    "└─────────────┴───────────┘",
])]
#[case::wide_character_wider_than_its_share_of_the_width("| 是 | ab | cd |\n|---|---|---|\n| 否 | ef | gh |", 14, &[
    "┌────┬───┬───┐",
    "│ 是 │ a │ c │",
    "│    │ b │ d │",
    "├────┼───┼───┤",
    "│ 否 │ e │ g │",
    "│    │ f │ h │",
    "└────┴───┴───┘",
])]
#[case::no_room_for_a_wide_character_in_each_column("| 是 | 否 |\n|---|---|\n| 日 | 本 |", 10, &[
    "是 | 否",
    "日 | 本",
])]
fn testNarrowTableKeepsWordsAndWideCharactersWhole(
    #[case] markdown: &str,
    #[case] columns: i64,
    #[case] expected: &[&str],
) {
    assert_eq!(expected, render_plain(markdown, columns));
}
