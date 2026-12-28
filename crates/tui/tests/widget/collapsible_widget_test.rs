//! Upstream: symfony/tui Tests/Widget/CollapsibleWidgetTest.php

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use php2rs_rustfony_tui::Tui;
use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::event::{ChangeEvent, CollapseEvent, EventClass, ExpandEvent};
use php2rs_rustfony_tui::render::RenderContext;
use php2rs_rustfony_tui::style::{Style, StyleSheet};
use php2rs_rustfony_tui::terminal::VirtualTerminal;
use php2rs_rustfony_tui::widget::{
    CollapsibleOptions, CollapsibleWidget, EditorWidget, InputWidget, TextWidget, Widget,
    WidgetRef, same_widget,
};

use crate::support::{assert_contains, assert_not_contains, show};

fn text(text: &str) -> WidgetRef {
    TextWidget::new(text)
}

/// `new CollapsibleWidget('Title', new TextWidget('Content'))`.
fn collapsed() -> Rc<CollapsibleWidget> {
    CollapsibleWidget::new("Title", text("Content"))
}

fn expanded(summary: &str, content: WidgetRef) -> Rc<CollapsibleWidget> {
    CollapsibleWidget::with(
        summary,
        content,
        CollapsibleOptions {
            expanded: true,
            ..CollapsibleOptions::default()
        },
    )
}

fn described(summary: &str, content: WidgetRef, description: &str) -> Rc<CollapsibleWidget> {
    CollapsibleWidget::with(
        summary,
        content,
        CollapsibleOptions {
            description: Some(description.into()),
            ..CollapsibleOptions::default()
        },
    )
}

fn tui() -> Rc<Tui> {
    Tui::new(Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false))))
}

/// `attachWithTui()`: the application, which the test keeps.
fn attach_with_tui(widget: &Rc<CollapsibleWidget>) -> Rc<Tui> {
    let tui = tui();
    tui.add(widget.clone());
    tui
}

/// `$context->renderWidget($widget, new RenderContext($columns, 10))`.
fn render(widget: &Rc<CollapsibleWidget>, columns: i64) -> Vec<Vec<u8>> {
    let widget: WidgetRef = widget.clone();
    widget
        .base()
        .get_context()
        .unwrap()
        .render_widget(&widget, &RenderContext::new(columns, 10))
        .unwrap()
}

fn stripped(lines: &[Vec<u8>]) -> Vec<String> {
    lines
        .iter()
        .map(|line| show(AnsiUtils::strip_ansi_codes(line)))
        .collect()
}

fn plain(widget: &Rc<CollapsibleWidget>, columns: i64) -> Vec<String> {
    stripped(&render(widget, columns))
}

fn has_parent(child: &WidgetRef, parent: &Rc<CollapsibleWidget>) -> bool {
    let parent: WidgetRef = parent.clone();
    child
        .base()
        .get_parent()
        .is_some_and(|actual| same_widget(&actual, &parent))
}

fn contains_widget(widgets: &[WidgetRef], widget: &WidgetRef) -> bool {
    widgets.iter().any(|other| same_widget(other, widget))
}

/// Whether a listener of `E` was called.
fn listen<E: EventClass>(widget: &CollapsibleWidget) -> Rc<Cell<bool>> {
    let called = Rc::new(Cell::new(false));
    let sink = Rc::clone(&called);
    widget.base().on(move |_: &mut E| sink.set(true));
    called
}

#[test]
fn testDefaultStateIsCollapsed() {
    assert!(!collapsed().is_expanded());
}

#[test]
fn testCanBeConstructedExpanded() {
    assert!(expanded("Title", text("Content")).is_expanded());
}

#[test]
fn testGetSummaryReturnsString() {
    let widget = CollapsibleWidget::new("My Title", text("Content"));

    assert_eq!(b"My Title".to_vec(), widget.get_summary());
}

#[test]
fn testNoDescriptionByDefault() {
    assert_eq!(None, collapsed().get_description());
}

#[test]
fn testDescriptionCanBeSetViaConstructor() {
    let widget = described("Title", text("Content"), "[3]");

    assert_eq!(Some(b"[3]".to_vec()), widget.get_description());
}

#[test]
fn testAllIsEmptyWhenCollapsed() {
    assert_eq!(0, collapsed().all().len());
}

