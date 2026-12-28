//! Upstream: symfony/tui Tests/Terminal/TeeTerminalTest.php

use php2rs_rustfony_tui::terminal::program_status::{
    ProgramState, ProgramStatus, ProgramStatusOptions,
};
use php2rs_rustfony_tui::terminal::{TeeTerminal, TerminalInterface, VirtualTerminal};

#[test]
fn testProgramStatusIsReportedToBothTerminals() {
    let mut terminal = TeeTerminal::new(VirtualTerminal::default(), VirtualTerminal::default());

    terminal.set_program_status(
        &ProgramStatus::new(ProgramState::Done, ProgramStatusOptions::default()).unwrap(),
    );
    terminal.clear_program_status(Some("build")).unwrap();

    assert_eq!(
        b"\x1b]7501;state=done\x1b\\\x1b]7501;state=clear:id=build\x1b\\".as_slice(),
        terminal.primary().get_output()
    );
    assert_eq!(
        terminal.primary().get_output(),
        terminal.secondary().get_output()
    );
}
