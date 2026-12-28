//! Upstream: symfony/tui Tests/Widget/SelectListTest.php

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use php2rs_rustfony_tui::Tui;
use php2rs_rustfony_tui::ansi::{AnsiCodeTracker, AnsiUtils};
use php2rs_rustfony_tui::event::{
    CancelEvent, MultiSelectEvent, SelectEvent, SelectionChangeEvent, SelectionToggleEvent,
};
use php2rs_rustfony_tui::render::{RenderContext, Renderer};
use php2rs_rustfony_tui::style::{Direction, Style, StyleSheet};
use php2rs_rustfony_tui::terminal::{ScreenBuffer, VirtualTerminal};
use php2rs_rustfony_tui::widget::{
    ContainerWidget, SelectItem, SelectListWidget, TextWidget, Widget, WidgetRef,
};
use rstest::rstest;

use crate::support::{assert_contains, assert_not_contains, position, show};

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

    let list = SelectListWidget::with(items, 5, false, None);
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
        false,
        None,
    );

    assert_eq!(
        vec!["→ abcdefgh", "  abcdefgh"],
        stripped(&render(&list, 10, 24))
    );
    assert_eq!(
        vec!["→ abcde", "  fgh", "  abcde", "  fgh"],
        stripped(&render(&list, 9, 24)),
        "A longer one wraps."
    );
}

fn create_test_list() -> Rc<SelectListWidget> {
    create_list(false)
}

/// `createTestList(multiselect: true)`.
fn create_multiselect_list() -> Rc<SelectListWidget> {
    create_list(true)
}

fn create_list(multiselect: bool) -> Rc<SelectListWidget> {
    let items = vec![
        SelectItem::new("opt1", "Option 1").with_description("First option"),
        SelectItem::new("opt2", "Option 2").with_description("Second option"),
        SelectItem::new("opt3", "Option 3").with_description("Third option"),
    ];

    SelectListWidget::with(items, 5, multiselect, None)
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
/// Budgeting in bytes would cost that row two columns of description.
#[test]
fn testSelectedRowGetsTheSameWidthBudgetAsTheOthers() {
    let description = "D".repeat(120);
    let list = SelectListWidget::new(vec![
        SelectItem::new("alpha", "alpha").with_description(description.clone()),
        SelectItem::new("beta", "beta").with_description(description),
    ]);

    list.set_selected_index(0);
    let selected = render(&list, 60, 24);
    list.set_selected_index(1);
    let unselected = render(&list, 60, 24);

    assert_contains("→ alpha", AnsiUtils::strip_ansi_codes(&selected[0]));
    assert_contains("  alpha", AnsiUtils::strip_ansi_codes(&unselected[0]));
    assert_eq!(
        AnsiUtils::visible_width(&unselected[0]),
        AnsiUtils::visible_width(&selected[0]),
        "The selected first row is budgeted to the same width as the unselected first row of the same item."
    );
}

#[test]
fn testSelectedRowWithoutDescriptionGetsTheSameWidthBudget() {
    let label = "L".repeat(120);
    let list = SelectListWidget::new(vec![
        SelectItem::new("alpha", label.clone()),
        SelectItem::new("beta", label),
    ]);

    list.set_selected_index(0);
    let selected = render(&list, 60, 24);
    list.set_selected_index(1);
    let unselected = render(&list, 60, 24);

    assert!(AnsiUtils::strip_ansi_codes(&selected[0]).starts_with("→ ".as_bytes()));
    assert!(AnsiUtils::strip_ansi_codes(&unselected[0]).starts_with(b"  "));
    assert_eq!(
        AnsiUtils::visible_width(&unselected[0]),
        AnsiUtils::visible_width(&selected[0]),
        "The selected first row is budgeted to the same width as the unselected first row of the same item."
    );
}

fn create_test_list_with_tui() -> (Rc<SelectListWidget>, Rc<Tui>) {
    with_tui(create_test_list())
}

fn with_tui(list: Rc<SelectListWidget>) -> (Rc<SelectListWidget>, Rc<Tui>) {
    let terminal = Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false)));
    let tui = Tui::new(terminal);
    tui.add(list.clone());

    (list, tui)
}

fn option(number: i64, description: &str) -> SelectItem {
    SelectItem::new(format!("opt{number}"), format!("Option {number}"))
        .with_description(description)
}

/// The first option of the test list, once it is checked.
fn first_checked() -> SelectItem {
    option(1, "First option").with_checked(true)
}

