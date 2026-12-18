//! Upstream: symfony/tui Tests/Widget/SelectListTest.php

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rstest::rstest;
use symfony_tui::Tui;
use symfony_tui::ansi::AnsiUtils;
use symfony_tui::event::{CancelEvent, SelectEvent, SelectionChangeEvent};
use symfony_tui::render::RenderContext;
use symfony_tui::terminal::VirtualTerminal;
use symfony_tui::widget::{SelectItem, SelectListWidget, Widget};

use crate::support::{assert_contains, assert_not_contains, show};

fn render(list: &SelectListWidget, columns: i64, rows: i64) -> Vec<Vec<u8>> {
    list.render(&RenderContext::new(columns, rows)).unwrap()
}

fn selected_value(list: &SelectListWidget) -> Vec<u8> {
    list.get_selected_item().unwrap().value
}

fn stripped(lines: &[Vec<u8>]) -> Vec<String> {
    lines
        .iter()
        .map(|line| show(AnsiUtils::strip_ansi_codes(line)))
        .collect()
}

#[test]
fn testRenderShowsItems() {
    let list = create_test_list();
    let lines = render(&list, 80, 24);

    assert_contains("Option 1", &lines[0]);
}

#[test]
fn testRenderShowsSelectedIndicator() {
    let list = create_test_list();
    let lines = render(&list, 80, 24);

    // First item should have arrow indicator
    assert_contains("→", &lines[0]);
}

#[test]
fn testNavigateDown() {
    let list = create_test_list();

    assert_eq!(b"opt1".to_vec(), selected_value(&list));

    // Simulate down arrow
    list.handle_input(b"\x1b[B");

    assert_eq!(b"opt2".to_vec(), selected_value(&list));
}

#[test]
fn testNavigateUp() {
    let list = create_test_list();
    list.set_selected_index(2);

    assert_eq!(b"opt3".to_vec(), selected_value(&list));

    // Simulate up arrow
    list.handle_input(b"\x1b[A");

    assert_eq!(b"opt2".to_vec(), selected_value(&list));
}

#[test]
fn testNavigateWrapsAtBottom() {
    let list = create_test_list();
    list.set_selected_index(2);

    // Simulate down arrow at bottom
    list.handle_input(b"\x1b[B");

    assert_eq!(b"opt1".to_vec(), selected_value(&list));
}

#[test]
fn testNavigateWrapsAtTop() {
    let list = create_test_list();
    list.set_selected_index(0);

    // Simulate up arrow at top
    list.handle_input(b"\x1b[A");

    assert_eq!(b"opt3".to_vec(), selected_value(&list));
}

#[test]
fn testOnSelectCallback() {
    let (list, tui) = create_test_list_with_tui();

    let selected_item: Rc<RefCell<Option<SelectItem>>> = Rc::default();
    let sink = selected_item.clone();
    tui.add_listener(
        move |e: &mut SelectEvent| {
            *sink.borrow_mut() = Some(e.get_item().clone());
        },
        0,
    );

    // Simulate Enter
    list.handle_input(b"\r");

    assert_eq!(
        b"opt1".to_vec(),
        selected_item.borrow().as_ref().unwrap().value
    );
}

#[test]
fn testOnCancelCallback() {
    let (list, tui) = create_test_list_with_tui();

    let cancelled = Rc::new(Cell::new(false));
    let sink = cancelled.clone();
    tui.add_listener(move |_: &mut CancelEvent| sink.set(true), 0);

    // Simulate Escape
    list.handle_input(b"\x1b");

    assert!(cancelled.get());
}

#[test]
fn testFilter() {
    let list = create_test_list();

    list.set_filter(b"opt2");

    let selected = list.get_selected_item().unwrap();
    assert_eq!(b"opt2".to_vec(), selected.value);
}

#[test]
fn testFilterNoMatch() {
    let list = create_test_list();

    list.set_filter(b"nonexistent");

    let lines = render(&list, 80, 24);
    assert_contains("No matching", &lines[0]);
}

#[test]
fn testNormalizesMultilineDescription() {
    let items =
        vec![SelectItem::new("test", "Test").with_description("Line one\nLine two\nLine three")];

    let list = SelectListWidget::with(items, 5, None);
    let lines = render(&list, 100, 24);

    assert_not_contains("\n", &lines[0]);
    assert_contains("Line one Line two Line three", &lines[0]);
}

#[test]
fn testRendersWithinWidth() {
    let list = create_test_list();
    let width = 60;
    let lines = render(&list, width, 24);

    for (i, line) in lines.iter().enumerate() {
        let line_width = AnsiUtils::visible_width(line);
        assert!(
            i64::try_from(line_width).unwrap() <= width,
            "Line {i} exceeds width: {line_width} > {width}"
        );
    }
}

#[test]
fn testOnSelectionChangeCallback() {
    let (list, tui) = create_test_list_with_tui();

    let changed_item: Rc<RefCell<Option<SelectItem>>> = Rc::default();
    let sink = changed_item.clone();
    tui.add_listener(
        move |e: &mut SelectionChangeEvent| {
            *sink.borrow_mut() = Some(e.get_item().clone());
        },
        0,
    );

    // Navigate down
    list.handle_input(b"\x1b[B");

    assert_eq!(
        b"opt2".to_vec(),
        changed_item.borrow().as_ref().unwrap().value
    );
}

