//! Upstream: symfony/tui Tests/Widget/KeyBindingWidgetTest.php

use std::cell::RefCell;
use std::rc::Rc;

use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::input::{Bindings, Keybindings, key};
use php2rs_rustfony_tui::render::RenderContext;
use php2rs_rustfony_tui::style::{Style, StyleSheet};
use php2rs_rustfony_tui::terminal::VirtualTerminal;
use php2rs_rustfony_tui::widget::{
    AbstractWidget, FocusableInterface, FocusableTrait, InputCallback, KeyBindingWidget,
    KeybindingLabels, KeybindingsTrait, Lines, Widget,
};
use php2rs_rustfony_tui::{Result, Tui, TuiOptions};

use crate::support::{assert_contains, assert_not_contains, position, show};

/// `new Keybindings($bindings)`, with one key for each action.
fn keybindings(bindings: &[(&str, &str)]) -> Keybindings {
    let bindings: Bindings = bindings
        .iter()
        .map(|&(action, key)| (action.to_owned(), vec![key.to_owned()]))
        .collect();
    Keybindings::new(bindings, None).unwrap()
}

fn labels(labels: &[(&str, &str)]) -> KeybindingLabels {
    labels
        .iter()
        .map(|&(action, label)| (action.to_owned(), label.to_owned()))
        .collect()
}

/// `$widget->setGlobalKeybindings(new Keybindings($bindings), $labels)`.
fn set_globals(widget: &KeyBindingWidget, bindings: &[(&str, &str)], names: &[(&str, &str)]) {
    widget.set_global_keybindings(&keybindings(bindings), Some(&labels(names)));
}

/// The globals of most tests: Ctrl+C quits.
fn set_quit(widget: &KeyBindingWidget) {
    set_globals(widget, &[("quit", "ctrl+c")], &[("quit", "Quit")]);
}

fn render(widget: &KeyBindingWidget, columns: i64) -> Lines {
    widget.render(&RenderContext::new(columns, 10)).unwrap()
}

fn render_stripped(widget: &KeyBindingWidget, columns: i64) -> Vec<String> {
    render(widget, columns)
        .iter()
        .map(|line| show(AnsiUtils::strip_ansi_codes(line)))
        .collect()
}

fn assert_fits(lines: &[Vec<u8>], columns: usize) {
    for line in lines {
        assert!(AnsiUtils::visible_width(line) <= columns);
    }
}

fn tui() -> Rc<Tui> {
    Tui::new(Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false))))
}

/// `StubFocusableWidget`. With `label_on_input`, the anonymous class whose
/// `handleInput()` changes the labels.
struct StubFocusableWidget {
    base: AbstractWidget,
    focusable: FocusableTrait,
    keybindings: KeybindingsTrait,
    label_on_input: Option<KeybindingLabels>,
}

impl StubFocusableWidget {
    const CLASS: &'static str = "Symfony\\Component\\Tui\\Tests\\Widget\\StubFocusableWidget";

    fn new(bindings: &[(&str, &str)], names: Option<&[(&str, &str)]>) -> Rc<Self> {
        Self::with_label_on_input(bindings, names, None)
    }

    fn with_label_on_input(
        bindings: &[(&str, &str)],
        names: Option<&[(&str, &str)]>,
        label_on_input: Option<KeybindingLabels>,
    ) -> Rc<Self> {
        let stub = AbstractWidget::share(Self {
            base: AbstractWidget::new(&[Self::CLASS]),
            focusable: FocusableTrait::default(),
            keybindings: KeybindingsTrait::default(),
            label_on_input,
        });
        stub.set_keybindings(Some(Rc::new(keybindings(bindings))));
        stub.set_keybinding_labels(names.map(labels));
        stub
    }
}

impl Widget for StubFocusableWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        Ok(Vec::new())
    }

    fn as_focusable(&self) -> Option<&dyn FocusableInterface> {
        Some(self)
    }
}

