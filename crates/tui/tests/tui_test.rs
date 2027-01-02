//! Upstream: symfony/tui Tests/TuiTest.php

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::event::{EventDispatcher, InputEvent, TickEvent};
use php2rs_rustfony_tui::input::{Keybindings, key};
use php2rs_rustfony_tui::render::{RenderContext, Renderer};
use php2rs_rustfony_tui::style::{Direction, Style, StyleSheet};
use php2rs_rustfony_tui::terminal::env::{getenv, putenv};
use php2rs_rustfony_tui::terminal::terminal_interface::{Callback, InputCallback};
use php2rs_rustfony_tui::terminal::{ScreenBuffer, TerminalInterface, VirtualTerminal};
use php2rs_rustfony_tui::widget::{
    AbstractWidget, ContainerWidget, InputWidget, Lines, MarkdownWidget, ParentInterface,
    SelectItem, SelectListWidget, TextWidget, Widget, WidgetRef, downcast, same_widget,
};
use php2rs_rustfony_tui::{Exception, Result, Tui, TuiOptions};
use rstest::rstest;

use crate::support::{assert_contains, assert_not_contains, contains, show};

type Terminal = Rc<RefCell<VirtualTerminal>>;

fn terminal(columns: i64, rows: i64) -> Terminal {
    Rc::new(RefCell::new(VirtualTerminal::new(columns, rows, false)))
}

fn output(terminal: &Terminal) -> Vec<u8> {
    terminal.borrow().get_output().to_vec()
}

fn usleep(microseconds: u64) {
    std::thread::sleep(Duration::from_micros(microseconds));
}

/// `explode("\n", $screen->getScreen())`, each line rtrimmed.
fn screen_lines(screen: &ScreenBuffer) -> Vec<Vec<u8>> {
    screen
        .get_screen()
        .split(|&b| b == b'\n')
        .map(|line| line.trim_ascii_end().to_vec())
        .collect()
}

fn strings(lines: &[Vec<u8>]) -> Vec<String> {
    lines.iter().map(show).collect()
}

#[test]
fn testRejectsTerminalUsingDifferentEventDispatcher() {
    let result = Tui::with(
        Rc::new(RefCell::new(VirtualTerminal::default())),
        TuiOptions {
            event_dispatcher: Some(Rc::new(EventDispatcher::default())),
            ..TuiOptions::default()
        },
    );

    let Err(Exception::InvalidArgument(message)) = result else {
        panic!("expected an InvalidArgumentException");
    };
    assert_eq!("The terminal must use the TUI event dispatcher.", message);
}

#[test]
fn testBasicRender() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());

    tui.add(TextWidget::new("Hello World"));

    tui.start();
    tui.process_render().unwrap();

    let output = output(&terminal);
    assert_contains("Hello World", &output);
}

#[test]
fn testGetWidgetRectReturnsWhereAWidgetWasDrawn() {
    let tui = Tui::new(terminal(40, 10));
    let first: WidgetRef = TextWidget::new("First\nSecond");
    let third: WidgetRef = TextWidget::new("Third");
    tui.add(first.clone());
    tui.add(third.clone());

    tui.start();
    tui.process_render().unwrap();

    assert_eq!(0, tui.get_widget_rect(&first).unwrap().row);
    assert_eq!(2, tui.get_widget_rect(&first).unwrap().rows);
    assert_eq!(
        2,
        tui.get_widget_rect(&third).unwrap().row,
        "A widget starts where the one above it ends."
    );
}

#[test]
fn testGetWidgetRectReturnsNullForAWidgetThatWasNotDrawn() {
    let tui = Tui::new(terminal(40, 10));
    tui.add(TextWidget::new("Drawn"));

    tui.start();
    tui.process_render().unwrap();

    let never_added: WidgetRef = TextWidget::new("Never added");
    assert!(tui.get_widget_rect(&never_added).is_none());
}

#[test]
fn testGetWidgetRectReturnsNullForAWidgetThatIsNotDrawnAnymore() {
    let tui = Tui::new(terminal(40, 10));
    let emptied = TextWidget::new("Emptied");
    tui.add(emptied.clone());
    let hidden = ContainerWidget::new();
    tui.add(hidden.clone());
    let hidden_child: WidgetRef = TextWidget::new("Hidden");
    hidden.add(hidden_child.clone());
    let removed = ContainerWidget::new();
    tui.add(removed.clone());
    let removed_child: WidgetRef = TextWidget::new("Removed");
    removed.add(removed_child.clone());
    let last: WidgetRef = TextWidget::new("Last");
    tui.add(last.clone());

    tui.start();
    tui.process_render().unwrap();

    let removed: WidgetRef = removed;
    emptied.set_text("");
    hidden
        .base()
        .set_style(Some(Rc::new(Style::new().with_hidden(true))));
    tui.remove(&removed);
    tui.request_render(false);
    tui.process_render().unwrap();

    assert!(tui.get_widget_rect(&(emptied as WidgetRef)).is_none());
    assert!(tui.get_widget_rect(&(hidden as WidgetRef)).is_none());
    assert!(tui.get_widget_rect(&hidden_child).is_none());
    assert!(tui.get_widget_rect(&removed).is_none());
    assert!(tui.get_widget_rect(&removed_child).is_none());
    assert_eq!(0, tui.get_widget_rect(&last).unwrap().row);
}

#[test]
fn testMultipleComponents() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());

    tui.add(TextWidget::new("First"));
    tui.add(TextWidget::new("Second"));

    tui.start();
    tui.process_render().unwrap();

    let output = output(&terminal);
    assert_contains("First", &output);
    assert_contains("Second", &output);
}

#[test]
fn testContainerOperations() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());
    tui.start();

    let text: WidgetRef = TextWidget::new("Hello");
    tui.add(text.clone());
    tui.process_render().unwrap();

    assert_contains("Hello", output(&terminal));

    terminal.borrow_mut().clear_output();
    tui.remove(&text);
    tui.request_render(false);
    tui.process_render().unwrap();

    assert_not_contains("Hello", output(&terminal));

    tui.stop();
}

