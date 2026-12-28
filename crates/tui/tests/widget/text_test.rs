//! Upstream: symfony/tui Tests/Widget/TextTest.php

use std::rc::Rc;

use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::render::{RenderContext, Renderer, WidgetRendererInterface};
use php2rs_rustfony_tui::style::Style;
use php2rs_rustfony_tui::widget::{TextWidget, Widget, WidgetRef};
use rstest::rstest;

use crate::support::{assert_contains, assert_not_contains};

#[test]
fn testRenderSimpleText() {
    let text = TextWidget::new("Hello");
    let lines = render_widget(&text, 20, 24);

    assert_eq!(1, lines.len());
    assert_contains("Hello", &lines[0]);
}

#[test]
fn testRenderWithPadding() {
    let style = Style::new().with_padding_array(&[1, 2]).unwrap();
    let text = TextWidget::new("Hello");
    text.base().set_style(Some(Rc::new(style)));
    let lines = render_widget(&text, 20, 24);

    // Should have 1 top padding + 1 content + 1 bottom padding = 3 lines
    assert_eq!(3, lines.len());

    // All lines should be full width
    for line in &lines {
        assert_eq!(20, AnsiUtils::visible_width(line));
    }

    // Middle line should contain text with padding
    assert_contains("Hello", &lines[1]);
}

#[test]
fn testRenderEmptyText() {
    let text = TextWidget::new("");
    let lines = text.render(&RenderContext::new(20, 24)).unwrap();

    assert_eq!(Vec::<Vec<u8>>::new(), lines);
}

#[test]
fn testRenderWhitespaceOnlyText() {
    let text = TextWidget::new("   ");
    let lines = text.render(&RenderContext::new(20, 24)).unwrap();

    assert_eq!(Vec::<Vec<u8>>::new(), lines);
}

#[test]
fn testRenderWithBackground() {
    let style = Style::new().with_background("red").unwrap();
    let text = TextWidget::new("Hello");
    text.base().set_style(Some(Rc::new(style)));
    let lines = render_widget(&text, 20, 24);

    assert_contains(b"\x1b[41m", &lines[0]);
    assert_eq!(20, AnsiUtils::visible_width(&lines[0]));
}

#[test]
fn testRenderStyledTextEndingWithInvalidUtf8() {
    // "crème café" in ISO-8859-1
    let text = TextWidget::new(b"cr\xE8me caf\xE9".to_vec());
    text.base()
        .set_style(Some(Rc::new(Style::new().with_color("gray").unwrap())));
    let lines = render_widget(&text, 20, 24);

    assert_eq!(1, lines.len());
    assert_eq!(20, AnsiUtils::visible_width(&lines[0]));
}

#[test]
fn testRenderLineWidthWithBackground() {
    let text = TextWidget::new("Hello");
    text.base()
        .set_style(Some(Rc::new(Style::new().with_background("blue").unwrap())));
    let width = 30;
    let lines = render_widget(&text, width, 24);

    // Lines are padded to full width when background is set
    for line in &lines {
        assert_eq!(
            width,
            i64::try_from(AnsiUtils::visible_width(line)).unwrap()
        );
    }
}

#[test]
fn testRenderLongTextWraps() {
    let long_text = "This is a longer text that should wrap across multiple lines.";
    let text = TextWidget::new(long_text);
    let lines = render_widget(&text, 20, 24);

    assert!(lines.len() > 1);

    // Each line should fit within the width
    for line in &lines {
        assert!(AnsiUtils::visible_width(line) <= 20);
    }
}

#[test]
fn testRenderTruncatedText() {
    let long_text = "This is a very long text that should be truncated with ellipsis";
    let text = TextWidget::with_truncate(long_text, true);
    let lines = render_widget(&text, 20, 24);

    // Should be exactly 1 line when truncated
    assert_eq!(1, lines.len());

    // Line should be exactly 20 wide
    assert_eq!(20, AnsiUtils::visible_width(&lines[0]));

    // Should contain ellipsis (...)
    assert_contains("...", &lines[0]);
}

#[rstest]
#[case::wrapped(false)]
#[case::truncated(true)]
fn testRenderSplitsLinesAtCrLineEndings(#[case] truncate: bool) {
    let text = TextWidget::with_truncate("Hello\r\nWorld\rAgain", truncate);
    let lines = render_widget(&text, 20, 24);

    let stripped: Vec<Vec<u8>> = lines
        .iter()
        .map(|line| {
            let mut line = AnsiUtils::strip_ansi_codes(line);
            while line.last() == Some(&b' ') {
                line.pop();
            }
            line
        })
        .collect();
    assert_eq!(
        vec![b"Hello".to_vec(), b"World".to_vec(), b"Again".to_vec()],
        stripped
    );
}

