//! Upstream: symfony/tui Tests/Render/AlignTest.php

use std::rc::Rc;

use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::render::Renderer;
use php2rs_rustfony_tui::style::{
    Align, Direction, Style, StyleSheet, TailwindStylesheet, VerticalAlign,
};
use php2rs_rustfony_tui::widget::{ContainerWidget, TextWidget, Widget, WidgetRef};
use rstest::rstest;

use crate::support::{assert_contains, assert_not_contains, show};

fn tailwind() -> StyleSheet {
    TailwindStylesheet::new(Vec::<(String, Style)>::new())
}

fn root_ref(root: &Rc<ContainerWidget>) -> WidgetRef {
    root.clone()
}

fn visible(line: &[u8]) -> Vec<u8> {
    AnsiUtils::strip_ansi_codes(line)
}

#[test]
fn testAlignCenter() {
    let renderer = Renderer::with(
        Some(&StyleSheet::new([
            (".parent", Style::new().with_align(Align::Center)),
            (".child", Style::new().with_max_columns(Some(10))),
        ])),
        None,
    );

    let root = ContainerWidget::new();
    root.base().add_style_class("parent");
    let child = TextWidget::new("Hello");
    child.base().add_style_class("child");
    root.add(child);

    let lines = renderer
        .render_frame(&root_ref(&root), 30, 5)
        .unwrap()
        .to_array();

    assert_eq!(1, lines.len());
    let visible = visible(&lines[0]);
    // "Hello" (5 chars) centered in 30-col parent: offset = floor((30-5)/2) = 12
    assert_eq!(format!("{}Hello", " ".repeat(12)), show(&visible));
}

#[test]
fn testAlignRight() {
    let renderer = Renderer::with(
        Some(&StyleSheet::new([
            (".parent", Style::new().with_align(Align::Right)),
            (".child", Style::new().with_max_columns(Some(10))),
        ])),
        None,
    );

    let root = ContainerWidget::new();
    root.base().add_style_class("parent");
    let child = TextWidget::new("Hello");
    child.base().add_style_class("child");
    root.add(child);

    let lines = renderer
        .render_frame(&root_ref(&root), 30, 5)
        .unwrap()
        .to_array();

    assert_eq!(1, lines.len());
    let visible = visible(&lines[0]);
    // "Hello" (5 chars) right-aligned in 30-col parent: offset = 30-5 = 25
    assert_eq!(format!("{}Hello", " ".repeat(25)), show(&visible));
}

#[test]
fn testAlignCenterWithMultipleChildren() {
    let renderer = Renderer::with(
        Some(&StyleSheet::new([
            (".parent", Style::new().with_align(Align::Center)),
            (".child", Style::new().with_max_columns(Some(10))),
        ])),
        None,
    );

    let root = ContainerWidget::new();
    root.base().add_style_class("parent");
    let child1 = TextWidget::new("AB");
    child1.base().add_style_class("child");
    let child2 = TextWidget::new("CDEF");
    child2.base().add_style_class("child");
    root.add(child1);
    root.add(child2);

    let lines = renderer
        .render_frame(&root_ref(&root), 30, 5)
        .unwrap()
        .to_array();

    assert_eq!(2, lines.len());
    let first_line = visible(&lines[0]);
    let second_line = visible(&lines[1]);
    // Widest line is "CDEF" (4 chars). Offset = floor((30-4)/2) = 13
    // All lines shifted uniformly by 13
    assert_eq!(format!("{}AB", " ".repeat(13)), show(&first_line));
    assert_eq!(format!("{}CDEF", " ".repeat(13)), show(&second_line));
}

#[test]
fn testAlignCenterNoEffectWhenContentFillsWidth() {
    let renderer = Renderer::with(
        Some(&StyleSheet::new([(
            ".parent",
            Style::new().with_align(Align::Center),
        )])),
        None,
    );

    let root = ContainerWidget::new();
    root.base().add_style_class("parent");
    // Text fills the full 10-column width
    root.add(TextWidget::new("0123456789"));

    let lines = renderer
        .render_frame(&root_ref(&root), 10, 5)
        .unwrap()
        .to_array();

    assert_eq!(1, lines.len());
    let visible = visible(&lines[0]);
    assert_eq!("0123456789", show(&visible));
}