#[test]
fn testClear() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());
    tui.start();

    tui.add(TextWidget::new("One"));
    tui.add(TextWidget::new("Two"));
    tui.process_render().unwrap();

    let out = output(&terminal);
    assert_contains("One", &out);
    assert_contains("Two", &out);

    terminal.borrow_mut().clear_output();
    tui.clear();
    tui.request_render(false);
    tui.process_render().unwrap();

    let out = output(&terminal);
    assert_not_contains("One", &out);
    assert_not_contains("Two", &out);

    tui.stop();
}

#[test]
fn testFocus() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal);

    let text: WidgetRef = TextWidget::new("Hello");
    tui.add(text.clone());

    assert!(tui.get_focus().is_none());

    tui.set_focus(Some(&text));
    assert!(same_widget(&text, &tui.get_focus().unwrap()));

    tui.set_focus(None);
    assert!(tui.get_focus().is_none());
}

#[test]
fn testRootAutoFocusesFirstFocusable() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal);

    tui.add(TextWidget::new("Hello"));

    let input: WidgetRef = InputWidget::new();
    tui.add(input.clone());

    assert!(same_widget(&input, &tui.get_focus().unwrap()));
}

#[test]
fn testRequestRenderForce() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());

    tui.add(TextWidget::new("Hello"));

    tui.start();
    tui.process_render().unwrap();

    // Force re-render should work
    tui.request_render(true);
    tui.process_render().unwrap();

    assert_contains("Hello", output(&terminal));
}

#[test]
fn testTickInvalidationQueuesRenderWithoutExplicitRequest() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());
    let text = TextWidget::new("0");
    let ticks = Rc::new(Cell::new(0));

    tui.add(text.clone());
    {
        let ticks = Rc::clone(&ticks);
        tui.on_tick(Some(Box::new(move |_: &mut TickEvent| {
            if 0 == ticks.get() {
                text.set_text("1");
            }
            ticks.set(ticks.get() + 1);
            None
        })));
    }

    tui.start();
    tui.process_render().unwrap();
    terminal.borrow_mut().clear_output();

    tui.tick();
    assert_eq!("", show(output(&terminal)));

    tui.tick();
    assert_contains("1", output(&terminal));

    tui.stop();
}

#[test]
fn testOnTickReceivesDeltaTime() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal);
    let deltas = Rc::new(RefCell::new(Vec::new()));

    {
        let deltas = Rc::clone(&deltas);
        tui.on_tick(Some(Box::new(move |event: &mut TickEvent| {
            deltas.borrow_mut().push(event.get_delta_time());
            None
        })));
    }

    tui.start();
    tui.tick();
    usleep(2_000);
    tui.tick();
    tui.stop();

    let deltas = deltas.borrow();
    assert_eq!(2, deltas.len());
    assert_eq!(0.0, deltas[0]);
    assert!(deltas[1] > 0.0);
}

#[test]
fn testScheduledCallbacksRunAgainWhenAStoppedTuiStartsAgain() {
    let tui = Tui::new(terminal(40, 10));
    let calls = Rc::new(Cell::new(0));
    {
        let calls = Rc::clone(&calls);
        tui.schedule_interval(move || calls.set(calls.get() + 1), 0.001)
            .unwrap();
    }
    tui.start();
    tui.stop();

    usleep(2_000);
    tui.tick();
    assert_eq!(0, calls.get());

    tui.start();
    usleep(2_000);
    tui.tick();
    assert_eq!(1, calls.get());
}

#[test]
fn testRenderAllLinesRespectWidth() {
    let renderer = Renderer::with(
        Some(&StyleSheet::new([(":root", Style::new().with_gap(1))])),
        None,
    );

    let root = ContainerWidget::new();
    root.add(TextWidget::new("Short"));
    let longer = TextWidget::new("This is a longer text that should wrap properly.");
    longer.base().set_style(Some(Rc::new(
        Style::new().with_padding_array(&[0, 1]).unwrap(),
    )));
    root.add(longer);
    root.add(TextWidget::new("End"));

    let lines = renderer
        .render_frame(&(root as WidgetRef), 40, 24)
        .unwrap()
        .to_array();

    for (i, line) in lines.iter().enumerate() {
        let width = AnsiUtils::visible_width(line);
        assert!(width <= 40, "Line {i} exceeds width: {width}");
    }
}

#[test]
fn testSimulateInput() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());

    let input = InputWidget::new();
    let input_ref: WidgetRef = input.clone();
    tui.add(input_ref.clone());
    tui.set_focus(Some(&input_ref));

    tui.start();

    // Simulate typing
    VirtualTerminal::simulate_input_shared(&terminal, b"H");
    VirtualTerminal::simulate_input_shared(&terminal, b"i");

    assert_eq!(b"Hi".as_slice(), input.get_value());
}

#[test]
fn testSimulateInputAfterStop() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());

    let input = InputWidget::new();
    let input_ref: WidgetRef = input.clone();
    tui.add(input_ref.clone());
    tui.set_focus(Some(&input_ref));

    tui.start();
    VirtualTerminal::simulate_input_shared(&terminal, b"A");
    tui.stop();

    // After stop, simulateInput should be a no-op
    VirtualTerminal::simulate_input_shared(&terminal, b"B");

    assert_eq!(b"A".as_slice(), input.get_value());
}

#[test]
fn testSimulateResize() {
    let terminal = terminal(80, 24);
    let tui = Tui::new(terminal.clone());

    tui.add(TextWidget::new("Hello"));
    tui.start();

    assert_eq!(80, terminal.borrow().get_columns());
    assert_eq!(24, terminal.borrow().get_rows());

    // Simulate resize
    VirtualTerminal::simulate_resize_shared(&terminal, 120, 40);

    assert_eq!(120, terminal.borrow().get_columns());
    assert_eq!(40, terminal.borrow().get_rows());
}

#[test]
fn testDefaultRendersContentAtTop() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());

    tui.add(TextWidget::new("Header"));
    tui.start();
    tui.process_render().unwrap();

    let output = output(&terminal);
    let lines = output
        .split(|&b| b == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line));
    let stripped: Vec<Vec<u8>> = lines.map(AnsiUtils::strip_ansi_codes).collect();

    // Content should start at the first line, not be pushed to the bottom
    let header_line_index = stripped
        .iter()
        .position(|line| crate::support::contains(line, "Header"));

    assert_eq!(
        Some(0),
        header_line_index,
        "Content should be on the first line by default (top-aligned)"
    );
}

