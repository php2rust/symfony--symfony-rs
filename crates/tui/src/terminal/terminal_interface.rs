//! `Symfony\Component\Tui\Terminal\TerminalInterface`: abstraction over
//! terminal I/O for the TUI framework. Implementations handle raw mode,
//! input reading, and output writing.
//!
//! Upstream: symfony/tui Terminal/TerminalInterface.php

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

    /// Stop the terminal and restore original state.
    ///
    /// This should restore the terminal to its original mode, remove signal
    /// handlers, and clean up resources.
    fn stop(&mut self);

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
    fn move_by(&mut self, lines: i64);

    /// Hide the terminal cursor.
    fn hide_cursor(&mut self);

    /// Show the terminal cursor.
    fn show_cursor(&mut self);

    /// Clear the current line.
    fn clear_line(&mut self);

    /// Clear from cursor to end of screen.
    fn clear_from_cursor(&mut self);

    /// Clear entire screen and move cursor to home position.
    fn clear_screen(&mut self);

    /// Set the terminal window title.
    fn set_title(&mut self, title: &[u8]);

    /// Ring the terminal bell.
    ///
    /// Emits the BEL character (`\x07`) which causes the terminal to produce
    /// an audible or visual notification.
    fn bell(&mut self);

    /// Whether this is a virtual (non-TTY) terminal.
    fn is_virtual(&self) -> bool;
}

/// A terminal shared by the TUI, its screen writer and its widgets, as a
/// PHP object is.
#[expect(
    clippy::disallowed_types,
    reason = "the terminal is shared by the TUI, its screen writer and its widgets"
)]
pub type SharedTerminal = std::rc::Rc<std::cell::RefCell<dyn TerminalInterface>>;

#[expect(
    clippy::disallowed_types,
    reason = "the terminal is shared by the TUI, its screen writer and its widgets"
)]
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

    fn stop(&mut self) {
        self.borrow_mut().stop();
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

    fn is_virtual(&self) -> bool {
        self.borrow().is_virtual()
    }
}
