//! Upstream: symfony/tui Tests/Widget/TabsWidgetTest.php

use std::cell::RefCell;
use std::rc::Rc;

use php2rs_rustfony_tui::Tui;
use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::event::TabChangeEvent;
use php2rs_rustfony_tui::render::RenderContext;
use php2rs_rustfony_tui::style::Style;
use php2rs_rustfony_tui::terminal::VirtualTerminal;
use php2rs_rustfony_tui::widget::{
    ContainerWidget, InputWidget, Lines, TabItem, TabPosition, TabsWidget, TextWidget, Widget,
    WidgetRef, same_widget,
};

use crate::support::{assert_contains, assert_not_contains, position, show};

fn text(text: &str) -> WidgetRef {
    TextWidget::new(text)
}

fn input() -> WidgetRef {
    InputWidget::new()
}

fn tab(id: &str, label: &str, content: &WidgetRef) -> TabItem {
    TabItem::new(id, label, Rc::clone(content))
}

/// Tabs with the texts, `[id, label, text]`, as their contents.
fn text_tabs(position: TabPosition, tabs: &[[&str; 3]]) -> Rc<TabsWidget> {
    let tabs = tabs
        .iter()
        .map(|[id, label, content]| tab(id, label, &text(content)))
        .collect();
    TabsWidget::with(tabs, position, None)
}

/// The tabs "First" and "Second" with the two contents.
fn two_tabs(first: &WidgetRef, second: &WidgetRef) -> Rc<TabsWidget> {
    TabsWidget::new(vec![
        tab("first", "First", first),
        tab("second", "Second", second),
    ])
}

fn attach(tabs: &Rc<TabsWidget>) -> Rc<Tui> {
    let tui = Tui::new(Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false))));
    tui.add(tabs.clone());
    tui
}

fn render(tabs: &TabsWidget, columns: i64, rows: i64) -> Lines {
    tabs.render(&RenderContext::new(columns, rows)).unwrap()
}

fn plain(tabs: &TabsWidget, columns: i64, rows: i64) -> Vec<String> {
    render(tabs, columns, rows)
        .iter()
        .map(|line| show(AnsiUtils::strip_ansi_codes(line)))
        .collect()
}

/// `mb_substr($line, $at, 1, 'UTF-8')`.
fn char_at(line: &str, at: usize) -> char {
    line.chars().nth(at).expect("a character")
}

/// The character at `at` in each line.
fn chars_at(tabs: &TabsWidget, rows: i64, columns: i64, at: usize) -> String {
    plain(tabs, columns, rows)
        .iter()
        .map(|line| char_at(line, at))
        .collect()
}

fn is_focusable(tui: &Tui, widget: &WidgetRef) -> bool {
    tui.get_focus_manager()
        .all()
        .iter()
        .any(|other| same_widget(other, widget))
}

fn has_focus(tui: &Tui, widget: &WidgetRef) -> bool {
    tui.get_focus()
        .is_some_and(|focused| same_widget(&focused, widget))
}

#[test]
fn testOnlyActiveTabContentIsAttached() {
    let first = input();
    let second = input();

    let tabs = two_tabs(&first, &second);
    let tabs_ref: WidgetRef = tabs.clone();

    assert!(same_widget(&tabs_ref, &first.base().get_parent().unwrap()));
    assert!(second.base().get_parent().is_none());

    let tui = attach(&tabs);

    assert!(is_focusable(&tui, &tabs_ref));
    assert!(is_focusable(&tui, &first));
    assert!(!is_focusable(&tui, &second));

    tabs.set_active_tab(1);

    assert!(is_focusable(&tui, &tabs_ref));
    assert!(is_focusable(&tui, &second));
    assert!(!is_focusable(&tui, &first));
}

#[test]
fn testFocusMovesBackToTabsWhenSwitchingAwayFromFocusedContent() {
    let first = input();
    let tabs = two_tabs(&first, &input());
    let tui = attach(&tabs);

    tui.set_focus(Some(&first));
    assert!(has_focus(&tui, &first));

    tabs.set_active_tab(1);

    assert!(has_focus(&tui, &(tabs as WidgetRef)));
}

