//! Upstream: symfony/tui Tests/Render/RendererTest.php

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::render::{
    LineBufferInterface, RenderContext, Renderer, SharedLineBuffer, WidgetRendererInterface,
    same_buffer,
};
use php2rs_rustfony_tui::style::{
    Align, Border, Direction, Padding, Style, StyleSheet, TextAlign, VerticalAlign,
};
use php2rs_rustfony_tui::widget::{
    AbstractWidget, ContainerWidget, Lines, ParentInterface, TextWidget, Widget, WidgetRef,
};
use php2rs_rustfony_tui::{Exception, Result};
use rstest::rstest;

use crate::support::{assert_contains, assert_not_contains, show};

fn widget_ref<W: Widget>(widget: &Rc<W>) -> WidgetRef {
    widget.clone()
}

fn set_style<W: Widget>(widget: &Rc<W>, style: Style) {
    widget.base().set_style(Some(Rc::new(style)));
}

/// `Border::all($value, $pattern)`.
fn border_all(value: i64, pattern: &str) -> Border {
    Border::all(value, Some(pattern.into()), None).unwrap()
}

fn render(renderer: &Renderer, root: &Rc<ContainerWidget>, columns: i64, rows: i64) -> Lines {
    renderer
        .render_frame(&widget_ref(root), columns, rows)
        .unwrap()
        .to_array()
}

fn rect_of<W: Widget>(
    renderer: &Renderer,
    widget: &Rc<W>,
) -> php2rs_rustfony_tui::render::WidgetRect {
    renderer.get_widget_rect(&widget_ref(widget)).unwrap()
}

fn visible(line: &[u8]) -> Vec<u8> {
    AnsiUtils::strip_ansi_codes(line)
}

// ---------------------------------------------------------------
// Render caching
// ---------------------------------------------------------------

#[test]
fn testRenderCacheInvalidatedWhenWidgetChanges() {
    let renderer = Renderer::new();
    let text = TextWidget::new("Before");
    let root = ContainerWidget::new();
    root.add(text.clone());

    let before = render(&renderer, &root, 40, 10);
    text.set_text("After");
    let after = render(&renderer, &root, 40, 10);

    assert_ne!(before, after);
    assert_contains("Before", &before[0]);
    assert_contains("After", &after[0]);
}

#[test]
fn testRenderCacheInvalidatedWhenDimensionsChange() {
    let renderer = Renderer::new();
    let fill = ContainerWidget::new();
    fill.expand_vertically(true);
    fill.add(TextWidget::new("A"));

    let root = ContainerWidget::new();
    root.add(fill);

    let small = render(&renderer, &root, 40, 5);
    let large = render(&renderer, &root, 40, 10);

    // The fill child expands differently with different rows
    assert_ne!(small, large);
    assert_eq!(5, small.len());
    assert_eq!(10, large.len());
}

#[test]
fn testRenderCacheInvalidatedWhenChildrenChange() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.add(TextWidget::new("First"));

    let one_child = render(&renderer, &root, 40, 10);

    root.add(TextWidget::new("Second"));
    let two_children = render(&renderer, &root, 40, 10);

    assert_eq!(1, one_child.len());
    assert_eq!(2, two_children.len());
}

#[test]
fn testRenderCacheInvalidatedWhenChildRemovedAfterFirstRender() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    let first = TextWidget::new("First");
    let second: WidgetRef = TextWidget::new("Second");
    root.add(first);
    root.add(second.clone());

    let before = render(&renderer, &root, 40, 10);

    root.remove(&second);
    let after = render(&renderer, &root, 40, 10);

    assert_eq!(2, before.len());
    assert_eq!(1, after.len());
    assert_contains("First", &after[0]);
}

// ---------------------------------------------------------------
// Fill-height distribution with multiple fill children
// ---------------------------------------------------------------

#[test]
fn testFillHeightDistributesEvenlyAmongTwoFillChildren() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();

    let fill1 = ContainerWidget::new();
    fill1.expand_vertically(true);
    fill1.add(TextWidget::new("A"));

    let fill2 = ContainerWidget::new();
    fill2.expand_vertically(true);
    fill2.add(TextWidget::new("B"));

    root.add(fill1);
    root.add(fill2);

    // 10 rows / 2 fill children = 5 each
    let result = render(&renderer, &root, 20, 10);
    assert_eq!(10, result.len());
}

#[test]
fn testFillHeightWithGapBetweenFillChildren() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, Style::new().with_gap(2));

    let fill1 = ContainerWidget::new();
    fill1.expand_vertically(true);
    fill1.add(TextWidget::new("A"));

    let fill2 = ContainerWidget::new();
    fill2.expand_vertically(true);
    fill2.add(TextWidget::new("B"));

    root.add(fill1);
    root.add(fill2);

    // 10 rows - 2 gap = 8 remaining, 8 / 2 = 4 each, total = 4 + 2 + 4 = 10
    let result = render(&renderer, &root, 20, 10);
    assert_eq!(10, result.len());
}

#[test]
fn testFillHeightDistributesRemainderToFirstChildren() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();

    let fill1 = ContainerWidget::new();
    fill1.expand_vertically(true);
    fill1.add(TextWidget::new("A"));

    let fill2 = ContainerWidget::new();
    fill2.expand_vertically(true);
    fill2.add(TextWidget::new("B"));

    root.add(fill1);
    root.add(fill2);

    // 11 rows / 2 = 5 base + 1 extra => first gets 6, second gets 5 = 11
    let result = render(&renderer, &root, 20, 11);
    assert_eq!(11, result.len(), "Remainder rows should be distributed");
}

// ---------------------------------------------------------------
// Chrome application (borders + padding + background)
// ---------------------------------------------------------------

#[rstest]
#[case::padding_only(Style::new().with_padding(Padding::new(1, 0, 1, 0)), 3)]
#[case::border_only(Style::new().with_border(border_all(1, "none")), 3)]
#[case::border_and_padding(Style::new().with_padding(Padding::all(1)).with_border(border_all(1, "none")), 5)]
fn testChromeLineCount(#[case] style: Style, #[case] expected_lines: usize) {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, style);
    root.add(TextWidget::new("Content"));

    let result = render(&renderer, &root, 40, 10);

    assert_eq!(expected_lines, result.len());
}

#[test]
fn testChromeWithBackgroundAppliesAnsiCodes() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, Style::new().with_background("red").unwrap());
    root.add(TextWidget::new("BG"));

    let result = render(&renderer, &root, 20, 10);

    // Red background ANSI code (\e[41m) should be in the output
    assert_contains(b"\x1b[41m", &result[0]);
}

#[test]
fn testChromeWithHorizontalPaddingReducesContentWidth() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    // 5 left + 5 right padding = 10 columns consumed
    set_style(&root, Style::new().with_padding(Padding::new(0, 5, 0, 5)));
    // Text that would be wider than the inner area
    root.add(TextWidget::new("ABCDEFGHIJKLMNOPQRSTUVWXYZ"));

    let result = render(&renderer, &root, 20, 10);

    // Inner width = 20 - 10 = 10, text should wrap or be contained
    for line in &result {
        assert!(AnsiUtils::visible_width(line) <= 20);
    }
}

// ---------------------------------------------------------------
// Hidden widget filtering
// ---------------------------------------------------------------