#[test]
fn testContentInAllWhenExpanded() {
    let content = text("Content");
    let widget = expanded("Title", content.clone());

    let all = widget.all();
    assert_eq!(1, all.len());
    assert!(same_widget(&content, &all[0]));
}

#[test]
fn testContentParentIsSetWhenExpanded() {
    let content = text("Content");
    let widget = expanded("Title", content.clone());

    assert!(has_parent(&content, &widget));
}

#[test]
fn testToggleExpandsAndCollapses() {
    let widget = collapsed();

    widget.toggle();
    assert!(widget.is_expanded());

    widget.toggle();
    assert!(!widget.is_expanded());
}

#[test]
fn testToggleWiresAndReleasesTheContent() {
    let content = text("Content");
    let widget = CollapsibleWidget::new("Title", content.clone());

    widget.toggle();
    assert!(has_parent(&content, &widget));

    widget.toggle();
    assert!(content.base().get_parent().is_none());
}

#[test]
fn testExpandIsIdempotent() {
    let widget = collapsed();

    widget.expand();
    widget.expand();

    assert!(widget.is_expanded());
}

#[test]
fn testCollapseIsIdempotent() {
    let widget = expanded("Title", text("Content"));

    widget.collapse();
    widget.collapse();

    assert!(!widget.is_expanded());
}

#[test]
fn testSetSummaryIsFluentInterface() {
    let widget = collapsed();

    assert!(std::ptr::eq(
        &raw const *widget,
        widget.set_summary("New Title")
    ));
    assert_eq!(b"New Title".to_vec(), widget.get_summary());
}

#[test]
fn testSetDescriptionIsFluentInterface() {
    let widget = collapsed();

    assert!(std::ptr::eq(
        &raw const *widget,
        widget.set_description(Some(b"[5]".to_vec()))
    ));
    assert_eq!(Some(b"[5]".to_vec()), widget.get_description());
}

#[test]
fn testSetDescriptionCanClearIt() {
    let widget = described("Title", text("Content"), "[3]");

    widget.set_description(None);

    assert_eq!(None, widget.get_description());
}

#[test]
fn testDispatchesExpandEvent() {
    let widget = collapsed();
    let target: Rc<RefCell<Option<WidgetRef>>> = Rc::default();
    let sink = Rc::clone(&target);
    widget.base().on(move |event: &mut ExpandEvent| {
        sink.replace(Some(Rc::clone(event.get_target())));
    });

    widget.toggle();

    assert!(same_widget(
        &(widget as WidgetRef),
        target.borrow().as_ref().unwrap()
    ));
}

#[test]
fn testDispatchesCollapseEvent() {
    let widget = expanded("Title", text("Content"));
    let called = listen::<CollapseEvent>(&widget);

    widget.toggle();

    assert!(called.get());
}

#[test]
fn testExpandDoesNotDispatchEventWhenAlreadyExpanded() {
    let widget = expanded("Title", text("Content"));
    let called = listen::<ExpandEvent>(&widget);

    widget.expand();

    assert!(!called.get());
}

#[test]
fn testCollapseDoesNotDispatchEventWhenAlreadyCollapsed() {
    let widget = collapsed();
    let called = listen::<CollapseEvent>(&widget);

    widget.collapse();

    assert!(!called.get());
}

#[test]
fn testSetContentReplacesContent() {
    let content1 = text("First");
    let content2 = text("Second");
    let widget = expanded("Title", content1.clone());

    widget.set_content(&content2);

    let all = widget.all();
    assert_eq!(1, all.len());
    assert!(same_widget(&content2, &all[0]));
    assert!(content1.base().get_parent().is_none());
    assert!(has_parent(&content2, &widget));
}

#[test]
fn testSetContentIsFluentInterface() {
    let widget = collapsed();

    assert!(std::ptr::eq(
        &raw const *widget,
        widget.set_content(&text("Second"))
    ));
}

#[test]
fn testSetContentWhileCollapsedAppearsAfterExpand() {
    let widget = CollapsibleWidget::new("Title", text("Old"));
    let _tui = attach_with_tui(&widget);

    widget.set_content(&text("New content"));
    widget.expand();

    let plain = plain(&widget, 40).join("\n");

    assert_contains("New content", &plain);
    assert_not_contains("Old", &plain);
}