/// `stop()` must leave the cursor on the line directly below the frame.
/// One line further leaves a blank line behind and, once the frame is
/// tall enough, scrolls the top of it off the screen.
#[rstest]
// [terminal rows, rendered lines]
#[case::frame_shorter_than_the_screen(6, 3)]
#[case::frame_one_line_short_of_the_screen(6, 5)]
#[case::frame_filling_the_screen(6, 6)]
fn testStopLeavesCursorOnTheLineBelowTheFrame(#[case] rows: i64, #[case] lines: i64) {
    let terminal = terminal(40, rows);
    let tui = Tui::new(terminal.clone());
    for i in 1..=lines {
        tui.add(TextWidget::new(format!("line {i}")));
    }

    tui.start();
    tui.process_render().unwrap();
    tui.stop();

    let mut screen = ScreenBuffer::new(40, rows);
    screen.write(&output(&terminal));
    // Stands in for the shell prompt printed once the process exits
    screen.write(b"PROMPT");

    let screen_lines = strings(&screen_lines(&screen));

    // The frame and the prompt need $lines + 1 rows, so a frame filling the
    // screen legitimately scrolls by one line — but never by more than that
    let scrolled = 0.max(lines + 1 - rows);

    for i in (scrolled + 1)..=lines {
        assert_eq!(
            format!("line {i}"),
            screen_lines[usize::try_from(i - 1 - scrolled).unwrap()]
        );
    }

    assert_eq!(
        "PROMPT",
        screen_lines[usize::try_from(lines - scrolled).unwrap()],
        "The prompt should follow the frame without a blank line in between"
    );
}

#[rstest]
#[case::room_for_everything(12, 3)]
#[case::frame_and_output_scroll(6, 3)]
#[case::frame_as_tall_as_the_screen(4, 4)]
fn testStartAfterStopDrawsTheFrameBelowTheOutputPrintedInBetween(
    #[case] rows: i64,
    #[case] lines: i64,
) {
    let terminal = terminal(20, rows);
    let mut screen = ScreenBuffer::new(20, rows);
    let tui = Tui::new(terminal.clone());
    let mut frame = Vec::new();
    let mut widget = None;
    for i in 1..=lines {
        frame.push(format!("line {i}"));
        let text = TextWidget::new(format!("line {i}"));
        tui.add(text.clone());
        widget = Some(text);
    }
    let widget = widget.unwrap();

    tui.start();
    tui.process_render().unwrap();
    tui.stop();
    screen.write(&terminal.borrow_mut().consume_output());

    // Stands in for the program that was given the terminal
    screen.write(b"output 1\r\noutput 2\r\n");

    tui.start();
    tui.process_render().unwrap();
    let output = terminal.borrow_mut().consume_output();
    screen.write(&output);

    let all: Vec<String> = frame
        .iter()
        .cloned()
        .chain(["output 1".to_owned(), "output 2".to_owned()])
        .chain(frame.iter().cloned())
        .collect();
    let rows = usize::try_from(rows).unwrap();
    let mut expected = all[all.len().saturating_sub(rows)..].to_vec();
    let actual = strings(&screen_lines(&screen));
    assert_eq!(expected, actual[..expected.len().min(actual.len())]);
    assert_not_contains("\x1b[2J", &output);
    assert_not_contains("\x1b[3J", &output);

    widget.set_text("changed");
    tui.request_render(false);
    tui.process_render().unwrap();
    screen.write(&terminal.borrow_mut().consume_output());

    let last = expected.len() - 1;
    expected[last] = "changed".to_owned();
    let actual = strings(&screen_lines(&screen));
    assert_eq!(expected, actual[..expected.len().min(actual.len())]);
}

#[test]
fn testStartWithAnotherSizeDoesNotClearTheScreen() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());
    tui.add(TextWidget::new("Hello"));
    tui.start();
    tui.process_render().unwrap();
    tui.stop();

    VirtualTerminal::simulate_resize_shared(&terminal, 20, 10);
    terminal.borrow_mut().clear_output();

    tui.start();
    tui.process_render().unwrap();

    assert_contains("Hello", output(&terminal));
    assert_not_contains("\x1b[2J", output(&terminal));
}

#[test]
fn testStartStillClearsTheScreenWhenAForcedRenderWasPending() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());
    tui.add(TextWidget::new("Hello"));
    tui.start();
    tui.process_render().unwrap();
    tui.request_render(true);
    tui.stop();
    terminal.borrow_mut().clear_output();

    tui.start();
    tui.process_render().unwrap();

    assert_contains("\x1b[2J", output(&terminal));
    assert_contains("Hello", output(&terminal));
}