#[test]
fn testHiddenChildrenDoNotTakeLayoutSpace() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.add(TextWidget::new("Visible"));

    let hidden = TextWidget::new("Hidden");
    set_style(&hidden, Style::new().with_hidden(true));
    root.add(hidden);

    root.add(TextWidget::new("Also visible"));

    let result = render(&renderer, &root, 40, 10);

    // Only 2 visible children should produce lines
    assert_eq!(2, result.len());

    let visible = result
        .iter()
        .map(|line| visible(line))
        .collect::<Vec<_>>()
        .join(&b'\n');
    assert_contains("Visible", &visible);
    assert_contains("Also visible", &visible);
    assert_not_contains("Hidden", &visible);
}

#[test]
fn testHiddenChildrenDoNotAffectGap() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, Style::new().with_gap(1));
    root.add(TextWidget::new("First"));

    let hidden = TextWidget::new("Hidden");
    set_style(&hidden, Style::new().with_hidden(true));
    root.add(hidden);

    root.add(TextWidget::new("Second"));

    let result = render(&renderer, &root, 40, 10);

    // Only 2 visible children + 1 gap = 3 lines
    assert_eq!(3, result.len());
}

#[test]
fn testHiddenContainerRendersNothing() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, Style::new().with_hidden(true));
    root.add(TextWidget::new("Should not render"));

    let result = render(&renderer, &root, 40, 10);
    assert_eq!(Lines::new(), result);
}

// ---------------------------------------------------------------
// Outer style resolution (ancestor chain merging)
// ---------------------------------------------------------------

#[test]
fn testOuterStylePropagatesThroughAncestors() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, Style::new().with_background("blue").unwrap());

    let child = ContainerWidget::new();
    set_style(&child, Style::new().with_border(border_all(1, "none")));

    let inner_text = TextWidget::new("Deep");
    child.add(inner_text);
    root.add(child);

    let result = render(&renderer, &root, 40, 10);

    // The root's blue background (ANSI code \e[44m) should appear in the
    // child's border rows since border segments reset to the outer background
    let border_top_row = &result[0];
    assert!(
        crate::support::contains(border_top_row, b"\x1b[44m"),
        "Outer blue background should propagate to child border: {:?}",
        show(border_top_row)
    );
}

#[test]
fn testOuterStyleCloserAncestorOverridesDistant() {
    let renderer = Renderer::new();

    // Grandparent sets red background
    let grandparent = ContainerWidget::new();
    set_style(&grandparent, Style::new().with_background("red").unwrap());

    // Parent overrides with green background
    let parent = ContainerWidget::new();
    set_style(&parent, Style::new().with_background("green").unwrap());

    // Child with a border will use outer style for border rendering
    let child = ContainerWidget::new();
    set_style(&child, Style::new().with_border(border_all(1, "none")));
    child.add(TextWidget::new("Nested"));

    grandparent.add(parent.clone());
    parent.add(child);

    let result = render(&renderer, &grandparent, 40, 10);

    // border-top + content + border-bottom = 3 lines
    assert_eq!(3, result.len());

    // The parent's green background (\e[42m) should appear in the child's
    // border rows: the outer style chain resolves green (closer ancestor)
    // as the outer background for border segment reset codes
    assert!(
        crate::support::contains(&result[0], b"\x1b[42m"),
        "Parent green background should propagate as outer style to child border: {:?}",
        show(&result[0])
    );
}

// ---------------------------------------------------------------
// Nested containers with conflicting styles
// ---------------------------------------------------------------

#[test]
fn testNestedContainersWithDifferentDirections() {
    let renderer = Renderer::new();

    // Outer: vertical
    let outer = ContainerWidget::new();
    set_style(&outer, Style::new().with_direction(Direction::Vertical));

    // Inner: horizontal
    let inner = ContainerWidget::new();
    set_style(&inner, Style::new().with_direction(Direction::Horizontal));
    inner.add(TextWidget::new("Left"));
    inner.add(TextWidget::new("Right"));

    outer.add(TextWidget::new("Top"));
    outer.add(inner);

    let result = render(&renderer, &outer, 40, 10);

    // Top is on first line, inner's two children on one line
    assert_eq!(2, result.len());
    assert_contains("Top", visible(&result[0]));
    let inner_line = visible(&result[1]);
    assert_contains("Left", &inner_line);
    assert_contains("Right", &inner_line);
}

#[test]
fn testNestedContainersWithConflictingPadding() {
    let renderer = Renderer::new();

    let outer = ContainerWidget::new();
    set_style(&outer, Style::new().with_padding(Padding::all(1)));

    let inner = ContainerWidget::new();
    set_style(&inner, Style::new().with_padding(Padding::new(0, 2, 0, 2)));
    inner.add(TextWidget::new("Content"));

    outer.add(inner);

    let result = render(&renderer, &outer, 40, 10);

    // Outer: 1 top + 1 bottom padding
    // Inner: 0 top + 0 bottom but 2 left/right padding
    // Total: 1 top + 1 content + 1 bottom = 3
    assert_eq!(3, result.len());

    // Content line should have outer padding + inner padding
    for line in &result {
        assert!(AnsiUtils::visible_width(line) <= 40);
    }
}

#[test]
fn testNestedContainersWithBordersStack() {
    let renderer = Renderer::new();

    let outer = ContainerWidget::new();
    set_style(&outer, Style::new().with_border(border_all(1, "none")));

    let inner = ContainerWidget::new();
    set_style(&inner, Style::new().with_border(border_all(1, "none")));
    inner.add(TextWidget::new("Deep"));

    outer.add(inner);

    let result = render(&renderer, &outer, 40, 10);

    // Outer border top + inner border top + content + inner border bottom + outer border bottom = 5
    assert_eq!(5, result.len());
}

// ---------------------------------------------------------------
// Edge cases
// ---------------------------------------------------------------

#[test]
fn testContainerWithZeroWidthAfterChromeDeduction() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    // Border takes 2 columns (left + right), padding takes 8 columns, total chrome = 10
    // With width 10, inner width = max(1, 10 - 10) = 1
    set_style(
        &root,
        Style::new()
            .with_padding(Padding::new(0, 4, 0, 4))
            .with_border(border_all(1, "none")),
    );
    root.add(TextWidget::new("X"));

    let result = render(&renderer, &root, 10, 10);

    // Should render without error, content area is 1 column
    assert_contains("X", result.join(&b'\n'));
}

#[test]
fn testManyChildrenExceedingAvailableVerticalSpace() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();

    for i in 0..50 {
        root.add(TextWidget::new(format!("Line {i}")));
    }

    // Only 10 rows available but 50 children
    let result = render(&renderer, &root, 40, 10);

    // All 50 children still produce lines (no truncation at container level)
    assert_eq!(50, result.len());
}

#[test]
fn testHorizontalLayoutWithMoreChildrenThanColumns() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, Style::new().with_direction(Direction::Horizontal));

    // 10 children with only 5 columns: only the first 5 fit
    for i in 0..10 {
        root.add(TextWidget::new(i.to_string()));
    }

    let result = render(&renderer, &root, 5, 10);

    // Only children 0–4 are rendered (one per column), each 1 column wide
    let visible = visible(&result[0]);
    assert_eq!(5, AnsiUtils::visible_width(&result[0]));
    assert_contains("0", &visible);
    assert_contains("4", &visible);
    // Child "5" and beyond are truncated away
    assert_not_contains("5", &visible);
}