#[test]
fn testFocusContentOnSwitchFocusesNewActiveContent() {
    let first = input();
    let second = input();
    let tabs = two_tabs(&first, &second);
    tabs.set_focus_content_on_switch(true);
    let tui = attach(&tabs);

    tui.set_focus(Some(&first));

    tabs.set_active_tab(1);

    assert!(has_focus(&tui, &second));
}

#[test]
fn testCanFocusActiveTabContentOnConfirm() {
    let first = input();
    let tabs = two_tabs(&first, &input());
    let tabs_ref: WidgetRef = tabs.clone();
    let tui = attach(&tabs);

    tui.set_focus(Some(&tabs_ref));
    assert!(has_focus(&tui, &tabs_ref));

    tabs.handle_input(b"\r");

    assert!(has_focus(&tui, &first));
}

#[test]
fn testHiddenContentIsNotFocused() {
    let hide = || Some(Rc::new(Style::new().with_hidden(true)));
    let hidden = input();
    hidden.base().set_style(hide());
    let visible = input();
    let inner = ContainerWidget::new();
    inner.add(hidden.clone());
    let form = ContainerWidget::new();
    form.add(inner).add(visible.clone());
    let form: WidgetRef = form;
    let first = input();
    let tabs = two_tabs(&first, &form);
    tabs.set_focus_content_on_switch(true);
    let tabs_ref: WidgetRef = tabs.clone();

    let tui = Tui::new(Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false))));
    tui.add(input()).add(tabs_ref.clone());
    tui.set_focus(Some(&first));

    tabs.set_active_tab(1);
    assert!(has_focus(&tui, &visible));

    // Hidden after the tab was opened
    tui.set_focus(Some(&tabs_ref));
    hidden.base().set_style(None);
    visible.base().set_style(hide());
    tabs.handle_input(b"\r");
    assert!(has_focus(&tui, &hidden));

    // With nothing visible to focus, the tabs get the focus
    tabs.set_active_tab(0);
    form.base().set_style(hide());
    tabs.set_active_tab(1);
    assert!(has_focus(&tui, &tabs_ref));
    tabs.handle_input(b"\r");
    tui.request_render(false);
    tui.process_render().unwrap();
    assert!(has_focus(&tui, &tabs_ref));
}

#[test]
fn testTabChangeEventIsDispatched() {
    let tabs = two_tabs(&text("A"), &text("B"));
    let tui = attach(&tabs);

    let change = Rc::new(RefCell::new(None));
    let sink = Rc::clone(&change);
    tui.add_listener(
        move |event: &mut TabChangeEvent| {
            sink.replace(Some((
                event.get_previous_id().to_owned(),
                event.get_id().to_owned(),
            )));
        },
        0,
    );

    tabs.set_active_tab(1);

    assert_eq!(
        Some(("first".to_owned(), "second".to_owned())),
        *change.borrow()
    );
}

#[test]
fn testRemoveActiveTabDispatchesTabChangeEvent() {
    let first = text("a");
    let second = text("b");
    let third = text("c");

    let tabs = TabsWidget::new(vec![
        tab("first", "First", &first),
        tab("second", "Second", &second),
        tab("third", "Third", &third),
    ]);
    let _tui = attach(&tabs);

    let events: Rc<RefCell<Vec<(String, String)>>> = Rc::default();
    let sink = Rc::clone(&events);
    tabs.on_tab_change(move |event| {
        sink.borrow_mut().push((
            event.get_previous_id().to_owned(),
            event.get_id().to_owned(),
        ));
    });

    tabs.remove(&third);
    assert_eq!(0, events.borrow().len());

    let first_to_second = [("first".to_owned(), "second".to_owned())];
    tabs.remove(&first);
    assert_eq!(first_to_second, **events.borrow());

    tabs.remove(&second);
    assert_eq!(first_to_second, **events.borrow());
}

#[test]
fn testTabAndShiftTabSwitchTabsByDefault() {
    let tabs = text_tabs(
        TabPosition::Top,
        &[
            ["first", "First", "A"],
            ["second", "Second", "B"],
            ["third", "Third", "C"],
        ],
    );
    let _tui = attach(&tabs);

    tabs.handle_input(b"\t");
    assert_eq!(Some("second"), tabs.get_active_tab_id().as_deref());

    tabs.handle_input(b"\x1b[Z");
    assert_eq!(Some("first"), tabs.get_active_tab_id().as_deref());

    tabs.handle_input(b"\x1b[Z");
    assert_eq!(Some("third"), tabs.get_active_tab_id().as_deref());
}

