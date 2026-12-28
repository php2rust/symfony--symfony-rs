//! Upstream: symfony/tui Tests/Terminal/VirtualTerminalTest.php
#![expect(
    clippy::disallowed_types,
    reason = "the input callback and the test share what it received, as PHP's `use (&$received)`"
)]

use std::cell::RefCell;
use std::rc::Rc;

use php2rs_rustfony_tui::event::{EventDispatcher, PasteCompletedEvent, PasteStartedEvent};
use php2rs_rustfony_tui::terminal::program_status::{
    ProgramState, ProgramStatus, ProgramStatusOptions,
};
use php2rs_rustfony_tui::terminal::{TerminalInterface, VirtualTerminal};
use rstest::rstest;

/// A started terminal, and what its input callback received.
fn started() -> (VirtualTerminal, Rc<RefCell<Vec<Vec<u8>>>>) {
    let mut terminal = VirtualTerminal::default();
    let received = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&received);
    terminal.start(
        Box::new(move |data| sink.borrow_mut().push(data.to_vec())),
        Box::new(|| {}),
        Box::new(|| {}),
    );
    (terminal, received)
}

#[test]
fn testSimulateInputForwardsKeySequences() {
    let (mut terminal, received) = started();

    terminal.simulate_input(b"abc");

    assert_eq!(*received.borrow(), [b"a", b"b", b"c"]);

    terminal.stop();
}

#[test]
fn testSimulateInputForwardsPasteContent() {
    let (mut terminal, received) = started();

    terminal.simulate_input(b"\x1b[200~Hello World\x1b[201~");

    assert_eq!(*received.borrow(), [b"\x1b[200~Hello World\x1b[201~"]);

    terminal.stop();
}

#[test]
fn testSimulateInputForwardsPasteMixedWithKeys() {
    let (mut terminal, received) = started();

    terminal.simulate_input(b"a\x1b[200~pasted\x1b[201~b");

    assert_eq!(
        *received.borrow(),
        [b"a".as_slice(), b"\x1b[200~pasted\x1b[201~", b"b"]
    );

    terminal.stop();
}

#[rstest]
#[case::strips_bel_character(b"evil\x07injected", b"\x1b]0;evilinjected\x07")]
#[case::strips_esc_character(b"evil\x1b[31mred", b"\x1b]0;evil[31mred\x07")]
#[case::strips_all_control_characters(b"a\x00b\x01c\x1fd\x7fe", b"\x1b]0;abcde\x07")]
#[case::strips_utf_8_c1_controls(b"evil\xc2\x9cinjected", b"\x1b]0;evilinjected\x07")]
#[case::preserves_unicode("✓ Complete! 🎉".as_bytes(), "\x1b]0;✓ Complete! 🎉\x07".as_bytes())]
fn testSetTitleSanitizesInput(#[case] input: &[u8], #[case] expected_output: &[u8]) {
    let mut terminal = VirtualTerminal::default();
    terminal.set_title(input);

    assert_eq!(terminal.get_output(), expected_output);
}

#[test]
fn testConsumeOutputReturnsAndClearsBuffer() {
    let mut terminal = VirtualTerminal::default();
    terminal.write(b"first");
    terminal.write(b" batch");

    assert_eq!(terminal.consume_output(), b"first batch");
    assert_eq!(terminal.consume_output(), b"");

    terminal.write(b"second batch");

    assert_eq!(terminal.consume_output(), b"second batch");
    assert_eq!(terminal.get_output(), b"");
}

#[test]
fn testSimulateInputPasteWithMultilineContent() {
    let (mut terminal, received) = started();

    terminal.simulate_input(b"\x1b[200~line1\nline2\nline3\x1b[201~");

    assert_eq!(
        *received.borrow(),
        [b"\x1b[200~line1\nline2\nline3\x1b[201~"]
    );

    terminal.stop();
}

#[test]
fn testProgramStatusIsWritten() {
    let mut terminal = VirtualTerminal::default();

    terminal.set_program_status(
        &ProgramStatus::new(
            ProgramState::Working,
            ProgramStatusOptions {
                app: Some("build".to_owned()),
                ..ProgramStatusOptions::default()
            },
        )
        .unwrap(),
    );
    terminal.clear_program_status(Some("test")).unwrap();
    terminal.clear_program_status(None).unwrap();

    assert_eq!(
        b"\x1b]7501;state=working:app=build\x1b\\\x1b]7501;state=clear:id=test\x1b\\\x1b]7501;state=clear\x1b\\".as_slice(),
        terminal.get_output()
    );
}

#[test]
fn testStopMidPasteDispatchesPasteCompleted() {
    let dispatcher = Rc::new(EventDispatcher::default());
    let mut terminal = VirtualTerminal::with_event_dispatcher(80, 24, false, dispatcher.clone());
    let events = Rc::new(RefCell::new(Vec::new()));

    let sink = Rc::clone(&events);
    dispatcher.listen(
        move |_: &mut PasteStartedEvent| sink.borrow_mut().push("started"),
        0,
    );
    let sink = Rc::clone(&events);
    dispatcher.listen(
        move |_: &mut PasteCompletedEvent| sink.borrow_mut().push("completed"),
        0,
    );

    terminal.start(Box::new(|_| {}), Box::new(|| {}), Box::new(|| {}));

    terminal.simulate_input(b"\x1b[200~partial");
    terminal.stop();

    assert_eq!(["started", "completed"], **events.borrow());
}
