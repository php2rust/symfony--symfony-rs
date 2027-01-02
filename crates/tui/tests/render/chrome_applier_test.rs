//! Upstream: symfony/tui Tests/Render/ChromeApplierTest.php

use std::rc::{Rc, Weak};

use php2rs_rustfony_tui::Result;
use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::render::{
    ArrayLineBuffer, ChromeApplier, RenderContext, SharedLineBuffer, WidgetRendererInterface,
    same_buffer,
};
use php2rs_rustfony_tui::style::{Border, Padding, Style, TextAlign};
use php2rs_rustfony_tui::widget::{Lines, TextWidget, WidgetRef};
use rstest::rstest;

use crate::support::assert_contains;

/// The stub of `WidgetRendererInterface`: `resolveStyle()` returns a
/// `new Style()`.
struct StubRenderer;

impl WidgetRendererInterface for StubRenderer {
    fn render_widget_lines(
        &self,
        _widget: &WidgetRef,
        _context: &RenderContext,
    ) -> Result<SharedLineBuffer> {
        Ok(lines(&[]))
    }

    fn resolve_style(&self, _widget: &WidgetRef) -> Rc<Style> {
        Rc::new(Style::new())
    }

    fn measure_intrinsic_width(
        &self,
        _widget: &WidgetRef,
        _max_columns: i64,
        _rows: i64,
    ) -> Result<i64> {
        Ok(0)
    }
}

/// The applier, with the stub it holds (kept alive with it).
struct Applier {
    _renderer: Rc<dyn WidgetRendererInterface>,
    applier: ChromeApplier,
}

impl std::ops::Deref for Applier {
    type Target = ChromeApplier;

    fn deref(&self) -> &ChromeApplier {
        &self.applier
    }
}

fn create_applier() -> Applier {
    let renderer: Rc<dyn WidgetRendererInterface> = Rc::new(StubRenderer);
    let weak: Weak<dyn WidgetRendererInterface> = Rc::downgrade(&renderer);

    Applier {
        _renderer: renderer,
        applier: ChromeApplier::new(weak),
    }
}

fn widget() -> WidgetRef {
    TextWidget::new("test")
}

/// `new ArrayLineBuffer($lines)`.
fn lines(lines: &[&str]) -> SharedLineBuffer {
    ArrayLineBuffer::shared(lines.iter().map(|line| line.as_bytes().to_vec()).collect())
}

/// `Border::all($value, $pattern)`.
fn border_all(value: i64, pattern: &str) -> Border {
    Border::all(value, Some(pattern.into()), None).unwrap()
}

/// `strlen($plain) - strlen(ltrim($plain))`.
fn leading(plain: &[u8]) -> usize {
    plain
        .iter()
        .take_while(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | b'\x0B'))
        .count()
}

// ---------------------------------------------------------------
// computeInnerDimensions
// ---------------------------------------------------------------

#[rstest]
#[case::no_chrome(40, 10, Style::new(), (40, 10))]
#[case::padding_only(40, 10, Style::new().with_padding(Padding::new(1, 2, 1, 2)), (36, 8))]
#[case::border_only(40, 10, Style::new().with_border(border_all(1, "none")), (38, 8))]
#[case::border_and_padding(40, 10, Style::new().with_padding(Padding::all(1)).with_border(border_all(1, "none")), (36, 6))]
#[case::asymmetric_padding(40, 10, Style::new().with_padding(Padding::new(2, 3, 1, 5)), (32, 7))]
#[case::clamps_to_1(4, 4, Style::new().with_padding(Padding::all(3)), (1, 1))]
fn testComputeInnerDimensions(
    #[case] columns: i64,
    #[case] rows: i64,
    #[case] style: Style,
    #[case] expected: (i64, i64),
) {
    let applier = create_applier();

    assert_eq!(
        expected,
        applier.compute_inner_dimensions(columns, rows, &style)
    );
}

// ---------------------------------------------------------------
// computeChromeOffset
// ---------------------------------------------------------------

#[rstest]
#[case::no_chrome(Style::new(), (0, 0))]
#[case::padding_only(Style::new().with_padding(Padding::new(2, 0, 0, 3)), (2, 3))]
#[case::border_only(Style::new().with_border(border_all(1, "none")), (1, 1))]
#[case::border_and_padding(Style::new().with_padding(Padding::new(1, 0, 0, 2)).with_border(border_all(1, "none")), (2, 3))]
fn testComputeChromeOffset(#[case] style: Style, #[case] expected: (i64, i64)) {
    let applier = create_applier();

    assert_eq!(expected, applier.compute_chrome_offset(&style, 10));
}

// ---------------------------------------------------------------
// computeInnerContext
// ---------------------------------------------------------------