/// "First" with "one line" and "Second" with "other line".
fn line_tabs(position: TabPosition) -> Rc<TabsWidget> {
    text_tabs(
        position,
        &[
            ["first", "First", "one line"],
            ["second", "Second", "other line"],
        ],
    )
}

#[test]
fn testHorizontalRenderDoesNotPadToContextHeight() {
    let tabs = line_tabs(TabPosition::Top);
    let _tui = attach(&tabs);

    let lines = render(&tabs, 40, 20);

    assert_eq!(4, lines.len());
    assert_contains("First", &lines[1]);
    assert_contains("one line", &lines[3]);
}

/// The same tabs, with two lines in the first one.
fn two_line_tabs() -> Rc<TabsWidget> {
    text_tabs(
        TabPosition::Bottom,
        &[
            ["first", "First", "first line\nsecond line"],
            ["second", "Second", "other line"],
        ],
    )
}

#[test]
fn testHeaderCanBeRenderedBelowContent() {
    let tabs = two_line_tabs();
    let _tui = attach(&tabs);

    let lines = plain(&tabs, 30, 20);

    assert_eq!("first line", lines[0].trim());
    assert_eq!("second line", lines[1].trim());
    assert_contains("First", &lines[3]);
    assert_contains("Second", &lines[3]);
    assert!(lines[4].starts_with('╰'));
}

#[test]
fn testVerticalRenderDoesNotPadToContextHeight() {
    let tabs = line_tabs(TabPosition::Left);
    let _tui = attach(&tabs);

    let lines = render(&tabs, 40, 20);

    // 2 tabs × 3 rows each = 6 lines
    assert_eq!(6, lines.len());
    // Tab 0: rows 0 (top), 1 (label), 2 (bottom); Tab 1: rows 3 (top), 4 (label), 5 (bottom)
    assert_contains("one line", &lines[1]);
    assert_contains("First", &lines[1]);
    assert_contains("Second", &lines[4]);
}

#[test]
fn testVerticalRenderUsesHeaderDecorationAndEnclosedLabels() {
    let tabs = line_tabs(TabPosition::Left);
    let _tui = attach(&tabs);

    // 2 tabs × 3 rows = 6 lines:
    // [0] top of tab 0 (top separator), [1] label tab 0 (active),
    // [2] bottom of tab 0, [3] top of tab 1,
    // [4] label tab 1 (inactive), [5] bottom of tab 1 (bottom separator)
    let lines = plain(&tabs, 40, 20);
    assert_eq!(6, lines.len());

    let at = lines[1].find("one line").unwrap();
    let header_width = lines[1][..at].chars().count();
    assert!(header_width >= 3);

    // Top separator (first tab top): ╭──── extended with ─ fill (active at edge, no vertical line)
    assert_eq!('╭', char_at(&lines[0], 0));
    assert_eq!('─', char_at(&lines[0], header_width - 1));
    assert_eq!('─', char_at(&lines[0], header_width));

    // Active tab label: open right (space)
    assert_eq!('│', char_at(&lines[1], 0));
    assert_eq!(' ', char_at(&lines[1], header_width - 1));

    // Active tab bottom: ╰──┐ (┐ starts the vertical line below)
    assert_eq!('╰', char_at(&lines[2], 0));
    assert_eq!('┐', char_at(&lines[2], header_width - 1));

    // Inactive tab top: ╭──┤ (┤ continues the vertical line)
    assert_eq!('╭', char_at(&lines[3], 0));
    assert_eq!('┤', char_at(&lines[3], header_width - 1));

    // Inactive tab label: closed right (│)
    assert_eq!('│', char_at(&lines[4], 0));
    assert_eq!('│', char_at(&lines[4], header_width - 1));

    // Bottom separator (last tab bottom): ╰──┴ extended with ─ fill (┴ connects vertical line)
    assert_eq!('╰', char_at(&lines[5], 0));
    assert_eq!('┴', char_at(&lines[5], header_width - 1));
    assert_eq!('─', char_at(&lines[5], header_width));
}