/// Restores the environment variables it saved, as upstream's `finally`
/// blocks do with `putenv()`.
struct EnvRestore(Vec<(&'static str, Option<Vec<u8>>)>);

impl EnvRestore {
    /// `$previous[$name] = getenv($name); putenv($name);` for each name.
    fn clear(names: [&'static str; 4]) -> Self {
        let previous = names.iter().map(|&name| (name, getenv(name))).collect();
        for name in names {
            putenv(name, None);
        }
        Self(previous)
    }
}

impl Drop for EnvRestore {
    fn drop(&mut self) {
        for (name, value) in &self.0 {
            let value = value
                .as_ref()
                .map(|value| String::from_utf8_lossy(value).into_owned());
            putenv(name, value.as_deref());
        }
    }
}

/// `$this->createStub(TerminalInterface::class)` with the callbacks of
/// testStartReadsTheSizeOnceTheTerminalIsStarted.
struct SizeStubTerminal {
    started: Rc<Cell<bool>>,
    rows: Rc<Cell<i64>>,
    output: Rc<RefCell<Vec<u8>>>,
    on_resize: Rc<RefCell<Option<Callback>>>,
    event_dispatcher: Rc<EventDispatcher>,
}

impl TerminalInterface for SizeStubTerminal {
    fn start(
        &mut self,
        _on_input: InputCallback,
        on_resize: Callback,
        _on_kitty_protocol_activated: Callback,
    ) {
        self.started.set(true);
        self.on_resize.replace(Some(on_resize));
    }

    fn stop(&mut self) {}

    fn write(&mut self, data: &[u8]) {
        self.output.borrow_mut().extend_from_slice(data);
    }

    // A size cached before start() and read again once the terminal is started
    fn get_columns(&self) -> i64 {
        if self.started.get() { 40 } else { 80 }
    }

    fn get_rows(&self) -> i64 {
        self.rows.get()
    }

    fn is_kitty_protocol_active(&self) -> bool {
        false
    }

    fn move_by(&mut self, _lines: i64) {}

    fn hide_cursor(&mut self) {}

    fn show_cursor(&mut self) {}

    fn clear_line(&mut self) {}

    fn clear_from_cursor(&mut self) {}

    fn clear_screen(&mut self) {}

    fn set_title(&mut self, _title: &[u8]) {}

    fn bell(&mut self) {}

    fn is_virtual(&self) -> bool {
        false
    }

    fn get_event_dispatcher(&self) -> Rc<EventDispatcher> {
        Rc::clone(&self.event_dispatcher)
    }
}

/// `implode("\n", range(1, 30))`.
fn thirty_lines() -> String {
    (1..=30)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn testStartReadsTheSizeOnceTheTerminalIsStarted() {
    let _restore = EnvRestore::clear(["TERMUX_VERSION", "TMUX", "STY", "ZELLIJ"]);
    putenv("TERMUX_VERSION", Some("0.118"));

    let started = Rc::new(Cell::new(false));
    let rows = Rc::new(Cell::new(20));
    let output = Rc::new(RefCell::new(Vec::new()));
    let on_resize: Rc<RefCell<Option<Callback>>> = Rc::default();
    let terminal = Rc::new(RefCell::new(SizeStubTerminal {
        event_dispatcher: Rc::default(),
        started,
        rows: rows.clone(),
        output: output.clone(),
        on_resize: on_resize.clone(),
    }));

    let tui = Tui::new(terminal);
    tui.add(TextWidget::new(thirty_lines()));
    tui.start();
    tui.process_render().unwrap();
    output.borrow_mut().clear();

    rows.set(12);
    let mut resize = on_resize.take().unwrap();
    resize();
    on_resize.replace(Some(resize));
    tui.process_render().unwrap();

    assert!(
        !contains(&*output.borrow(), "\x1b[2J"),
        "Only the height changed since the terminal was started."
    );
}

#[test]
fn testSimulateResizeTriggersRender() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());

    tui.add(TextWidget::new("Hello"));
    tui.start();
    tui.process_render().unwrap();

    // Clear output to detect new render
    terminal.borrow_mut().clear_output();

    // Simulate resize - should trigger render request
    VirtualTerminal::simulate_resize_shared(&terminal, 60, 20);
    tui.process_render().unwrap();

    assert_contains("Hello", output(&terminal));
}

#[test]
fn testSameSizeResizeRepaintsTheFullScreen() {
    // Multiplexers send SIGWINCH on reattach even at an unchanged size;
    // the new terminal is blank, so diff-only rendering would show nothing
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());

    tui.add(TextWidget::new("Hello"));
    tui.start();
    tui.process_render().unwrap();

    terminal.borrow_mut().clear_output();

    VirtualTerminal::simulate_resize_shared(&terminal, 40, 10);
    tui.process_render().unwrap();

    assert_contains("Hello", output(&terminal));
}

/// `pendingRepaintProvider`: what requests a full repaint.
type RepaintRequest = fn(&Tui, &Terminal);

#[rstest]
#[case::forced_render((|tui, _| tui.request_render(true)) as RepaintRequest)]
#[case::scroll_offset((|tui, _| tui.set_scroll_offset(1)) as RepaintRequest)]
#[case::resize(
    (|_, terminal| VirtualTerminal::simulate_resize_shared(terminal, 20, 10)) as RepaintRequest
)]
fn testStopLeavesCursorOnTheLineBelowTheFrameWhenARepaintIsPending(
    #[case] request_repaint: RepaintRequest,
) {
    let terminal = terminal(20, 10);
    let tui = Tui::new(terminal.clone());
    tui.add(TextWidget::new("one"));
    tui.add(InputWidget::new());
    tui.add(TextWidget::new("three"));

    tui.start();
    tui.process_render().unwrap();
    request_repaint(&tui, &terminal);
    tui.stop();

    let mut screen = ScreenBuffer::new(20, 10);
    screen.write(&output(&terminal));
    screen.write(b"PROMPT");

    assert_eq!(
        vec!["one", ">", "three", "PROMPT"],
        strings(&screen_lines(&screen)[..4])
    );
}

#[rstest]
#[case::forced_render((|tui, _| tui.request_render(true)) as RepaintRequest)]
#[case::scroll_offset((|tui, _| tui.set_scroll_offset(1)) as RepaintRequest)]
#[case::resize(
    (|_, terminal| VirtualTerminal::simulate_resize_shared(terminal, 20, 10)) as RepaintRequest
)]
fn testStopRightAfterARestartDoesNotMoveTheCursor(#[case] request_repaint: RepaintRequest) {
    let terminal = terminal(20, 10);
    let tui = Tui::new(terminal.clone());
    tui.add(TextWidget::new("one"));
    tui.add(InputWidget::new());
    tui.add(TextWidget::new("three"));

    tui.start();
    tui.process_render().unwrap();
    request_repaint(&tui, &terminal);
    tui.stop();
    tui.start();
    terminal.borrow_mut().clear_output();
    tui.stop();

    assert_eq!(show(b"\x1b[0 q\x1b[?25h"), show(output(&terminal)));
}

/// `new Keybindings(['quit' => [Key::ctrl('c')]])`.
fn quit_on_ctrl_c() -> Keybindings {
    Keybindings::new([("quit".to_owned(), vec![key::ctrl("c")])].into(), None).unwrap()
}

#[test]
fn testInputEventCanConsumeGlobalInputBeforeFocusedWidget() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal);

    let input = InputWidget::new();
    let input_ref: WidgetRef = input.clone();
    tui.add(input_ref.clone());
    tui.set_focus(Some(&input_ref));

    let called = Rc::new(Cell::new(false));
    let global_keys = quit_on_ctrl_c();
    {
        let called = Rc::clone(&called);
        tui.add_listener(
            move |event: &mut InputEvent| {
                if global_keys.matches(event.get_data(), "quit") {
                    called.set(true);
                    event.stop_propagation();
                }
            },
            0,
        );
    }

    tui.handle_input(b"\x03");

    assert!(called.get());
    assert_eq!(b"".as_slice(), input.get_value());
}

