//! Upstream: symfony/tui Tests/Focus/FocusManagerTest.php

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use php2rs_rustfony_tui::event::{CancelEvent, FocusEvent};
use php2rs_rustfony_tui::input::{Keybindings, key};
use php2rs_rustfony_tui::style::{Style, StyleSheet};
use php2rs_rustfony_tui::terminal::VirtualTerminal;
use php2rs_rustfony_tui::widget::{ContainerWidget, InputWidget, Widget, WidgetRef, same_widget};
use php2rs_rustfony_tui::{Tui, TuiOptions};

use crate::key_sequence_parser::KeySequenceParser;
use crate::support::assert_contains;

fn virtual_terminal() -> Rc<RefCell<VirtualTerminal>> {
    Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false)))
}

fn assert_focus(expected: &WidgetRef, tui: &Tui) {
    assert!(same_widget(expected, &tui.get_focus().unwrap()));
}

#[test]
fn testFocusNavigation() {
    let tui = Tui::new(virtual_terminal());
    let focus_manager = tui.get_focus_manager();

    let first: WidgetRef = InputWidget::new();
    let second: WidgetRef = InputWidget::new();

    focus_manager.add(&first).add(&second);

    tui.set_focus(Some(&first));
    assert_focus(&first, &tui);

    focus_manager.focus_next();
    assert_focus(&second, &tui);

    focus_manager.focus_previous();
    assert_focus(&first, &tui);
}

#[test]
fn testHandleInputMovesFocus() {
    let tui = Tui::new(virtual_terminal());
    let focus_manager = tui.get_focus_manager();

    let first: WidgetRef = InputWidget::new();
    let second: WidgetRef = InputWidget::new();

    focus_manager.add(&first).add(&second);
    tui.set_focus(Some(&first));

    tui.handle_input(&KeySequenceParser::parse_keys("<F6>"));
    assert_focus(&second, &tui);

    tui.handle_input(&KeySequenceParser::parse_keys("<Shift+F6>"));
    assert_focus(&first, &tui);
}

#[test]
fn testCustomFocusKeybindings() {
    let keybindings = Keybindings::new(
        [
            ("focus_next".to_owned(), vec![key::TAB.to_owned()]),
            ("focus_previous".to_owned(), vec!["shift+tab".to_owned()]),
        ]
        .into(),
        None,
    )
    .unwrap();
    let tui = Tui::with(
        virtual_terminal(),
        TuiOptions {
            keybindings: Some(keybindings),
            ..TuiOptions::default()
        },
    )
    .unwrap();
    let focus_manager = tui.get_focus_manager();

    let first: WidgetRef = InputWidget::new();
    let second: WidgetRef = InputWidget::new();

    focus_manager.add(&first).add(&second);
    tui.set_focus(Some(&first));

    // Default F6 should no longer work
    tui.handle_input(&KeySequenceParser::parse_keys("<F6>"));
    assert_focus(&first, &tui);

    // Custom Tab binding should work
    tui.handle_input(&KeySequenceParser::parse_keys("<Tab>"));
    assert_focus(&second, &tui);

    // Custom Shift+Tab binding should work
    tui.handle_input(&KeySequenceParser::parse_keys("<Shift+Tab>"));
    assert_focus(&first, &tui);
}

#[test]
fn testFocusChangedEventProvidesPreviousWidget() {
    let tui = Tui::new(virtual_terminal());
    let focus_manager = tui.get_focus_manager();

    let first: WidgetRef = InputWidget::new();
    let second: WidgetRef = InputWidget::new();

    focus_manager.add(&first).add(&second);

    let received: Rc<RefCell<Option<FocusEvent>>> = Rc::new(RefCell::new(None));
    {
        let received = Rc::clone(&received);
        tui.add_listener(
            move |event: &mut FocusEvent| {
                received.replace(Some(event.clone()));
            },
            0,
        );
    }

    tui.set_focus(Some(&first));
    tui.set_focus(Some(&second));

    let received = received.take().unwrap();
    assert!(same_widget(&second, received.get_target()));
    assert!(same_widget(&first, received.get_previous().unwrap()));
}

fn inputs<const N: usize>() -> [Rc<InputWidget>; N] {
    std::array::from_fn(|_| InputWidget::new())
}

fn hidden() -> Rc<Style> {
    Rc::new(Style::new().with_hidden(true))
}