#[test]
fn testMultiselectRendersInitialCheckedItems() {
    let list = SelectListWidget::with(
        vec![
            option(1, "First option"),
            option(2, "Second option").with_checked(true),
        ],
        5,
        true,
        None,
    );

    let lines = render(&list, 80, 24);

    assert_contains("[ ] Option 1", &lines[0]);
    assert_contains("[x] Option 2", &lines[1]);
    assert_eq!(
        vec![option(2, "Second option").with_checked(true)],
        list.get_selected_items()
    );
}

#[test]
fn testMultiselectTogglesCurrentItem() {
    let list = create_multiselect_list();

    list.handle_input(b" ");

    assert_eq!(vec![first_checked()], list.get_selected_items());
    assert_contains("[x] Option 1", &render(&list, 80, 24)[0]);

    list.handle_input(b" ");

    assert_eq!(Vec::<SelectItem>::new(), list.get_selected_items());
    assert_contains("[ ] Option 1", &render(&list, 80, 24)[0]);
}

#[test]
fn testSingleSelectIgnoresSpaceToggle() {
    let list = create_test_list();

    list.handle_input(b" ");
    let lines = render(&list, 80, 24);

    assert_eq!(Vec::<SelectItem>::new(), list.get_selected_items());
    assert_not_contains("[ ]", &lines[0]);
    assert_not_contains("[x]", &lines[0]);
}

#[test]
fn testMultiselectPreservesTogglesAcrossFilter() {
    let list = create_multiselect_list();

    list.set_filter(b"opt2");
    list.handle_input(b" ");
    list.set_filter(b"");

    assert_eq!(
        vec![option(2, "Second option").with_checked(true)],
        list.get_selected_items()
    );

    let lines = render(&list, 80, 24);
    assert_contains("[ ] Option 1", &lines[0]);
    assert_contains("[x] Option 2", &lines[1]);
}

#[test]
fn testOnSelectionToggleCallback() {
    let (list, tui) = with_tui(create_multiselect_list());

    let toggle: Rc<RefCell<Option<SelectionToggleEvent>>> = Rc::default();
    let sink = toggle.clone();
    tui.add_listener(
        move |e: &mut SelectionToggleEvent| {
            sink.replace(Some(e.clone()));
        },
        0,
    );

    list.handle_input(b" ");

    let toggle = toggle.borrow();
    let toggle = toggle.as_ref().unwrap();
    assert_eq!(b"opt1", toggle.get_value());
    assert!(toggle.is_checked());
    assert_eq!([first_checked()], toggle.get_selected_items());
    assert_eq!(first_checked(), *toggle.get_item());
}

/// The last `MultiSelectEvent` the application gets.
fn multi_select_events(tui: &Tui) -> Rc<RefCell<Option<MultiSelectEvent>>> {
    let event: Rc<RefCell<Option<MultiSelectEvent>>> = Rc::default();
    let sink = event.clone();
    tui.add_listener(
        move |e: &mut MultiSelectEvent| {
            sink.replace(Some(e.clone()));
        },
        0,
    );
    event
}

#[test]
fn testOnMultiSelectCallback() {
    let (list, tui) = with_tui(create_multiselect_list());
    let event = multi_select_events(&tui);

    list.handle_input(b" ");
    list.handle_input(b"\r");

    let event = event.borrow();
    let event = event.as_ref().unwrap();
    assert!(!event.is_empty());
    assert_eq!(vec![b"opt1"], event.get_values());
    assert_eq!([first_checked()], event.get_items());
}

#[test]
fn testMultiSelectEventDispatchesWhenEmpty() {
    let (list, tui) = with_tui(create_multiselect_list());
    let event = multi_select_events(&tui);

    list.handle_input(b"\r");

    let event = event.borrow();
    let event = event.as_ref().unwrap();
    assert!(event.is_empty());
    assert_eq!(Vec::<&[u8]>::new(), event.get_values());
    assert_eq!(0, event.get_items().len());
}

#[test]
fn testMultiselectRendersWithinWidth() {
    let list = create_multiselect_list();
    let width = 60;

    for (i, line) in render(&list, 60, 24).iter().enumerate() {
        let line_width = AnsiUtils::visible_width(line);
        assert!(
            line_width <= width,
            "Line {i} exceeds width: {line_width} > {width}"
        );
    }
}

