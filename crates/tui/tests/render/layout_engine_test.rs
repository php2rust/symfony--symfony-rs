//! Upstream: symfony/tui Tests/Render/LayoutEngineTest.php

use std::rc::Rc;

use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::render::Renderer;
use php2rs_rustfony_tui::style::{Border, Direction, Padding, Style};
use php2rs_rustfony_tui::widget::{ContainerWidget, TextWidget, Widget, WidgetRef};

use crate::support::assert_contains;

fn root_ref(root: &Rc<ContainerWidget>) -> WidgetRef {
    root.clone()
}

fn styled(text: &str, style: Style) -> WidgetRef {
    let widget = TextWidget::new(text);
    widget.base().set_style(Some(Rc::new(style)));
    widget
}

/// `mb_substr($text, $start, 1)`.
fn char_at(line: &[u8], at: usize) -> String {
    String::from_utf8_lossy(line)
        .chars()
        .skip(at)
        .take(1)
        .collect()
}

#[test]
fn testLayoutVerticalSingleChild() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.add(TextWidget::new("Hello"));

    let result = renderer
        .render_frame(&root_ref(&root), 80, 24)
        .unwrap()
        .to_array();

    assert_eq!(1, result.len());
    assert_contains("Hello", &result[0]);
}

#[test]
fn testLayoutVerticalMultipleChildren() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.add(TextWidget::new("First"));
    root.add(TextWidget::new("Second"));

    let result = renderer
        .render_frame(&root_ref(&root), 80, 24)
        .unwrap()
        .to_array();

    assert_eq!(2, result.len());
    assert_contains("First", &result[0]);
    assert_contains("Second", &result[1]);
}

#[test]
fn testLayoutVerticalWithGap() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.base()
        .set_style(Some(Rc::new(Style::new().with_gap(2))));
    root.add(TextWidget::new("First"));
    root.add(TextWidget::new("Second"));

    let result = renderer
        .render_frame(&root_ref(&root), 80, 24)
        .unwrap()
        .to_array();

    assert_eq!(4, result.len());
    assert_contains("First", &result[0]);
    assert_eq!(" ".repeat(80).as_bytes(), result[1].as_slice());
    assert_eq!(" ".repeat(80).as_bytes(), result[2].as_slice());
    assert_contains("Second", &result[3]);
}

#[test]
fn testLayoutHorizontalMultipleChildren() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.base().set_style(Some(Rc::new(
        Style::new().with_direction(Direction::Horizontal),
    )));
    root.add(TextWidget::new("Left"));
    root.add(TextWidget::new("Right"));

    let result = renderer
        .render_frame(&root_ref(&root), 80, 24)
        .unwrap()
        .to_array();

    assert_eq!(1, result.len());
    assert_contains("Left", &result[0]);
    assert_contains("Right", &result[0]);
}

#[test]
fn testLayoutHorizontalWithGap() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.base().set_style(Some(Rc::new(
        Style::new()
            .with_direction(Direction::Horizontal)
            .with_gap(4),
    )));
    root.add(TextWidget::new("A"));
    root.add(TextWidget::new("B"));

    let result = renderer
        .render_frame(&root_ref(&root), 80, 24)
        .unwrap()
        .to_array();

    assert_eq!(1, result.len());
    // Gap of 4 spaces between the two columns
    // (assertMatchesRegularExpression('/A\s{4,}B/'))
    let line = &result[0];
    let matches = line.iter().enumerate().any(|(at, &byte)| {
        if byte != b'A' {
            return false;
        }
        let spaces = line[at + 1..]
            .iter()
            .take_while(|b| b.is_ascii_whitespace())
            .count();
        spaces >= 4 && line.get(at + 1 + spaces) == Some(&b'B')
    });
    assert!(matches, "{:?}", String::from_utf8_lossy(line));
}

