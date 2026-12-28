//! Upstream: symfony/tui Tests/Widget/SettingsListTest.php

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use php2rs_rustfony_tui::Tui;
use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::event::{CancelEvent, EventClass, SelectEvent, SettingChangeEvent};
use php2rs_rustfony_tui::input::{Bindings, Keybindings};
use php2rs_rustfony_tui::render::{RenderContext, Renderer, WidgetRendererInterface};
use php2rs_rustfony_tui::style::{Padding, Style};
use php2rs_rustfony_tui::terminal::VirtualTerminal;
use php2rs_rustfony_tui::widget::setting_item::SubmenuDone;
use php2rs_rustfony_tui::widget::{
    SelectItem, SelectListWidget, SettingItem, SettingsListWidget, Widget, WidgetRef, same_widget,
};
use rstest::rstest;

/// `$widget->render(new RenderContext($columns, $rows))`.
fn render(widget: &SettingsListWidget, columns: i64, rows: i64) -> Vec<Vec<u8>> {
    widget.render(&RenderContext::new(columns, rows)).unwrap()
}

/// `array_map(AnsiUtils::stripAnsiCodes(...), $lines)`.
fn strip_all(lines: &[Vec<u8>]) -> Vec<Vec<u8>> {
    lines
        .iter()
        .map(|line| AnsiUtils::strip_ansi_codes(line))
        .collect()
}

/// Byte strings from literals.
fn bytes(lines: &[&str]) -> Vec<Vec<u8>> {
    lines.iter().map(|line| line.as_bytes().to_vec()).collect()
}

/// `new Keybindings($bindings)`.
fn keybindings(bindings: &[(&str, Vec<&str>)]) -> Rc<Keybindings> {
    let bindings: Bindings = bindings
        .iter()
        .map(|(action, keys)| {
            (
                (*action).to_owned(),
                keys.iter().map(|&key| key.to_owned()).collect(),
            )
        })
        .collect();
    Rc::new(Keybindings::new(bindings, None).unwrap())
}

#[test]
fn testRenderShowsItems() {
    let widget = SettingsListWidget::new(create_items());
    let lines = render(&widget, 80, 24);

    crate::support::assert_contains("Theme", &lines[0]);
}

#[rstest]
#[case::fits("Color theme", 20, &["  Color theme"])]
#[case::longer_than_a_row("The color theme of the terminal", 20, &["  The color theme of", "  the terminal"])]
#[case::line_breaks("one\ntwo\r\nthree", 20, &["  one", "  two", "  three"])]
#[case::narrower_than_the_indent(&"ab ".repeat(20), 2, &[])]
fn testDescriptionIsWrapped(
    #[case] description: &str,
    #[case] columns: i64,
    #[case] expected: &[&str],
) {
    let widget = SettingsListWidget::new(vec![
        SettingItem::new("a", "A", "x").with_description(description),
        SettingItem::new("b", "B", "y"),
    ]);
    let lines = render(&widget, columns, 24);

    // Without the setting above, and the other setting and the hint below
    assert_eq!(bytes(expected), strip_all(&lines[1..lines.len() - 2]));
    for line in &lines {
        assert!(i64::try_from(AnsiUtils::visible_width(line)).unwrap() <= columns);
    }
}

#[test]
fn testEachRowOfTheDescriptionIsStyled() {
    let (widget, _tui) = create_with_tui(Some(SettingsListWidget::new(vec![
        SettingItem::new("a", "A", "x").with_description("one\ntwo"),
    ])));

    assert_eq!(
        bytes(&["  \x1b[90mone\x1b[39m", "  \x1b[90mtwo\x1b[39m"]),
        render(&widget, 20, 24)[1..3].to_vec()
    );
}