#[test]
fn testInputEventCanPassThroughToFocusedWidget() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal);

    let input = InputWidget::new();
    let input_ref: WidgetRef = input.clone();
    tui.add(input_ref.clone());
    tui.set_focus(Some(&input_ref));

    let global_keys = quit_on_ctrl_c();
    tui.add_listener(
        move |event: &mut InputEvent| {
            if global_keys.matches(event.get_data(), "quit") {
                event.stop_propagation();
            }
        },
        0,
    );

    tui.handle_input(b"a");

    assert_eq!(b"a".as_slice(), input.get_value());
}

#[test]
fn testInputEventCanConsumeKittyCtrlCSequence() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal);

    let input = InputWidget::new();
    let input_ref: WidgetRef = input.clone();
    tui.add(input_ref.clone());
    tui.set_focus(Some(&input_ref));

    let called = Rc::new(Cell::new(false));
    let global_keys = quit_on_ctrl_c();
    {
        let called = Rc::clone(&called);
        tui.add_listener(
            move |event: &mut InputEvent| {
                if global_keys.matches(event.get_data(), "quit") {
                    called.set(true);
                    event.stop_propagation();
                }
            },
            0,
        );
    }

    tui.handle_input(b"\x1b[99;5u");

    assert!(called.get());
    assert_eq!(b"".as_slice(), input.get_value());
}

#[test]
fn testEscapeKeyIsDispatchedViaSimulateInput() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());

    let received = Rc::new(RefCell::new(None));
    {
        let received = Rc::clone(&received);
        tui.add_listener(
            move |event: &mut InputEvent| {
                received.replace(Some(event.get_data().to_vec()));
            },
            0,
        );
    }

    tui.start();
    VirtualTerminal::simulate_input_shared(&terminal, b"\x1b");

    assert_eq!(Some(b"\x1b".to_vec()), received.take());
    tui.stop();
}

#[test]
fn testStopFromInputEventListenerDoesNotCrash() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());

    let keys =
        Keybindings::new([("quit".to_owned(), vec![key::UP.to_owned()])].into(), None).unwrap();
    {
        let tui_ref = Rc::downgrade(&tui);
        tui.add_listener(
            move |event: &mut InputEvent| {
                if keys.matches(event.get_data(), "quit")
                    && let Some(tui) = tui_ref.upgrade()
                {
                    tui.stop();
                }
            },
            0,
        );
    }

    tui.start();
    assert!(tui.is_running());

    // Arrow Up is a multi-byte sequence dispatched during process().
    // stop() sets stdinBuffer to null; the nullsafe flush() must not crash.
    VirtualTerminal::simulate_input_shared(&terminal, b"\x1b[A");

    assert!(!tui.is_running());
}

type StopRunner = fn(&Rc<Tui>, &Terminal, Rc<dyn Fn()>);

fn from_a_scheduled_callback(tui: &Rc<Tui>, _terminal: &Terminal, stop: Rc<dyn Fn()>) {
    tui.schedule_interval(move || stop(), 0.001).unwrap();
    usleep(50_000); // On Windows, a sleep can end about 15 ms early
    tui.tick();
}

fn from_a_tick_listener(tui: &Rc<Tui>, _terminal: &Terminal, stop: Rc<dyn Fn()>) {
    tui.on_tick(Some(Box::new(move |_: &mut TickEvent| {
        stop();
        None
    })));
    tui.tick();
}

fn from_an_input_listener(tui: &Rc<Tui>, terminal: &Terminal, stop: Rc<dyn Fn()>) {
    tui.add_listener(move |_: &mut InputEvent| stop(), 0);
    VirtualTerminal::simulate_input_shared(terminal, b"q");
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature of the other cases, which move the closure"
)]
fn between_ticks(_tui: &Rc<Tui>, _terminal: &Terminal, stop: Rc<dyn Fn()>) {
    stop();
}

#[rstest]
#[case::from_a_scheduled_callback(from_a_scheduled_callback as StopRunner)]
#[case::from_a_tick_listener(from_a_tick_listener as StopRunner)]
#[case::from_an_input_listener(from_an_input_listener as StopRunner)]
#[case::between_ticks(between_ticks as StopRunner)]
fn testNothingIsDrawnOnceStopped(#[case] run: StopRunner) {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());
    let widget = TextWidget::new("before");
    tui.add(widget.clone());
    tui.start();
    tui.process_render().unwrap();
    terminal.borrow_mut().clear_output();

    let stop: Rc<dyn Fn()> = {
        let tui = Rc::downgrade(&tui);
        Rc::new(move || {
            widget.set_text("after");
            if let Some(tui) = tui.upgrade() {
                tui.request_render(false);
                tui.stop();
            }
        })
    };
    run(&tui, &terminal, stop);
    tui.tick();

    assert!(!tui.is_running());
    assert_not_contains("after", output(&terminal));
    assert!(
        output(&terminal).ends_with(b"\x1b[?25h"),
        "The cursor is left visible."
    );
}

/// The anonymous widget of testNothingIsDrawnWhenAWidgetStopsTheTuiWhileRendering.
struct StoppingWidget {
    base: AbstractWidget,
}

impl Widget for StoppingWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn before_render(&self) {
        if let Some(context) = self.base.get_context() {
            context.stop();
        }
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        Ok(vec![b"drawn".to_vec()])
    }
}

#[test]
fn testNothingIsDrawnWhenAWidgetStopsTheTuiWhileRendering() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());
    tui.add(AbstractWidget::share(StoppingWidget {
        base: AbstractWidget::new(&["class@anonymous"]),
    }));
    tui.start();
    tui.process_render().unwrap();

    assert!(!tui.is_running());
    assert_not_contains("drawn", output(&terminal));
    assert!(
        output(&terminal).ends_with(b"\x1b[?25h"),
        "The cursor is left visible."
    );
}

/// The anonymous widget of testWidgetsAreNotRenderedOnceStopped.
struct CountingWidget {
    base: AbstractWidget,
    renders: Cell<i64>,
}

impl Widget for CountingWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        self.renders.set(self.renders.get() + 1);

        Ok(vec![b"drawn".to_vec()])
    }
}

#[test]
fn testWidgetsAreNotRenderedOnceStopped() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal);
    let widget = AbstractWidget::share(CountingWidget {
        base: AbstractWidget::new(&["class@anonymous"]),
        renders: Cell::new(0),
    });
    tui.add(widget.clone());
    tui.start();
    tui.process_render().unwrap();
    let renders = widget.renders.get();
    tui.stop();

    widget.base().invalidate();
    tui.request_render(false);
    tui.process_render().unwrap();

    assert_eq!(renders, widget.renders.get());
}