#[rstest]
#[case::up_arrow(b"\x1b[A")]
#[case::down_arrow(b"\x1b[B")]
#[case::page_up(b"\x1b[5~")]
#[case::page_down(b"\x1b[6~")]
#[case::confirm(b"\r")]
fn testNavigationOnEmptyFilteredItemsDoesNotCrash(#[case] input: &[u8]) {
    let (list, tui) = create_test_list_with_tui();
    list.set_filter(b"nonexistent");

    let selection_changed = Rc::new(Cell::new(false));
    let sink = selection_changed.clone();
    tui.add_listener(move |_: &mut SelectionChangeEvent| sink.set(true), 0);

    list.handle_input(input);

    assert_eq!(None, list.get_selected_item());
    assert!(!selection_changed.get());
}

#[test]
fn testCancelStillWorksOnEmptyFilteredItems() {
    let (list, tui) = create_test_list_with_tui();
    list.set_filter(b"nonexistent");

    let cancelled = Rc::new(Cell::new(false));
    let sink = cancelled.clone();
    tui.add_listener(move |_: &mut CancelEvent| sink.set(true), 0);

    list.handle_input(b"\x1b");

    assert!(cancelled.get());
}

#[test]
fn testALabelThatFitsIsNotCut() {
    let list = SelectListWidget::with(
        vec![
            SelectItem::new("a", "abcdefgh"),
            SelectItem::new("b", "abcdefgh"),
        ],
        5,
        None,
    );

    assert_eq!(
        vec!["→ abcdefgh", "  abcdefgh"],
        stripped(&render(&list, 10, 24))
    );
    assert_eq!(
        vec!["→ abcde", "  abcde"],
        stripped(&render(&list, 9, 24)),
        "A longer one is cut."
    );
}

fn create_test_list() -> Rc<SelectListWidget> {
    let items = vec![
        SelectItem::new("opt1", "Option 1").with_description("First option"),
        SelectItem::new("opt2", "Option 2").with_description("Second option"),
        SelectItem::new("opt3", "Option 3").with_description("Third option"),
    ];

    SelectListWidget::with(items, 5, None)
}

#[test]
fn testNoMatchLineIsTruncatedToTheWidth() {
    let list = SelectListWidget::new(vec![SelectItem::new("alpha", "alpha")]);
    list.set_filter(b"zzz");

    for columns in [40, 19, 10, 5, 1] {
        let lines = render(&list, columns, 24);

        assert!(
            i64::try_from(AnsiUtils::visible_width(&lines[0])).unwrap() <= columns,
            "The no-match line fits in {columns} columns."
        );
    }
}

#[test]
fn testALabelWithLineBreaksDoesNotBreakTheRows() {
    let list = SelectListWidget::new(vec![
        SelectItem::new("a", "one\r\ntwo"),
        SelectItem::new("b", "three\nfour").with_description("five"),
    ]);

    for columns in [60, 30] {
        let output = render(&list, columns, 24).concat();

        assert!(
            !output.iter().any(|&b| b == b'\r' || b == b'\n'),
            "{}",
            show(&output)
        );
        for word in ["one", "two", "three", "four"] {
            assert_contains(word, &output);
        }
    }
}

#[test]
fn testItemsAreTruncatedToTheWidth() {
    let list = SelectListWidget::new(vec![
        SelectItem::new("a", "alpha").with_description("the first one"),
        SelectItem::new("b", "beta").with_description("the second one"),
    ]);

    for columns in [60, 40, 20, 6, 4, 2, 1] {
        for line in render(&list, columns, 24) {
            assert!(
                i64::try_from(AnsiUtils::visible_width(&line)).unwrap() <= columns,
                "Every row fits in {columns} columns."
            );
        }
    }
}

/// The selected row is prefixed with an arrow: three bytes, two columns.
/// Budgeting in bytes cost that row two columns of description.
#[test]
fn testSelectedRowGetsTheSameWidthBudgetAsTheOthers() {
    let description = "D".repeat(120);
    let list = SelectListWidget::new(vec![
        SelectItem::new("alpha", "alpha").with_description(description.clone()),
        SelectItem::new("beta", "beta").with_description(description),
    ]);

    let lines = render(&list, 60, 24);

    assert_eq!(
        AnsiUtils::visible_width(&lines[1]),
        AnsiUtils::visible_width(&lines[0]),
        "The selected row is truncated to the same width as the others."
    );
}

#[test]
fn testSelectedRowWithoutDescriptionGetsTheSameWidthBudget() {
    let label = "L".repeat(120);
    let list = SelectListWidget::new(vec![
        SelectItem::new("alpha", label.clone()),
        SelectItem::new("beta", label),
    ]);

    let lines = render(&list, 60, 24);

    assert_eq!(
        AnsiUtils::visible_width(&lines[1]),
        AnsiUtils::visible_width(&lines[0])
    );
}

fn create_test_list_with_tui() -> (Rc<SelectListWidget>, Rc<Tui>) {
    let terminal = Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false)));
    let tui = Tui::new(terminal);
    let list = create_test_list();
    tui.add(list.clone());

    (list, tui)
}