fn bold(text: &str) -> Vec<u8> {
    Style::new().with_bold(true).apply(text.as_bytes())
}

#[test]
fn testCompactItemsStayOnOneRowWhenColumnsFit() {
    let list = SelectListWidget::new(vec![
        SelectItem::new("d", "Development").with_description("Local development server"),
        SelectItem::new("p", "Production").with_description("Public production server"),
        SelectItem::new("n", "Normal").with_description("Normal"),
    ]);
    let gray = |text: &str| {
        Style::new()
            .with_color("gray")
            .unwrap()
            .apply(text.as_bytes())
    };

    assert_eq!(
        vec![
            bold("→ Development  Local development server"),
            [
                b"  Production   ".to_vec(),
                gray("Public production server")
            ]
            .concat(),
            [b"  Normal       ".to_vec(), gray("Normal")].concat(),
        ],
        render(&list, 60, 10)
    );
}

#[test]
fn testLongLabelWrapsWithinLabelColumnBesideDescription() {
    let list = SelectListWidget::new(vec![
        SelectItem::new("a", "alpha beta gamma delta epsilon zeta")
            .with_description("Public production server"),
        SelectItem::new("n", "Normal option").with_description("Normal"),
    ]);

    let lines = render(&list, 80, 10);
    let plain = stripped(&lines);

    assert_eq!(
        "→ alpha beta gamma delta epsilon  Public production server",
        plain[0]
    );
    assert_eq!("  zeta", plain[1]);
    assert_eq!("  Normal option                   Normal", plain[2]);
    assert_eq!(
        bold("→ alpha beta gamma delta epsilon  Public production server"),
        lines[0]
    );
    assert_eq!(bold("  zeta"), lines[1]);
}

#[test]
fn testLongDescriptionWrapsUnderDescriptionColumn() {
    let list = SelectListWidget::new(vec![
        SelectItem::new("d", "Development").with_description("Local development server is long"),
        SelectItem::new("p", "Production is long").with_description("Public production server"),
        SelectItem::new("n", "Normal").with_description("Normal"),
    ]);

    let lines = stripped(&render(&list, 48, 10));

    assert_eq!(
        vec![
            "→ Development         Local development server",
            "                      is long",
            "  Production is long  Public production server",
            "  Normal              Normal",
        ],
        lines
    );
    assert_not_contains("(1/", lines.join("\n"));
}

#[test]
fn testLabelOnlyListWrapsAcrossAvailableWidth() {
    let list = SelectListWidget::new(vec![SelectItem::new(
        "v",
        "alpha beta gamma delta epsilon zeta",
    )]);

    assert_eq!(
        vec![bold("→ alpha beta gamma delta"), bold("  epsilon zeta")],
        render(&list, 30, 10)
    );
}

#[test]
fn testMultiselectWrapsWithAlignedContinuationPrefix() {
    let list = SelectListWidget::with(
        vec![
            SelectItem::new("a", "alpha beta gamma delta epsilon zeta")
                .with_description("Public production server")
                .with_checked(true),
            SelectItem::new("n", "Normal option").with_description("Normal"),
        ],
        5,
        true,
        None,
    );

    let lines = render(&list, 80, 10);
    let plain = stripped(&lines);

    assert_eq!(
        "→ [x] alpha beta gamma delta epsilon  Public production server",
        plain[0]
    );
    assert_eq!("      zeta", plain[1]);
    assert_eq!("  [ ] Normal option                   Normal", plain[2]);
    assert_eq!(
        bold("→ [x] alpha beta gamma delta epsilon  Public production server"),
        lines[0]
    );
    assert_eq!(bold("      zeta"), lines[1]);
}

#[test]
fn testWrappedWindowReclaimsTrailingItemsAfterLeadingTrim() {
    let list = SelectListWidget::with(
        vec![
            SelectItem::new("a", "a".repeat(80)),
            SelectItem::new("b", "sel"),
            SelectItem::new("c", "tail"),
        ],
        3,
        false,
        None,
    );
    list.set_selected_index(1);

    let plain = stripped(&render(&list, 30, 5));

    assert!(plain.len() <= 5);
    assert_eq!("→ sel", plain[0]);
    assert!(
        plain[1].contains("tail"),
        "Trailing items must re-enter the window after leading items are trimmed."
    );
    assert_contains("(2/3)", plain.join("\n"));
}

