//! `Symfony\Component\Tui\Terminal\TerminalInterface`: abstraction over
//! terminal I/O for the TUI framework. Implementations handle raw mode,
//! input reading, and output writing.
//!
//! The methods that only write an escape sequence have provided bodies:
//! upstream's `TerminalEscapeTrait`.
//!
//! Upstream: symfony/tui Terminal/TerminalInterface.php Terminal/TerminalEscapeTrait.php
#![expect(
    clippy::disallowed_types,
    reason = "the terminal and its dispatcher are shared by the TUI, its screen writer and its widgets"
)]

use std::rc::Rc;

use super::program_status::ProgramStatus;
use crate::Result;
use crate::event::EventDispatcher;

/// A callback taking input: `callable(string): void`.
pub type InputCallback = Box<dyn FnMut(&[u8])>;

/// A callback without arguments: `callable(): void`.
pub type Callback = Box<dyn FnMut()>;

/// `TerminalInterface`.
pub trait TerminalInterface {
    /// Start the terminal with input and resize handlers.
    ///
    /// This typically enables raw mode, sets up signal handlers, and
    /// prepares the terminal for TUI operation. `on_input` is called when
    /// input is received, `on_resize` when the terminal is resized and
    /// `on_kitty_protocol_activated` when the Kitty keyboard protocol is
    /// detected.
    fn start(
        &mut self,
        on_input: InputCallback,
        on_resize: Callback,
        on_kitty_protocol_activated: Callback,
    );

    /// Get the event dispatcher used for terminal events.
    fn get_event_dispatcher(&self) -> Rc<EventDispatcher>;

    /// Stop the terminal and restore original state.
    ///
    /// This should restore the terminal to its original mode, remove signal
    /// handlers, and clean up resources.
    fn stop(&mut self);

    /// Stop the terminal as [`Self::stop()`], but give back what it would
    /// dispatch to listeners last. Rust only: a listener that reaches a
    /// [`SharedTerminal`] needs it released first, which only the caller
    /// can do.
    fn stop_quietly(&mut self) -> Option<Box<dyn FnOnce()>> {
        self.stop();
        None
    }

    /// Write data to the terminal output.
    fn write(&mut self, data: &[u8]);

    /// Get the terminal width in columns.
    fn get_columns(&self) -> i64;

    /// Get the terminal height in rows.
    fn get_rows(&self) -> i64;

    /// Check if Kitty keyboard protocol is active.
    ///
    /// The Kitty protocol provides enhanced key reporting including key
    /// release events and modifier disambiguation.
    fn is_kitty_protocol_active(&self) -> bool;

    /// Move cursor up (negative) or down (positive) by N lines.
    fn move_by(&mut self, lines: i64) {
        if lines > 0 {
            self.write(format!("\x1b[{lines}B").as_bytes());
        } else if lines < 0 {
            // PHP's -PHP_INT_MIN is a float
            let up = lines
                .checked_neg()
                .map_or_else(|| "9.2233720368548E+18".to_owned(), |up| up.to_string());
            self.write(format!("\x1b[{up}A").as_bytes());
        }
    }

    /// Hide the terminal cursor.
    fn hide_cursor(&mut self) {
        self.write(b"\x1b[?25l");
    }

    /// Show the terminal cursor.
    fn show_cursor(&mut self) {
        self.write(b"\x1b[?25h");
    }

    /// Clear the current line.
    fn clear_line(&mut self) {
        self.write(b"\x1b[2K");
    }

    /// Clear from cursor to end of screen.
    fn clear_from_cursor(&mut self) {
        self.write(b"\x1b[0J");
    }

    /// Clear entire screen and move cursor to home position.
    fn clear_screen(&mut self) {
        self.write(b"\x1b[2J\x1b[H");
    }