#[rstest]
#[case::default_keys(vec![], "  ↑↓ Navigate  Enter/Space Activate  Esc Cancel")]
#[case::other_keys(
    vec![("select_up", vec!["k", "up"]), ("select_down", vec!["j", "down"]), ("select_confirm", vec!["ctrl+y"]), ("select_cancel", vec!["f10"])],
    "  K/J Navigate  Ctrl+Y/Space Activate  F10 Cancel"
)]
#[case::space_to_confirm(vec![("select_confirm", vec!["space"])], "  ↑↓ Navigate  Space Activate  Esc Cancel")]
#[case::actions_without_a_key(vec![("select_confirm", vec![]), ("select_cancel", vec![])], "  ↑↓ Navigate  Space Activate")]
fn testHintNamesTheConfiguredKeys(
    #[case] bindings: Vec<(&str, Vec<&str>)>,
    #[case] expected_hint: &str,
) {
    let widget = SettingsListWidget::new(create_items());
    widget.set_keybindings(Some(keybindings(&bindings)));
    let lines = render(&widget, 80, 24);

    assert_eq!(
        expected_hint.as_bytes(),
        AnsiUtils::strip_ansi_codes(lines.last().unwrap())
    );
}

#[test]
fn testChangingTheKeysRendersTheHintAgain() {
    let widget = SettingsListWidget::new(create_items());
    let widget_ref: WidgetRef = widget.clone();
    let renderer = Renderer::new();
    renderer
        .render_widget_lines(&widget_ref, &RenderContext::new(80, 24))
        .unwrap()
        .to_array();

    widget.set_keybindings(Some(keybindings(&[("select_cancel", vec!["f10"])])));
    let lines = renderer
        .render_widget_lines(&widget_ref, &RenderContext::new(80, 24))
        .unwrap()
        .to_array();

    assert_eq!(
        "  ↑↓ Navigate  Enter/Space Activate  F10 Cancel".as_bytes(),
        AnsiUtils::strip_ansi_codes(lines.last().unwrap())
    );
}

#[test]
fn testCycleValueRight() {
    let (widget, _tui) = create_with_tui(None);

    assert_eq!(Some(b"dark".to_vec()), widget.get_value("theme"));

    // Right arrow cycles forward
    widget.handle_input(b"\x1b[C");

    assert_eq!(Some(b"auto".to_vec()), widget.get_value("theme"));
}

#[test]
fn testCycleValueLeft() {
    let (widget, _tui) = create_with_tui(None);

    assert_eq!(Some(b"dark".to_vec()), widget.get_value("theme"));

    // Left arrow cycles backward
    widget.handle_input(b"\x1b[D");

    assert_eq!(Some(b"light".to_vec()), widget.get_value("theme"));
}

#[test]
fn testOnChangeCallback() {
    let (widget, tui) = create_with_tui(None);

    let changed_id: Rc<RefCell<Option<String>>> = Rc::default();
    let changed_value: Rc<RefCell<Option<Vec<u8>>>> = Rc::default();
    {
        let (changed_id, changed_value) = (changed_id.clone(), changed_value.clone());
        tui.add_listener(
            move |e: &mut SettingChangeEvent| {
                changed_id.replace(Some(e.get_id().to_owned()));
                changed_value.replace(Some(e.get_value().to_vec()));
            },
            0,
        );
    }

    // Cycle theme value
    widget.handle_input(b"\x1b[C");

    assert_eq!(Some("theme".to_owned()), *changed_id.borrow());
    assert_eq!(Some(b"auto".to_vec()), *changed_value.borrow());
}

#[test]
fn testOnCancelCallback() {
    let (widget, tui) = create_with_tui(None);

    let cancelled = Rc::new(Cell::new(false));
    {
        let cancelled = cancelled.clone();
        tui.add_listener(move |_e: &mut CancelEvent| cancelled.set(true), 0);
    }

    // Escape
    widget.handle_input(b"\x1b");

    assert!(cancelled.get());
}

#[test]
fn testNavigateDown() {
    let (widget, _tui) = create_with_tui(None);

    // Navigate down
    widget.handle_input(b"\x1b[B");

    // Cycle the now-selected item (Font Size)
    widget.handle_input(b"\x1b[C");

    assert_eq!(Some(b"large".to_vec()), widget.get_value("fontSize"));
}