/// Five items whose labels are `Item N` and `rest`.
fn five_items(rest: &str) -> Rc<SelectListWidget> {
    SelectListWidget::new(
        (1..=5)
            .map(|i| SelectItem::new(format!("v{i}"), format!("Item {i} {rest}")))
            .collect(),
    )
}

#[test]
fn testWrappedWindowDropsItemsPastTheSelectedOneWhenRowsRunOut() {
    let list = five_items(&"x".repeat(40));

    let lines = stripped(&render(&list, 30, 4));

    // Three wrapped rows for the selected item plus the scroll indicator.
    assert_eq!(4, lines.len());
    assert_contains("Item 1", &lines[0]);
    assert_contains("(1/5)", &lines[3]);
}

#[test]
fn testWrappedWindowKeepsSelectedItemInsideAvailableRows() {
    let list = five_items(&"word ".repeat(17));
    list.set_selected_index(2);

    let lines = stripped(&render(&list, 30, 4));

    assert!(
        lines.len() <= 4,
        "Wrapped rendering must not emit more rows than the context provides."
    );
    assert!(
        lines.join("\n").contains("→ Item 3"),
        "The selected item must stay visible inside the available rows."
    );
}

#[test]
fn testWrappedWindowClampsSelectedItemTallerThanViewport() {
    let list = SelectListWidget::new(vec![SelectItem::new("a", "word ".repeat(20))]);

    let lines = stripped(&render(&list, 30, 3));

    assert!(
        lines.len() <= 3,
        "A selected item taller than the viewport must be clamped to the available rows."
    );
    assert!(
        lines[0].contains("→ word"),
        "The first row of the clamped selected item stays anchored at the top."
    );
}

fn alpha_and_beta() -> Vec<SelectItem> {
    vec![SelectItem::new("a", "alpha"), SelectItem::new("b", "beta")]
}

#[test]
fn testExactFitDoesNotShowScrollIndicator() {
    let list = SelectListWidget::new(alpha_and_beta());

    let lines = stripped(&render(&list, 20, 2));

    assert_eq!(
        2,
        lines.len(),
        "Both items fit the two available rows exactly; nothing is left to scroll."
    );
    assert_contains("alpha", &lines[0]);
    assert_contains("beta", &lines[1]);
}

#[test]
fn testOneRowViewportShowsOnlyTheSelectedLabel() {
    let list = SelectListWidget::new(alpha_and_beta());

    let lines = stripped(&render(&list, 20, 1));

    assert_eq!(
        1,
        lines.len(),
        "A one-row viewport renders exactly one row."
    );
    assert!(
        lines[0].contains("→ alpha"),
        "The selected label keeps the row; the indicator is suppressed."
    );
}

#[test]
fn testWrappedRowsFitEveryWidth() {
    let list = SelectListWidget::new(vec![
        SelectItem::new("a", "alpha beta gamma ★ étoile verified")
            .with_description("the first one"),
        SelectItem::new("b", "日本語のオプション with CJK and ascii mixed")
            .with_description("the second one"),
    ]);

    for columns in [60, 40, 20, 6, 4, 2, 1] {
        for line in render(&list, columns, 24) {
            assert!(
                i64::try_from(AnsiUtils::visible_width(&line)).unwrap() <= columns,
                "Every wrapped row fits in {columns} columns."
            );
        }
    }
}

#[test]
fn testKeybindingLabelsOmitToggleWithoutMultiselect() {
    let labels = create_test_list().get_keybinding_labels();

    assert!(!labels.contains_key("choice_toggle"));
    assert_eq!("Select", labels["select_confirm"]);
}

#[test]
fn testKeybindingLabelsIncludeToggleWithMultiselect() {
    let labels = create_multiselect_list().get_keybinding_labels();

    assert_eq!("Toggle", labels["choice_toggle"]);
}

#[test]
fn testExplicitKeybindingLabelsWin() {
    let list = create_test_list();
    let explicit: php2rs_rustfony_tui::widget::KeybindingLabels =
        [("select_confirm".to_owned(), "OK".to_owned())].into();
    list.set_keybinding_labels(Some(explicit.clone()));

    assert_eq!(explicit, list.get_keybinding_labels());
}

/// `count` items; `label` gives the label of each.
fn numbered(count: usize, label: impl Fn(usize) -> String) -> Vec<SelectItem> {
    (0..count)
        .map(|i| SelectItem::new(format!("v{i}"), label(i)))
        .collect()
}

fn long_label(i: usize) -> String {
    format!("Item{i} {}", "word ".repeat(20))
}