#[rstest]
#[case::border_only(Style::new().with_border(border_all(1, "none")), 2)]
#[case::border_and_padding(Style::new().with_padding(Padding::all(1)).with_border(border_all(1, "none")), 4)]
fn testEmptyContainerWithChrome(#[case] style: Style, #[case] expected_lines: usize) {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, style);

    let result = render(&renderer, &root, 20, 10);

    assert_eq!(expected_lines, result.len());
}

#[rstest]
#[case::equal_distribution_30_3(30)]
#[case::remainder_distribution_31_3(31)]
fn testHorizontalLayoutColumnDistribution(#[case] total_columns: i64) {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, Style::new().with_direction(Direction::Horizontal));

    root.add(TextWidget::new("A"));
    root.add(TextWidget::new("B"));
    root.add(TextWidget::new("C"));

    let result = render(&renderer, &root, total_columns, 10);

    assert_eq!(1, result.len());
    assert_eq!(
        total_columns,
        i64::try_from(AnsiUtils::visible_width(&result[0])).unwrap()
    );
}

#[test]
fn testContainerWithOnlyHiddenChildrenProducesNoOutput() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();

    let h1 = TextWidget::new("Hidden 1");
    set_style(&h1, Style::new().with_hidden(true));
    let h2 = TextWidget::new("Hidden 2");
    set_style(&h2, Style::new().with_hidden(true));

    root.add(h1);
    root.add(h2);

    let result = render(&renderer, &root, 40, 10);
    assert_eq!(Lines::new(), result);
}

#[test]
fn testStyleSheetRuleAppliedToWidget() {
    let style_sheet = StyleSheet::new([(TextWidget::CLASS, Style::new().with_bold(true))]);
    let renderer = Renderer::with(Some(&style_sheet), None);
    let root = ContainerWidget::new();
    root.add(TextWidget::new("Bold text"));

    let result = render(&renderer, &root, 40, 10);

    // Bold ANSI code should be in the output
    assert_contains(b"\x1b[1m", &result[0]);
}

// ---------------------------------------------------------------
// Inner dimension computation consistency
// ---------------------------------------------------------------

#[test]
fn testContainerInnerDimensionsWithBorderAndPadding() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    // border=1 each side + padding=2 each side => 6 off each dimension
    set_style(
        &root,
        Style::new()
            .with_border(border_all(1, "none"))
            .with_padding(Padding::all(2)),
    );

    // outer=40 cols => inner = 40 - 2 (border) - 4 (padding) = 34 content width
    // 'X' * 34 fits exactly one content line
    root.add(TextWidget::new("X".repeat(34)));

    let result = render(&renderer, &root, 40, 10);

    // Row count: border-top(1) + padding-top(2) + content(1) + padding-bottom(2) + border-bottom(1) = 7
    assert_eq!(7, result.len());

    // Every line should have visible width = 40 (full outer width with chrome)
    assert_eq!(40, AnsiUtils::visible_width(&result[3]));
}

#[test]
fn testInnerDimensionsNeverBelowOne() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    // Huge padding that exceeds the available space
    set_style(&root, Style::new().with_padding(Padding::all(50)));
    root.add(TextWidget::new("X"));

    // Even with 10x5 viewport and padding=50 each side, padding is clamped
    // so inner content gets at least 1 column and lines don't exceed width
    let result = render(&renderer, &root, 10, 5);

    // Content is rendered and no line exceeds the container width
    assert_contains("X", result.concat());
    for line in &result {
        assert!(AnsiUtils::visible_width(line) <= 10);
    }
}

// ---------------------------------------------------------------
// Widget position tracking
// ---------------------------------------------------------------

#[test]
fn testWidgetPositionTrackingForRootWidget() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.add(TextWidget::new("Hello"));

    let result = render(&renderer, &root, 40, 10);
    let rect = rect_of(&renderer, &root);

    assert_eq!(0, rect.row);
    assert_eq!(0, rect.col);
    assert_eq!(40, rect.columns);
    assert_eq!(i64::try_from(result.len()).unwrap(), rect.rows);
}

#[test]
fn testWidgetPositionTrackingForVerticalChildren() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    let child1 = TextWidget::new("Line 1");
    let child2 = TextWidget::new("Line 2");
    let child3 = TextWidget::new("Line 3");
    root.add(child1.clone());
    root.add(child2.clone());
    root.add(child3.clone());

    render(&renderer, &root, 40, 10);

    let rect1 = rect_of(&renderer, &child1);
    let rect2 = rect_of(&renderer, &child2);
    let rect3 = rect_of(&renderer, &child3);

    // Each child takes 1 row, no gap
    assert_eq!(0, rect1.row);
    assert_eq!(1, rect2.row);
    assert_eq!(2, rect3.row);

    // All children span the full width
    assert_eq!(40, rect1.columns);
    assert_eq!(40, rect2.columns);
    assert_eq!(40, rect3.columns);
}

#[test]
fn testWidgetPositionTrackingWithGap() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, Style::new().with_gap(2));
    let child1 = TextWidget::new("A");
    let child2 = TextWidget::new("B");
    root.add(child1.clone());
    root.add(child2.clone());

    render(&renderer, &root, 40, 20);

    let rect1 = rect_of(&renderer, &child1);
    let rect2 = rect_of(&renderer, &child2);

    // First child at row 0, second at row 3 (1 row content + 2 gap)
    assert_eq!(0, rect1.row);
    assert_eq!(3, rect2.row);
}

#[test]
fn testWidgetPositionTrackingWithPaddingAndBorder() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(
        &root,
        Style::new()
            .with_padding(Padding::new(2, 1, 0, 1))
            .with_border(Border::all(1, None, None).unwrap()),
    );
    let child = TextWidget::new("Inside");
    root.add(child.clone());

    render(&renderer, &root, 40, 20);

    let rect = rect_of(&renderer, &child);

    // Chrome offset: border top (1) + padding top (2) = 3
    assert_eq!(3, rect.row);
    // Chrome offset: border left (1) + padding left (1) = 2
    assert_eq!(2, rect.col);
}

#[test]
fn testWidgetPositionTrackingForHorizontalChildren() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, Style::new().with_direction(Direction::Horizontal));
    let child1 = TextWidget::new("Left");
    let child2 = TextWidget::new("Right");
    root.add(child1.clone());
    root.add(child2.clone());

    render(&renderer, &root, 40, 10);

    let rect1 = rect_of(&renderer, &child1);
    let rect2 = rect_of(&renderer, &child2);

    // Both at row 0
    assert_eq!(0, rect1.row);
    assert_eq!(0, rect2.row);

    // First child starts at col 0, second at col 20 (40 / 2 children)
    assert_eq!(0, rect1.col);
    assert_eq!(20, rect2.col);

    // Each gets half the width
    assert_eq!(20, rect1.columns);
    assert_eq!(20, rect2.columns);
}

#[test]
fn testWidgetPositionTrackingForNestedContainers() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, Style::new().with_padding(Padding::new(1, 0, 0, 2)));

    let inner = ContainerWidget::new();
    set_style(&inner, Style::new().with_padding(Padding::new(1, 0, 0, 3)));
    let leaf = TextWidget::new("Deep");
    inner.add(leaf.clone());
    root.add(inner.clone());

    render(&renderer, &root, 40, 20);

    let inner_rect = rect_of(&renderer, &inner);
    let leaf_rect = rect_of(&renderer, &leaf);

    // Inner container: root padding-top=1, padding-left=2
    assert_eq!(1, inner_rect.row);
    assert_eq!(2, inner_rect.col);

    // Leaf: root padding(1,2) + inner padding(1,3) = row 2, col 5
    assert_eq!(2, leaf_rect.row);
    assert_eq!(5, leaf_rect.col);
}

