//! Upstream: symfony/tui Tests/Widget/ContainerTest.php

use std::cell::RefCell;
use std::rc::Rc;

use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::render::{RenderContext, Renderer};
use php2rs_rustfony_tui::style::{
    Border, BorderPattern, Color, Direction, Padding, Style, StyleSheet, border_pattern,
};
use php2rs_rustfony_tui::widget::{
    AbstractWidget, ContainerWidget, ParentInterface, TextWidget, VerticallyExpandableInterface,
    Widget, WidgetRef,
};
use rstest::rstest;

use crate::support::{assert_contains, assert_not_contains, contains, position};

#[expect(
    clippy::unnecessary_wraps,
    reason = "what setStyle() takes: a nullable style"
)]
fn styled(style: Style) -> Option<Rc<Style>> {
    Some(Rc::new(style))
}

fn hidden_text(text: &str) -> WidgetRef {
    let widget = TextWidget::new(text);
    widget
        .base()
        .set_style(styled(Style::new().with_hidden(true)));
    widget
}

fn implode(lines: &[Vec<u8>]) -> Vec<u8> {
    lines.join(&b"\n"[..])
}

fn strip_all(lines: &[Vec<u8>]) -> Vec<Vec<u8>> {
    lines
        .iter()
        .map(|l| AnsiUtils::strip_ansi_codes(l))
        .collect()
}

/// PHP `trim()`.
fn trim(line: &[u8]) -> &[u8] {
    line.trim_ascii_start().trim_ascii_end()
}

#[test]
fn testRender() {
    let container = ContainerWidget::new();
    container.add(TextWidget::new("First"));
    container.add(TextWidget::new("Second"));

    let lines = render_container(container, 40, 24);

    let content = implode(&lines);
    assert_contains("First", &content);
    assert_contains("Second", &content);
}

#[test]
fn testRenderEmpty() {
    let container = ContainerWidget::new();
    let lines = render_container(container, 40, 24);

    assert_eq!(Vec::<Vec<u8>>::new(), lines);
}

#[test]
fn testRenderEmptyWithBorder() {
    let container = ContainerWidget::new();
    container.base().set_style(styled(
        Style::new().with_border(Border::all(1, None, None).unwrap()),
    ));

    let lines = render_container(container, 40, 24);

    let stripped = strip_all(&lines);
    // Should have at least a top and bottom border line
    assert!(stripped.len() >= 2);
    assert_contains("┌", &stripped[0]);
    assert_contains("└", &stripped[stripped.len() - 1]);
}

#[test]
fn testRenderEmptyWithPadding() {
    let container = ContainerWidget::new();
    container
        .base()
        .set_style(styled(Style::new().with_padding(Padding::new(1, 0, 1, 0))));

    let lines = render_container(container, 40, 24);

    // An empty container with vertical padding should still render padding lines
    assert_eq!(2, lines.len());
}

#[test]
fn testRenderAllChildrenHiddenWithBorder() {
    let container = ContainerWidget::new();
    container.base().set_style(styled(
        Style::new().with_border(Border::all(1, None, None).unwrap()),
    ));
    container.add(hidden_text("Hidden"));

    let lines = render_container(container, 40, 24);

    let stripped = strip_all(&lines);
    assert_contains("┌", &stripped[0]);
    assert_contains("└", &stripped[stripped.len() - 1]);
}

#[test]
fn testRenderWithGap() {
    let container = ContainerWidget::new();
    container.base().set_style(styled(Style::new().with_gap(2)));
    container.add(TextWidget::new("Top"));
    container.add(TextWidget::new("Bottom"));

    let lines = render_container(container, 40, 24);

    // Should have at least 4 lines (Top + 2 gap + Bottom)
    assert!(lines.len() >= 4);
}

#[test]
fn testNestedContainers() {
    let outer = ContainerWidget::new();
    let inner = ContainerWidget::new();

    inner.add(TextWidget::new("Nested"));
    outer.add(TextWidget::new("Outer"));
    outer.add(inner);

    let lines = render_container(outer, 40, 24);
    let content = implode(&lines);

    assert_contains("Outer", &content);
    assert_contains("Nested", &content);
}

