//! Upstream: symfony/tui Tests/Widget/FigletTest.php

use std::path::{Path, PathBuf};
use std::rc::Rc;

use php2rs_rustfony_tui::Exception;
use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::render::{RenderContext, Renderer, WidgetRendererInterface};
use php2rs_rustfony_tui::style::{Style, StyleSheet, TailwindStylesheet};
use php2rs_rustfony_tui::widget::figlet::FontRegistry;
use php2rs_rustfony_tui::widget::{ContainerWidget, TextWidget, Widget, WidgetRef};
use rstest::rstest;

use crate::support::assert_contains;

fn fonts_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/widget/figlet/fonts")
}

fn font_context(columns: i64, rows: i64, font: &str) -> RenderContext {
    RenderContext::with(
        columns,
        rows,
        Some(Rc::new(Style::new().with_font(Some(font)))),
        None,
        false,
    )
}

#[rstest]
#[case::big("big", 6)]
#[case::small("small", 4)]
#[case::slant("slant", 5)]
#[case::standard("standard", 5)]
#[case::mini("mini", 3)]
fn testRenderWithFont(#[case] font: &str, #[case] expected_lines: usize) {
    let widget = TextWidget::new("Hi");
    let lines = render_widget_with_font(&widget, font, 80, 24);

    assert_eq!(expected_lines, lines.len());
}

#[test]
fn testRenderEmptyText() {
    let widget = TextWidget::new("");
    let lines = widget.render(&font_context(80, 24, "big")).unwrap();

    assert_eq!(Vec::<Vec<u8>>::new(), lines);
}

#[test]
fn testRenderWhitespaceOnlyText() {
    let widget = TextWidget::new("   ");
    let lines = widget.render(&font_context(80, 24, "big")).unwrap();

    assert_eq!(Vec::<Vec<u8>>::new(), lines);
}

#[test]
fn testTruncatesWhenTooWide() {
    let widget = TextWidget::new("Hello World!");
    let width = 30;
    let lines = widget.render(&font_context(width, 24, "big")).unwrap();

    for line in &lines {
        assert!(i64::try_from(AnsiUtils::visible_width(line)).unwrap() <= width);
    }
}

#[test]
fn testSetText() {
    let widget = TextWidget::new("A");
    let lines_a = render_widget_with_font(&widget, "big", 80, 24);

    widget.set_text("B");
    let lines_b = render_widget_with_font(&widget, "big", 80, 24);

    assert_ne!(lines_a, lines_b);
}

#[test]
fn testChangingFontViaStyle() {
    let widget = TextWidget::new("Hi");
    let lines_big = render_widget_with_font(&widget, "big", 80, 24);
    let lines_small = render_widget_with_font(&widget, "small", 80, 24);

    // Small font should produce fewer lines
    assert!(lines_small.len() < lines_big.len());
}

#[test]
fn testUnknownFontThrows() {
    let widget = TextWidget::new("Hi");
    let error = widget
        .render(&font_context(80, 24, "nonexistent_font"))
        .unwrap_err();

    assert!(matches!(error, Exception::InvalidArgument(_)));
    assert_contains("is not registered", error.message());
}

#[test]
fn testWithoutFontRendersNormalText() {
    let widget = TextWidget::new("Hi");
    let lines = render_widget(&widget, 80, 24);

    assert_eq!(1, lines.len());
    assert_contains("Hi", AnsiUtils::strip_ansi_codes(&lines[0]));
}

#[test]
fn testStyleFontSwitchesRendering() {
    let widget = TextWidget::new("Ok");

    // Normal text (no font in style)
    let normal_lines = render_widget(&widget, 80, 24);
    assert_eq!(1, normal_lines.len());

    // FIGlet (font in style)
    let figlet_lines = render_widget_with_font(&widget, "small", 80, 24);
    assert_eq!(4, figlet_lines.len());
}

#[test]
fn testFontFromStylesheet() {
    let stylesheet = StyleSheet::new([(TextWidget::CLASS, Style::new().with_font(Some("big")))]);
    let renderer = Renderer::with(Some(&stylesheet), None);

    let root = ContainerWidget::new();
    let widget = TextWidget::new("Ok");
    root.add(widget);

    let lines = renderer
        .render_frame(&(root as WidgetRef), 80, 24)
        .unwrap()
        .to_array();

    // Should render as FIGlet (multi-line), not normal text
    assert_eq!(6, lines.len());
}

#[test]
fn testFontFromCssClassRule() {
    let stylesheet = StyleSheet::new([(".title", Style::new().with_font(Some("small")))]);
    let renderer = Renderer::with(Some(&stylesheet), None);

    let root = ContainerWidget::new();
    let widget = TextWidget::new("Hi");
    widget.base().add_style_class("title");
    root.add(widget);

    let lines = renderer
        .render_frame(&(root as WidgetRef), 80, 24)
        .unwrap()
        .to_array();

    // Should render as FIGlet
    assert_eq!(4, lines.len());
}