/// Item 10 takes many rows, the others one.
fn around_a_tall_option() -> Rc<SelectListWidget> {
    SelectListWidget::new(numbered(15, |i| {
        if i == 10 {
            "word ".repeat(40)
        } else {
            format!("Item{i}")
        }
    }))
}

fn visible_text(list: &SelectListWidget) -> String {
    stripped(&render(list, 40, 8)).join("\n")
}

#[test]
fn testPageDownDoesNotSkipUnseenWrappedOptions() {
    let list = SelectListWidget::new(numbered(10, long_label));

    let before = visible_text(&list);
    assert!(before.lines().next().unwrap().contains("→ Item0"));
    assert_contains("Item1", &before);
    assert_not_contains("Item2", &before);

    list.handle_input(b"\x1b[6~");

    assert!(
        visible_text(&list).contains("Item2"),
        "PageDown must bring the next unseen option into view."
    );
    assert_ne!(
        b"v5".to_vec(),
        selected_value(&list),
        "PageDown must not jump to an option that was never shown."
    );
}

#[test]
fn testPageUpDoesNotSkipUnseenWrappedOptions() {
    let list = SelectListWidget::new(numbered(10, long_label));
    list.set_selected_index(5);

    let before = visible_text(&list);
    assert_contains("→ Item5", &before);
    assert_not_contains("Item2", &before);

    list.handle_input(b"\x1b[5~");

    assert!(
        visible_text(&list).contains("Item2"),
        "PageUp must bring a previously unseen option into view."
    );
    assert_ne!(
        b"v0".to_vec(),
        selected_value(&list),
        "PageUp must not jump over unseen options to the first item."
    );
}

fn short_items(count: usize) -> Vec<SelectItem> {
    numbered(count, |i| format!("Item{i}"))
}

#[test]
fn testPageDownInTallViewportStaysWithinMaxVisible() {
    let list = SelectListWidget::new(short_items(20));

    render(&list, 40, 24);
    list.handle_input(b"\x1b[6~");

    assert_eq!(b"v5".to_vec(), selected_value(&list));
}

#[test]
fn testMixedHeightPageDownAndPageUpKeepAdjacentUnseenItems() {
    let list = SelectListWidget::new(numbered(7, |i| {
        if i == 1 || i == 3 {
            long_label(i)
        } else {
            format!("short{i}")
        }
    }));

    let before = visible_text(&list);
    assert_contains("→ short0", &before);
    assert_contains("short2", &before);
    assert_not_contains("Item3", &before);

    list.handle_input(b"\x1b[6~");
    let visible_down = visible_text(&list);

    assert_eq!(b"v3".to_vec(), selected_value(&list));
    assert_contains("Item3", &visible_down);
    assert_not_contains("→ short0", &visible_down);

    list.handle_input(b"\x1b[5~");
    let visible_up = visible_text(&list);

    assert_eq!(b"v0".to_vec(), selected_value(&list));
    assert_contains("→ short0", &visible_up);
    assert_contains("short2", &visible_up);
}

/// The rows of a 40 by 8 screen with a heading, `list` and a footer.
fn screen_around(list: &Rc<SelectListWidget>) -> Vec<String> {
    let terminal = Rc::new(RefCell::new(VirtualTerminal::new(40, 8, false)));
    let tui = Tui::new(terminal.clone());
    tui.add(TextWidget::new("heading1"));
    tui.add(list.clone());
    tui.add(TextWidget::new("footer1"));

    tui.start();
    tui.process_render().unwrap();

    let mut screen = ScreenBuffer::new(40, 8);
    screen.write(terminal.borrow().get_output());
    let visible = show(screen.get_screen())
        .split('\n')
        .map(|line| line.trim_end().to_owned())
        .collect();
    tui.stop();
    visible
}

#[test]
fn testSelectListDoesNotPadTheLayoutByDefault() {
    let list = SelectListWidget::new(alpha_and_beta());

    let visible = screen_around(&list);

    assert!(!list.is_vertically_expanded());
    assert_eq!("heading1", visible[0]);
    assert_contains("→ alpha", &visible[1]);
    assert_contains("beta", &visible[2]);
    assert_eq!("footer1", visible[3]);
}