#[test]
fn testWidgetPositionTrackingReturnsNullForUnrenderedWidget() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.add(TextWidget::new("A"));

    render(&renderer, &root, 40, 10);

    // A widget that was not part of the tree
    let orphan: WidgetRef = TextWidget::new("Orphan");
    assert_eq!(None, renderer.get_widget_rect(&orphan));
}

#[test]
fn testWidgetPositionTrackingForgetsChildrenOfAnEmptiedHorizontalLayout() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, Style::new().with_direction(Direction::Horizontal));
    let left = TextWidget::new("Left");
    let right = TextWidget::new("Right");
    root.add(left.clone());
    root.add(right.clone());

    render(&renderer, &root, 40, 10);
    left.set_text("");
    right.set_text("");
    render(&renderer, &root, 40, 10);

    assert!(renderer.get_widget_rect(&widget_ref(&left)).is_none());
    assert!(renderer.get_widget_rect(&widget_ref(&right)).is_none());
}

#[test]
fn testWidgetPositionTrackingForgetsHorizontalChildrenThatNoLongerFit() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, Style::new().with_direction(Direction::Horizontal));
    root.add(TextWidget::new("A"));
    root.add(TextWidget::new("B"));
    let last = TextWidget::new("C");
    root.add(last.clone());

    render(&renderer, &root, 3, 10);
    assert_eq!(2, rect_of(&renderer, &last).col);

    render(&renderer, &root, 2, 10);
    assert!(renderer.get_widget_rect(&widget_ref(&last)).is_none());
}

#[test]
fn testWidgetPositionTrackingForNonFillChildAfterFillChild() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();

    // Fill child: expands to consume remaining vertical space
    let fill_child = ContainerWidget::new();
    fill_child.expand_vertically(true);
    let fill_leaf = TextWidget::new("Fill");
    fill_child.add(fill_leaf);

    // Non-fill child: renders after the fill child
    let footer = ContainerWidget::new();
    set_style(&footer, Style::new().with_padding(Padding::new(0, 0, 0, 1)));
    let footer_leaf = TextWidget::new("Footer");
    footer.add(footer_leaf.clone());

    root.add(fill_child.clone());
    root.add(footer.clone());

    render(&renderer, &root, 40, 20);

    let fill_rect = rect_of(&renderer, &fill_child);
    let footer_rect = rect_of(&renderer, &footer);
    let footer_leaf_rect = rect_of(&renderer, &footer_leaf);

    // Fill child starts at row 0
    assert_eq!(0, fill_rect.row);

    // Footer starts after fill child (20 rows - 1 row footer = 19 rows fill)
    assert_eq!(19, footer_rect.row);

    // Footer leaf accounts for footer's padding-left=1
    assert_eq!(19, footer_leaf_rect.row);
    assert_eq!(1, footer_leaf_rect.col);
}

#[test]
fn testWidgetPositionTrackingForDescendantsInHorizontalLayout() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, Style::new().with_direction(Direction::Horizontal));

    // Left pane with nested content
    let left_pane = ContainerWidget::new();
    set_style(
        &left_pane,
        Style::new().with_padding(Padding::new(1, 0, 0, 2)),
    );
    let left_leaf = TextWidget::new("Left");
    left_pane.add(left_leaf.clone());

    // Right pane with nested content
    let right_pane = ContainerWidget::new();
    set_style(
        &right_pane,
        Style::new().with_padding(Padding::new(1, 0, 0, 2)),
    );
    let right_leaf = TextWidget::new("Right");
    right_pane.add(right_leaf.clone());

    root.add(left_pane);
    root.add(right_pane);

    render(&renderer, &root, 40, 10);

    let left_leaf_rect = rect_of(&renderer, &left_leaf);
    let right_leaf_rect = rect_of(&renderer, &right_leaf);

    // Left leaf: pane padding top=1, left=2
    assert_eq!(1, left_leaf_rect.row);
    assert_eq!(2, left_leaf_rect.col);

    // Right leaf: pane starts at col 20 (40/2), padding top=1, left=2
    assert_eq!(1, right_leaf_rect.row);
    assert_eq!(22, right_leaf_rect.col);
}

#[test]
fn testWidgetPositionTrackingForDescendantsOfHorizontalChildrenInVerticalLayout() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    let prefix = TextWidget::new("Prefix");
    let row = ContainerWidget::new();
    set_style(&row, Style::new().with_direction(Direction::Horizontal));

    let left_pane = ContainerWidget::new();
    let left_leaf = TextWidget::new("Left");
    let left_counter = CountingLeafWidget::new();
    left_pane.add(left_leaf.clone());
    left_pane.add(left_counter.clone());
    let right_pane = ContainerWidget::new();
    let right_leaf = TextWidget::new("Right");
    right_pane.add(right_leaf.clone());
    row.add(left_pane);
    row.add(right_pane);

    root.add(prefix.clone());
    root.add(row);

    render(&renderer, &root, 40, 10);

    let left_leaf_rect = renderer.get_widget_rect(&widget_ref(&left_leaf));
    assert!(left_leaf_rect.is_some());
    let left_leaf_rect = left_leaf_rect.unwrap();
    assert_eq!(1, left_leaf_rect.row);
    assert_eq!(0, left_leaf_rect.col);
    let right_leaf_rect = renderer.get_widget_rect(&widget_ref(&right_leaf));
    assert!(right_leaf_rect.is_some());
    let right_leaf_rect = right_leaf_rect.unwrap();
    assert_eq!(1, right_leaf_rect.row);
    assert_eq!(20, right_leaf_rect.col);

    // Shift the row down while the left pane stays cached
    prefix.set_text("First line\nSecond line");
    right_leaf.set_text("Changed");
    render(&renderer, &root, 40, 10);

    assert_eq!(1, left_counter.render_count.get());
    assert_eq!(2, rect_of(&renderer, &left_leaf).row);
    assert_eq!(2, rect_of(&renderer, &right_leaf).row);
}

#[test]
fn testWidgetPositionTrackingForDescendantsOfVerticallyAlignedHorizontalChildren() {
    let renderer = Renderer::with(
        Some(&StyleSheet::new([(
            ".row",
            Style::new()
                .with_direction(Direction::Horizontal)
                .with_vertical_align(VerticalAlign::Center),
        )])),
        None,
    );

    let root = ContainerWidget::new();
    let row = ContainerWidget::new();
    row.base().add_style_class("row");

    let tall = ContainerWidget::new();
    tall.add(TextWidget::new("top"));
    tall.add(TextWidget::new("mid"));
    tall.add(TextWidget::new("bot"));

    let short_pane = ContainerWidget::new();
    let short_leaf = TextWidget::new("url");
    short_pane.add(short_leaf.clone());

    row.add(tall);
    row.add(short_pane.clone());
    root.add(row);

    render(&renderer, &root, 40, 10);

    // shortPane is 1 line centered in 3: floor((3-1)/2) = 1, and its
    // descendant must carry the same cross-axis offset.
    assert_eq!(1, rect_of(&renderer, &short_pane).row);
    assert_eq!(1, rect_of(&renderer, &short_leaf).row);
}

