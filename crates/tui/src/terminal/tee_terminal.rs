//! `Symfony\Component\Tui\Terminal\TeeTerminal`: a terminal that delegates
//! to two terminals simultaneously.
//!
//! This is useful for:
//! - Running examples with both a real terminal and a `VirtualTerminal` for
//!   testing
//! - Recording terminal output while displaying it
//! - Debugging terminal output
//!
//! The primary terminal is used for input handling and dimension queries.
//! All terminals receive write operations.
//!
//! Upstream: symfony/tui Terminal/TeeTerminal.php

#![expect(
    clippy::disallowed_types,
    reason = "the event dispatcher is shared, as a PHP object"
)]

use std::rc::Rc;

use super::program_status::ProgramStatus;
use super::terminal_interface::{Callback, InputCallback, TerminalInterface};
use crate::Result;
use crate::event::EventDispatcher;

/// `TeeTerminal`. It owns both terminals, which `primary()` and
/// `secondary()` lend out (PHP shares the objects).
#[derive(Debug, Clone, Default)]
pub struct TeeTerminal<P, S> {
    primary: P,
    secondary: S,
}

impl<P: TerminalInterface, S: TerminalInterface> TeeTerminal<P, S> {
    /// `new TeeTerminal($primary, $secondary)`: the primary terminal is used
    /// for input and dimensions, the secondary one receives writes.
    #[must_use]
    pub fn new(primary: P, secondary: S) -> Self {
        Self { primary, secondary }
    }

    /// The primary terminal.
    #[must_use]
    pub fn primary(&self) -> &P {
        &self.primary
    }

    /// The secondary terminal.
    #[must_use]
    pub fn secondary(&self) -> &S {
        &self.secondary
    }
}

impl<P: TerminalInterface, S: TerminalInterface> TerminalInterface for TeeTerminal<P, S> {
    fn start(
        &mut self,
        on_input: InputCallback,
        on_resize: Callback,
        on_kitty_protocol_activated: Callback,
    ) {
        // Start primary with real callbacks
        self.primary
            .start(on_input, on_resize, on_kitty_protocol_activated);

        // Start secondary with no-op callbacks (they just record)
        self.secondary
            .start(Box::new(|_| {}), Box::new(|| {}), Box::new(|| {}));
    }

    fn get_event_dispatcher(&self) -> Rc<EventDispatcher> {
        self.primary.get_event_dispatcher()
    }

    fn stop(&mut self) {
        self.primary.stop();
        self.secondary.stop();
    }

    fn stop_quietly(&mut self) -> Option<Box<dyn FnOnce()>> {
        let primary = self.primary.stop_quietly();
        let secondary = self.secondary.stop_quietly();
        if primary.is_none() && secondary.is_none() {
            return None;
        }

        Some(Box::new(move || {
            for dispatch in [primary, secondary].into_iter().flatten() {
                dispatch();
            }
        }))
    }

    fn write(&mut self, data: &[u8]) {
        self.primary.write(data);
        self.secondary.write(data);
    }

    fn get_columns(&self) -> i64 {
        self.primary.get_columns()
    }

    fn get_rows(&self) -> i64 {
        self.primary.get_rows()
    }

    fn is_kitty_protocol_active(&self) -> bool {
        self.primary.is_kitty_protocol_active()
    }

    fn move_by(&mut self, lines: i64) {
        self.primary.move_by(lines);
        self.secondary.move_by(lines);
    }

    fn hide_cursor(&mut self) {
        self.primary.hide_cursor();
        self.secondary.hide_cursor();
    }

    fn show_cursor(&mut self) {
        self.primary.show_cursor();
        self.secondary.show_cursor();
    }

    fn clear_line(&mut self) {
        self.primary.clear_line();
        self.secondary.clear_line();
    }

    fn clear_from_cursor(&mut self) {
        self.primary.clear_from_cursor();
        self.secondary.clear_from_cursor();
    }

    fn clear_screen(&mut self) {
        self.primary.clear_screen();
        self.secondary.clear_screen();
    }

    fn set_title(&mut self, title: &[u8]) {
        self.primary.set_title(title);
        self.secondary.set_title(title);
    }

    fn bell(&mut self) {
        self.primary.bell();
        self.secondary.bell();
    }

    fn set_program_status(&mut self, status: &ProgramStatus) {
        self.primary.set_program_status(status);
        self.secondary.set_program_status(status);
    }

    fn clear_program_status(&mut self, id: Option<&str>) -> Result<()> {
        self.primary.clear_program_status(id)?;
        self.secondary.clear_program_status(id)
    }

    fn is_virtual(&self) -> bool {
        self.primary.is_virtual()
    }
}