#[test]
fn testComputeInnerContextReducesDimensions() {
    let applier = create_applier();
    let context = RenderContext::new(40, 10);
    let style = Style::new()
        .with_padding(Padding::all(1))
        .with_border(border_all(1, "none"));

    let inner = applier.compute_inner_context(&context, &style);

    assert_eq!(36, inner.get_columns());
    assert_eq!(6, inner.get_rows());
}

#[test]
fn testComputeInnerContextStripsLayoutProperties() {
    let applier = create_applier();
    let style = Style::new()
        .with_padding(Padding::all(1))
        .with_border(border_all(1, "none"))
        .with_text_align(TextAlign::Center)
        .with_bold(true);
    let context = RenderContext::with(40, 10, Some(Rc::new(style.clone())), None, false);

    let inner = applier.compute_inner_context(&context, &style);

    // Layout properties stripped from the context style
    let inner_style = inner.get_style();
    assert!(inner_style.get_padding().is_none());
    assert!(inner_style.get_border().is_none());
    assert!(inner_style.get_text_align().is_none());
    // Visual properties preserved
    assert_eq!(Some(true), inner_style.get_bold());
}

// ---------------------------------------------------------------
// apply: passthrough
// ---------------------------------------------------------------

#[test]
fn testApplyPassesThroughPlainStyleWithNoChromeOrAlign() {
    let applier = create_applier();
    let widget = widget();
    let lines = lines(&["Hello", "World"]);

    let result = applier.apply(Rc::clone(&lines), 20, &Style::new(), &widget);

    assert!(same_buffer(&lines, &result));
}

#[test]
fn testApplyEmptyLinesWithNoChromeReturnsEmpty() {
    let applier = create_applier();
    let widget = widget();

    let result = applier
        .apply(lines(&[]), 20, &Style::new(), &widget)
        .to_array();

    assert_eq!(Lines::new(), result);
}

// ---------------------------------------------------------------
// apply: padding
// ---------------------------------------------------------------

#[test]
fn testApplyWithVerticalPadding() {
    let applier = create_applier();
    let widget = widget();
    let style = Style::new().with_padding(Padding::new(1, 0, 1, 0));

    let result = applier
        .apply(lines(&["Content"]), 20, &style, &widget)
        .to_array();

    // 1 top padding + 1 content + 1 bottom padding = 3 lines
    assert_eq!(3, result.len());
    // Top and bottom padding lines should be spaces
    assert_eq!(20, AnsiUtils::visible_width(&result[0]));
    assert_eq!(20, AnsiUtils::visible_width(&result[2]));
    // Content line should contain the text
    assert_contains("Content", &result[1]);
}

#[test]
fn testApplyWithHorizontalPadding() {
    let applier = create_applier();
    let widget = widget();
    let style = Style::new().with_padding(Padding::new(0, 3, 0, 5));

    let result = applier
        .apply(lines(&["Hi"]), 20, &style, &widget)
        .to_array();

    assert_eq!(1, result.len());
    // The content line should be padded to full width
    assert_eq!(20, AnsiUtils::visible_width(&result[0]));
    // Left padding: 5 spaces before content
    let plain = AnsiUtils::strip_ansi_codes(&result[0]);
    assert!(plain.starts_with(b"     Hi"));
}

#[test]
fn testApplyEmptyLinesWithVerticalPaddingProducesOutput() {
    let applier = create_applier();
    let widget = widget();
    let style = Style::new().with_padding(Padding::new(2, 0, 1, 0));

    let result = applier.apply(lines(&[]), 20, &style, &widget).to_array();

    // 2 top padding + 1 bottom padding = 3 lines (even with no content)
    assert_eq!(3, result.len());
}

// ---------------------------------------------------------------
// apply: border
// ---------------------------------------------------------------

#[test]
fn testApplyWithBorder() {
    let applier = create_applier();
    let widget = widget();
    let style = Style::new().with_border(border_all(1, "none"));

    let result = applier
        .apply(lines(&["Hello"]), 20, &style, &widget)
        .to_array();

    // 1 border-top + 1 content + 1 border-bottom = 3 lines
    assert_eq!(3, result.len());
    // All lines should respect width
    for line in &result {
        assert_eq!(20, AnsiUtils::visible_width(line));
    }
}

#[test]
fn testApplyEmptyLinesWithBorderProducesBorderBox() {
    let applier = create_applier();
    let widget = widget();
    let style = Style::new().with_border(border_all(1, "none"));

    let result = applier.apply(lines(&[]), 20, &style, &widget).to_array();

    // 1 border-top + 1 border-bottom = 2 lines
    assert_eq!(2, result.len());
}