#[test]
fn testGapBetweenChildren() {
    let container = ContainerWidget::new();
    container.base().set_style(styled(Style::new().with_gap(2)));
    container.add(TextWidget::new("First"));
    container.add(TextWidget::new("Second"));
    container.add(TextWidget::new("Third"));

    let lines = render_container(container, 40, 24);

    // With gap=2, we expect: First, 2 empty lines, Second, 2 empty lines, Third
    // That's 3 text lines + 4 gap lines = 7 total (assuming each Text renders 1 line)
    assert_eq!(7, lines.len());
    assert_contains("First", &lines[0]);
    assert_eq!(b"", trim(&lines[1]));
    assert_eq!(b"", trim(&lines[2]));
    assert_contains("Second", &lines[3]);
    assert_eq!(b"", trim(&lines[4]));
    assert_eq!(b"", trim(&lines[5]));
    assert_contains("Third", &lines[6]);
}

#[test]
fn testGapWithSingleChild() {
    let container = ContainerWidget::new();
    container.base().set_style(styled(Style::new().with_gap(2)));
    container.add(TextWidget::new("Only"));

    let lines = render_container(container, 40, 24);

    // With single child, no gap should be added
    assert_eq!(1, lines.len());
    assert_contains("Only", &lines[0]);
}

#[test]
fn testGapWithNoChildren() {
    let container = ContainerWidget::new();
    container.base().set_style(styled(Style::new().with_gap(2)));
    let lines = render_container(container, 40, 24);

    assert_eq!(Vec::<Vec<u8>>::new(), lines);
}

#[test]
fn testHorizontalDirectionRendersSingleLine() {
    let container = ContainerWidget::new();
    container
        .base()
        .set_style(styled(Style::new().with_direction(Direction::Horizontal)));
    container.add(TextWidget::new("Left"));
    container.add(TextWidget::new("Right"));

    let lines = render_container(container, 40, 24);

    assert_eq!(1, lines.len());
    assert_contains("Left", &lines[0]);
    assert_contains("Right", &lines[0]);
}

#[test]
fn testHorizontalDirectionWithGap() {
    let container = ContainerWidget::new();
    container.base().set_style(styled(
        Style::new()
            .with_direction(Direction::Horizontal)
            .with_gap(2),
    ));
    container.add(TextWidget::new("Left"));
    container.add(TextWidget::new("Right"));

    let lines = render_container(container, 40, 24);

    assert_eq!(1, lines.len());
    let line = AnsiUtils::strip_ansi_codes(&lines[0]);
    // /Left\s{2,}Right/
    let matches = (0..line.len()).any(|at| {
        line[at..].starts_with(b"Left") && {
            let rest = &line[at + 4..];
            let spaces = rest.iter().take_while(|b| b.is_ascii_whitespace()).count();
            spaces >= 2 && rest[spaces..].starts_with(b"Right")
        }
    });
    assert!(matches, "{:?}", String::from_utf8_lossy(&line));
}

#[test]
fn testStyleWithPadding() {
    // [1, 2] = top/bottom: 1, left/right: 2
    let container = ContainerWidget::new();
    container
        .base()
        .set_style(styled(Style::new().with_padding_array(&[1, 2]).unwrap()));
    container.add(TextWidget::new("Hello"));

    let lines = render_container(container, 40, 24);

    // Should have: 1 top padding + 1 content + 1 bottom padding = 3 lines
    assert_eq!(3, lines.len());
    // Content line should contain 'Hello'
    assert_contains("Hello", &lines[1]);
}

#[test]
fn testStyleWithBackground() {
    let container = ContainerWidget::new();
    container.base().set_style(styled(
        Style::new()
            .with_padding_array(&[0, 1])
            .unwrap()
            .with_background("blue")
            .unwrap(),
    ));
    container.add(TextWidget::new("Hi"));

    let lines = render_container(container, 20, 24);

    // Should contain background color code
    assert_contains(b"\x1b[44m", &lines[0]);
}