#[test]
fn testFontFromTailwindUtilityClass() {
    let stylesheet = TailwindStylesheet::new(Vec::<(String, Style)>::new());
    let renderer = Renderer::with(Some(&stylesheet), None);

    let root = ContainerWidget::new();
    let widget = TextWidget::new("Hi");
    widget.base().add_style_class("font-small");
    root.add(widget);

    let lines = renderer
        .render_frame(&(root as WidgetRef), 80, 24)
        .unwrap()
        .to_array();

    // Should render as FIGlet
    assert_eq!(4, lines.len());
}

#[test]
fn testTailwindFontUtilityDoesNotSelectAFigletFont() {
    let renderer = Renderer::with(
        Some(&TailwindStylesheet::new(Vec::<(String, Style)>::new())),
        None,
    );

    let root = ContainerWidget::new();
    let widget = TextWidget::new("Hello");
    widget.base().add_style_class("font-bold");
    root.add(widget);

    let lines = renderer
        .render_frame(&(root as WidgetRef), 80, 24)
        .unwrap()
        .to_array();

    assert_eq!(1, lines.len());
    assert_contains("Hello", AnsiUtils::strip_ansi_codes(&lines[0]));
}

#[test]
fn testInstanceStyleFontOverridesStylesheet() {
    let stylesheet = StyleSheet::new([(TextWidget::CLASS, Style::new().with_font(Some("big")))]);
    let renderer = Renderer::with(Some(&stylesheet), None);

    let root = ContainerWidget::new();
    let widget = TextWidget::new("Hi");
    // Instance style overrides stylesheet rule
    widget
        .base()
        .set_style(Some(Rc::new(Style::new().with_font(Some("small")))));
    root.add(widget);

    let lines = renderer
        .render_frame(&(root as WidgetRef), 80, 24)
        .unwrap()
        .to_array();

    // Render with small font directly for comparison
    let renderer2 = Renderer::with(
        Some(&StyleSheet::new([(
            TextWidget::CLASS,
            Style::new().with_font(Some("small")),
        )])),
        None,
    );
    let root2 = ContainerWidget::new();
    root2.add(TextWidget::new("Hi"));
    let lines_small = renderer2
        .render_frame(&(root2 as WidgetRef), 80, 24)
        .unwrap()
        .to_array();

    // Both should use 'small' font, so same line count
    assert_eq!(lines_small.len(), lines.len());
}

#[test]
fn testNoFontRendersNormalTextEvenWithStylesheet() {
    // Stylesheet has no font rule; should render as normal text
    let stylesheet =
        StyleSheet::new([(TextWidget::CLASS, Style::new().with_color("red").unwrap())]);
    let renderer = Renderer::with(Some(&stylesheet), None);

    let root = ContainerWidget::new();
    let widget = TextWidget::new("Hi");
    root.add(widget);

    let lines = renderer
        .render_frame(&(root as WidgetRef), 80, 24)
        .unwrap()
        .to_array();

    // Normal text: single line
    assert_eq!(1, lines.len());
}

#[test]
fn testCustomRegisteredFont() {
    let fonts_dir = fonts_dir();

    let font_registry = FontRegistry::new();
    font_registry.register("my-custom", fonts_dir.join("mini.flf"));

    let stylesheet = StyleSheet::new([(".banner", Style::new().with_font(Some("my-custom")))]);
    let renderer = Renderer::with(Some(&stylesheet), Some(Rc::new(font_registry)));

    let root = ContainerWidget::new();
    let widget = TextWidget::new("Hi");
    widget.base().add_style_class("banner");
    root.add(widget);

    let lines = renderer
        .render_frame(&(root as WidgetRef), 80, 24)
        .unwrap()
        .to_array();

    // Should render as FIGlet using the registered custom font
    assert_eq!(3, lines.len());
}

#[test]
fn testCustomFontViaTailwindUtility() {
    let fonts_dir = fonts_dir();

    let font_registry = FontRegistry::new();
    font_registry.register("my-title", fonts_dir.join("slant.flf"));

    let stylesheet = TailwindStylesheet::new(Vec::<(String, Style)>::new());
    let renderer = Renderer::with(Some(&stylesheet), Some(Rc::new(font_registry)));

    let root = ContainerWidget::new();
    let widget = TextWidget::new("Hi");
    widget.base().add_style_class("font-my-title");
    root.add(widget);

    let lines = renderer
        .render_frame(&(root as WidgetRef), 80, 24)
        .unwrap()
        .to_array();

    // Should render as FIGlet
    assert_eq!(5, lines.len());
}

fn render_widget(widget: &Rc<TextWidget>, columns: i64, rows: i64) -> Vec<Vec<u8>> {
    let renderer = Renderer::new();
    let widget: WidgetRef = widget.clone();

    renderer
        .render_widget_lines(&widget, &RenderContext::new(columns, rows))
        .unwrap()
        .to_array()
}

fn render_widget_with_font(
    widget: &Rc<TextWidget>,
    font: &str,
    columns: i64,
    rows: i64,
) -> Vec<Vec<u8>> {
    let stylesheet = StyleSheet::new([(TextWidget::CLASS, Style::new().with_font(Some(font)))]);
    let renderer = Renderer::with(Some(&stylesheet), None);

    let root = ContainerWidget::new();
    root.add(widget.clone());

    renderer
        .render_frame(&(root as WidgetRef), columns, rows)
        .unwrap()
        .to_array()
}