#[test]
fn testLayoutVerticalFillDistributesRemainderRows() {
    let renderer = Renderer::new();

    // 1 non-fill child of 1 row + 3 fill children, total 10 rows
    // remaining = 10 - 1 = 9, base = intdiv(9, 3) = 3, extra = 9 % 3 = 0
    // All fill children get 3 rows => 1 + 3*3 = 10 rows total
    let root = ContainerWidget::new();
    root.add(TextWidget::new("Header"));
    let fill1 = ContainerWidget::new();
    fill1.expand_vertically(true);
    fill1.add(TextWidget::new("A"));
    let fill2 = ContainerWidget::new();
    fill2.expand_vertically(true);
    fill2.add(TextWidget::new("B"));
    let fill3 = ContainerWidget::new();
    fill3.expand_vertically(true);
    fill3.add(TextWidget::new("C"));
    root.add(fill1);
    root.add(fill2);
    root.add(fill3);

    // With 10 rows: 1 for header, 9 remaining for 3 fill children (no remainder)
    let result = renderer
        .render_frame(&root_ref(&root), 20, 10)
        .unwrap()
        .to_array();
    assert_eq!(10, result.len());

    // With 11 rows: 1 for header, 10 remaining for 3 fill children
    // base=3, extra=1 => first fill gets 4, others get 3 => 1+4+3+3 = 11
    let result = renderer
        .render_frame(&root_ref(&root), 20, 11)
        .unwrap()
        .to_array();
    assert_eq!(
        11,
        result.len(),
        "Remainder rows should be distributed to fill children, not lost"
    );

    // With 12 rows: 1 for header, 11 remaining for 3 fill children
    // base=3, extra=2 => first two fills get 4, last gets 3 => 1+4+4+3 = 12
    let result = renderer
        .render_frame(&root_ref(&root), 20, 12)
        .unwrap()
        .to_array();
    assert_eq!(
        12,
        result.len(),
        "All remainder rows should be distributed across fill children"
    );
}

#[test]
fn testHorizontalFlexProportionalDistribution() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.base().set_style(Some(Rc::new(
        Style::new().with_direction(Direction::Horizontal),
    )));

    // 1:2:1 ratio across 80 columns → 20, 40, 20
    let left = styled("L", Style::new().with_flex(Some(1)));
    let center = styled("C", Style::new().with_flex(Some(2)));
    let right = styled("R", Style::new().with_flex(Some(1)));

    root.add(left);
    root.add(center);
    root.add(right);

    let result = renderer
        .render_frame(&root_ref(&root), 80, 24)
        .unwrap()
        .to_array();

    assert_eq!(1, result.len());
    // L starts at position 0, C at position 20, R at position 60
    let line = &result[0];
    assert_eq!(b'L', line[0]);
    assert_eq!(b'C', line[20]);
    assert_eq!(b'R', line[60]);
}

#[test]
fn testHorizontalFlexZeroUsesIntrinsicWidth() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.base().set_style(Some(Rc::new(
        Style::new().with_direction(Direction::Horizontal),
    )));

    // Fixed-width sidebar + flexible content
    let sidebar = styled("Menu", Style::new().with_flex(Some(0)));
    let content = styled("Content", Style::new().with_flex(Some(1)));

    root.add(sidebar);
    root.add(content);

    let result = renderer
        .render_frame(&root_ref(&root), 80, 24)
        .unwrap()
        .to_array();

    assert_eq!(1, result.len());
    // "Menu" is 4 chars; sidebar gets intrinsic width (4)
    // Content gets 80 - 4 = 76
    let line = &result[0];
    assert_eq!(b'M', line[0]);
    assert_eq!(b'C', line[4]);
}

#[test]
fn testHorizontalFlexZeroWithMaxColumns() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.base().set_style(Some(Rc::new(
        Style::new().with_direction(Direction::Horizontal),
    )));

    // Text wider than maxColumns: intrinsic width should be capped by maxColumns
    let sidebar = styled(
        "ABCDEFGHIJKLMNO",
        Style::new().with_flex(Some(0)).with_max_columns(Some(10)),
    );
    let content = styled("Main", Style::new().with_flex(Some(1)));

    root.add(sidebar);
    root.add(content);

    let result = renderer
        .render_frame(&root_ref(&root), 80, 24)
        .unwrap()
        .to_array();

    // Text wraps within the 10-column constraint; content starts at column 10
    assert_eq!(b'M', result[0][10]);
}