#[test]
fn testWidgetPositionTrackingForHorizontalChildrenWithVerticalAlignCenter() {
    // Shorter children in a horizontal container with VerticalAlign::Center must have their
    // tracked row offset by floor((maxRows - childHeight) / 2) so mouse clicks land correctly.
    let renderer = Renderer::with(
        Some(&StyleSheet::new([(
            ".row",
            Style::new()
                .with_direction(Direction::Horizontal)
                .with_vertical_align(VerticalAlign::Center),
        )])),
        None,
    );

    let root = ContainerWidget::new();
    let row = ContainerWidget::new();
    row.base().add_style_class("row");

    let tall = ContainerWidget::new();
    tall.add(TextWidget::new("top"));
    tall.add(TextWidget::new("mid"));
    tall.add(TextWidget::new("bot"));

    let short = TextWidget::new("url");

    row.add(tall.clone());
    row.add(short.clone());
    root.add(row);

    render(&renderer, &root, 40, 10);

    let tall_rect = rect_of(&renderer, &tall);
    let short_rect = rect_of(&renderer, &short);

    // tall is the tallest (3 lines) — no offset
    assert_eq!(0, tall_rect.row);

    // short is 1 line, centered in 3: floor((3-1)/2) = 1
    assert_eq!(1, short_rect.row);
}

#[test]
fn testFillChildExpandsToAllocatedRowsWithoutVerticalAlign() {
    // A fill child must pad its output to fill its allocated rows even without VerticalAlign,
    // so that chrome (background-color, border) covers the full height before layoutVertical
    // can append bare empty strings that bypass the chrome applier.
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.expand_vertically(true);

    let fill = ContainerWidget::new();
    fill.expand_vertically(true);
    fill.add(TextWidget::new("Content"));

    let footer = TextWidget::new("Footer");

    root.add(fill);
    root.add(footer);

    let lines = render(&renderer, &root, 40, 10);

    // fill gets 9 rows, footer gets 1 — total must be 10
    assert_eq!(10, lines.len());
    assert_contains("Footer", visible(&lines[9]));
    assert_contains("Content", visible(&lines[0]));
}

#[test]
fn testVerticalLayoutDoesNotReRenderLeafChildrenInSecondPass() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();

    let first = CountingLeafWidget::new();
    let second = CountingLeafWidget::new();
    root.add(first.clone());
    root.add(second.clone());

    render(&renderer, &root, 40, 10);

    assert_eq!(1, first.render_count.get());
    assert_eq!(1, second.render_count.get());
}

#[test]
fn testVerticalLayoutReusesCachedParentChildrenWhenSiblingChanges() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();

    let prefix = TextWidget::new("Prefix");
    let child_parent = CountingParentWidget::new();
    child_parent.add(TextWidget::new("Leaf"));
    root.add(prefix.clone());
    root.add(child_parent.clone());

    render(&renderer, &root, 40, 10);
    assert_eq!(2, child_parent.render_count.get());
    assert_eq!(1, rect_of(&renderer, &child_parent).row);

    prefix.set_text("First line\nSecond line");
    render(&renderer, &root, 40, 10);

    assert_eq!(2, child_parent.render_count.get());
    assert_eq!(2, rect_of(&renderer, &child_parent).row);
}

// ---------------------------------------------------------------
// Render cache
// ---------------------------------------------------------------

#[test]
fn testRenderCacheSkipsReRenderForUnchangedWidget() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();

    let widget = CountingLeafWidget::new();
    root.add(widget.clone());

    render(&renderer, &root, 40, 10);
    assert_eq!(1, widget.render_count.get());

    // Second render with no changes: cache hit, render() not called again
    render(&renderer, &root, 40, 10);
    assert_eq!(1, widget.render_count.get());
}

#[test]
fn testRenderCacheInvalidatesOnWidgetChange() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();

    let widget = CountingLeafWidget::new();
    root.add(widget.clone());

    render(&renderer, &root, 40, 10);
    assert_eq!(1, widget.render_count.get());

    // Invalidate the widget: next render must call render() again
    widget.base().invalidate();
    render(&renderer, &root, 40, 10);
    assert_eq!(2, widget.render_count.get());
}

#[test]
fn testRenderCacheInvalidatesOnDimensionChange() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();

    let widget = CountingLeafWidget::new();
    root.add(widget.clone());

    render(&renderer, &root, 40, 10);
    assert_eq!(1, widget.render_count.get());

    // Different columns: cache miss, render() called again
    render(&renderer, &root, 60, 10);
    assert_eq!(2, widget.render_count.get());
}

#[test]
fn testRenderCacheSkipsSiblingWhenOnlyOneChildChanges() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();

    let stable = CountingLeafWidget::new();
    let changing = CountingLeafWidget::new();
    root.add(stable.clone());
    root.add(changing.clone());

    render(&renderer, &root, 40, 10);
    assert_eq!(1, stable.render_count.get());
    assert_eq!(1, changing.render_count.get());

    // Only invalidate one child: the other should be cached
    changing.base().invalidate();
    render(&renderer, &root, 40, 10);
    assert_eq!(1, stable.render_count.get());
    assert_eq!(2, changing.render_count.get());
}

#[test]
fn testVerticalLayoutPreservesUnchangedChildBuffer() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    let transcript = ContainerWidget::new();
    transcript.add(TextWidget::new("First\nSecond"));
    let footer = TextWidget::new("Footer 1");
    root.add(transcript.clone());
    root.add(footer.clone());

    let first_frame = renderer.render_frame(&widget_ref(&root), 40, 10).unwrap();
    let transcript_lines = renderer
        .render_widget_lines(&widget_ref(&transcript), &RenderContext::new(40, 10))
        .unwrap();

    assert!(contains_buffer(&first_frame, &transcript_lines));

    footer.set_text("Footer 2");
    let next_frame = renderer.render_frame(&widget_ref(&root), 40, 10).unwrap();

    assert!(contains_buffer(&next_frame, &transcript_lines));
}

#[test]
fn testRenderCachePreservesCorrectOutput() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();

    let widget = TextWidget::new("Hello");
    root.add(widget);

    let first = render(&renderer, &root, 40, 10);
    let second = render(&renderer, &root, 40, 10);

    assert_eq!(first, second);
}

#[test]
fn testRenderCacheStillTracksDescendantPositions() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();

    let inner = ContainerWidget::new();
    set_style(&inner, Style::new().with_padding(Padding::new(1, 0, 0, 2)));
    let leaf = TextWidget::new("Nested");
    inner.add(leaf.clone());
    root.add(inner);

    // First render populates positions
    render(&renderer, &root, 40, 20);
    let leaf_rect = renderer.get_widget_rect(&widget_ref(&leaf));
    assert!(leaf_rect.is_some());
    let leaf_rect = leaf_rect.unwrap();
    assert_eq!(1, leaf_rect.row);
    assert_eq!(2, leaf_rect.col);

    // Second render: inner + leaf unchanged, positions still tracked
    render(&renderer, &root, 40, 20);
    let leaf_rect2 = renderer.get_widget_rect(&widget_ref(&leaf));
    assert!(leaf_rect2.is_some());
    let leaf_rect2 = leaf_rect2.unwrap();
    assert_eq!(1, leaf_rect2.row);
    assert_eq!(2, leaf_rect2.col);
}

