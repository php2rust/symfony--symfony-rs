//! Upstream: symfony/tui Tests/Render/TextAlignTest.php

use std::rc::Rc;

use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::render::Renderer;
use php2rs_rustfony_tui::style::{Style, StyleSheet, TailwindStylesheet};
use php2rs_rustfony_tui::widget::{ContainerWidget, TextWidget, Widget, WidgetRef};
use rstest::rstest;

use crate::support::show;

fn tailwind() -> StyleSheet {
    TailwindStylesheet::new(Vec::<(String, Style)>::new())
}

fn root_ref(root: &Rc<ContainerWidget>) -> WidgetRef {
    root.clone()
}

fn visible(line: &[u8]) -> String {
    show(AnsiUtils::strip_ansi_codes(line))
}

/// `strlen(preg_match('/^(\s*)/')[1])`.
fn leading_whitespace(line: &str) -> usize {
    line.bytes()
        .take_while(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\x0B' | b'\x0C'))
        .count()
}

#[rstest]
#[case::left("text-left", "Hi        ")]
#[case::center("text-center", "    Hi    ")]
#[case::right("text-right", "        Hi")]
fn testTextAlignment(#[case] style_class: &str, #[case] expected_visible: &str) {
    let renderer = Renderer::with(Some(&tailwind()), None);

    let root = ContainerWidget::new();
    let text = TextWidget::new("Hi");
    text.base().add_style_class(style_class);
    root.add(text);

    let lines = renderer
        .render_frame(&root_ref(&root), 10, 5)
        .unwrap()
        .to_array();

    assert_eq!(1, lines.len());
    assert_eq!(expected_visible, visible(&lines[0]));
}

#[test]
fn testTextCenterWithPadding() {
    let renderer = Renderer::with(Some(&tailwind()), None);

    let root = ContainerWidget::new();
    let text = TextWidget::new("Hi");
    text.base().add_style_class("text-center");
    text.base().add_style_class("pl-1");
    text.base().add_style_class("pr-1");
    root.add(text);

    let lines = renderer
        .render_frame(&root_ref(&root), 10, 5)
        .unwrap()
        .to_array();

    assert_eq!(1, lines.len());
    let visible = visible(&lines[0]);
    // 10 columns total, 1 padding each side = 8 content width
    // "Hi" (2) centered in 8 content: 3 left + Hi + 3 right, then +1 padding each side
    // = 1 + 3 + 2 + 3 + 1 = 10
    assert_eq!(format!(" {}Hi{} ", " ".repeat(3), " ".repeat(3)), visible);
}

#[test]
fn testTextCenterMultipleLines() {
    let renderer = Renderer::with(Some(&tailwind()), None);

    let root = ContainerWidget::new();
    let text = TextWidget::new("AB\nCDEF");
    text.base().add_style_class("text-center");
    root.add(text);

    let lines = renderer
        .render_frame(&root_ref(&root), 10, 5)
        .unwrap()
        .to_array();

    assert_eq!(2, lines.len());
    let first_line = visible(&lines[0]);
    let second_line = visible(&lines[1]);
    // Both lines are centered as a block based on the widest line (CDEF=4).
    // Available space = 10 - 4 = 6, offset = floor(6/2) = 3.
    // "AB": 3 + AB + 5 trailing = 10
    assert_eq!("   AB     ", first_line);
    // "CDEF": 3 + CDEF + 3 trailing = 10
    assert_eq!("   CDEF   ", second_line);
}

#[test]
fn testTextCenterWithColor() {
    let renderer = Renderer::with(Some(&tailwind()), None);

    let root = ContainerWidget::new();
    let text = TextWidget::new("Hi");
    text.base().add_style_class("text-center");
    text.base().add_style_class("text-red-500");
    root.add(text);

    let lines = renderer
        .render_frame(&root_ref(&root), 10, 5)
        .unwrap()
        .to_array();

    assert_eq!(1, lines.len());
    let visible = visible(&lines[0]);
    assert_eq!("    Hi    ", visible);
    // Should contain ANSI color codes
    assert_ne!(visible.as_bytes(), lines[0].as_slice());
}

#[test]
fn testTextCenterMultipleLinesAlignAsBlock() {
    let renderer = Renderer::with(Some(&tailwind()), None);

    let root = ContainerWidget::new();
    // Simulate multi-line content where lines have different widths
    // (like FIGlet output). All lines must shift by the same offset
    // to preserve internal alignment.
    let text = TextWidget::new("X\nABC\nHello");
    text.base().add_style_class("text-center");
    root.add(text);

    let lines = renderer
        .render_frame(&root_ref(&root), 20, 5)
        .unwrap()
        .to_array();

    assert_eq!(3, lines.len());

    // Widest line is "Hello" (5 chars). Available = 20 - 5 = 15, offset = 7.
    // All lines get the same 7-space left offset.
    let visible_lines: Vec<String> = lines.iter().map(|line| visible(line)).collect();
    assert_eq!("       X            ", visible_lines[0]); // 7 + 1 + 12
    assert_eq!("       ABC          ", visible_lines[1]); // 7 + 3 + 10
    assert_eq!("       Hello        ", visible_lines[2]); // 7 + 5 + 8

    // Verify all lines have the same leading whitespace
    let m0 = leading_whitespace(&visible_lines[0]);
    let m1 = leading_whitespace(&visible_lines[1]);
    let m2 = leading_whitespace(&visible_lines[2]);
    assert_eq!(m0, m1);
    assert_eq!(m1, m2);
}

#[test]
fn testDefaultIsLeftAligned() {
    let renderer = Renderer::with(Some(&tailwind()), None);

    let root = ContainerWidget::new();
    let text = TextWidget::new("Hi");
    // Force chrome application by adding background
    text.base().add_style_class("bg-blue-500");
    root.add(text);

    let lines = renderer
        .render_frame(&root_ref(&root), 10, 5)
        .unwrap()
        .to_array();

    assert_eq!(1, lines.len());
    let visible = visible(&lines[0]);
    assert_eq!("Hi        ", visible);
}