#[rstest]
#[case::center("align-center", format!("{}Hi", " ".repeat(14)))]
#[case::right("align-right", format!("{}Hi", " ".repeat(28)))]
#[case::left("align-left", "Hi".to_owned())]
fn testAlignViaTailwind(#[case] class: &str, #[case] expected_visible: String) {
    let renderer = Renderer::with(Some(&tailwind()), None);

    let root = ContainerWidget::new();
    root.base().add_style_class(class);
    let child = TextWidget::new("Hi");
    child
        .base()
        .set_style(Some(Rc::new(Style::new().with_max_columns(Some(10)))));
    root.add(child);

    let lines = renderer
        .render_frame(&root_ref(&root), 30, 5)
        .unwrap()
        .to_array();

    assert_eq!(1, lines.len());
    let visible = visible(&lines[0]);
    assert_eq!(expected_visible, show(&visible));
}

// --- Vertical align ---

#[test]
fn testVerticalAlignCenter() {
    let renderer = Renderer::with(
        Some(&StyleSheet::new([(
            ".parent",
            Style::new().with_vertical_align(VerticalAlign::Center),
        )])),
        None,
    );

    let root = ContainerWidget::new();
    root.base().add_style_class("parent");
    root.add(TextWidget::new("Hello"));

    let lines = renderer
        .render_frame(&root_ref(&root), 10, 10)
        .unwrap()
        .to_array();

    // 1 content line + centering: floor((10-1)/2) = 4 empty lines top, 5 bottom
    assert_eq!(10, lines.len());
    for (i, line) in lines.iter().enumerate().take(4) {
        assert_eq!(
            b"",
            line.as_slice(),
            "Line {i} should be empty (top padding)"
        );
    }
    assert_contains("Hello", &lines[4]);
    for (i, line) in lines.iter().enumerate().skip(5) {
        assert_eq!(
            b"",
            line.as_slice(),
            "Line {i} should be empty (bottom padding)"
        );
    }
}

#[test]
fn testVerticalAlignTop() {
    let renderer = Renderer::with(
        Some(&StyleSheet::new([(
            ".parent",
            Style::new().with_vertical_align(VerticalAlign::Top),
        )])),
        None,
    );

    let root = ContainerWidget::new();
    root.base().add_style_class("parent");
    root.add(TextWidget::new("Hello"));

    let lines = renderer
        .render_frame(&root_ref(&root), 10, 10)
        .unwrap()
        .to_array();

    // Content at top, all remaining rows are empty at bottom
    assert_eq!(10, lines.len());
    assert_contains("Hello", &lines[0]);
    for (i, line) in lines.iter().enumerate().skip(1) {
        assert_eq!(
            b"",
            line.as_slice(),
            "Line {i} should be empty (bottom padding)"
        );
    }
}

#[test]
fn testVerticalAlignCenterViaTailwind() {
    let renderer = Renderer::with(Some(&tailwind()), None);

    let root = ContainerWidget::new();
    root.base().add_style_class("valign-center");
    root.add(TextWidget::new("Hi"));

    let lines = renderer
        .render_frame(&root_ref(&root), 10, 10)
        .unwrap()
        .to_array();

    // 1 content line centered in 10 rows: 4 empty top, content, 5 empty bottom
    assert_eq!(10, lines.len());
    for (i, line) in lines.iter().enumerate().take(4) {
        assert_eq!(
            b"",
            line.as_slice(),
            "Line {i} should be empty (top padding)"
        );
    }
    assert_contains("Hi", &lines[4]);
}

#[test]
fn testVerticalAlignCenterWithMultipleChildren() {
    let renderer = Renderer::with(
        Some(&StyleSheet::new([(
            ".parent",
            Style::new().with_vertical_align(VerticalAlign::Center),
        )])),
        None,
    );

    let root = ContainerWidget::new();
    root.base().add_style_class("parent");
    root.add(TextWidget::new("Line1"));
    root.add(TextWidget::new("Line2"));

    let lines = renderer
        .render_frame(&root_ref(&root), 10, 10)
        .unwrap()
        .to_array();

    // 2 content lines centered in 10 rows: floor((10-2)/2) = 4 empty top
    assert_eq!(10, lines.len());
    for (i, line) in lines.iter().enumerate().take(4) {
        assert_eq!(
            b"",
            line.as_slice(),
            "Line {i} should be empty (top padding)"
        );
    }
    assert_contains("Line1", &lines[4]);
    assert_contains("Line2", &lines[5]);
}