#[test]
fn testRenderTruncatedMultilineText() {
    let multiline_text = "First line that is very long and will be truncated\nSecond line also very long and will be truncated\nThird line too";
    let text = TextWidget::with_truncate(multiline_text, true);
    let lines = render_widget(&text, 30, 24);

    // Should have 3 lines (one per input line)
    assert_eq!(3, lines.len());

    // Each line should fit within 30
    for line in &lines {
        assert!(AnsiUtils::visible_width(line) <= 30);
    }

    // First two lines should have ellipsis (they're long)
    assert_contains("...", &lines[0]);
    assert_contains("...", &lines[1]);
}

#[test]
fn testRenderTruncatedShortText() {
    let short_text = "Short";
    let text = TextWidget::with_truncate(short_text, true);
    let lines = render_widget(&text, 20, 24);

    // Should be exactly 1 line
    assert_eq!(1, lines.len());

    // Should contain the text without ellipsis
    assert_contains("Short", &lines[0]);
    assert_not_contains("…", &lines[0]);
}

#[test]
fn testRenderTruncatedWithPadding() {
    let long_text = "This text will be truncated after padding is applied";
    let style = Style::new().with_padding_array(&[1, 2]).unwrap();
    let text = TextWidget::with_truncate(long_text, true);
    text.base().set_style(Some(Rc::new(style)));
    let lines = render_widget(&text, 30, 24);

    // Should have 1 top padding + 1 content + 1 bottom padding = 3 lines
    assert_eq!(3, lines.len());

    // Content line should have padding spaces at start
    assert!(lines[1].starts_with(b"  "));

    // All lines should be exactly 30 wide
    for line in &lines {
        assert_eq!(30, AnsiUtils::visible_width(line));
    }
}

#[test]
fn testRenderTruncatedWithAnsiCodes() {
    let styled_text = "\x1b[32mGreen text that is very long and should be truncated\x1b[0m";
    let text = TextWidget::with_truncate(styled_text, true);
    let lines = render_widget(&text, 20, 24);

    // Should be exactly 1 line
    assert_eq!(1, lines.len());

    // Should contain ANSI codes
    assert_contains(b"\x1b[32m", &lines[0]);

    // Visible width should be exactly 20
    assert_eq!(20, AnsiUtils::visible_width(&lines[0]));
}

#[test]
fn testRenderTruncatedWithBackground() {
    let long_text = "This text has a background and will be truncated";
    let style = Style::new().with_background("red").unwrap();
    let text = TextWidget::with_truncate(long_text, true);
    text.base().set_style(Some(Rc::new(style)));
    let lines = render_widget(&text, 25, 24);

    // Should contain background ANSI code
    assert_contains(b"\x1b[41m", &lines[0]);

    // Should be exactly 25 visible width
    assert_eq!(25, AnsiUtils::visible_width(&lines[0]));
}

#[test]
fn testTruncateVsWrapBehavior() {
    let long_text = "This is a text that would normally wrap to multiple lines but with truncate it stays on one line";

    // Without truncate (wrapping)
    let wrapped_text = TextWidget::with_truncate(long_text, false);
    let wrapped_lines = render_widget(&wrapped_text, 30, 24);

    // With truncate
    let truncated_text = TextWidget::with_truncate(long_text, true);
    let truncated_lines = render_widget(&truncated_text, 30, 24);

    // Wrapped should have multiple lines
    assert!(wrapped_lines.len() > 1);

    // Truncated should have exactly 1 line
    assert_eq!(1, truncated_lines.len());
}

#[test]
fn testInverseThatWrapsDoesNotGoOnIntoThePadding() {
    let widget = TextWidget::new("\x1b[7minverse me\x1b[27m");
    widget.base().set_style(Some(Rc::new(
        Style::new().with_padding_array(&[0, 1]).unwrap(),
    )));

    assert_eq!(
        vec![
            b" \x1b[7minverse\x1b[27m  ".to_vec(),
            b" \x1b[7mme\x1b[27m       ".to_vec()
        ],
        render_widget(&widget, 10, 5)
    );
}

#[test]
fn testBackgroundThatWrapsDoesNotGoOnIntoThePadding() {
    let widget = TextWidget::new("a \x1b[41mb c d\x1b[49m e");
    widget.base().set_style(Some(Rc::new(
        Style::new()
            .with_padding_array(&[0, 1])
            .unwrap()
            .with_background("blue")
            .unwrap(),
    )));

    assert_eq!(
        vec![
            b"\x1b[44m a \x1b[41mb\x1b[49m\x1b[44m  \x1b[49m".to_vec(),
            b"\x1b[44m \x1b[41mc d\x1b[49m\x1b[44m  \x1b[49m".to_vec(),
            b"\x1b[44m e    \x1b[49m".to_vec(),
        ],
        render_widget(&widget, 6, 5)
    );
}

/// Render a widget through the Renderer pipeline to get full chrome applied.
fn render_widget(widget: &Rc<TextWidget>, columns: i64, rows: i64) -> Vec<Vec<u8>> {
    let renderer = Renderer::new();
    let widget: WidgetRef = widget.clone();

    renderer
        .render_widget_lines(&widget, &RenderContext::new(columns, rows))
        .unwrap()
        .to_array()
}