#[test]
fn testCachedDescendantPositionsMoveWithTheirParent() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    let prefix = TextWidget::new("Prefix");
    let inner = ContainerWidget::new();
    set_style(&inner, Style::new().with_padding(Padding::new(1, 0, 0, 2)));
    let leaf = TextWidget::new("Nested");
    inner.add(leaf.clone());
    root.add(prefix.clone());
    root.add(inner);

    render(&renderer, &root, 40, 20);
    let leaf_rect = rect_of(&renderer, &leaf);
    assert_eq!(2, leaf_rect.row);
    assert_eq!(2, leaf_rect.col);

    prefix.set_text("First line\nSecond line");
    render(&renderer, &root, 40, 20);
    let leaf_rect = rect_of(&renderer, &leaf);
    assert_eq!(3, leaf_rect.row);
    assert_eq!(2, leaf_rect.col);
}

#[test]
fn testCachedFillChildDescendantPositionsMoveWithTheirParent() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    let prefix = TextWidget::new("Prefix");
    let fill = ContainerWidget::new();
    fill.expand_vertically(true);
    let leaf = CountingLeafWidget::new();
    fill.add(leaf.clone());
    let second = ContainerWidget::new();
    second.expand_vertically(true);
    second.add(TextWidget::new("Other"));
    root.add(prefix.clone());
    root.add(fill);
    root.add(second);

    // 8 remaining rows split 4/4; after the prefix grows, 7 rows split
    // 4/3, so the first fill child keeps its rows (cache hit) but shifts.
    render(&renderer, &root, 40, 9);
    assert_eq!(1, leaf.render_count.get());
    assert_eq!(1, rect_of(&renderer, &leaf).row);

    prefix.set_text("First line\nSecond line");
    render(&renderer, &root, 40, 9);

    assert_eq!(1, leaf.render_count.get());
    assert_eq!(2, rect_of(&renderer, &leaf).row);
}

#[test]
fn testPositionsFollowAChangeInANestedRow() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    let outer = ContainerWidget::new();
    let row = ContainerWidget::new();
    set_style(
        &row,
        Style::new()
            .with_direction(Direction::Horizontal)
            .with_gap(1),
    );
    let a = TextWidget::new("a");
    set_style(&a, Style::new().with_flex(Some(0)));
    row.add(a.clone());
    let b = TextWidget::new("b");
    set_style(&b, Style::new().with_flex(Some(0)));
    row.add(b.clone());
    outer.add(row);
    root.add(outer);

    render(&renderer, &root, 40, 10);
    assert_eq!(2, rect_of(&renderer, &b).col);

    a.set_text("a longer text");
    render(&renderer, &root, 40, 10);

    assert_eq!(14, rect_of(&renderer, &b).col);
    assert_eq!(13, rect_of(&renderer, &a).columns);
}

#[test]
fn testPositionsFollowAChangeInAColumnOfARow() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    let row = ContainerWidget::new();
    set_style(&row, Style::new().with_direction(Direction::Horizontal));
    let column = ContainerWidget::new();
    let first = TextWidget::new("first");
    column.add(first.clone());
    let second = TextWidget::new("second");
    column.add(second.clone());
    row.add(column);
    root.add(row);

    render(&renderer, &root, 40, 10);
    assert_eq!(1, rect_of(&renderer, &second).row);

    first.set_text("first\nnow on two rows");
    render(&renderer, &root, 40, 10);

    assert_eq!(2, rect_of(&renderer, &second).row);
}

#[test]
fn testAlignedPositionsAreShiftedOnEveryFrame() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, Style::new().with_align(Align::Right));
    let prefix = TextWidget::new("tick 0");
    let leaf = TextWidget::new("abc");
    root.add(prefix.clone());
    root.add(leaf.clone());

    render(&renderer, &root, 20, 5);
    assert_eq!(14, rect_of(&renderer, &leaf).col);

    prefix.set_text("tick 1");
    render(&renderer, &root, 20, 5);

    assert_eq!(14, rect_of(&renderer, &leaf).col);
}

#[test]
fn testAlignedPositionsFollowCachedChildrenThatStartUnshifted() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, Style::new().with_align(Align::Right));
    let prefix = TextWidget::new("x".repeat(20));
    let inner = ContainerWidget::new();
    let leaf = TextWidget::new("ab");
    inner.add(leaf.clone());
    root.add(prefix.clone());
    root.add(inner.clone());

    // The prefix fills the width, so nothing is shifted on the first frame.
    render(&renderer, &root, 20, 5);
    assert_eq!(0, rect_of(&renderer, &inner).col);
    assert_eq!(0, rect_of(&renderer, &leaf).col);

    // Shrinking it introduces an offset while the inner container stays cached.
    prefix.set_text("x");
    render(&renderer, &root, 20, 5);

    assert_eq!(18, rect_of(&renderer, &inner).col);
    assert_eq!(18, rect_of(&renderer, &leaf).col);
}

#[test]
fn testAlignmentAccountsForTextAroundImageSequences() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(&root, Style::new().with_align(Align::Right));
    root.add(FixedWidget::new(&["a\x1b_Gdata\x1b\\b"]));

    let lines = render(&renderer, &root, 10, 5);

    assert_eq!(10, AnsiUtils::visible_width(&lines[0]));
}

/// PHP's widget returns an array with a hole in its keys, `[0 => 'a', 2 =>
/// 'c']`. The lines of a Rust widget are always a list.
#[test]
fn testWidgetLinesDoNotNeedToBeAList() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.add(FixedWidget::new(&["a", "c"]));

    let lines = renderer.render_frame(&widget_ref(&root), 10, 5).unwrap();

    assert_eq!(vec![b"a".to_vec(), b"c".to_vec()], lines.to_array());
    assert_eq!(b"c", lines.get_line(1).unwrap());
}

// ---------------------------------------------------------------
// Width contract validation
// ---------------------------------------------------------------

#[test]
fn testOverwideWidgetThrowsRenderExceptionWithWidgetContext() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.add(OverwideWidget::new(50));

    match renderer.render_frame(&widget_ref(&root), 20, 10) {
        Ok(_) => panic!("Expected RenderException"),
        Err(Exception::Render(e)) => {
            assert_contains("OverwideWidget", e.message());
            assert_eq!(50, e.get_line_width());
            assert_eq!(20, e.get_terminal_width());
        }
        Err(e) => panic!(
            "Expected RenderException, got {}: {}",
            e.class(),
            e.message()
        ),
    }
}

// [childCount, gap, columns, expectedWidth]
#[rstest]
#[case::no_gap_20_children_in_8_cols(20, 0, 8, 8)]
#[case::gap_1_10_children_in_7_cols(10, 1, 7, 7)]
#[case::gap_2_10_children_in_10_cols(10, 2, 10, 10)]
fn testHorizontalLayoutCapsChildrenToAvailableColumns(
    #[case] child_count: i64,
    #[case] gap: i64,
    #[case] columns: i64,
    #[case] expected_width: usize,
) {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    set_style(
        &root,
        Style::new()
            .with_direction(Direction::Horizontal)
            .with_gap(gap),
    );

    for i in 0..child_count {
        root.add(TextWidget::new(i.to_string()));
    }

    let result = render(&renderer, &root, columns, 10);
    assert_eq!(expected_width, AnsiUtils::visible_width(&result[0]));
}