#[test]
fn testStyleWithGap() {
    let container = ContainerWidget::new();
    container.base().set_style(styled(
        Style::new().with_padding_array(&[0]).unwrap().with_gap(1),
    ));
    container.add(TextWidget::new("First"));
    container.add(TextWidget::new("Second"));

    let lines = render_container(container, 40, 24);

    // Should have: First, 1 gap line, Second = 3 lines
    assert_eq!(3, lines.len());
    assert_contains("First", &lines[0]);
    assert_eq!(b"", trim(&lines[1]));
    assert_contains("Second", &lines[2]);
}

#[test]
fn testRenderWithinWidth() {
    // [1, 2] = top/bottom: 1, left/right: 2
    let container = ContainerWidget::new();
    container
        .base()
        .set_style(styled(Style::new().with_padding_array(&[1, 2]).unwrap()));
    container.add(TextWidget::new("This is some longer text that should wrap"));

    let width = 30;
    let lines = render_container(container, width, 24);

    for (i, line) in lines.iter().enumerate() {
        let line_width = AnsiUtils::visible_width(line);
        assert!(
            line_width <= 30,
            "{}",
            format!("Line {i} exceeds width: {line_width} > {width}")
        );
    }
}

#[test]
fn testGapViaStylesheet() {
    let container = ContainerWidget::new();
    container.base().add_style_class("spaced");
    container.add(TextWidget::new("First"));
    container.add(TextWidget::new("Second"));

    let root = ContainerWidget::new();
    root.expand_vertically(true);
    root.add(container);

    let stylesheet = StyleSheet::new([(".spaced", Style::new().with_gap(2))]);
    let renderer = Renderer::with(Some(&stylesheet), None);
    let lines = renderer
        .render_frame(&(root as WidgetRef), 40, 24)
        .unwrap()
        .to_array();

    // With gap=2: First, 2 empty lines, Second = 4 total
    assert_eq!(4, lines.len());
    assert_contains("First", &lines[0]);
    assert_contains("Second", &lines[3]);
}

#[test]
fn testDirectionViaStylesheet() {
    let container = ContainerWidget::new();
    container.base().add_style_class("horizontal");
    container.add(TextWidget::new("Left"));
    container.add(TextWidget::new("Right"));

    let root = ContainerWidget::new();
    root.expand_vertically(true);
    root.add(container);

    let stylesheet = StyleSheet::new([(
        ".horizontal",
        Style::new().with_direction(Direction::Horizontal),
    )]);
    let renderer = Renderer::with(Some(&stylesheet), None);
    let lines = renderer
        .render_frame(&(root as WidgetRef), 40, 24)
        .unwrap()
        .to_array();

    assert_eq!(1, lines.len());
    assert_contains("Left", &lines[0]);
    assert_contains("Right", &lines[0]);
}

#[test]
fn testResponsiveDirectionViaBreakpoint() {
    let container = ContainerWidget::new();
    container.base().add_style_class("panes");
    container.add(TextWidget::new("A"));
    container.add(TextWidget::new("B"));

    let root = ContainerWidget::new();
    root.expand_vertically(true);
    root.add(container);
    let root: WidgetRef = root;

    let mut stylesheet =
        StyleSheet::new([(".panes", Style::new().with_direction(Direction::Vertical))]);
    stylesheet.add_breakpoint(
        100,
        ".panes",
        Style::new().with_direction(Direction::Horizontal),
    );

    let renderer = Renderer::with(Some(&stylesheet), None);

    // Narrow terminal: vertical (2 lines)
    let lines = renderer.render_frame(&root, 60, 24).unwrap().to_array();
    assert_eq!(2, lines.len());
    assert_contains("A", &lines[0]);
    assert_contains("B", &lines[1]);

    // Wide terminal: horizontal (1 line)
    let lines = renderer.render_frame(&root, 120, 24).unwrap().to_array();
    assert_eq!(1, lines.len());
    assert_contains("A", &lines[0]);
    assert_contains("B", &lines[0]);
}