fn assert_input_focus(expected: &Rc<InputWidget>, tui: &Tui) {
    assert_focus(&(expected.clone() as WidgetRef), tui);
}

fn render_frame(tui: &Tui) {
    tui.request_render(false);
    tui.process_render().unwrap();
}

fn tui_with_styles(style_sheet: StyleSheet, terminal: Rc<RefCell<VirtualTerminal>>) -> Rc<Tui> {
    Tui::with(
        terminal,
        TuiOptions {
            style_sheet: Some(style_sheet),
            ..TuiOptions::default()
        },
    )
    .unwrap()
}

#[test]
fn testFocusNavigationSkipsHiddenWidgets() {
    let tui = tui_with_styles(
        StyleSheet::new([(".gone", Style::new().with_hidden(true))]),
        virtual_terminal(),
    );
    let all = inputs::<5>();
    let [first, by_style, by_class, by_parent, last] = &all;
    by_style.base().set_style(Some(hidden()));
    by_class.base().add_style_class("gone");
    let parent = ContainerWidget::new();
    parent.base().add_style_class("gone");
    let inner = ContainerWidget::new();
    inner.add(by_parent.clone());
    parent.add(inner);
    tui.add(first.clone())
        .add(by_style.clone())
        .add(by_class.clone())
        .add(parent)
        .add(last.clone());

    assert_input_focus(first, &tui);

    tui.handle_input(&KeySequenceParser::parse_keys("<F6>"));
    assert_input_focus(last, &tui);
    tui.handle_input(&KeySequenceParser::parse_keys("<F6>"));
    assert_input_focus(first, &tui);
    tui.handle_input(&KeySequenceParser::parse_keys("<Shift+F6>"));
    assert_input_focus(last, &tui);
    tui.handle_input(&KeySequenceParser::parse_keys("<Shift+F6>"));
    assert_input_focus(first, &tui);

    tui.handle_input(b"a");
    assert_eq!(
        [&b"a"[..], b"", b"", b"", b""].map(<[u8]>::to_vec),
        all.each_ref().map(|input| input.get_value())
    );
}

#[test]
fn testAutoFocusSkipsWidgetsHiddenWhenTheFrameIsRendered() {
    let tui = Tui::new(virtual_terminal());
    let [first, second, third] = inputs();
    first.base().set_style(Some(hidden()));
    tui.add(first.clone())
        .add(second.clone())
        .add(third.clone());

    // Styles can also be set after the widgets were added
    second.base().add_style_class("gone");
    tui.add_style_sheet(&StyleSheet::new([(
        ".gone",
        Style::new().with_hidden(true),
    )]));

    render_frame(&tui);

    assert_input_focus(&third, &tui);
    assert!(!first.as_focusable().unwrap().is_focused());
}

#[test]
fn testAutoFocusKeepsTheFirstWidgetShownBeforeTheFrameIsRendered() {
    let tui = Tui::new(virtual_terminal());
    let [first, second] = inputs();
    first.base().set_style(Some(hidden()));
    tui.add(first.clone()).add(second);
    first.base().set_style(None);

    render_frame(&tui);

    assert_input_focus(&first, &tui);
}

#[test]
fn testFocusMovesToAVisibleWidgetWhenTheFocusedOneIsRemoved() {
    let tui = Tui::new(virtual_terminal());
    let [first, second, third] = inputs();
    first.base().set_style(Some(hidden()));
    tui.add(first.clone())
        .add(second.clone())
        .add(third.clone());
    render_frame(&tui);
    assert_input_focus(&second, &tui);

    tui.remove(&(second as WidgetRef));
    render_frame(&tui);
    assert_input_focus(&third, &tui);

    // Shown before the next frame, the first widget keeps the focus it gets
    let third: WidgetRef = third;
    tui.remove(&third).add(third);
    first.base().set_style(None);
    render_frame(&tui);
    assert_input_focus(&first, &tui);
}

