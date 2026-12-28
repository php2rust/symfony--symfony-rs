//! Upstream: symfony/tui Tests/Widget/CancellableLoaderWidgetTest.php

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use php2rs_rustfony_tui::Tui;
use php2rs_rustfony_tui::event::CancelEvent;
use php2rs_rustfony_tui::terminal::VirtualTerminal;
use php2rs_rustfony_tui::widget::{CancellableLoaderWidget, WidgetRef, same_widget};

#[test]
fn testCancelViaEscapeKey() {
    let (loader, tui) = create_loader_with_tui();
    let cancel_called = Rc::new(Cell::new(false));

    let sink = cancel_called.clone();
    let target: WidgetRef = loader.clone();
    tui.add_listener(
        move |event: &mut CancelEvent| {
            sink.set(true);
            assert!(same_widget(&target, event.get_target()));
        },
        0,
    );

    // Escape key = \x1b
    loader.handle_input(b"\x1b");

    assert!(loader.is_cancelled());
    assert!(cancel_called.get());
}

#[test]
fn testCancelViaCtrlC() {
    let (loader, tui) = create_loader_with_tui();

    let cancel_called = Rc::new(Cell::new(false));
    let sink = cancel_called.clone();
    tui.add_listener(move |_: &mut CancelEvent| sink.set(true), 0);

    // Ctrl+C = \x03
    loader.handle_input(b"\x03");

    assert!(loader.is_cancelled());
    assert!(cancel_called.get());
}

#[test]
fn testCancelWithoutListener() {
    let (loader, _tui) = create_loader_with_tui();

    // Should not throw even without any listener
    loader.handle_input(b"\x1b");

    assert!(loader.is_cancelled());
}

#[test]
fn testNonCancelInputDoesNotCancel() {
    let loader = CancellableLoaderWidget::new();

    loader.handle_input(b"a");

    assert!(!loader.is_cancelled());
}

#[test]
fn testReset() {
    let (loader, _tui) = create_loader_with_tui();

    loader.handle_input(b"\x1b");
    assert!(loader.is_cancelled());

    loader.reset();
    assert!(!loader.is_cancelled());
}

#[test]
fn testStartResetsCancelledState() {
    let (loader, _tui) = create_loader_with_tui();

    loader.handle_input(b"\x1b");
    assert!(loader.is_cancelled());

    loader.stop();
    loader.start().unwrap();

    assert!(!loader.is_cancelled());
    assert!(loader.is_running());
}

#[test]
fn testMultipleListenersAllCalled() {
    let (loader, tui) = create_loader_with_tui();
    let first_called = Rc::new(Cell::new(false));
    let second_called = Rc::new(Cell::new(false));

    let sink = first_called.clone();
    tui.add_listener(move |_: &mut CancelEvent| sink.set(true), 0);

    let sink = second_called.clone();
    tui.add_listener(move |_: &mut CancelEvent| sink.set(true), 0);

    loader.handle_input(b"\x1b");

    assert!(first_called.get());
    assert!(second_called.get());
}

#[test]
fn testMultipleCancellationsCallListenerEachTime() {
    let (loader, tui) = create_loader_with_tui();
    let call_count = Rc::new(Cell::new(0));

    let sink = call_count.clone();
    tui.add_listener(move |_: &mut CancelEvent| sink.set(sink.get() + 1), 0);

    loader.handle_input(b"\x1b");
    loader.handle_input(b"\x1b");

    assert_eq!(2, call_count.get());
    assert!(loader.is_cancelled());
}

#[test]
fn testListenersRemovedOnDetach() {
    let (loader, tui) = create_loader_with_tui();
    let call_count = Rc::new(Cell::new(0));

    let sink = call_count.clone();
    loader.on_cancel(move |_: &mut CancelEvent| sink.set(sink.get() + 1));

    loader.handle_input(b"\x1b");
    assert_eq!(1, call_count.get());

    // Remove and re-add the widget (simulates screen transition)
    let widget: WidgetRef = loader;
    tui.remove(&widget);

    let loader2 = CancellableLoaderWidget::new();
    tui.add(loader2.clone());

    // The old listener should NOT fire for the new widget
    loader2.handle_input(b"\x1b");
    assert_eq!(
        1,
        call_count.get(),
        "Detached widget listener should not fire"
    );
}

fn create_loader_with_tui() -> (Rc<CancellableLoaderWidget>, Rc<Tui>) {
    let terminal = Rc::new(RefCell::new(VirtualTerminal::new(80, 24, false)));
    let tui = Tui::new(terminal);
    let loader = CancellableLoaderWidget::new();
    tui.add(loader.clone());

    (loader, tui)
}
