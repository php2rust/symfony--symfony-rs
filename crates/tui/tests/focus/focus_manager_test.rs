//! Upstream: symfony/tui Tests/Focus/FocusManagerTest.php

use std::cell::RefCell;
use std::rc::Rc;

use php2rs_rustfony_tui::event::FocusEvent;
use php2rs_rustfony_tui::input::{Keybindings, key};
use php2rs_rustfony_tui::terminal::VirtualTerminal;
use php2rs_rustfony_tui::widget::{InputWidget, WidgetRef, same_widget};
use php2rs_rustfony_tui::{Tui, TuiOptions};

use crate::key_sequence_parser::KeySequenceParser;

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