    /// Set the terminal window title.
    fn set_title(&mut self, title: &[u8]) {
        // preg_replace("/[\x00-\x1f\x7f]|\xc2[\x80-\x9f]/", '', $title)
        let mut safe = Vec::with_capacity(title.len());
        let mut i = 0;
        while let Some(&byte) = title.get(i) {
            if byte < 0x20 || byte == 0x7f {
                i += 1;
            } else if byte == 0xc2
                && title
                    .get(i + 1)
                    .is_some_and(|next| (0x80..=0x9f).contains(next))
            {
                i += 2;
            } else {
                safe.push(byte);
                i += 1;
            }
        }
        self.write(&[b"\x1b]0;", safe.as_slice(), b"\x07"].concat());
    }

    /// Ring the terminal bell.
    ///
    /// Emits the BEL character (`\x07`) which causes the terminal to produce
    /// an audible or visual notification.
    fn bell(&mut self);

    /// Report what the program, or one of its tasks, is doing (OSC 7501).
    fn set_program_status(&mut self, status: &ProgramStatus) {
        self.write(&status.to_escape_sequence());
    }

    /// Remove the status of a task and of the tasks beneath it, or every
    /// status when no id is given.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an id that is not valid.
    fn clear_program_status(&mut self, id: Option<&str>) -> Result<()> {
        self.write(&ProgramStatus::to_clear_escape_sequence(id)?);
        Ok(())
    }

    /// Whether this is a virtual (non-TTY) terminal.
    fn is_virtual(&self) -> bool;
}

/// A terminal shared by the TUI, its screen writer and its widgets, as a
/// PHP object is.
pub type SharedTerminal = std::rc::Rc<std::cell::RefCell<dyn TerminalInterface>>;

impl<T: TerminalInterface + ?Sized> TerminalInterface for std::rc::Rc<std::cell::RefCell<T>> {
    fn start(
        &mut self,
        on_input: InputCallback,
        on_resize: Callback,
        on_kitty_protocol_activated: Callback,
    ) {
        self.borrow_mut()
            .start(on_input, on_resize, on_kitty_protocol_activated);
    }

    fn get_event_dispatcher(&self) -> Rc<EventDispatcher> {
        self.borrow().get_event_dispatcher()
    }

    fn stop(&mut self) {
        let dispatch = self.borrow_mut().stop_quietly();
        if let Some(dispatch) = dispatch {
            dispatch();
        }
    }

    fn stop_quietly(&mut self) -> Option<Box<dyn FnOnce()>> {
        self.borrow_mut().stop_quietly()
    }

    fn write(&mut self, data: &[u8]) {
        self.borrow_mut().write(data);
    }

    fn get_columns(&self) -> i64 {
        self.borrow().get_columns()
    }

    fn get_rows(&self) -> i64 {
        self.borrow().get_rows()
    }

    fn is_kitty_protocol_active(&self) -> bool {
        self.borrow().is_kitty_protocol_active()
    }

    fn move_by(&mut self, lines: i64) {
        self.borrow_mut().move_by(lines);
    }

    fn hide_cursor(&mut self) {
        self.borrow_mut().hide_cursor();
    }

    fn show_cursor(&mut self) {
        self.borrow_mut().show_cursor();
    }

    fn clear_line(&mut self) {
        self.borrow_mut().clear_line();
    }

    fn clear_from_cursor(&mut self) {
        self.borrow_mut().clear_from_cursor();
    }

    fn clear_screen(&mut self) {
        self.borrow_mut().clear_screen();
    }

    fn set_title(&mut self, title: &[u8]) {
        self.borrow_mut().set_title(title);
    }

    fn bell(&mut self) {
        self.borrow_mut().bell();
    }

    fn set_program_status(&mut self, status: &ProgramStatus) {
        self.borrow_mut().set_program_status(status);
    }

    fn clear_program_status(&mut self, id: Option<&str>) -> Result<()> {
        self.borrow_mut().clear_program_status(id)
    }

    fn is_virtual(&self) -> bool {
        self.borrow().is_virtual()
    }
}
