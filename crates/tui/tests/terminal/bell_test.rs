//! Upstream: symfony/tui Tests/Terminal/BellTest.php

use php2rs_rustfony_tui::terminal::{TeeTerminal, TerminalInterface, VirtualTerminal};

#[test]
fn testBellWritesBelCharacter() {
    let mut terminal = VirtualTerminal::default();
    terminal.bell();

    assert_eq!(terminal.get_output(), b"\x07");
}

#[test]
fn testBellOnTeeTerminalWritesToBothTerminals() {
    let primary = VirtualTerminal::default();
    let secondary = VirtualTerminal::default();
    let mut tee = TeeTerminal::new(primary, secondary);

    tee.bell();

    assert_eq!(tee.primary().get_output(), b"\x07");
    assert_eq!(tee.secondary().get_output(), b"\x07");
}