#[test]
fn testBorderedChildrenNarrowerThanTheirBorderStayWithinTheirColumns() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    let row = ContainerWidget::new();
    set_style(&row, Style::new().with_direction(Direction::Horizontal));

    // 20 children in 40 columns leaves 2 columns each, which a left and a
    // right border alone would already exceed
    for _ in 0..20 {
        let cell = ContainerWidget::new();
        set_style(&cell, Style::new().with_border(border_all(1, "none")));
        cell.add(TextWidget::new("x"));
        row.add(cell);
    }
    root.add(row);

    let result = render(&renderer, &root, 40, 6);

    for line in &result {
        assert!(AnsiUtils::visible_width(line) <= 40);
    }
}

fn contains_buffer(buffer: &SharedLineBuffer, expected: &SharedLineBuffer) -> bool {
    same_buffer(buffer, expected)
        || buffer.as_concatenated().is_some_and(|buffer| {
            buffer
                .get_buffers()
                .iter()
                .any(|child| contains_buffer(child, expected))
        })
}

#[test]
fn testStyleChangedDuringBeforeRenderIsApplied() {
    let mut style_sheet = StyleSheet::default();
    style_sheet.add_rule(
        ".highlighted",
        Style::new().with_text_align(TextAlign::Right),
    );

    let root = ContainerWidget::new();
    let widget = RestylingWidget::new();
    root.add(widget.clone());

    let lines = render(&Renderer::with(Some(&style_sheet), None), &root, 10, 3);

    assert_eq!(b"        hi", &lines[0][..]);
    assert!(widget.before_render_ran.get());
}

// ---------------------------------------------------------------
// postRender hook
// ---------------------------------------------------------------

#[test]
fn testPostRenderReceivesTheFinishedBoxAndItsResultIsRendered() {
    let renderer = Renderer::new();
    let widget = PostRenderWidget::new();
    set_style(&widget, Style::new().with_border(border_all(1, "none")));
    let root = ContainerWidget::new();
    root.add(widget.clone());

    let frame = render(&renderer, &root, 10, 5).join(&b'\n');

    // The hook saw the box with its border already drawn, not the raw content
    let seen_lines = widget.seen_lines.borrow();
    assert_eq!(3, seen_lines.len());
    assert_contains("ab", &seen_lines[1]);
    assert_not_contains("ab", &seen_lines[0]);

    // What the hook returned is what the frame carries
    assert_contains("AB", &frame);
    assert_not_contains("ab", &frame);
}

#[test]
fn testPostRenderResultIsCachedUntilTheWidgetIsInvalidated() {
    let renderer = Renderer::new();
    let widget = PostRenderWidget::new();
    let root = ContainerWidget::new();
    root.add(widget.clone());

    render(&renderer, &root, 10, 5);
    render(&renderer, &root, 10, 5);
    assert_eq!(1, widget.calls.get());

    widget.base().invalidate();
    render(&renderer, &root, 10, 5);
    assert_eq!(2, widget.calls.get());
}

#[test]
fn testPostRenderLinesKeepTheWidthContract() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.add(OverwidePostRenderWidget::new());

    assert!(matches!(
        renderer.render_frame(&widget_ref(&root), 10, 5),
        Err(Exception::Render(_))
    ));
}

/// The anonymous widgets that return fixed lines.
struct FixedWidget {
    base: AbstractWidget,
    lines: Lines,
}

impl FixedWidget {
    fn new(lines: &[&str]) -> Rc<Self> {
        AbstractWidget::share(Self {
            base: AbstractWidget::new(&[]),
            lines: lines.iter().map(|line| line.as_bytes().to_vec()).collect(),
        })
    }
}

impl Widget for FixedWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        Ok(self.lines.clone())
    }
}

/// `newPostRenderWidget()`: its hook writes the finished lines in capitals.
struct PostRenderWidget {
    base: AbstractWidget,
    seen_lines: RefCell<Lines>,
    calls: Cell<i64>,
}

impl PostRenderWidget {
    fn new() -> Rc<Self> {
        AbstractWidget::share(Self {
            base: AbstractWidget::new(&[]),
            seen_lines: RefCell::default(),
            calls: Cell::new(0),
        })
    }
}

impl Widget for PostRenderWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        Ok(vec![b"ab".to_vec()])
    }

    fn post_render(
        &self,
        lines: &dyn LineBufferInterface,
        _context: &RenderContext,
    ) -> Result<Option<Lines>> {
        self.calls.set(self.calls.get() + 1);
        self.seen_lines.replace(lines.to_array());

        Ok(Some(lines.iter().map(<[u8]>::to_ascii_uppercase).collect()))
    }
}

struct OverwidePostRenderWidget {
    base: AbstractWidget,
}

impl OverwidePostRenderWidget {
    fn new() -> Rc<Self> {
        AbstractWidget::share(Self {
            base: AbstractWidget::new(&[]),
        })
    }
}

impl Widget for OverwidePostRenderWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        Ok(vec![b"ab".to_vec()])
    }

    fn post_render(
        &self,
        _lines: &dyn LineBufferInterface,
        _context: &RenderContext,
    ) -> Result<Option<Lines>> {
        Ok(Some(vec![vec![b'x'; 100]]))
    }
}

/// Adds a style class from `beforeRender()`, which the renderer must observe
/// even though the container already resolved this widget's style when
/// filtering out hidden children.
struct RestylingWidget {
    base: AbstractWidget,
    before_render_ran: Cell<bool>,
}

impl RestylingWidget {
    const CLASS: &'static str = "Symfony\\Component\\Tui\\Tests\\Render\\RestylingWidget";

    fn new() -> Rc<Self> {
        AbstractWidget::share(Self {
            base: AbstractWidget::new(&[Self::CLASS]),
            before_render_ran: Cell::new(false),
        })
    }
}

impl Widget for RestylingWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn before_render(&self) {
        self.before_render_ran.set(true);
        self.base.add_style_class("highlighted");
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        Ok(vec![b"hi".to_vec()])
    }
}

/// Test widget that intentionally produces a line wider than the context allows.
struct OverwideWidget {
    base: AbstractWidget,
    output_width: usize,
}

impl OverwideWidget {
    const CLASS: &'static str = "Symfony\\Component\\Tui\\Tests\\Render\\OverwideWidget";

    fn new(output_width: usize) -> Rc<Self> {
        AbstractWidget::share(Self {
            base: AbstractWidget::new(&[Self::CLASS]),
            output_width,
        })
    }
}

impl Widget for OverwideWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        Ok(vec![vec![b'X'; self.output_width]])
    }
}

struct CountingLeafWidget {
    base: AbstractWidget,
    render_count: Cell<i64>,
}

impl CountingLeafWidget {
    const CLASS: &'static str = "Symfony\\Component\\Tui\\Tests\\Render\\CountingLeafWidget";

    fn new() -> Rc<Self> {
        AbstractWidget::share(Self {
            base: AbstractWidget::new(&[Self::CLASS]),
            render_count: Cell::new(0),
        })
    }
}

impl Widget for CountingLeafWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        self.render_count.set(self.render_count.get() + 1);

        Ok(vec![b"leaf".to_vec()])
    }
}

struct CountingParentWidget {
    base: AbstractWidget,
    render_count: Cell<i64>,
    children: RefCell<Vec<WidgetRef>>,
}

impl CountingParentWidget {
    const CLASS: &'static str = "Symfony\\Component\\Tui\\Tests\\Render\\CountingParentWidget";

    fn new() -> Rc<Self> {
        AbstractWidget::share(Self {
            base: AbstractWidget::new(&[Self::CLASS]),
            render_count: Cell::new(0),
            children: RefCell::new(Vec::new()),
        })
    }