impl FocusableInterface for StubFocusableWidget {
    fn is_focused(&self) -> bool {
        self.focusable.is_focused()
    }

    fn set_focused(&self, focused: bool) {
        self.focusable.set_focused(&self.base, focused);
    }

    fn on_input(&self, callback: Option<InputCallback>) {
        self.keybindings.on_input(callback);
    }

    fn handle_input(&self, _data: &[u8]) {
        if let Some(labels) = &self.label_on_input {
            self.set_keybinding_labels(Some(labels.clone()));
        }
    }

    fn get_keybindings(&self) -> Keybindings {
        self.keybindings
            .get_keybindings(&self.base, Bindings::default())
    }

    fn set_keybindings(&self, keybindings: Option<Rc<Keybindings>>) {
        self.keybindings.set_keybindings(&self.base, keybindings);
    }

    fn get_keybinding_labels(&self) -> KeybindingLabels {
        self.keybindings.get_keybinding_labels().unwrap_or_default()
    }

    fn set_keybinding_labels(&self, labels: Option<KeybindingLabels>) {
        self.keybindings.set_keybinding_labels(&self.base, labels);
    }
}

/// What `createWithTui()` makes, with the application, which the test keeps.
struct Attached {
    widget: Rc<KeyBindingWidget>,
    stub: Rc<StubFocusableWidget>,
    _tui: Rc<Tui>,
}

fn attach(tui: Rc<Tui>, stub: Rc<StubFocusableWidget>) -> Attached {
    let widget = KeyBindingWidget::new();

    tui.add(stub.clone()); // added first: gets focus
    tui.add(widget.clone()); // its onAttach() sees the stub as focused, and populates the items

    Attached {
        widget,
        stub,
        _tui: tui,
    }
}

fn create_with_tui(bindings: &[(&str, &str)], names: &[(&str, &str)]) -> Attached {
    attach(tui(), StubFocusableWidget::new(bindings, Some(names)))
}

fn move_up(label: &str) -> Attached {
    create_with_tui(&[("move_up", key::UP)], &[("move_up", label)])
}

fn action_a() -> Attached {
    create_with_tui(&[("a", "a")], &[("a", "Action A")])
}

// --- Render: empty state ---

#[test]
fn testRenderEmptyReturnsNoLines() {
    assert_eq!(Lines::new(), render(&KeyBindingWidget::new(), 80));
}

#[test]
fn testActionsWithoutKeysAreSkipped() {
    let widget = KeyBindingWidget::new();
    let without_keys = Bindings::from_iter([("quit".to_owned(), Vec::new())]);
    widget.set_global_keybindings(
        &Keybindings::new(without_keys, None).unwrap(),
        Some(&labels(&[("quit", "Quit")])),
    );

    assert_eq!(Lines::new(), render(&widget, 80));
}

// --- Render: globals only ---

#[test]
fn testRenderGlobalItemsOnly() {
    let widget = KeyBindingWidget::new();
    set_quit(&widget);

    let lines = render_stripped(&widget, 80);
    assert_eq!(1, lines.len());
    assert_contains("Quit", &lines[0]);
    assert_contains("Ctrl+C", &lines[0]);
}

#[test]
fn testGlobalsOnlyLineIsRightAnchored() {
    let widget = KeyBindingWidget::new();
    set_quit(&widget);

    let lines = render_stripped(&widget, 40);
    assert_eq!(1, lines.len());
    assert_eq!(40, AnsiUtils::visible_width(lines[0].as_bytes()));
    assert!(lines[0].ends_with("Quit"));
}

// --- Render: focused items only ---

#[test]
fn testRenderFocusedItemsOnly() {
    let f = move_up("Move Up");

    let lines = render_stripped(&f.widget, 80);
    assert_eq!(1, lines.len());
    assert_contains("Move Up", &lines[0]);
    assert_contains("▲", &lines[0]);
}