#[rstest]
#[case::via_instance_style(None)]
#[case::via_stylesheet(Some(StyleSheet::new([(".hide-me", Style::new().with_hidden(true))])))]
fn testHiddenWidgetIsNotRendered(#[case] stylesheet: Option<StyleSheet>) {
    let container = ContainerWidget::new();
    container.add(TextWidget::new("Visible"));
    let hidden_widget = TextWidget::new("Hidden");
    if stylesheet.is_some() {
        hidden_widget.base().add_style_class("hide-me");
    } else {
        hidden_widget
            .base()
            .set_style(styled(Style::new().with_hidden(true)));
    }
    container.add(hidden_widget);
    container.add(TextWidget::new("Also Visible"));

    let root = ContainerWidget::new();
    root.expand_vertically(true);
    root.add(container);

    let renderer = Renderer::with(stylesheet.as_ref(), None);
    let lines = renderer
        .render_frame(&(root as WidgetRef), 40, 24)
        .unwrap()
        .to_array();

    let text = implode(&strip_all(&lines));
    assert_contains("Visible", &text);
    assert_not_contains("Hidden", &text);
    assert_contains("Also Visible", &text);
}

#[test]
fn testHiddenWidgetTakesNoVerticalSpace() {
    let container = ContainerWidget::new();
    container.base().set_style(styled(Style::new().with_gap(1)));
    container.add(TextWidget::new("A"));
    container.add(hidden_text("B"));
    container.add(TextWidget::new("C"));

    let root = ContainerWidget::new();
    root.expand_vertically(true);
    root.add(container);

    let renderer = Renderer::new();
    let lines = renderer
        .render_frame(&(root as WidgetRef), 40, 24)
        .unwrap()
        .to_array();

    // A + gap + C = 3 lines (no gap for the hidden widget)
    assert_eq!(3, lines.len());
    assert_contains("A", AnsiUtils::strip_ansi_codes(&lines[0]));
    assert_contains("C", AnsiUtils::strip_ansi_codes(&lines[2]));
}

#[test]
fn testHiddenWidgetTakesNoHorizontalSpace() {
    let container = ContainerWidget::new();
    container
        .base()
        .set_style(styled(Style::new().with_direction(Direction::Horizontal)));
    container.add(TextWidget::new("Left"));
    container.add(hidden_text("Middle"));
    container.add(TextWidget::new("Right"));

    let root = ContainerWidget::new();
    root.expand_vertically(true);
    root.add(container);

    let renderer = Renderer::new();
    let lines = renderer
        .render_frame(&(root as WidgetRef), 40, 24)
        .unwrap()
        .to_array();

    // Hidden widget should not take column space: the visible widgets should share the full width
    assert_eq!(1, lines.len());
    let stripped = AnsiUtils::strip_ansi_codes(&lines[0]);
    assert_contains("Left", &stripped);
    assert_not_contains("Middle", &stripped);
    assert_contains("Right", &stripped);

    // Each visible child gets 20 columns (40/2)
    // (mb_strpos: the stripped line is ASCII)
    let left_pos = position(&stripped, "Left");
    let right_pos = position(&stripped, "Right");
    assert_eq!(Some(0), left_pos);
    assert_eq!(Some(20), right_pos);
}