#[test]
fn testARenderRequestedWhileStoppedIsDrawnOnStart() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());
    let widget = TextWidget::new("before");
    tui.add(widget.clone());
    tui.start();
    tui.process_render().unwrap();
    tui.stop();

    widget.set_text("after");
    tui.request_render(false);
    tui.process_render().unwrap();
    assert_not_contains("after", output(&terminal));

    tui.start();
    tui.process_render().unwrap();
    assert_contains("after", output(&terminal));
}

#[test]
fn testGetById() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal);

    let text: WidgetRef = TextWidget::new("Hello");
    text.base().set_id("greeting");
    tui.add(text.clone());

    let found = tui.get_by_id("greeting").unwrap();
    assert!(same_widget(&text, &found));
}

#[test]
fn testGetByIdThrowsWhenNotFound() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal);

    let Err(Exception::InvalidArgument(message)) = tui.get_by_id("missing") else {
        panic!("An InvalidArgumentException is expected");
    };
    assert_contains("No widget found with id \"missing\"", message);
}

#[test]
fn testGetByIdFindsNestedWidget() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal);

    let container = ContainerWidget::new();
    let inner: WidgetRef = TextWidget::new("Deep");
    inner.base().set_id("deep");
    container.add(inner.clone());
    tui.add(container);

    let found = tui.get_by_id("deep").unwrap();
    assert!(same_widget(&inner, &found));
}

#[test]
fn testOnInfersEventClassFromClosureTypeHint() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());

    let received = Rc::new(RefCell::new(None));
    {
        let received = Rc::clone(&received);
        tui.add_listener(
            move |event: &mut InputEvent| {
                received.replace(Some(event.get_data().to_vec()));
            },
            0,
        );
    }

    tui.start();
    VirtualTerminal::simulate_input_shared(&terminal, b"x");

    assert_eq!(Some(b"x".to_vec()), received.take());
    tui.stop();
}

#[test]
fn testOnInfersEventClassWithPriority() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());

    let order = Rc::new(RefCell::new(Vec::new()));
    {
        let order = Rc::clone(&order);
        tui.add_listener(move |_: &mut InputEvent| order.borrow_mut().push("low"), 0);
    }
    {
        let order = Rc::clone(&order);
        tui.add_listener(
            move |_: &mut InputEvent| order.borrow_mut().push("high"),
            10,
        );
    }

    tui.start();
    VirtualTerminal::simulate_input_shared(&terminal, b"a");

    assert_eq!(vec!["high", "low"], *order.borrow());
    tui.stop();
}

/// The lines of a 40 by 8 screen with a heading, `list` and a footer.
fn screen_around(list: WidgetRef) -> Vec<Vec<u8>> {
    let terminal = terminal(40, 8);
    let tui = Tui::new(terminal.clone());
    tui.add(TextWidget::new("heading1"));
    tui.add(list);
    tui.add(TextWidget::new("footer1"));

    tui.start();
    tui.process_render().unwrap();

    let mut screen = ScreenBuffer::new(40, 8);
    screen.write(&output(&terminal));
    let visible = screen_lines(&screen);
    tui.stop();
    visible
}

/// A list whose first item takes more rows than the screen has.
fn overflowing_list() -> Rc<SelectListWidget> {
    SelectListWidget::with(
        vec![
            SelectItem::new("a", "word ".repeat(50)),
            SelectItem::new("b", "another option"),
        ],
        5,
        false,
        None,
    )
}

#[test]
fn testExpandedSelectListOverflowKeepsSelectedArrowVisible() {
    let list = overflowing_list();
    list.expand_vertically(true);

    let visible = screen_around(list);

    assert!(
        visible.iter().any(|line| contains(line, "→")),
        "The selected arrow must remain visible on the rendered screen."
    );
    assert!(
        visible.iter().any(|line| contains(line, "heading1")),
        "The heading must remain visible on the rendered screen."
    );
    assert!(
        visible.iter().any(|line| contains(line, "footer1")),
        "The footer must remain visible on the rendered screen."
    );
}

#[test]
fn testExpandedSelectListContainerKeepsSelectedArrowVisible() {
    let wrap = ContainerWidget::new();
    wrap.expand_vertically(true);
    wrap.add(overflowing_list());

    let visible = screen_around(wrap);

    assert!(
        visible.iter().any(|line| contains(line, "→")),
        "An expanding container around the list keeps the selected arrow visible."
    );
    assert!(
        visible.iter().any(|line| contains(line, "heading1")),
        "An expanding container around the list keeps the heading visible."
    );
    assert!(
        visible.iter().any(|line| contains(line, "footer1")),
        "An expanding container around the list keeps the footer visible."
    );
}

#[rstest]
#[case::height_change_in_termux(Some("0.118"), None, 40, 12, false)]
#[case::width_change_in_termux(Some("0.118"), None, 30, 20, true)]
#[case::same_size_in_termux(Some("0.118"), None, 40, 20, true)]
#[case::height_change_in_tmux_in_termux(Some("0.118"), Some(("TMUX", "/tmp/tmux-10123/default,1234,0")), 40, 12, true)]
#[case::height_change_in_gnu_screen_in_termux(Some("0.118"), Some(("STY", "1234.pts-0.localhost")), 40, 12, true)]
#[case::height_change_in_zellij_in_termux(Some("0.118"), Some(("ZELLIJ", "0")), 40, 12, true)]
#[case::height_change_elsewhere(None, None, 40, 12, true)]
fn testResizeRepaintsTheWholeScreenUnlessOnlyTheHeightChangedInTermux(
    #[case] termux_version: Option<&str>,
    #[case] multiplexer: Option<(&str, &str)>,
    #[case] columns: i64,
    #[case] rows: i64,
    #[case] repaints: bool,
) {
    let _restore = EnvRestore::clear(["TERMUX_VERSION", "TMUX", "STY", "ZELLIJ"]);
    if let Some(termux_version) = termux_version {
        putenv("TERMUX_VERSION", Some(termux_version));
    }
    if let Some((name, value)) = multiplexer {
        putenv(name, Some(value));
    }

    let terminal = terminal(40, 20);
    let tui = Tui::new(terminal.clone());
    tui.add(TextWidget::new(thirty_lines()));
    tui.start();
    tui.process_render().unwrap();
    terminal.borrow_mut().clear_output();

    VirtualTerminal::simulate_resize_shared(&terminal, columns, rows);
    tui.process_render().unwrap();

    assert_eq!(repaints, contains(output(&terminal), "\x1b[2J"));
}