#[test]
fn testFocusMovesOnInTheSameFrameWhenTheFocusedWidgetBecomesHidden() {
    let terminal = Rc::new(RefCell::new(VirtualTerminal::new(20, 5, false)));
    let tui = tui_with_styles(
        StyleSheet::new([(
            format!("{}:focus", InputWidget::CLASS),
            Style::new().with_bold(true),
        )]),
        terminal.clone(),
    );
    let [first, second, third] = inputs();
    third.set_value("third");
    let parent = ContainerWidget::new();
    parent.add(second.clone());
    tui.add(first).add(parent.clone()).add(third.clone());
    tui.set_focus(Some(&(second.clone() as WidgetRef)));
    render_frame(&tui);
    assert_input_focus(&second, &tui);

    let events: Rc<RefCell<Vec<FocusEvent>>> = Rc::default();
    {
        let events = Rc::clone(&events);
        tui.add_listener(
            move |event: &mut FocusEvent| events.borrow_mut().push(event.clone()),
            0,
        );
    }
    parent.base().set_style(Some(hidden()));
    terminal.borrow_mut().clear_output();
    render_frame(&tui);

    assert_input_focus(&third, &tui);
    {
        let events = events.borrow();
        let [event] = &events[..] else {
            panic!("expected one event");
        };
        assert!(same_widget(
            &(second as WidgetRef),
            event.get_previous().unwrap()
        ));
        assert!(same_widget(&(third as WidgetRef), event.get_target()));
    }
    assert_contains("\x1b[1m", terminal.borrow().get_output());

    // Nothing is left to draw
    terminal.borrow_mut().clear_output();
    tui.process_render().unwrap();
    assert_eq!(b"", terminal.borrow().get_output());
}

#[test]
fn testTheFocusStaysWhileAllWidgetsAreHidden() {
    let tui = Tui::new(virtual_terminal());
    let [first, second] = inputs();
    let form = ContainerWidget::new();
    form.add(first).add(second.clone());
    tui.add(form.clone());
    tui.set_focus(Some(&(second.clone() as WidgetRef)));
    render_frame(&tui);
    form.base().set_style(Some(hidden()));
    render_frame(&tui);

    tui.handle_input(&KeySequenceParser::parse_keys("<F6>"));
    tui.handle_input(&KeySequenceParser::parse_keys("<Shift+F6>"));
    assert_input_focus(&second, &tui);

    // The application can still be cancelled
    let cancelled = Rc::new(Cell::new(false));
    {
        let cancelled = Rc::clone(&cancelled);
        second.on_cancel(move |_: &mut CancelEvent| cancelled.set(true));
    }
    tui.handle_input(b"\x03");
    assert!(cancelled.get());

    let visible = InputWidget::new();
    tui.add(visible.clone());
    render_frame(&tui);
    assert_input_focus(&visible, &tui);
}

#[test]
fn testExplicitFocusOnAHiddenWidgetIsKeptUntilItIsShownAndHiddenAgain() {
    let tui = Tui::new(virtual_terminal());
    let [first, second] = inputs();
    second.base().set_style(Some(hidden()));
    tui.add(first.clone()).add(second.clone());
    tui.set_focus(Some(&(second.clone() as WidgetRef)));

    for (style, expected) in [
        (Some(hidden()), &second),
        (None, &second),
        (Some(hidden()), &first),
    ] {
        second.base().set_style(style);
        render_frame(&tui);
        assert_input_focus(expected, &tui);
    }
}

#[test]
fn testExplicitFocusIsKeptOnAWidgetHiddenByABreakpoint() {
    let mut style_sheet = StyleSheet::default();
    style_sheet.add_breakpoint(80, ".side", Style::new().with_hidden(true));
    let tui = tui_with_styles(
        style_sheet,
        Rc::new(RefCell::new(VirtualTerminal::new(100, 24, false))),
    );
    let [first, side] = inputs();
    side.base().add_style_class("side");
    tui.add(first).add(side.clone());
    tui.set_focus(Some(&(side.clone() as WidgetRef)));

    render_frame(&tui);
    assert_input_focus(&side, &tui);
}

#[test]
fn testFocusSetByAListenerOfTheAutomaticFocusIsKept() {
    let tui = Tui::new(virtual_terminal());
    let [first, keys] = inputs();
    keys.base().set_style(Some(hidden()));
    {
        let weak_tui = Rc::downgrade(&tui);
        let first: WidgetRef = first.clone();
        let keys: WidgetRef = keys.clone();
        tui.add_listener(
            move |event: &mut FocusEvent| {
                if same_widget(&first, event.get_target()) {
                    weak_tui.upgrade().unwrap().set_focus(Some(&keys));
                }
            },
            0,
        );
    }
    tui.add(first).add(keys.clone());

    render_frame(&tui);
    assert_input_focus(&keys, &tui);
}