#[test]
fn testHiddenWidgetViaBreakpoint() {
    let container = ContainerWidget::new();
    container.add(TextWidget::new("Always"));
    let hint = TextWidget::new("Mobile Only");
    hint.base().add_style_class("mobile-hint");
    container.add(hint);

    let root = ContainerWidget::new();
    root.expand_vertically(true);
    root.add(container);
    let root: WidgetRef = root;

    let mut stylesheet = StyleSheet::default();
    // Hide the hint on wide terminals
    stylesheet.add_breakpoint(100, ".mobile-hint", Style::new().with_hidden(true));

    let renderer = Renderer::with(Some(&stylesheet), None);

    // Narrow: both visible
    let lines = renderer.render_frame(&root, 60, 24).unwrap().to_array();
    let text = implode(&strip_all(&lines));
    assert_contains("Always", &text);
    assert_contains("Mobile Only", &text);

    // Wide: hint hidden
    let lines = renderer.render_frame(&root, 120, 24).unwrap().to_array();
    let text = implode(&strip_all(&lines));
    assert_contains("Always", &text);
    assert_not_contains("Mobile Only", &text);
}

#[test]
fn testHiddenFalseOverridesInheritedHidden() {
    let container = ContainerWidget::new();
    let visible = TextWidget::new("Visible");
    visible.base().add_style_class("item");
    visible
        .base()
        .set_style(styled(Style::new().with_hidden(false)));
    container.add(visible);

    let root = ContainerWidget::new();
    root.expand_vertically(true);
    root.add(container);

    let stylesheet = StyleSheet::new([(".item", Style::new().with_hidden(true))]);
    let renderer = Renderer::with(Some(&stylesheet), None);
    let lines = renderer
        .render_frame(&(root as WidgetRef), 40, 24)
        .unwrap()
        .to_array();

    let text = implode(&strip_all(&lines));
    assert_contains("Visible", &text);
}

#[test]
fn testHiddenContainerHidesAllChildren() {
    let inner = ContainerWidget::new();
    inner.add(TextWidget::new("Child A"));
    inner.add(TextWidget::new("Child B"));
    inner
        .base()
        .set_style(styled(Style::new().with_hidden(true)));

    let container = ContainerWidget::new();
    container.add(TextWidget::new("Before"));
    container.add(inner);
    container.add(TextWidget::new("After"));

    let root = ContainerWidget::new();
    root.expand_vertically(true);
    root.add(container);

    let renderer = Renderer::new();
    let lines = renderer
        .render_frame(&(root as WidgetRef), 40, 24)
        .unwrap()
        .to_array();

    let text = implode(&strip_all(&lines));
    assert_contains("Before", &text);
    assert_not_contains("Child A", &text);
    assert_not_contains("Child B", &text);
    assert_contains("After", &text);
}

#[test]
fn testBeforeRenderIsCalledByRenderer() {
    let text = TextWidget::new("initial");
    let container = BeforeRenderTestContainer::new();
    container.target_text.replace(Some(text.clone()));
    container.inner.add(text);

    let lines = render_container(container, 40, 24);

    let content = implode(&lines);
    // beforeRender() should have updated the text before rendering
    assert_contains("updated by beforeRender", &content);
    assert_not_contains("initial", &content);
}

#[test]
fn testChildrenStylesAppliedByRenderer() {
    // Child has padding: the Renderer should apply it as chrome
    let child = TextWidget::new("Padded");
    child
        .base()
        .set_style(styled(Style::new().with_padding(Padding::new(0, 0, 0, 4))));

    let container = ContainerWidget::new();
    container.add(child);

    let lines = render_container(container, 40, 24);

    // The text should be indented by 4 characters (left padding)
    let content = implode(&strip_all(&lines));
    assert_contains("    Padded", &content);
}