#[test]
fn testHorizontalFlexMixedWithNullTreatsNullAsFlex1() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.base().set_style(Some(Rc::new(
        Style::new().with_direction(Direction::Horizontal),
    )));

    // One child with explicit flex, one without (null)
    let left = styled("L", Style::new().with_flex(Some(1)));
    let right = TextWidget::new("R");
    // No flex set on right; should be treated as flex: 1

    root.add(left);
    root.add(right);

    let result = renderer
        .render_frame(&root_ref(&root), 80, 24)
        .unwrap()
        .to_array();

    assert_eq!(1, result.len());
    // Both get equal space: 40 each
    let line = &result[0];
    assert_eq!(b'L', line[0]);
    assert_eq!(b'R', line[40]);
}

#[test]
fn testHorizontalNoFlexSetEqualDistribution() {
    // Backward compatibility: no flex set anywhere → equal split
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.base().set_style(Some(Rc::new(
        Style::new().with_direction(Direction::Horizontal),
    )));

    root.add(TextWidget::new("A"));
    root.add(TextWidget::new("B"));
    root.add(TextWidget::new("C"));

    let result = renderer
        .render_frame(&root_ref(&root), 90, 24)
        .unwrap()
        .to_array();

    assert_eq!(1, result.len());
    // 90 / 3 = 30 each
    let line = &result[0];
    assert_eq!(b'A', line[0]);
    assert_eq!(b'B', line[30]);
    assert_eq!(b'C', line[60]);
}

#[test]
fn testHorizontalFlexWithGap() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.base().set_style(Some(Rc::new(
        Style::new()
            .with_direction(Direction::Horizontal)
            .with_gap(2),
    )));

    let left = styled("L", Style::new().with_flex(Some(1)));
    let right = styled("R", Style::new().with_flex(Some(1)));

    root.add(left);
    root.add(right);

    let result = renderer
        .render_frame(&root_ref(&root), 82, 24)
        .unwrap()
        .to_array();

    assert_eq!(1, result.len());
    // Available = 82 - 2 gap = 80, each gets 40
    // Right starts at 40 + 2 gap = 42
    let line = &result[0];
    assert_eq!(b'L', line[0]);
    assert_eq!(b'R', line[42]);
}

#[test]
fn testHorizontalFlexZeroWithPadding() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.base().set_style(Some(Rc::new(
        Style::new().with_direction(Direction::Horizontal),
    )));

    // flex:0 with padding: intrinsic width = padding-left + content + padding-right
    let sidebar = styled(
        "Hi",
        Style::new()
            .with_flex(Some(0))
            .with_padding(Padding::new(0, 2, 0, 2)),
    );
    let content = styled("Main", Style::new().with_flex(Some(1)));

    root.add(sidebar);
    root.add(content);

    let result = renderer
        .render_frame(&root_ref(&root), 80, 24)
        .unwrap()
        .to_array();

    assert_eq!(1, result.len());
    // "Hi" = 2 chars + 2 pad left + 2 pad right = 6 cols
    assert_eq!(b'M', result[0][6]);
}

#[test]
fn testHorizontalFlexZeroWithBorder() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.base().set_style(Some(Rc::new(
        Style::new().with_direction(Direction::Horizontal),
    )));

    // flex:0 with border: intrinsic width = border-left + content + border-right
    let sidebar = styled(
        "Hi",
        Style::new()
            .with_flex(Some(0))
            .with_border(Border::from_array(&[1], None, None).unwrap()),
    );
    let content = styled("Main", Style::new().with_flex(Some(1)));

    root.add(sidebar);
    root.add(content);

    let result = renderer
        .render_frame(&root_ref(&root), 80, 24)
        .unwrap()
        .to_array();

    // "Hi" = 2 chars + 1 border left + 1 border right = 4 cols
    // Border chars are multibyte; use mb_substr for character-level position
    let stripped = AnsiUtils::strip_ansi_codes(&result[0]);
    assert_eq!("M", char_at(&stripped, 4));
}