#[test]
fn testHeaderCanBeRenderedToTheRightOfContent() {
    let tabs = line_tabs(TabPosition::Right);
    let _tui = attach(&tabs);

    let lines = plain(&tabs, 30, 20);

    assert_eq!(30, AnsiUtils::visible_width(lines[0].as_bytes()));
    assert!(lines[0].ends_with('╮'));
    let content = position(&lines[1], "one line").unwrap();
    let label = position(&lines[1], "First").unwrap();
    assert!(label > content);
    assert_contains("Second", &lines[4]);
}

/// The tabs A, B and C.
fn three_tabs(position: TabPosition) -> Rc<TabsWidget> {
    text_tabs(
        position,
        &[["a", "A", "x"], ["b", "B", "y"], ["c", "C", "z"]],
    )
}

#[test]
fn testVerticalTabBoxStructureVariesByActiveTab() {
    let tabs = three_tabs(TabPosition::Left);
    let _tui = attach(&tabs);

    // Header width for 1-char labels is 5 (│ A │), right char at position 4.
    // 3 tabs × 3 rows = 9 lines: the top, the label and the bottom of each.

    // Active tab 0: vertical line starts at ┐ on active bottom, runs down
    tabs.set_active_tab(0);
    assert_eq!("─ ┐┤│┤┤│┴", chars_at(&tabs, 20, 40, 4));

    // Active tab 1: line breaks at tab 1 label
    tabs.set_active_tab(1);
    assert_eq!("┬│┤┘ ┐┤│┴", chars_at(&tabs, 20, 40, 4));

    // Active tab 2: line ends at ┘ on active top
    tabs.set_active_tab(2);
    assert_eq!("┬│┤┤│┤┘ ─", chars_at(&tabs, 20, 40, 4));
}

#[test]
fn testHorizontalTabBoxStructureWithHeaderBelowContent() {
    let tabs = two_line_tabs();
    let _tui = attach(&tabs);

    // The first tab box spans columns 0 to 8 (╭ + ' First ' + ╮)
    let lines = plain(&tabs, 30, 20);

    // Separator against the content above: the active tab opens upwards with ┐ ┌,
    // the inactive one stays closed with ┬, and the ─ fill runs to the right edge
    assert_eq!("┐       ┌┬────────┬───────────", lines[2]);

    // Label row, then the outer border below with rounded corners
    assert_eq!("│ First ││ Second │           ", lines[3]);
    assert_eq!("╰───────╯╰────────╯           ", lines[4]);

    tabs.set_active_tab(1);
    let lines = plain(&tabs, 30, 20);
    assert_eq!("┬───────┬┐        ┌───────────", lines[1]);
    assert_eq!("╰───────╯╰────────╯           ", lines[3]);
}

#[test]
fn testVerticalTabBoxStructureWithHeaderAtTheRight() {
    let tabs = three_tabs(TabPosition::Right);
    let _tui = attach(&tabs);

    // Header width for 1-char labels is 5 (│ A │), so the inner char sits at position 35.
    // Mirror of the left-side layout: the junctions point right instead of left

    tabs.set_active_tab(0);
    assert_eq!("─ ┌├│├├│┴", chars_at(&tabs, 20, 40, 35));

    tabs.set_active_tab(1);
    assert_eq!("┬│├└ ┌├│┴", chars_at(&tabs, 20, 40, 35));

    tabs.set_active_tab(2);
    assert_eq!("┬│├├│├└ ─", chars_at(&tabs, 20, 40, 35));

    // Outer corners sit on the right edge
    let lines = plain(&tabs, 40, 20);
    assert!(lines[0].ends_with('╮'));
    assert!(lines[2].ends_with('╯'));
}

#[test]
fn testVerticalTopAndBottomSeparatorsFillToRightEdge() {
    let tabs = text_tabs(
        TabPosition::Left,
        &[["first", "A", "content"], ["second", "B", "other"]],
    );
    let _tui = attach(&tabs);

    let lines = plain(&tabs, 30, 10);

    // 2 tabs × 3 rows = 6 total lines
    assert_eq!(6, lines.len());

    // Top separator (first tab top, line 0) should fill to full width with ─
    assert_eq!(30, AnsiUtils::visible_width(lines[0].as_bytes()));
    assert_eq!('╭', char_at(&lines[0], 0));
    assert_eq!('─', char_at(&lines[0], 29));

    // Bottom separator (last tab bottom, line 5) should fill to full width with ─
    assert_eq!(30, AnsiUtils::visible_width(lines[5].as_bytes()));
    assert_eq!('╰', char_at(&lines[5], 0));
    assert_eq!('─', char_at(&lines[5], 29));
}