#[test]
fn testBorderOuterStyleInheritsFromGrandparent() {
    // Grandparent has a green background; intermediate container has no
    // background (only gap). The border of the leaf widget should use
    // the green background from the grandparent as the outer style,
    // so border characters reset to green (42) rather than default (49).
    let inner_style = Style::new()
        .with_background(Color::from_value("black").unwrap())
        .unwrap()
        .with_border_array(
            &[1],
            Some(
                BorderPattern::from_name(border_pattern::NORMAL)
                    .unwrap()
                    .into(),
            ),
            None,
        )
        .unwrap();

    let child = TextWidget::new("Hello");
    child.base().set_style(styled(inner_style));

    // Intermediate container with gap only (no color/background)
    let middle = ContainerWidget::new();
    middle.base().set_style(styled(Style::new().with_gap(1)));
    middle.add(child);

    // Outer container with green background
    let outer = ContainerWidget::new();
    outer.base().set_style(styled(
        Style::new()
            .with_background(Color::from_value("green").unwrap())
            .unwrap(),
    ));
    outer.add(middle);

    let root = ContainerWidget::new();
    root.expand_vertically(true);
    root.add(outer);

    let renderer = Renderer::new();
    let lines = renderer
        .render_frame(&(root as WidgetRef), 30, 10)
        .unwrap()
        .to_array();

    let border_line = &lines[0];

    // After the border corner "┌" with black bg (\e[40m), the border should
    // reset to green bg (\e[42m); not default bg (\e[49m); because the
    // outer style inherits the green background from the grandparent
    assert!(
        contains(border_line, "\x1b[40m┌\x1b[39m\x1b[42m"),
        "Border should reset to green (grandparent) background, not default"
    );
    assert!(
        !contains(border_line, "\x1b[40m┌\x1b[39m\x1b[49m"),
        "Border should not reset to default background"
    );
}

#[test]
fn testContainerWithGapAndBeforeRender() {
    let text1 = TextWidget::new("First");
    let text2 = TextWidget::new("");
    let container = BeforeRenderTestContainer::new();
    container.target_text.replace(Some(text2.clone()));
    container.base().set_style(styled(Style::new().with_gap(1)));
    container.inner.add(text1);
    container.inner.add(text2);

    let lines = render_container(container, 40, 24);

    let stripped = strip_all(&lines);

    // First and "updated" text should both be present with a gap between them
    let mut first_idx = None;
    let mut updated_idx = None;
    for (i, line) in stripped.iter().enumerate() {
        if contains(line, "First") {
            first_idx = Some(i);
        }
        if contains(line, "updated by beforeRender") {
            updated_idx = Some(i);
        }
    }

    // Gap of 1 means there should be exactly 1 line between them
    assert_eq!(
        2,
        updated_idx.unwrap() - first_idx.unwrap(),
        "Gap of 1 should produce 1 blank line between children"
    );
}

fn render_container(container: WidgetRef, columns: i64, rows: i64) -> Vec<Vec<u8>> {
    let root = ContainerWidget::new();
    root.expand_vertically(true);
    root.add(container);
    let renderer = Renderer::new();

    renderer
        .render_frame(&(root as WidgetRef), columns, rows)
        .unwrap()
        .to_array()
}

/// Test helper: a `ContainerWidget` subclass that updates child state in
/// `beforeRender()`.
struct BeforeRenderTestContainer {
    inner: ContainerWidget,
    target_text: RefCell<Option<Rc<TextWidget>>>,
}

impl BeforeRenderTestContainer {
    const CLASS: &'static str = "Symfony\\Component\\Tui\\Tests\\Widget\\BeforeRenderTestContainer";

    fn new() -> Rc<Self> {
        AbstractWidget::share(Self {
            inner: ContainerWidget::with_hierarchy(&[ContainerWidget::CLASS, Self::CLASS]),
            target_text: RefCell::new(None),
        })
    }
}

impl Widget for BeforeRenderTestContainer {
    fn base(&self) -> &AbstractWidget {
        self.inner.base()
    }

    fn render(&self, context: &RenderContext) -> php2rs_rustfony_tui::Result<Vec<Vec<u8>>> {
        self.inner.render(context)
    }

    fn before_render(&self) {
        if let Some(target_text) = &*self.target_text.borrow() {
            target_text.set_text("updated by beforeRender");
        }
    }

    fn as_parent(&self) -> Option<&dyn ParentInterface> {
        Some(&self.inner)
    }

    fn as_vertically_expandable(&self) -> Option<&dyn VerticallyExpandableInterface> {
        Some(&self.inner)
    }

    fn as_container(&self) -> Option<&ContainerWidget> {
        Some(&self.inner)
    }
}