// --- Render: both groups on one line ---

#[test]
fn testRenderBothGroupsOnOneLine() {
    let f = move_up("Move Up");
    set_quit(&f.widget);

    let lines = render_stripped(&f.widget, 80);
    assert_eq!(1, lines.len());
    assert_contains("Move Up", &lines[0]);
    assert_contains("│", &lines[0]);
    assert_contains("Quit", &lines[0]);
}

#[test]
fn testGlobalsAreRightAligned() {
    let f = move_up("Up");
    set_quit(&f.widget);

    let lines = render_stripped(&f.widget, 40);
    assert_eq!(1, lines.len());
    // Globals appear after focused items in the line
    assert!(position(&lines[0], "Quit").unwrap() > position(&lines[0], "Up").unwrap());
}

// --- Render: wrapping ---

/// The first `count` of eight actions, `a` to `h`, with their labels.
fn many_actions(count: usize) -> Attached {
    let bindings = ["a", "b", "c", "d", "e", "f", "g", "h"].map(|key| (key, key));
    let names = [
        ("a", "Action A"),
        ("b", "Action B"),
        ("c", "Action C"),
        ("d", "Action D"),
        ("e", "Action E"),
        ("f", "Action F"),
        ("g", "Action G"),
        ("h", "Action H"),
    ];
    let f = create_with_tui(&bindings[..count], &names[..count]);
    set_quit(&f.widget);
    f
}

#[test]
fn testFocusedItemsWrapToMultipleLines() {
    let f = many_actions(8);

    let lines = render_stripped(&f.widget, 40);
    assert!(lines.len() > 1);
    assert_contains("Quit", lines.last().unwrap());
}

#[test]
fn testGlobalsOnOwnLineWhenLastLineFull() {
    let f = create_with_tui(
        &[("a", "a"), ("b", "b"), ("c", "c")],
        &[
            ("a", "Action A Long"),
            ("b", "Action B Long"),
            ("c", "Action C Long"),
        ],
    );
    set_globals(
        &f.widget,
        &[("quit", "ctrl+c"), ("help", "?"), ("save", "ctrl+s")],
        &[("quit", "Quit"), ("help", "Help"), ("save", "Save")],
    );

    let lines = render_stripped(&f.widget, 20);
    assert_contains("Quit", lines.last().unwrap());
}

// --- Width constraints ---

#[test]
fn testLinesNeverExceedColumns() {
    let f = many_actions(7);

    assert_fits(&render(&f.widget, 30), 30);
}

#[test]
fn testUnicodeKeyLabelsCountedCorrectly() {
    let f = move_up("Up");
    f.widget.set_key_labels(Some(labels(&[(key::UP, "▲▲")])));

    assert_fits(&render(&f.widget, 20), 20);
}

#[test]
fn testItemsWiderThanColumnsAreClamped() {
    let f = move_up("A Focused Action Label Wider Than The Terminal");
    set_globals(
        &f.widget,
        &[("quit", "ctrl+c")],
        &[("quit", "A Global Label Wider Than The Terminal")],
    );

    let lines = render(&f.widget, 20);
    assert_ne!(0, lines.len());
    assert_fits(&lines, 20);
}

// --- Gap ---

#[test]
fn testSetGapChangesSpacingBetweenItems() {
    let f = create_with_tui(&[("a", "a"), ("b", "b")], &[("a", "A"), ("b", "B")]);
    f.widget.set_gap(4);

    // The two items should have 4 spaces between them
    assert_contains("A    ", &render_stripped(&f.widget, 80)[0]);
}

// --- Separator ---

#[test]
fn testSeparatorAbsentWhenNoGlobals() {
    let f = action_a();

    assert_not_contains("│", &render_stripped(&f.widget, 80)[0]);
}