#[rstest]
#[case::border_leaves_no_room_for_content(2, Style::new().with_border(border_all(1, "none")))]
#[case::border_wider_than_the_box(1, Style::new().with_border(border_all(1, "none")))]
#[case::thick_border_wider_than_the_box(3, Style::new().with_border(border_all(2, "none")))]
#[case::border_and_padding_wider_than_the_box(2, Style::new().with_padding(Padding::all(1)).with_border(border_all(1, "none")))]
fn testApplyClampsBorderToTheAvailableWidth(#[case] width: i64, #[case] style: Style) {
    let applier = create_applier();
    let widget = widget();

    let result = applier
        .apply(lines(&["Hello"]), width, &style, &widget)
        .to_array();

    for line in &result {
        assert_eq!(
            width,
            i64::try_from(AnsiUtils::visible_width(line)).unwrap()
        );
    }
}

// ---------------------------------------------------------------
// apply: background
// ---------------------------------------------------------------

#[test]
fn testApplyWithBackground() {
    let applier = create_applier();
    let widget = widget();
    let style = Style::new().with_background("red").unwrap();

    let result = applier
        .apply(lines(&["Hi"]), 20, &style, &widget)
        .to_array();

    assert_eq!(1, result.len());
    // Red background ANSI code should be present
    assert_contains(b"\x1b[41m", &result[0]);
    assert_eq!(20, AnsiUtils::visible_width(&result[0]));
}

// ---------------------------------------------------------------
// apply: text alignment
// ---------------------------------------------------------------

#[test]
fn testApplyWithCenterAlignment() {
    let applier = create_applier();
    let widget = widget();
    let style = Style::new().with_text_align(TextAlign::Center);

    let result = applier
        .apply(lines(&["Hi"]), 20, &style, &widget)
        .to_array();

    // "Hi" is 2 chars wide, centered in 20 = 9 spaces + "Hi" + 9 spaces
    let plain = AnsiUtils::strip_ansi_codes(&result[0]);
    assert_eq!(20, AnsiUtils::visible_width(&result[0]));
    assert_eq!(9, leading(&plain));
}

#[test]
fn testApplyWithRightAlignment() {
    let applier = create_applier();
    let widget = widget();
    let style = Style::new().with_text_align(TextAlign::Right);

    let result = applier
        .apply(lines(&["Hi"]), 20, &style, &widget)
        .to_array();

    // "Hi" is 2 chars wide, right-aligned in 20 = 18 spaces + "Hi"
    let plain = AnsiUtils::strip_ansi_codes(&result[0]);
    assert_eq!(20, AnsiUtils::visible_width(&result[0]));
    assert_eq!(18, leading(&plain));
}

#[test]
fn testAlignmentIsUniformAcrossMultipleLines() {
    let applier = create_applier();
    let widget = widget();
    let style = Style::new().with_text_align(TextAlign::Center);

    // Two lines of different length: both should shift by the same offset
    // (based on the widest line, not per-line)
    let result = applier
        .apply(lines(&["Long line", "Hi"]), 30, &style, &widget)
        .to_array();

    let plain0 = AnsiUtils::strip_ansi_codes(&result[0]);
    let plain1 = AnsiUtils::strip_ansi_codes(&result[1]);
    // Both lines should have the same leading offset
    assert_eq!(leading(&plain0), leading(&plain1));
}

// ---------------------------------------------------------------
// apply: content truncation
// ---------------------------------------------------------------

#[test]
fn testApplyTruncatesContentToInnerWidth() {
    let applier = create_applier();
    let widget = widget();
    // Left padding 5, right padding 5 → inner width = 10
    let style = Style::new().with_padding(Padding::new(0, 5, 0, 5));
    let long_line = "X".repeat(30);

    let result = applier
        .apply(lines(&[&long_line]), 20, &style, &widget)
        .to_array();

    assert_eq!(1, result.len());
    assert_eq!(20, AnsiUtils::visible_width(&result[0]));
}

// ---------------------------------------------------------------
// apply: border + padding combined
// ---------------------------------------------------------------

#[test]
fn testApplyBorderAndPaddingCombined() {
    let applier = create_applier();
    let widget = widget();
    let style = Style::new()
        .with_padding(Padding::all(1))
        .with_border(border_all(1, "none"));

    let result = applier
        .apply(lines(&["Text"]), 20, &style, &widget)
        .to_array();

    // 1 border-top + 1 padding-top + 1 content + 1 padding-bottom + 1 border-bottom = 5
    assert_eq!(5, result.len());
    for line in &result {
        assert_eq!(20, AnsiUtils::visible_width(line));
    }
    // Content should be on line 2 (index 2)
    assert_contains("Text", &result[2]);
}