    fn add(&self, child: WidgetRef) {
        child.base().set_parent(self.base.this().as_ref());
        self.children.borrow_mut().push(child);
        self.base.invalidate();
    }
}

impl ParentInterface for CountingParentWidget {
    fn all(&self) -> Vec<WidgetRef> {
        self.children.borrow().clone()
    }
}

impl Widget for CountingParentWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        self.render_count.set(self.render_count.get() + 1);

        Ok(vec![b"parent".to_vec()])
    }

    fn as_parent(&self) -> Option<&dyn ParentInterface> {
        Some(self)
    }
}

#[rstest]
#[case::padding(Style::new().with_padding(Padding::new(0, 10, 0, 10)))]
#[case::left_padding(Style::new().with_padding(Padding::new(0, 0, 0, 10)))]
#[case::right_padding(Style::new().with_padding(Padding::new(0, 10, 0, 0)))]
#[case::border(Style::new().with_border(Border::all(1, None, None).unwrap()))]
#[case::left_border(Style::new().with_border(Border::new(0, 0, 0, 3, None, None).unwrap()))]
#[case::border_and_padding(
    Style::new()
        .with_padding(Padding::new(1, 3, 1, 2))
        .with_border(Border::new(1, 2, 1, 2, None, None).unwrap())
)]
fn testWidgetPositionTrackingInABoxNarrowerThanItsChrome(#[case] style: Style) {
    for columns in 1..=12 {
        let root = ContainerWidget::new();
        let boxed = ContainerWidget::new();
        set_style(&boxed, style.clone());
        root.add(boxed.clone());
        let text = TextWidget::new("x");
        boxed.add(text.clone());

        let renderer = Renderer::new();
        let lines = render(&renderer, &root, columns, 10);
        let rect = rect_of(&renderer, &text);

        assert_eq!(
            "x",
            text_at(&lines, rect, 1),
            "On {columns} columns, the text is not drawn at row {}, column {}.",
            rect.row,
            rect.col
        );
    }
}

/// `mb_substr(AnsiUtils::stripAnsiCodes($lines[$rect->row]), $rect->col, $length)`.
fn text_at(lines: &Lines, rect: php2rs_rustfony_tui::render::WidgetRect, length: usize) -> String {
    show(visible(&lines[usize::try_from(rect.row).unwrap()]))
        .chars()
        .skip(usize::try_from(rect.col).unwrap())
        .take(length)
        .collect()
}

fn bordered_text() -> Rc<TextWidget> {
    let text = TextWidget::new("Hello");
    set_style(
        &text,
        Style::new().with_border_array(&[1], None, None).unwrap(),
    );
    text
}

/// The tree of testBorderFollowsTheColorsOfAnAncestor: the root and the
/// red box.
fn red_box() -> (Rc<ContainerWidget>, Rc<ContainerWidget>) {
    let row = ContainerWidget::new();
    set_style(&row, Style::new().with_direction(Direction::Horizontal));
    row.add(bordered_text());
    let boxed = ContainerWidget::new();
    set_style(&boxed, Style::new().with_color("red").unwrap());
    boxed.add(row);
    let root = ContainerWidget::new();
    root.add(boxed.clone());

    (root, boxed)
}

#[rstest]
#[case::color(|boxed: &Rc<ContainerWidget>| set_style(boxed, Style::new().with_color("green").unwrap()))]
#[case::background(|boxed: &Rc<ContainerWidget>| {
    let style = Style::new().with_color("red").unwrap();
    set_style(boxed, style.with_background("blue").unwrap());
})]
#[case::class(|boxed: &Rc<ContainerWidget>| {
    boxed.base().add_style_class("alert");
})]
fn testBorderFollowsTheColorsOfAnAncestor(#[case] change: fn(&Rc<ContainerWidget>)) {
    let style_sheet =
        StyleSheet::new([(".alert", Style::new().with_background("yellow").unwrap())]);

    let (root, boxed) = red_box();
    let renderer = Renderer::with(Some(&style_sheet), None);
    let before = render(&renderer, &root, 20, 5);
    change(&boxed);
    let after = render(&renderer, &root, 20, 5);

    let (expected, boxed) = red_box();
    change(&boxed);
    assert_ne!(before, after);
    assert_eq!(
        render(&Renderer::with(Some(&style_sheet), None), &expected, 20, 5),
        after
    );
}

#[test]
fn testBorderFollowsColorsThatAreEqualAsNumbers() {
    let boxed = ContainerWidget::new();
    set_style(&boxed, Style::new().with_background("#000000").unwrap());
    boxed.add(bordered_text());
    let root = ContainerWidget::new();
    root.add(boxed.clone());
    let renderer = Renderer::new();
    render(&renderer, &root, 20, 5);

    set_style(&boxed, Style::new().with_background("#00e676").unwrap());

    assert_contains("48;2;0;230;118", &render(&renderer, &root, 20, 5)[0]);
}

#[test]
fn testBorderFollowsTheColorsOfANewParent() {
    let boxed = ContainerWidget::new();
    boxed.add(bordered_text());
    let red = ContainerWidget::new();
    set_style(&red, Style::new().with_color("red").unwrap());
    let green = ContainerWidget::new();
    set_style(&green, Style::new().with_color("green").unwrap());
    let root = ContainerWidget::new();
    root.add(red.clone()).add(green.clone());
    let renderer = Renderer::new();

    red.add(boxed.clone());
    let before = render(&renderer, &root, 20, 5);
    red.remove(&widget_ref(&boxed));
    green.add(boxed);
    let after = render(&renderer, &root, 20, 5);

    assert_eq!(3, after.len());
    assert_ne!(before, after);
    assert_contains("\x1b[32m", &after[1]);
    assert_not_contains("\x1b[31m", after.concat());
}

#[rstest]
#[case::left(Style::new().with_text_align(TextAlign::Left))]
#[case::center(Style::new().with_text_align(TextAlign::Center))]
#[case::right(Style::new().with_text_align(TextAlign::Right))]
#[case::center_in_a_box(
    Style::new()
        .with_padding(Padding::new(1, 2, 0, 1))
        .with_border(Border::all(1, None, None).unwrap())
        .with_text_align(TextAlign::Center)
)]
#[case::with_align(Style::new().with_align(Align::Center).with_text_align(TextAlign::Center))]
#[case::horizontal(
    Style::new()
        .with_direction(Direction::Horizontal)
        .with_text_align(TextAlign::Right)
)]
fn testWidgetPositionTrackingInATextAlignedContainer(#[case] style: Style) {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    let boxed = ContainerWidget::new();
    set_style(&boxed, style);
    root.add(boxed.clone());
    let text = TextWidget::new("a");
    let nested = ContainerWidget::new();
    boxed.add(text.clone()).add(nested.clone());
    let nested_text = TextWidget::new("xyz");
    nested.add(nested_text.clone());

    // The nested container is cached after the first frame
    for content in ["a", "b", "abcdef"] {
        text.set_text(content);
        let lines = render(&renderer, &root, 16, 10);

        let rect = rect_of(&renderer, &text);
        assert_eq!(content, text_at(&lines, rect, content.len()));
        let rect = rect_of(&renderer, &nested_text);
        assert_eq!("xyz", text_at(&lines, rect, 3));
        assert_eq!(rect.col, rect_of(&renderer, &nested).col);
    }
}