#[test]
fn testSetSeparatorChangesCharacter() {
    let f = action_a();
    set_globals(&f.widget, &[("quit", "q")], &[("quit", "Quit")]);
    f.widget.set_separator(" | ");

    let lines = render_stripped(&f.widget, 80);
    assert_contains("|", &lines[0]);
    assert_not_contains("│", &lines[0]);
}

#[test]
fn testSetSeparatorEmptyHidesIt() {
    let f = action_a();
    set_globals(&f.widget, &[("quit", "q")], &[("quit", "Quit")]);
    f.widget.set_separator("");

    assert_not_contains("│", &render_stripped(&f.widget, 80)[0]);
}

// --- setGlobalKeybindings() ---

#[test]
fn testGlobalKeybindingsWithExplicitLabels() {
    let widget = KeyBindingWidget::new();
    set_globals(
        &widget,
        &[("quit", "ctrl+c"), ("help", "?")],
        &[("quit", "Quit"), ("help", "Help")],
    );

    let lines = render_stripped(&widget, 80);
    assert_contains("Quit", &lines[0]);
    assert_contains("Help", &lines[0]);
}

#[test]
fn testGlobalKeybindingsWithHumanizedLabels() {
    let widget = KeyBindingWidget::new();
    widget.set_global_keybindings(
        &keybindings(&[("move_up", key::UP), ("page_down", key::PAGE_DOWN)]),
        None,
    );

    let lines = render_stripped(&widget, 80);
    assert_contains("Move Up", &lines[0]);
    assert_contains("Page Down", &lines[0]);
}

#[test]
fn testGlobalKeybindingsSkipsUnknownActions() {
    let widget = KeyBindingWidget::new();
    set_globals(
        &widget,
        &[("quit", "ctrl+c")],
        &[("quit", "Quit"), ("nonexistent", "Ghost")],
    );

    assert_not_contains("Ghost", render_stripped(&widget, 80).concat());
}

#[test]
fn testALabelWithLineBreaksStaysOnItsRow() {
    let f = move_up("Move\r\nUp");
    set_globals(&f.widget, &[("quit", "ctrl+q")], &[("quit", "Qu\nit")]);
    f.widget
        .set_key_labels(Some(labels(&[(key::UP, "Arrow\n\nUp")])));

    assert_eq!(
        vec![format!(
            " Arrow Up  Move Up{} │  Ctrl+Q  Qu it",
            " ".repeat(25)
        )],
        render_stripped(&f.widget, 60)
    );
}

// --- setKeyLabels() ---

#[test]
fn testKeyLabelOverrideAppearsInRender() {
    let f = move_up("Move Up");
    f.widget
        .set_key_labels(Some(labels(&[(key::UP, "CUSTOM-UP")])));

    let lines = render_stripped(&f.widget, 80);
    assert_contains("CUSTOM-UP", &lines[0]);
    assert_not_contains("▲", &lines[0]);
}

#[test]
fn testSetKeyLabelsNullRevertsToDefaults() {
    let f = move_up("Move Up");
    f.widget
        .set_key_labels(Some(labels(&[(key::UP, "CUSTOM-UP")])));
    f.widget.set_key_labels(None);

    let lines = render_stripped(&f.widget, 80);
    assert_contains("▲", &lines[0]);
    assert_not_contains("CUSTOM-UP", &lines[0]);
}

// --- setKeybindingLabels() on focused widget ---

#[test]
fn testExplicitKeybindingLabelsOnFocusedWidget() {
    let f = move_up("Monter");

    let lines = render_stripped(&f.widget, 80);
    assert_contains("Monter", &lines[0]);
    assert_not_contains("Move Up", &lines[0]);
}

#[test]
fn testSetKeybindingLabelsNullRevertsToDefaults() {
    // No labels: the action names are humanized
    let f = attach(
        tui(),
        StubFocusableWidget::new(&[("move_up", key::UP)], None),
    );

    assert_contains("Move Up", &render_stripped(&f.widget, 80)[0]);
}