#[test]
fn testSubmenuRenderedThroughRenderer() {
    // Create a settings widget with a submenu that has a border
    let submenu_widget: Rc<RefCell<Option<WidgetRef>>> = Rc::default();
    let items = {
        let submenu_widget = submenu_widget.clone();
        vec![SettingItem::new("model", "Model", "gpt-4").with_submenu(
            move |_current_value: &[u8], _on_done: SubmenuDone| -> WidgetRef {
                let list = SelectListWidget::with(
                    vec![
                        SelectItem::new("gpt-4", "GPT-4"),
                        SelectItem::new("claude", "Claude"),
                    ],
                    5,
                    false,
                    None,
                );

                // Events are wired by SettingsListWidget via the dispatcher

                // Add a border to the submenu to verify it's applied through the Renderer
                list.base().set_style(Some(Rc::new(
                    Style::new().with_padding(Padding::new(1, 2, 1, 2)),
                )));

                let list: WidgetRef = list;
                submenu_widget.replace(Some(list.clone()));

                list
            },
        )]
    };

    let widget = SettingsListWidget::new(items);
    let (widget, _tui) = create_with_tui(Some(widget));

    // Activate the submenu
    widget.handle_input(b"\r");

    // Verify the submenu is now a child
    assert_eq!(1, widget.all().len());
    assert!(same_widget(
        submenu_widget.borrow().as_ref().unwrap(),
        &widget.all()[0]
    ));

    // Render through the Renderer (which applies chrome)
    let renderer = Renderer::new();
    let widget_ref: WidgetRef = widget;
    let lines = renderer
        .render_widget_lines(&widget_ref, &RenderContext::new(60, 20))
        .unwrap()
        .to_array();

    // The submenu's padding should have been applied by the Renderer.
    // Without the fix, render() would call submenu->render() directly,
    // skipping the Renderer pipeline and its chrome application.
    // With padding (top: 1, left: 2), the first line should be blank padding
    // and content lines should have left padding
    let first_non_empty = lines
        .iter()
        .position(|line| !AnsiUtils::strip_ansi_codes(line).trim_ascii().is_empty());

    // With top padding of 1, the first non-empty line should be at index 1 or later
    assert!(
        first_non_empty.is_some_and(|i| i >= 1),
        "Submenu padding should be applied by the Renderer"
    );
}

#[test]
fn testSubmenuCloseSetsChildrenEmpty() {
    let on_done_callback: Rc<RefCell<Option<SubmenuDone>>> = Rc::default();
    let items = {
        let on_done_callback = on_done_callback.clone();
        vec![SettingItem::new("model", "Model", "gpt-4").with_submenu(
            move |_current_value: &[u8], on_done: SubmenuDone| -> WidgetRef {
                on_done_callback.replace(Some(on_done));

                // Events are wired by SettingsListWidget via the dispatcher

                SelectListWidget::with(vec![SelectItem::new("gpt-4", "GPT-4")], 5, false, None)
            },
        )]
    };

    let widget = SettingsListWidget::new(items);
    let (widget, _tui) = create_with_tui(Some(widget));

    // Open submenu
    widget.handle_input(b"\r");
    assert_eq!(1, widget.all().len());

    // Close submenu via callback
    let on_done = on_done_callback.borrow().clone().unwrap();
    on_done(None);
    assert!(widget.all().is_empty());
}

#[test]
fn testDetachClearsActiveSubmenu() {
    let items = vec![SettingItem::new("model", "Model", "gpt-4").with_submenu(
        |_current_value: &[u8], _on_done: SubmenuDone| -> WidgetRef {
            // Events are wired by SettingsListWidget via the dispatcher

            SelectListWidget::with(
                vec![
                    SelectItem::new("gpt-4", "GPT-4"),
                    SelectItem::new("claude", "Claude"),
                ],
                5,
                false,
                None,
            )
        },
    )];

    let widget = SettingsListWidget::new(items);
    let (widget, tui) = create_with_tui(Some(widget));

    // Open submenu
    widget.handle_input(b"\r");
    assert_eq!(1, widget.all().len());

    // Detach the settings widget (simulating overlay close)
    let widget_ref: WidgetRef = widget.clone();
    tui.remove(&widget_ref);

    // The active submenu reference should be cleared
    assert!(widget.all().is_empty());
}