#[test]
fn testExpandedSelectListPadsTheLayoutBelowItsContent() {
    let list = SelectListWidget::new(alpha_and_beta());
    list.expand_vertically(true);

    let visible = screen_around(&list);

    assert!(list.is_vertically_expanded());
    assert_eq!("heading1", visible[0]);
    assert_contains("→ alpha", &visible[1]);
    assert_contains("beta", &visible[2]);
    assert_eq!(["", "", "", ""], visible[3..7]);
    assert_eq!("footer1", visible[7]);
}

/// The codes active at the start of the description, whose text is `plain
/// description text here`.
fn active_codes_at_description(line: &[u8]) -> String {
    let plain = AnsiUtils::strip_ansi_codes(line);
    let at = position(&plain, "plain").expect("the description");
    active_codes_at_column(line, AnsiUtils::visible_width(&plain[..at]))
}

fn active_codes_at_column(line: &[u8], column: usize) -> String {
    let column = i64::try_from(column).unwrap();
    let mut tracker = AnsiCodeTracker::new();
    for token in AnsiUtils::walk_cells(line) {
        if token.width == 0 {
            tracker.process(token.text);
        } else if token.col == column {
            return show(tracker.get_active_codes());
        }
    }

    panic!(
        "No visible cell found at column {column} in line {:?}.",
        show(line)
    );
}

#[test]
fn testCustomSelectedStyleIsRestoredAcrossWrappedAnsiLabelBoundary() {
    let list = SelectListWidget::new(vec![
        SelectItem::new(
            "a",
            "\x1b[31malpha beta gamma delta epsilon zeta eta theta\x1b[39;49m",
        )
        .with_description("plain description text here"),
        SelectItem::new("b", "Normal").with_description("Normal"),
    ]);

    let tui = Tui::new(Rc::new(RefCell::new(VirtualTerminal::new(80, 10, false))));
    let selected = Style::new()
        .with_bold(true)
        .with_color("cyan")
        .unwrap()
        .with_background("blue")
        .unwrap();
    tui.add_style_sheet(&StyleSheet::new([
        (
            format!("{}::selected", SelectListWidget::CLASS),
            selected.clone(),
        ),
        (
            format!("{}::selected:focus", SelectListWidget::CLASS),
            selected,
        ),
    ]));
    tui.add(list.clone());

    tui.start();
    let lines = render(&list, 80, 10);
    tui.stop();

    let active_at_description = active_codes_at_description(&lines[0]);
    assert_not_contains("31", &active_at_description);
    assert_contains("1", &active_at_description);
    assert_contains("36", &active_at_description);
    assert_contains("44", &active_at_description);
}

/// The numbers of the items seen on three pages, each reached with `key`.
fn seen_on_three_pages(list: &SelectListWidget, key: &[u8]) -> Vec<usize> {
    let mut seen: Vec<usize> = Vec::new();
    for _ in 0..3 {
        seen.extend(visible_text(list).lines().filter_map(|line| {
            let (_, rest) = line.split_once("Item")?;
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits.parse::<usize>().ok()
        }));
        if selected_value(list) == b"v10" {
            seen.push(10);
        }
        list.handle_input(key);
    }
    seen
}

#[test]
fn testSuccessivePageDownDoesNotSkipItemsBeforeTallOption() {
    let seen = seen_on_three_pages(&around_a_tall_option(), b"\x1b[6~");

    assert!(
        seen.contains(&8),
        "Successive PageDown must expose Item8 before the tall Item10 window."
    );
    assert!(
        seen.contains(&9),
        "Successive PageDown must expose Item9 before or with the tall Item10 window."
    );
}

#[test]
fn testSuccessivePageUpDoesNotSkipTallOption() {
    let list = around_a_tall_option();
    list.set_selected_index(12);

    let seen = seen_on_three_pages(&list, b"\x1b[5~");

    assert!(
        seen.contains(&10),
        "Successive PageUp from below the tall option must land on or show Item10 instead of jumping over it."
    );
}

#[test]
fn testLabelOnlyWrappedAnsiDoesNotLeakIntoHorizontalSibling() {
    let label = format!("\x1b[31;42m{}\x1b[39;49m", "word ".repeat(20));
    let list = SelectListWidget::new(vec![
        SelectItem::new("a", label),
        SelectItem::new("b", "plain"),
    ]);
    let root = ContainerWidget::new();
    root.base().set_style(Some(Rc::new(
        Style::new().with_direction(Direction::Horizontal),
    )));
    root.add(list);
    root.add(TextWidget::new(["RIGHT"; 8].join("\n")));

    let frame = Renderer::new()
        .render_frame(&(root as WidgetRef), 40, 10)
        .unwrap();
    let mut checked_rows = 0;
    for line in frame.iter() {
        if position(AnsiUtils::strip_ansi_codes(line), "RIGHT").is_none() {
            continue;
        }
        checked_rows += 1;
        let active_at_sibling = active_codes_at_column(line, 20);
        assert_not_contains("31", &active_at_sibling);
        assert_not_contains("42", &active_at_sibling);
    }
    assert!(
        checked_rows > 0,
        "Horizontal sibling pane must be present in the rendered frame."
    );
}