#[test]
fn testLabelChangeOnFocusedWidgetAppearsOnNextRender() {
    let f = move_up("Move Up");

    assert_contains("Move Up", &render_stripped(&f.widget, 80)[0]);

    f.stub
        .set_keybinding_labels(Some(labels(&[("move_up", "Monter")])));
    f.widget.before_render();

    let lines = render_stripped(&f.widget, 80);
    assert_contains("Monter", &lines[0]);
    assert_not_contains("Move Up", &lines[0]);
}

#[test]
fn testLabelsChangedAfterFocusReachTheScreen() {
    let terminal = Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false)));
    let tui = Tui::new(terminal.clone());

    tui.add(StubFocusableWidget::with_label_on_input(
        &[("move_up", key::UP)],
        Some(&[("move_up", "Move Up")]),
        Some(labels(&[("move_up", "Monter")])),
    ));
    tui.add(KeyBindingWidget::new());
    tui.start();
    tui.process_render().unwrap();
    assert_contains("Move Up", terminal.borrow_mut().consume_output());

    tui.handle_input(b"r");
    tui.process_render().unwrap();

    assert_contains("Monter", terminal.borrow_mut().consume_output());
}

// --- Focus integration ---

#[test]
fn testInitialFocusedWidgetPopulatesItemsOnAttach() {
    let f = move_up("Move Up");

    assert_ne!(0, render_stripped(&f.widget, 80).len());
}

/// Two focusable widgets with one action each, and the bar.
fn two_actions() -> (Rc<Tui>, Rc<KeyBindingWidget>) {
    let tui = tui();
    let widget = KeyBindingWidget::new();

    tui.add(StubFocusableWidget::new(
        &[("action_a", "a")],
        Some(&[("action_a", "Action A")]),
    ));
    tui.add(StubFocusableWidget::new(
        &[("action_b", "b")],
        Some(&[("action_b", "Action B")]),
    ));
    tui.add(widget.clone());
    (tui, widget)
}

#[test]
fn testUpdatesOnFocusChange() {
    let (tui, widget) = two_actions();

    assert_contains("Action A", render_stripped(&widget, 80).concat());

    // F6 moves focus to next focusable widget
    tui.handle_input(b"\x1b[17~");

    let lines = render_stripped(&widget, 80).concat();
    assert_contains("Action B", &lines);
    assert_not_contains("Action A", &lines);
}

#[test]
fn testFocusCycleReturnsToFirstWidgetBindings() {
    let (tui, widget) = two_actions();

    // Navigate until back to the first widget
    tui.handle_input(b"\x1b[17~"); // the second one
    tui.handle_input(b"\x1b[17~"); // back to the first one

    let lines = render_stripped(&widget, 80).concat();
    assert_contains("Action A", &lines);
    assert_not_contains("Action B", &lines);
}

// --- Sub-element styles ---

/// An application whose style sheet has the bar's `element` in bold.
fn tui_with_bold(element: &str) -> Rc<Tui> {
    let style_sheet = StyleSheet::new([(
        format!("{}::{element}", KeyBindingWidget::CLASS),
        Style::new().with_bold(true),
    )]);
    Tui::with(
        Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false))),
        TuiOptions {
            style_sheet: Some(style_sheet),
            ..TuiOptions::default()
        },
    )
    .unwrap()
}

#[test]
fn testSubElementKeyStyleApplied() {
    let f = attach(
        tui_with_bold("key"),
        StubFocusableWidget::new(&[("move_up", key::UP)], Some(&[("move_up", "Move Up")])),
    );

    assert_contains("\x1b[1m", render(&f.widget, 80).concat()); // bold ANSI code
}

#[test]
fn testSubElementGlobalKeyStyleApplied() {
    let tui = tui_with_bold("global-key");
    let widget = KeyBindingWidget::new();
    set_quit(&widget);
    tui.add(widget.clone());

    assert_contains("\x1b[1m", render(&widget, 80).concat()); // bold ANSI code
}
