//! `Symfony\Component\Tui\Terminal\VirtualTerminal`: a virtual terminal for
//! testing.
//!
//! Captures output and allows simulating input for unit tests. Uses
//! `StdinBuffer` for input parsing to match real `Terminal` behavior.
//!
//! Virtual terminals don't have a physical screen: they don't scroll
//! content out of the addressable area and don't respond to terminal
//! queries (e.g. cell size). This is used by the rendering pipeline to
//! adjust its behavior accordingly.
//!
//! Upstream: symfony/tui Terminal/VirtualTerminal.php

#![expect(
    clippy::disallowed_types,
    reason = "the input callback is shared by the data and paste callbacks of the StdinBuffer, as the PHP closure is"
)]

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use super::terminal_interface::{Callback, InputCallback, TerminalInterface};
use crate::input::StdinBuffer;

/// `VirtualTerminal`.
pub struct VirtualTerminal {
    output: Vec<u8>,
    stdin_buffer: Option<StdinBuffer>,
    on_resize: Option<Callback>,
    /// Counts the calls of `start()` and `stop()`: a shared terminal's
    /// handler that ran one of them must not get its old buffer or resize
    /// callback back. Rust only.
    generation: u64,
    columns: i64,
    rows: i64,
    kitty_protocol_active: bool,
}

impl fmt::Debug for VirtualTerminal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VirtualTerminal")
            .field("output", &String::from_utf8_lossy(&self.output))
            .field("started", &self.stdin_buffer.is_some())
            .field("columns", &self.columns)
            .field("rows", &self.rows)
            .field("kitty_protocol_active", &self.kitty_protocol_active)
            .finish_non_exhaustive()
    }
}

impl Default for VirtualTerminal {
    /// `new VirtualTerminal()`: 80 columns, 24 rows, no Kitty protocol.
    fn default() -> Self {
        Self::new(80, 24, false)
    }
}

impl VirtualTerminal {
    /// `new VirtualTerminal($columns, $rows, $kittyProtocolActive)`.
    #[must_use]
    pub fn new(columns: i64, rows: i64, kitty_protocol_active: bool) -> Self {
        Self {
            output: Vec::new(),
            stdin_buffer: None,
            on_resize: None,
            generation: 0,
            columns,
            rows,
            kitty_protocol_active,
        }
    }

    // Testing helpers

    /// All output written so far.
    #[must_use]
    pub fn get_output(&self) -> &[u8] {
        &self.output
    }

    /// Forgets the output written so far.
    pub fn clear_output(&mut self) {
        self.output.clear();
    }

    /// Get all output written since the last call and clear the buffer.
    ///
    /// This is useful for streaming scenarios where you need to get the
    /// output diff since the last read (e.g. publishing to Mercure).
    pub fn consume_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.output)
    }

    /// Simulate raw input from the user.
    ///
    /// Input is processed through `StdinBuffer` for proper sequence parsing,
    /// matching the behavior of the real `Terminal`.
    pub fn simulate_input(&mut self, data: &[u8]) {
        if let Some(stdin_buffer) = &mut self.stdin_buffer {
            stdin_buffer.process(data);
            stdin_buffer.flush();
        }
    }

    /// Changes the size and calls the resize handler.
    pub fn simulate_resize(&mut self, columns: i64, rows: i64) {
        self.columns = columns;
        self.rows = rows;

        if let Some(on_resize) = &mut self.on_resize {
            on_resize();
        }
    }

    /// [`VirtualTerminal::simulate_input()`] on a terminal shared with the
    /// TUI, whose input handler reads and writes the terminal again. Rust
    /// only: the buffer is taken out of the cell while it runs, and put
    /// back unless the handler stopped or restarted the terminal. As
    /// upstream's nullsafe `flush()`, a buffer dropped by `stop()` while
    /// processing is not flushed.
    pub fn simulate_input_shared(terminal: &RefCell<Self>, data: &[u8]) {
        let (mut stdin_buffer, generation) = {
            let mut this = terminal.borrow_mut();
            let Some(stdin_buffer) = this.stdin_buffer.take() else {
                return;
            };
            (stdin_buffer, this.generation)
        };

        stdin_buffer.process(data);
        if terminal.borrow().generation != generation {
            return;
        }
        stdin_buffer.flush();

        let mut this = terminal.borrow_mut();
        if this.generation == generation {
            this.stdin_buffer = Some(stdin_buffer);
        }
    }

    /// [`VirtualTerminal::simulate_resize()`] on a terminal shared with
    /// the TUI, whose resize handler reads the terminal again. Rust only,
    /// as [`VirtualTerminal::simulate_input_shared()`].
    pub fn simulate_resize_shared(terminal: &RefCell<Self>, columns: i64, rows: i64) {
        let (on_resize, generation) = {
            let mut this = terminal.borrow_mut();
            this.columns = columns;
            this.rows = rows;
            (this.on_resize.take(), this.generation)
        };

        if let Some(mut on_resize) = on_resize {
            on_resize();
            let mut this = terminal.borrow_mut();
            if this.generation == generation {
                this.on_resize = Some(on_resize);
            }
        }
    }

    /// `setKittyProtocolActive()`.
    pub fn set_kitty_protocol_active(&mut self, active: bool) {
        self.kitty_protocol_active = active;
    }
}

impl TerminalInterface for VirtualTerminal {
    fn start(
        &mut self,
        on_input: InputCallback,
        on_resize: Callback,
        _on_kitty_protocol_activated: Callback,
    ) {
        self.generation = self.generation.wrapping_add(1);
        self.on_resize = Some(on_resize);

        // Set up StdinBuffer for input parsing (matches real Terminal behavior)
        let on_input = Rc::new(RefCell::new(on_input));
        let mut stdin_buffer = StdinBuffer::new();
        let on_data = Rc::clone(&on_input);
        stdin_buffer.on_data(move |data| (on_data.borrow_mut())(data));

        // Re-wrap paste content with bracketed paste markers (matches real Terminal behavior)
        stdin_buffer.on_paste(move |content| {
            (on_input.borrow_mut())(&[b"\x1b[200~", content, b"\x1b[201~"].concat());
        });
        self.stdin_buffer = Some(stdin_buffer);
    }

    fn stop(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.on_resize = None;
        self.stdin_buffer = None;
    }

    fn write(&mut self, data: &[u8]) {
        self.output.extend_from_slice(data);
    }

    fn get_columns(&self) -> i64 {
        self.columns
    }

    fn get_rows(&self) -> i64 {
        self.rows
    }

    fn is_kitty_protocol_active(&self) -> bool {
        self.kitty_protocol_active
    }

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

    fn hide_cursor(&mut self) {
        self.write(b"\x1b[?25l");
    }

    fn show_cursor(&mut self) {
        self.write(b"\x1b[?25h");
    }

    fn clear_line(&mut self) {
        self.write(b"\x1b[2K");
    }

    fn clear_from_cursor(&mut self) {
        self.write(b"\x1b[0J");
    }

    fn clear_screen(&mut self) {
        self.write(b"\x1b[2J\x1b[H");
    }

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

    fn bell(&mut self) {
        self.write(b"\x07");
    }

    fn is_virtual(&self) -> bool {
        true
    }
}