#[test]
fn testHorizontalFlexZeroWithBorderAndPadding() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.base().set_style(Some(Rc::new(
        Style::new().with_direction(Direction::Horizontal),
    )));

    // flex:0 with border + padding
    let sidebar = styled(
        "Hi",
        Style::new()
            .with_flex(Some(0))
            .with_border(Border::from_array(&[1], None, None).unwrap())
            .with_padding(Padding::new(0, 1, 0, 1)),
    );
    let content = styled("Main", Style::new().with_flex(Some(1)));

    root.add(sidebar);
    root.add(content);

    let result = renderer
        .render_frame(&root_ref(&root), 80, 24)
        .unwrap()
        .to_array();

    // "Hi" = 2 + 1 border-left + 1 pad-left + 1 pad-right + 1 border-right = 6
    let stripped = AnsiUtils::strip_ansi_codes(&result[0]);
    assert_eq!("M", char_at(&stripped, 6));
}

#[test]
fn testHorizontalFlexZeroAndProportionalWithGap() {
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.base().set_style(Some(Rc::new(
        Style::new()
            .with_direction(Direction::Horizontal)
            .with_gap(2),
    )));

    let sidebar = styled("AB", Style::new().with_flex(Some(0)));
    let main = styled("M", Style::new().with_flex(Some(1)));
    let aside = styled("X", Style::new().with_flex(Some(1)));

    root.add(sidebar);
    root.add(main);
    root.add(aside);

    let result = renderer
        .render_frame(&root_ref(&root), 80, 24)
        .unwrap()
        .to_array();

    assert_eq!(1, result.len());
    // Gap total = 2 * 2 = 4, available = 80 - 4 = 76
    // Sidebar intrinsic = 2, remaining = 76 - 2 = 74, each flex gets 37
    // Sidebar: 0..1, gap: 2..3, Main: 4..40, gap: 41..42, Aside: 43..79
    let line = &result[0];
    assert_eq!(b'A', line[0]);
    assert_eq!(b'M', line[4]);
    assert_eq!(b'X', line[43]);
}

#[test]
fn testIntrinsicChildrenAreClampedToTheAvailableColumns() {
    // Each flex: 0 child is measured on its own against the full width, so
    // their natural widths can add up to more columns than the row has.
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.base().set_style(Some(Rc::new(
        Style::new().with_direction(Direction::Horizontal),
    )));

    for text in ["abcdefgh", "ijklmnop"] {
        root.add(styled(text, Style::new().with_flex(Some(0))));
    }

    let result = renderer
        .render_frame(&root_ref(&root), 10, 1)
        .unwrap()
        .to_array();

    assert_eq!(10, AnsiUtils::visible_width(&result[0]));
    for line in &result {
        assert!(AnsiUtils::visible_width(line) <= 10);
    }
}

#[test]
fn testClampedIntrinsicChildrenStillFillTheRow() {
    // Scaling the natural widths down leaves a remainder, and dropping it
    // would cost a child a column the row has room for.
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.base().set_style(Some(Rc::new(
        Style::new().with_direction(Direction::Horizontal),
    )));

    for text in ["aaaa", "bbbbbb", "cc"] {
        root.add(styled(text, Style::new().with_flex(Some(0))));
    }

    let result = renderer
        .render_frame(&root_ref(&root), 10, 1)
        .unwrap()
        .to_array();

    assert_eq!(
        b"aaabbbbbcc".as_slice(),
        AnsiUtils::strip_ansi_codes(&result[0]).as_slice()
    );
}

#[test]
fn testFlexChildrenLeaveAColumnForEachRemainingSibling() {
    // A heavier weight must not spend the columns its later siblings need:
    // they are floored to one column each, which overflowed the row.
    let renderer = Renderer::new();
    let root = ContainerWidget::new();
    root.base().set_style(Some(Rc::new(
        Style::new().with_direction(Direction::Horizontal),
    )));

    for flex in [None, Some(3), Some(1), None, None] {
        root.add(styled("Hello", Style::new().with_flex(flex)));
    }

    let result = renderer
        .render_frame(&root_ref(&root), 5, 1)
        .unwrap()
        .to_array();

    assert_eq!(5, AnsiUtils::visible_width(&result[0]));
    for line in &result {
        assert!(AnsiUtils::visible_width(line) <= 5);
    }
}