#[test]
fn testATuiStartedAndDroppedWithoutStoppingIsCollected() {
    let tui = Tui::new(terminal(40, 10));
    tui.add(TextWidget::new("Hello"));
    tui.start();
    let reference = Rc::downgrade(&tui);

    drop(tui);

    assert!(
        reference.upgrade().is_none(),
        "Neither the event loop nor the shutdown restore holds the TUI."
    );
}

#[cfg(unix)]
#[test]
fn testKeepsRunningOnceStdinIsGone() {
    let mut process =
        crate::terminal::terminal_test::Fixture::spawn("run_with_stdin_at_eof", None, &[], false);
    process.close_stdin();

    // Wait until the TUI runs, then give it time to poll STDIN once and to go idle
    process.read_until(b"[run]\n");
    std::thread::sleep(Duration::from_millis(500));

    let (running, exit_code, signal) = process.status();
    if running {
        process.terminate();
    }
    let errors = process.read_errors();
    process.close();

    assert!(
        running,
        "The TUI ended while STDIN was gone (exit code {exit_code}, signal {signal}): {errors}"
    );
    assert_eq!("", errors);
}

fn new_base() -> AbstractWidget {
    AbstractWidget::new(&["class@anonymous"])
}

fn directed(direction: Direction) -> Rc<ContainerWidget> {
    let container = ContainerWidget::new();
    container
        .base()
        .set_style(Some(Rc::new(Style::new().with_direction(direction))));
    container
}

fn titled(text: &str, class: &str) -> Rc<TextWidget> {
    let text = TextWidget::new(text);
    text.base().add_style_class(class);
    text
}

/// A widget in two containers: the outer one.
fn nested(widgets: impl IntoIterator<Item = WidgetRef>) -> WidgetRef {
    let inner = ContainerWidget::new();
    for widget in widgets {
        inner.add(widget);
    }
    let outer = ContainerWidget::new();
    outer.add(inner);
    outer
}

fn counting_widget() -> Rc<CountingWidget> {
    AbstractWidget::share(CountingWidget {
        base: new_base(),
        renders: Cell::new(0),
    })
}

#[rstest]
#[case::vertical(Direction::Vertical)]
#[case::horizontal(Direction::Horizontal)]
fn testDescendantsChangedWhileDetachedAreRenderedOnceAttachedAgain(#[case] direction: Direction) {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());
    let parent = directed(direction);
    tui.add(parent.clone());
    let text = TextWidget::new("Before");
    let outer = nested([text.clone() as WidgetRef]);
    parent.add(outer.clone());

    tui.start();
    tui.process_render().unwrap();
    assert_contains("Before", output(&terminal));

    parent.remove(&outer);
    text.set_text("After");
    terminal.borrow_mut().clear_output();
    parent.add(outer);
    tui.request_render(true);
    tui.process_render().unwrap();

    assert_contains("After", output(&terminal));
    assert_not_contains("Before", output(&terminal));
}

#[rstest]
#[case::vertical(Direction::Vertical)]
#[case::horizontal(Direction::Horizontal)]
fn testUnchangedWidgetsAreNotRenderedAgainOnceAttachedAgain(#[case] direction: Direction) {
    let widget = counting_widget();
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());
    let parent = directed(direction);
    tui.add(parent.clone());
    let outer = nested([widget.clone() as WidgetRef]);
    parent.add(outer.clone());

    tui.start();
    tui.process_render().unwrap();
    let renders = widget.renders.get();

    parent.remove(&outer);
    terminal.borrow_mut().clear_output();
    parent.add(outer);
    tui.request_render(true);
    tui.process_render().unwrap();

    assert_contains("drawn", output(&terminal));
    assert_eq!(renders, widget.renders.get());
}

#[test]
fn testStyleSheetAddedAfterTheFirstFrameIsApplied() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());
    tui.add(titled("Top", "title"));
    tui.add(nested([
        titled("Nested", "title") as WidgetRef,
        titled("Secret", "secret"),
    ]));
    tui.add_style_sheet(&StyleSheet::new([(
        ".secret",
        Style::new().with_hidden(true),
    )]));

    tui.start();
    tui.process_render().unwrap();
    assert_not_contains("\x1b[1m", output(&terminal));
    assert_not_contains("Secret", output(&terminal));
    terminal.borrow_mut().clear_output();

    tui.add_style_sheet(&StyleSheet::new([
        (".title", Style::new().with_bold(true)),
        (".secret", Style::new().with_hidden(false)),
    ]));
    tui.process_render().unwrap();

    assert_contains("\x1b[1mTop", output(&terminal));
    assert_contains("\x1b[1mNested", output(&terminal));
    assert_contains("Secret", output(&terminal));
}

#[test]
fn testStyleSheetAddedWhileAWidgetIsDetachedIsAppliedOnceAttachedAgain() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());
    let outer = nested([titled("Nested", "title") as WidgetRef]);
    tui.add(outer.clone());

    tui.start();
    tui.process_render().unwrap();

    tui.remove(&outer);
    tui.add_style_sheet(&StyleSheet::new([(".title", Style::new().with_bold(true))]));
    tui.process_render().unwrap();
    terminal.borrow_mut().clear_output();

    tui.add(outer);
    tui.request_render(false);
    tui.process_render().unwrap();

    assert_contains("\x1b[1mNested", output(&terminal));
}

#[test]
fn testWidgetsAreNotRenderedAgainOnceAttachedAgainWithTheSameStyleSheet() {
    let widget = counting_widget();
    let tui = Tui::new(terminal(40, 10));
    let outer = nested([widget.clone() as WidgetRef]);
    tui.add(outer.clone());
    tui.add_style_sheet(&StyleSheet::new([(".title", Style::new().with_bold(true))]));

    tui.start();
    tui.process_render().unwrap();
    let renders = widget.renders.get();

    tui.remove(&outer);
    tui.add(outer);
    tui.request_render(false);
    tui.process_render().unwrap();

    assert_eq!(renders, widget.renders.get());
}