#[test]
fn testSetContentWhileCollapsedKeepsTheReplacedContentListeners() {
    let old = text("Old");
    let widget = CollapsibleWidget::new("Title", old.clone());
    let _tui = attach_with_tui(&widget);
    old.base().on(|_: &mut ChangeEvent| {});

    widget.set_content(&text("New"));

    assert!(old.base().has_listeners(ChangeEvent::CLASS));
}

#[test]
fn testSetSummaryUpdatesRender() {
    let widget = CollapsibleWidget::new("Old Title", text("Content"));
    let _tui = attach_with_tui(&widget);

    widget.set_summary("New Title");

    let first_line = plain(&widget, 40).swap_remove(0);

    assert_contains("New Title", &first_line);
    assert_not_contains("Old Title", &first_line);
}

#[test]
fn testSymbolPrefixedOnFirstSummaryLine() {
    let widget = CollapsibleWidget::new("My Title", text("Content"));
    let _tui = attach_with_tui(&widget);

    assert!(plain(&widget, 40)[0].starts_with("▶ My Title"));

    widget.toggle();

    assert!(plain(&widget, 40)[0].starts_with("▼ My Title"));
}

#[test]
fn testCustomSymbols() {
    let widget = CollapsibleWidget::with(
        "Title",
        text("Content"),
        CollapsibleOptions {
            collapsed_symbol: b"+".to_vec(),
            expanded_symbol: b"-".to_vec(),
            ..CollapsibleOptions::default()
        },
    );
    let _tui = attach_with_tui(&widget);

    assert!(plain(&widget, 40)[0].starts_with("+ Title"));

    widget.toggle();

    assert!(plain(&widget, 40)[0].starts_with("- Title"));
}

#[test]
fn testDescriptionIsRightAligned() {
    let widget = described("Settings", text("Content"), "[3]");
    let _tui = attach_with_tui(&widget);

    let first_line = plain(&widget, 40).swap_remove(0);

    // `/^▶ Settings\s+\[3\]$/`
    let gap = first_line
        .strip_prefix("▶ Settings")
        .and_then(|rest| rest.strip_suffix("[3]"))
        .unwrap();
    assert!(!gap.is_empty() && gap.trim().is_empty(), "{first_line:?}");
    assert_eq!(40, AnsiUtils::visible_width(first_line.as_bytes()));
}

#[test]
fn testDescriptionWrapsToNextLineWhenNoSpace() {
    let widget = described("VeryLongSummary", text("Content"), "[desc]");
    let _tui = attach_with_tui(&widget);

    let lines = plain(&widget, 20);

    assert_eq!(2, lines.len());
    assert_contains("[desc]", &lines[1]);
}

#[test]
fn testLongSummaryIsTruncatedToTheAvailableWidth() {
    let widget = CollapsibleWidget::new("Long summary ".repeat(5), text("Content"));
    let _tui = attach_with_tui(&widget);

    assert!(AnsiUtils::visible_width(&render(&widget, 20)[0]) <= 20);
}

#[test]
fn testWrappedDescriptionIsTruncatedToTheAvailableWidth() {
    let widget = described("Summary", text("Content"), &"description ".repeat(5));
    let _tui = attach_with_tui(&widget);

    let lines = render(&widget, 20);

    assert_eq!(2, lines.len());
    assert!(AnsiUtils::visible_width(&lines[1]) <= 20);
}

#[test]
fn testContentRenderedWhenExpanded() {
    let widget = CollapsibleWidget::new("Title", text("Hello content"));
    let _tui = attach_with_tui(&widget);

    widget.toggle();

    assert_contains("Hello content", plain(&widget, 40).join("\n"));
}

#[test]
fn testContentNotRenderedWhenCollapsed() {
    let widget = CollapsibleWidget::new("Title", text("Hidden content"));
    let _tui = attach_with_tui(&widget);

    assert_not_contains("Hidden content", plain(&widget, 40).join("\n"));
}