#[test]
fn testDescriptionOnlyContinuationRowsCloseFieldLocalAnsi() {
    let list = SelectListWidget::new(vec![
        SelectItem::new("a", "short")
            .with_description(format!("\x1b[31m{}\x1b[39m", "desc ".repeat(20))),
    ]);

    let lines = render(&list, 80, 10);
    assert!(lines.len() > 1);

    for (index, line) in lines.iter().enumerate() {
        let mut tracker = AnsiCodeTracker::new();
        tracker.process_text(line);
        assert_eq!(
            "",
            show(tracker.get_active_codes()),
            "Physical row {index} must close description field styles before the line ends."
        );
    }
}

#[rstest]
#[case::foreground("\x1b[31m", "31")]
#[case::background("\x1b[42m", "42")]
fn testWrappedAnsiLabelDoesNotLeakStyleIntoDescriptionCells(
    #[case] open_code: &str,
    #[case] forbidden_param: &str,
) {
    let label = format!("{open_code}alpha beta gamma delta epsilon zeta eta theta\x1b[39;49m");
    let list = SelectListWidget::new(vec![
        SelectItem::new("a", label).with_description("plain description text here"),
        SelectItem::new("b", "Normal").with_description("Normal"),
    ]);

    let lines = render(&list, 80, 10);

    assert_eq!(
        "\x1b[1m",
        active_codes_at_description(&lines[0]),
        "Description cells may keep selected bold, but must not keep label SGR param {forbidden_param}."
    );
}

#[test]
fn testPageUpAfterSetItemsWithoutRenderStaysWithinCurrentItems() {
    let list = SelectListWidget::new(short_items(20));
    list.set_selected_index(15);
    render(&list, 40, 8);

    list.set_items(short_items(2));
    list.handle_input(b"\x1b[5~");

    assert_eq!(b"v0".to_vec(), selected_value(&list));
}

#[test]
fn testPageUpAfterFilterWithoutRenderStaysWithinFilteredItems() {
    let items = (0..20)
        .map(|i| {
            let name = if i < 2 { "keep" } else { "drop" };
            SelectItem::new(format!("{name}{i}"), format!("Item{i}"))
        })
        .collect();
    let list = SelectListWidget::new(items);
    list.set_selected_index(15);
    render(&list, 40, 8);

    list.set_filter(b"keep");
    list.handle_input(b"\x1b[5~");

    assert_eq!(b"keep0".to_vec(), selected_value(&list));
}

#[test]
fn testConsecutivePageDownWithoutRenderAdvancesUsingRefittedWindow() {
    let list = SelectListWidget::new(short_items(20));
    render(&list, 40, 8);

    list.handle_input(b"\x1b[6~");
    assert_eq!(b"v5".to_vec(), selected_value(&list));

    list.handle_input(b"\x1b[6~");
    assert_eq!(
        b"v8".to_vec(),
        selected_value(&list),
        "A second PageDown before repaint must advance from a refitted window, not reuse the stale end."
    );
}

#[test]
fn testBatchedPageDownAroundTallOptionDoesNotSkipNeighbors() {
    let list = around_a_tall_option();
    render(&list, 40, 8);

    let selected: Vec<usize> = (0..4)
        .map(|_| {
            list.handle_input(b"\x1b[6~");
            show(&selected_value(&list)[1..]).parse().unwrap()
        })
        .collect();

    assert!(
        selected.contains(&8),
        "Batched PageDown must select Item8 before jumping around the tall option."
    );
    assert_ne!(
        vec![5, 5, 5, 5],
        selected,
        "Batched PageDown must keep advancing instead of reusing a stale window end."
    );
    for pair in selected.windows(2) {
        assert!(
            !(pair[0] < 8 && pair[1] > 9),
            "Batched PageDown must not jump from before Item8 to after Item9 in one step."
        );
    }
}