/// The anonymous widget of testAWidgetInvalidatedWhileItRendersIsRenderedAgain.
struct LoadingWidget {
    base: AbstractWidget,
    loaded: Cell<bool>,
}

impl Widget for LoadingWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        if self.loaded.replace(true) {
            return Ok(vec![b"loaded".to_vec()]);
        }

        self.base.invalidate();

        Ok(vec![b"loading".to_vec()])
    }
}

#[test]
fn testAWidgetInvalidatedWhileItRendersIsRenderedAgain() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());
    let row = directed(Direction::Horizontal);
    tui.add(row.clone());
    let column = ContainerWidget::new();
    row.add(column.clone());
    column.add(AbstractWidget::share(LoadingWidget {
        base: new_base(),
        loaded: Cell::new(false),
    }));

    tui.start();
    tui.tick();
    tui.tick();

    assert_contains("loaded", output(&terminal));
    terminal.borrow_mut().clear_output();

    tui.request_render(true);
    tui.tick();

    assert_contains("loaded", output(&terminal));
    assert_not_contains("loading", output(&terminal));
}

/// The anonymous widget of testAWidgetInvalidatedBeforeItRendersIsNotRenderedForever.
struct TitledWidget {
    base: AbstractWidget,
    renders: Cell<i64>,
    title: RefCell<Vec<u8>>,
}

impl Widget for TitledWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn before_render(&self) {
        self.title.replace(b"title".to_vec());
        self.base.invalidate();
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        self.renders.set(self.renders.get() + 1);

        Ok(vec![self.title.borrow().clone()])
    }
}

#[test]
fn testAWidgetInvalidatedBeforeItRendersIsNotRenderedForever() {
    let widget = AbstractWidget::share(TitledWidget {
        base: new_base(),
        renders: Cell::new(0),
        title: RefCell::default(),
    });
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());
    let row = directed(Direction::Horizontal);
    tui.add(row.clone());
    // Measured, then rendered
    widget
        .base()
        .set_style(Some(Rc::new(Style::new().with_flex(Some(0)))));
    row.add(widget.clone());

    tui.start();
    tui.tick();
    tui.tick();
    assert_contains("title", output(&terminal));

    let renders = widget.renders.get();
    tui.tick();
    tui.tick();

    assert_eq!(renders, widget.renders.get());
}

/// The anonymous widget of testAWidgetUpdatingASiblingBeforeItRendersIsNotRenderedForever.
struct SiblingUpdatingWidget {
    base: AbstractWidget,
    syncs: Cell<i64>,
    status: Rc<TextWidget>,
}

impl Widget for SiblingUpdatingWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn before_render(&self) {
        self.syncs.set(self.syncs.get() + 1);
        self.status.base().invalidate();
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        Ok(vec![b"widget".to_vec()])
    }
}

#[test]
fn testAWidgetUpdatingASiblingBeforeItRendersIsNotRenderedForever() {
    let tui = Tui::new(terminal(40, 10));
    let status = TextWidget::new("status");
    tui.add(status.clone());
    let widget = AbstractWidget::share(SiblingUpdatingWidget {
        base: new_base(),
        syncs: Cell::new(0),
        status,
    });
    tui.add(widget.clone());

    tui.start();
    tui.tick();
    tui.tick();
    let syncs = widget.syncs.get();
    tui.tick();
    tui.tick();

    assert_eq!(syncs, widget.syncs.get());
}

/// The anonymous widget of testAWidgetRemovingItselfBeforeItRendersIsNotDrawnAgain.
struct ToastWidget {
    base: AbstractWidget,
}

impl Widget for ToastWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn before_render(&self) {
        if let (Some(parent), Some(this)) = (self.base.get_parent(), self.base.this())
            && let Some(container) = parent.as_container()
        {
            container.remove(&this);
        }
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        Ok(vec![b"toast".to_vec()])
    }
}

#[test]
fn testAWidgetRemovingItselfBeforeItRendersIsNotDrawnAgain() {
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());
    let row = directed(Direction::Horizontal);
    tui.add(row.clone());
    row.add(AbstractWidget::share(ToastWidget { base: new_base() }));
    row.add(TextWidget::new("text"));

    tui.start();
    tui.tick();
    tui.tick();
    terminal.borrow_mut().clear_output();
    tui.request_render(true);
    tui.tick();

    assert_contains("text", output(&terminal));
    assert_not_contains("toast", output(&terminal));
}

/// The anonymous widget of
/// testAWidgetSettingTheSameTextOnAChildWhileItRendersIsNotRenderedForever.
struct TitleParentWidget {
    base: AbstractWidget,
    renders: Cell<i64>,
    title: WidgetRef,
    set_title: fn(&WidgetRef),
}

impl ParentInterface for TitleParentWidget {
    fn all(&self) -> Vec<WidgetRef> {
        vec![Rc::clone(&self.title)]
    }
}

impl Widget for TitleParentWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, context: &RenderContext) -> Result<Lines> {
        self.renders.set(self.renders.get() + 1);
        (self.set_title)(&self.title);

        self.base
            .get_context()
            .expect("an attached widget")
            .render_widget(&self.title, context)
    }

    fn as_parent(&self) -> Option<&dyn ParentInterface> {
        Some(self)
    }
}

#[rstest]
#[case::text(TextWidget::new(""), |title: &WidgetRef| {
    downcast::<TextWidget>(title).unwrap().set_text("title");
})]
#[case::markdown(MarkdownWidget::new(""), |title: &WidgetRef| {
    downcast::<MarkdownWidget>(title).unwrap().set_text("title");
})]
fn testAWidgetSettingTheSameTextOnAChildWhileItRendersIsNotRenderedForever(
    #[case] title: WidgetRef,
    #[case] set_title: fn(&WidgetRef),
) {
    let widget = AbstractWidget::share(TitleParentWidget {
        base: new_base(),
        renders: Cell::new(0),
        title,
        set_title,
    });
    let terminal = terminal(40, 10);
    let tui = Tui::new(terminal.clone());
    tui.add(widget.clone());

    tui.start();
    tui.tick();
    tui.tick();
    tui.tick();
    assert_contains("title", output(&terminal));

    let renders = widget.renders.get();
    tui.tick();
    tui.tick();

    assert_eq!(renders, widget.renders.get());
}