#[test]
fn testBothAlignAndVerticalAlignCenter() {
    let renderer = Renderer::with(
        Some(&StyleSheet::new([
            (
                ".parent",
                Style::new()
                    .with_align(Align::Center)
                    .with_vertical_align(VerticalAlign::Center),
            ),
            (".child", Style::new().with_max_columns(Some(10))),
        ])),
        None,
    );

    let root = ContainerWidget::new();
    root.base().add_style_class("parent");
    let child = TextWidget::new("Hi");
    child.base().add_style_class("child");
    root.add(child);

    let lines = renderer
        .render_frame(&root_ref(&root), 30, 10)
        .unwrap()
        .to_array();

    // 1 content line centered both ways
    // Vertical: floor((10-1)/2) = 4 empty top
    // Horizontal: "Hi" (2 chars), offset = floor((30-2)/2) = 14
    assert_eq!(10, lines.len());
    let visible_line = visible(&lines[4]);
    assert_eq!(format!("{}Hi", " ".repeat(14)), show(&visible_line));

    // Content should appear only on line 4
    for (i, line) in lines.iter().enumerate() {
        if 4 == i {
            continue;
        }
        assert_not_contains("Hi", visible(line));
    }
}

#[test]
fn testVerticalAlignCenterDoesNotExpandNonExpandedNestedContainer() {
    // A non-expanded container with VerticalAlign::Center must not fill its parent's
    // row budget — it must use its natural content height only.
    let renderer = Renderer::with(
        Some(&StyleSheet::new([(
            ".inner",
            Style::new().with_vertical_align(VerticalAlign::Center),
        )])),
        None,
    );

    let root = ContainerWidget::new();

    let inner = ContainerWidget::new();
    inner.base().add_style_class("inner");
    inner.add(TextWidget::new("A"));
    inner.add(TextWidget::new("B"));

    root.add(inner);
    root.add(TextWidget::new("After"));

    let lines = renderer
        .render_frame(&root_ref(&root), 10, 10)
        .unwrap()
        .to_array();

    // inner renders 2 lines (A + B), After renders 1 line — total 3 lines.
    // If inner incorrectly expands to 10 rows, After is pushed off and total is > 3.
    assert_eq!(3, lines.len());
    assert_contains("A", visible(&lines[0]));
    assert_contains("B", visible(&lines[1]));
    assert_contains("After", visible(&lines[2]));
}

#[test]
fn testVerticalAlignCenterInHorizontalContainerCentersShortChildren() {
    // In a horizontal container, VerticalAlign::Center must behave like CSS align-items: center —
    // shorter children are vertically centered relative to the tallest child, not pinned to the top.
    let renderer = Renderer::with(
        Some(&StyleSheet::new([(
            ".row",
            Style::new()
                .with_direction(Direction::Horizontal)
                .with_vertical_align(VerticalAlign::Center),
        )])),
        None,
    );

    // tall: 3-line vertical sub-container (top/METHOD/bottom)
    // short: 1-line text (url)
    let root = ContainerWidget::new();

    let row = ContainerWidget::new();
    row.base().add_style_class("row");

    let tall = ContainerWidget::new();
    tall.add(TextWidget::new("top"));
    tall.add(TextWidget::new("METHOD"));
    tall.add(TextWidget::new("bottom"));

    let short = TextWidget::new("url");

    row.add(tall);
    row.add(short);
    root.add(row);

    let lines = renderer
        .render_frame(&root_ref(&root), 30, 10)
        .unwrap()
        .to_array();

    // $row is a non-expanded nested container — it renders exactly 3 lines (tallest child height).
    // 'url' must appear on line 1 (center of 3), not line 0 (top).
    assert_eq!(3, lines.len());
    assert_not_contains("url", visible(&lines[0]));
    assert_contains("url", visible(&lines[1]));
    assert_not_contains("url", visible(&lines[2]));
}