#[test]
fn testHorizontalBottomLineFillsToRightEdge() {
    let tabs = text_tabs(TabPosition::Top, &[["first", "First", "content"]]);
    let _tui = attach(&tabs);

    let lines = plain(&tabs, 30, 10);

    assert_eq!(4, lines.len());
    assert_eq!(30, AnsiUtils::visible_width(lines[2].as_bytes()));
    assert_eq!('─', char_at(&lines[2], 29));
}

#[test]
fn testHorizontalHeaderKeepsActiveTabVisible() {
    let tabs = text_tabs(
        TabPosition::Top,
        &[
            ["first", "AAAA", "a"],
            ["second", "BBBB", "b"],
            ["third", "CCCC", "c"],
        ],
    );
    let _tui = attach(&tabs);
    tabs.set_active_tab(2);

    let lines = plain(&tabs, 10, 10);

    assert_contains("CCCC", &lines[1]);
    assert_not_contains("AAAA", &lines[1]);
    assert_contains("c", &lines[3]);
}

/// Six tabs, `T0` to `T5`, on the left.
fn six_tabs() -> Rc<TabsWidget> {
    let tabs = (0..6)
        .map(|i| TabItem::new(i.to_string(), format!("T{i}"), text(&format!("content{i}"))))
        .collect();
    TabsWidget::with(tabs, TabPosition::Left, None)
}

#[test]
fn testVerticalHeaderKeepsActiveTabVisible() {
    let tabs = six_tabs();
    let _tui = attach(&tabs);
    tabs.set_active_tab(5);

    let output = plain(&tabs, 20, 6).join("\n");

    assert_contains("T5", &output);
    assert_not_contains("T0", &output);
    assert_contains("content5", &output);
}

#[test]
fn testVerticalScrolledHeaderUsesEdgeJunctions() {
    let tabs = six_tabs();
    let _tui = attach(&tabs);

    // Header width for 2-char labels is 6 (│ T0 │), right char at position 5.
    // 9 rows show 3 of the 6 tab boxes; the first and last visible rows are
    // the full-width separators and must use edge junctions (┬, ┴ or ─)

    // Active tab 0: window shows tabs 0-2, active at the window top
    assert_eq!("─ ┐┤│┤┤│┴", chars_at(&tabs, 9, 20, 5));

    // Active tab 3: window shows tabs 1-3, active at the window bottom
    tabs.set_active_tab(3);
    assert_eq!("┬│┤┤│┤┘ ─", chars_at(&tabs, 9, 20, 5));

    // Active tab 5: window shows tabs 3-5, active at the window bottom
    tabs.set_active_tab(5);
    assert_eq!("┬│┤┤│┤┘ ─", chars_at(&tabs, 9, 20, 5));
}

#[test]
fn testVerticalRenderFitsNarrowContexts() {
    for position in [TabPosition::Left, TabPosition::Right] {
        let tabs = text_tabs(position, &[["first", "First", "content"]]);
        let _tui = attach(&tabs);

        for columns in [1, 2, 3] {
            for line in render(&tabs, columns, 5) {
                assert!(i64::try_from(AnsiUtils::visible_width(&line)).unwrap() <= columns);
            }
        }
    }
}

#[test]
fn testPositionCanBeChanged() {
    let tabs = two_tabs(&text("A"), &text("B"));
    let _tui = attach(&tabs);

    tabs.set_position(TabPosition::Right);
    tabs.handle_input(b"\x1b[B");

    assert_eq!(Some("second"), tabs.get_active_tab_id().as_deref());
    assert_contains("Second", &render(&tabs, 40, 20)[4]);
}

#[test]
fn testAddAttachesFirstTabContentWhenAlreadyAttached() {
    let tabs = TabsWidget::new(Vec::new());
    let tui = attach(&tabs);

    let first = input();
    tabs.add(first.clone());

    assert!(is_focusable(&tui, &first));
}

#[test]
fn testRemoveActiveTabDetachesContentAndAttachesNewActive() {
    let first = input();
    let second = input();
    let tabs = two_tabs(&first, &second);
    let tui = attach(&tabs);

    tabs.remove(&first);

    assert!(!is_focusable(&tui, &first));
    assert!(is_focusable(&tui, &second));
}