#[test]
fn testSubmenuListenersCleanedUpOnDetach() {
    let items = vec![SettingItem::new("model", "Model", "gpt-4").with_submenu(
        |_current_value: &[u8], _on_done: SubmenuDone| -> WidgetRef {
            SelectListWidget::with(
                vec![
                    SelectItem::new("gpt-4", "GPT-4"),
                    SelectItem::new("claude", "Claude"),
                ],
                5,
                false,
                None,
            )
        },
    )];

    let widget = SettingsListWidget::new(items);
    let (widget, tui) = create_with_tui(Some(widget));

    let dispatcher = tui.get_event_dispatcher();

    let select_before = dispatcher.get_listeners(SelectEvent::CLASS);
    let cancel_before = dispatcher.get_listeners(CancelEvent::CLASS);

    // Open submenu; adds listeners to global dispatcher
    widget.handle_input(b"\r");
    assert_eq!(
        select_before.len() + 1,
        dispatcher.get_listeners(SelectEvent::CLASS).len()
    );
    assert_eq!(
        cancel_before.len() + 1,
        dispatcher.get_listeners(CancelEvent::CLASS).len()
    );

    // Detach the settings widget while submenu is open
    let widget_ref: WidgetRef = widget;
    tui.remove(&widget_ref);

    // Submenu listeners should be cleaned up
    assert_eq!(
        select_before.len(),
        dispatcher.get_listeners(SelectEvent::CLASS).len()
    );
    assert_eq!(
        cancel_before.len(),
        dispatcher.get_listeners(CancelEvent::CLASS).len()
    );
}

#[test]
fn testALabelOrValueWithLineBreaksStaysOnItsRow() {
    let widget = SettingsListWidget::new(vec![
        SettingItem::new("a", "one\r\ntwo", "three\nfour"),
        SettingItem::new("b", "five\nsix", "seven"),
    ]);
    let lines = strip_all(&render(&widget, 30, 24));

    assert_eq!(3, lines.len());
    assert_eq!("→ one two         three four".as_bytes(), lines[0]);
    assert_eq!(b"  five six             seven".to_vec(), lines[1]);
}

#[test]
fn testUpdateValue() {
    let widget = SettingsListWidget::new(create_items());

    widget.update_value("theme", b"auto");

    assert_eq!(Some(b"auto".to_vec()), widget.get_value("theme"));
}

#[test]
fn testGetValueReturnsNullForUnknownId() {
    let widget = SettingsListWidget::new(create_items());

    assert_eq!(None, widget.get_value("nonexistent"));
}

/// `createItems()`.
fn create_items() -> Vec<SettingItem> {
    vec![
        SettingItem::new("theme", "Theme", "dark")
            .with_description("Color theme")
            .with_values(["light", "dark", "auto"]),
        SettingItem::new("fontSize", "Font Size", "medium")
            .with_values(["small", "medium", "large"]),
    ]
}

/// `createWithTui()`.
fn create_with_tui(widget: Option<Rc<SettingsListWidget>>) -> (Rc<SettingsListWidget>, Rc<Tui>) {
    let terminal = Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false)));
    let tui = Tui::new(terminal);
    let widget = widget.unwrap_or_else(|| SettingsListWidget::new(create_items()));
    tui.add(widget.clone());

    (widget, tui)
}

/// A setting can hold a value that is not one of the ones it offers --
/// `SettingItem` takes the current value independently of the list, and
/// `updateValue()` accepts anything.
#[test]
fn testCyclingFromAValueThatIsNotInTheList() {
    assert_eq!(
        b"light".to_vec(),
        cycle_from_custom_value(b"\x1b[C"),
        "Right steps onto the first value."
    );
    assert_eq!(
        b"dark".to_vec(),
        cycle_from_custom_value(b"\x1b[D"),
        "Left steps onto the last value."
    );
    assert_eq!(
        b"light".to_vec(),
        cycle_from_custom_value(b"\r"),
        "Enter agrees with Right."
    );
}

#[test]
fn testCyclingFromTheFirstValueIsUnchanged() {
    let item = SettingItem::new("theme", "Theme", "light").with_values(["light", "dark"]);
    let widget = SettingsListWidget::new(vec![item]);

    widget.handle_input(b"\x1b[C");
    assert_eq!(Some(b"dark".to_vec()), widget.get_value("theme"));

    widget.handle_input(b"\x1b[D");
    assert_eq!(Some(b"light".to_vec()), widget.get_value("theme"));
}

/// `cycleFromCustomValue()`.
fn cycle_from_custom_value(key: &[u8]) -> Vec<u8> {
    let item = SettingItem::new("theme", "Theme", "custom").with_values(["light", "dark"]);
    let widget = SettingsListWidget::new(vec![item]);
    widget.handle_input(key);

    widget.get_value("theme").unwrap()
}