#[test]
fn testNestedCollapsiblesRender() {
    let inner = expanded("Inner", text("Deep content"));
    let outer = expanded("Outer", inner);
    let _tui = attach_with_tui(&outer);

    let plain = plain(&outer, 40).join("\n");

    assert_contains("Outer", &plain);
    assert_contains("Inner", &plain);
    assert_contains("Deep content", &plain);
}

/// An expanded editor with 20 lines.
fn editor() -> Rc<EditorWidget> {
    let editor = EditorWidget::new();
    editor.expand_vertically(true);
    let lines: Vec<String> = (1..=20).map(|i| format!("line {i}")).collect();
    editor.set_text(lines.join("\n"));
    editor
}

#[test]
fn testExpandedContentFitsTheRowBudget() {
    let widget = expanded("Title", editor());
    let _tui = attach_with_tui(&widget);

    let lines = plain(&widget, 40);

    assert_eq!(10, lines.len());
    assert_contains("line 1", lines.join("\n"));
}

#[test]
fn testExpandedContentFitsTheRowBudgetWithAWrappedDescription() {
    let widget = CollapsibleWidget::with(
        "VeryLongSummary",
        editor(),
        CollapsibleOptions {
            expanded: true,
            description: Some(b"[desc]".to_vec()),
            ..CollapsibleOptions::default()
        },
    );
    let _tui = attach_with_tui(&widget);

    let lines = plain(&widget, 20);

    assert_contains("[desc]", &lines[1]);
    assert_eq!(10, lines.len());
}

#[test]
fn testASummaryOrDescriptionWithLineBreaksStaysOnItsRow() {
    let widget = described("one\r\ntwo", text("x"), "three\n\nfour");
    let render =
        |columns| stripped(&Widget::render(&*widget, &RenderContext::new(columns, 24)).unwrap());

    assert_eq!(vec!["▶ one two           three four"], render(30));
    assert_eq!(vec!["▶ one two", "  three four"], render(15));
}

#[test]
fn testKeybindingsToggleExpandAndCollapse() {
    let widget = collapsed();
    let _tui = attach_with_tui(&widget);

    widget.handle_input(b"\r");
    assert!(widget.is_expanded());

    widget.handle_input(b"\r");
    assert!(!widget.is_expanded());

    widget.handle_input(b"\x1b[C");
    assert!(widget.is_expanded());

    widget.handle_input(b"\x1b[D");
    assert!(!widget.is_expanded());
}

#[test]
fn testFocusedHeaderIsReversedByDefault() {
    let widget = collapsed();
    let _tui = attach_with_tui(&widget);

    widget.set_focused(true);

    assert_contains("\x1b[7m", &render(&widget, 40)[0]);
}

#[test]
fn testFocusStyleIsDrivenByTheStylesheet() {
    let widget = collapsed();
    let tui = tui();
    tui.add_style_sheet(&StyleSheet::new([(
        format!("{}::summary:focus", CollapsibleWidget::CLASS),
        Style::new().with_underline(true),
    )]));
    tui.add(widget.clone());

    widget.set_focused(true);

    assert_contains("\x1b[4m", &render(&widget, 40)[0]);
}

#[test]
fn testCollapsingReturnsFocusToTheHeader() {
    let input = InputWidget::new();
    let input_ref: WidgetRef = input.clone();
    let widget = expanded("Title", input_ref.clone());
    let tui = attach_with_tui(&widget);

    tui.set_focus(Some(&input_ref));
    assert!(input.is_focused());

    widget.collapse();

    assert!(same_widget(
        &(widget.clone() as WidgetRef),
        &tui.get_focus().unwrap()
    ));
    assert!(widget.is_focused());
    assert!(!input.is_focused());
}

#[test]
fn testCollapsedContentIsNotFocusReachable() {
    let input: WidgetRef = InputWidget::new();
    let widget = expanded("Title", input.clone());
    let widget_ref: WidgetRef = widget.clone();
    let tui = attach_with_tui(&widget);
    let focus_manager = tui.get_focus_manager();

    assert!(contains_widget(&focus_manager.all(), &input));

    widget.collapse();

    assert!(!contains_widget(&focus_manager.all(), &input));
    focus_manager.focus_next();
    assert!(same_widget(&widget_ref, &tui.get_focus().unwrap()));

    widget.expand();

    focus_manager.focus_next();
    assert!(same_widget(&input, &tui.get_focus().unwrap()));
}