#[test]
fn testRemoveInactiveTabBeforeActiveTabPreservesActiveContent() {
    let first = input();
    let second = input();
    let third = input();

    let tabs = TabsWidget::new(vec![
        tab("first", "First", &first),
        tab("second", "Second", &second),
        tab("third", "Third", &third),
    ]);
    let tui = attach(&tabs);
    tabs.set_active_tab(1);

    tabs.remove(&first);

    assert_eq!(Some("second"), tabs.get_active_tab_id().as_deref());
    assert!(is_focusable(&tui, &second));
    assert!(!is_focusable(&tui, &third));
}

/// An application with an input before the tabs.
fn attach_after_input(tabs: &Rc<TabsWidget>) -> Rc<Tui> {
    let tui = Tui::new(Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false))));
    tui.add(input());
    tui.add(tabs.clone());
    tui
}

#[test]
fn testRemoveActiveTabKeepsFocusOnTabsWhenContentWasFocused() {
    let first = input();
    let tabs = two_tabs(&first, &input());
    let tui = attach_after_input(&tabs);

    tui.set_focus(Some(&first));

    tabs.remove(&first);

    assert!(has_focus(&tui, &(tabs as WidgetRef)));
}

#[test]
fn testClearKeepsFocusOnTabsWhenContentWasFocused() {
    let first = input();
    let tabs = TabsWidget::new(vec![tab("first", "First", &first)]);
    let tui = attach_after_input(&tabs);

    tui.set_focus(Some(&first));

    tabs.clear();

    assert!(has_focus(&tui, &(tabs as WidgetRef)));
}

#[test]
fn testAutoGeneratedTabIdsStayUniqueAfterRemoval() {
    let tabs = TabsWidget::new(Vec::new());
    let first = text("a");

    tabs.add(first.clone());
    tabs.add(text("b"));
    tabs.remove(&first);
    tabs.add(text("c"));

    let tabs = tabs.get_tabs();
    let ids: Vec<&str> = tabs.iter().map(TabItem::get_id).collect();

    assert_eq!(vec!["tab_1", "tab_2"], ids);
}

#[test]
fn testClearDetachesActiveContent() {
    let first = input();
    let tabs = TabsWidget::new(vec![tab("first", "First", &first)]);
    let tui = attach(&tabs);

    assert!(is_focusable(&tui, &first));

    tabs.clear();

    assert!(!is_focusable(&tui, &first));
}

#[test]
fn testEmptyTabsCanBeAttachedRenderedAndNavigated() {
    let tabs = TabsWidget::new(Vec::new());
    let _tui = attach(&tabs);

    tabs.handle_input(b"\x1b[C");

    assert_eq!(None, tabs.get_active_tab_id());
    assert_eq!(Lines::new(), render(&tabs, 40, 10));

    tabs.add(text("content"));
    tabs.clear();
    tabs.handle_input(b"\x1b[D");

    assert_eq!(None, tabs.get_active_tab_id());
}

#[test]
fn testALabelWithLineBreaksStaysOnItsRow() {
    let tabs = text_tabs(
        TabPosition::Top,
        &[["a", "one\r\ntwo", "x"], ["b", "three\n\nfour", "y"]],
    );
    let lines = || {
        plain(&tabs, 40, 24)
            .iter()
            .map(|line| line.trim_end_matches(' ').to_owned())
            .collect::<Vec<_>>()
    };

    assert_eq!(
        vec![
            "╭─────────╮╭────────────╮",
            "│ one two ││ three four │",
            "┘         └┴────────────┴───────────────",
        ],
        lines()
    );

    tabs.set_position(TabPosition::Left);

    assert_eq!(
        vec![
            "╭───────────────────────────────────────",
            "│ one two",
            "╰────────────┐",
            "╭────────────┤",
            "│ three four │",
            "╰────────────┴──────────────────────────",
        ],
        lines()
    );
}

#[test]
fn testFocusedTabsRenderBackgroundOnHeaderLabels() {
    let tabs = two_tabs(&text("A"), &text("B"));
    let tui = attach(&tabs);

    tui.set_focus(None);
    assert_not_contains("\x1b[48;", &render(&tabs, 40, 10)[1]);

    tui.set_focus(Some(&(tabs.clone() as WidgetRef)));

    assert_contains("\x1b[48;", &render(&tabs, 40, 10)[1]);
}
