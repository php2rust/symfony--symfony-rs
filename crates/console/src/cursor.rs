//! Port of Symfony\Component\Console\Cursor.php.
//!
//! The cursor writes its escape sequences to an output it borrows. Its
//! input is a [`InputStream`], `STDIN` when none is given.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Cursor.php

use std::io::IsTerminal;
use std::sync::OnceLock;

use php2rs_compatibility_tools::value::string;

use crate::exception::Result;
use crate::input::input_stream::InputStream;
use crate::output::output::OutputInterface;
use crate::terminal::shell_exec;

/// `Cursor`.
pub struct Cursor<'a> {
    output: &'a mut dyn OutputInterface,
    input: InputStream,
}

impl<'a> Cursor<'a> {
    /// `new Cursor($output, $input)`.
    pub fn new(output: &'a mut dyn OutputInterface, input: Option<InputStream>) -> Self {
        Self {
            output,
            input: input.unwrap_or(InputStream::Stdin),
        }
    }

    fn write(&mut self, sequence: &str) -> Result<&mut Self> {
        self.output.write(sequence)?;
        Ok(self)
    }

    /// `moveUp($lines)`.
    pub fn move_up(&mut self, lines: i64) -> Result<&mut Self> {
        self.write(&format!("\x1b[{lines}A"))
    }

    /// `moveDown($lines)`.
    pub fn move_down(&mut self, lines: i64) -> Result<&mut Self> {
        self.write(&format!("\x1b[{lines}B"))
    }

    /// `moveRight($columns)`.
    pub fn move_right(&mut self, columns: i64) -> Result<&mut Self> {
        self.write(&format!("\x1b[{columns}C"))
    }

    /// `moveLeft($columns)`.
    pub fn move_left(&mut self, columns: i64) -> Result<&mut Self> {
        self.write(&format!("\x1b[{columns}D"))
    }

    /// `moveToColumn($column)`.
    pub fn move_to_column(&mut self, column: i64) -> Result<&mut Self> {
        self.write(&format!("\x1b[{column}G"))
    }

    /// `moveToPosition($column, $row)`.
    pub fn move_to_position(&mut self, column: i64, row: i64) -> Result<&mut Self> {
        self.write(&format!("\x1b[{};{column}H", row + 1))
    }

    /// `savePosition()`.
    pub fn save_position(&mut self) -> Result<&mut Self> {
        self.write("\x1b7")
    }

    /// `restorePosition()`.
    pub fn restore_position(&mut self) -> Result<&mut Self> {
        self.write("\x1b8")
    }

    /// `hide()`.
    pub fn hide(&mut self) -> Result<&mut Self> {
        self.write("\x1b[?25l")
    }

    /// `show()`.
    pub fn show(&mut self) -> Result<&mut Self> {
        self.write("\x1b[?25h\x1b[?0c")
    }

    /// `clearLine()`.
    pub fn clear_line(&mut self) -> Result<&mut Self> {
        self.write("\x1b[2K")
    }

    /// `clearLineAfter()`.
    pub fn clear_line_after(&mut self) -> Result<&mut Self> {
        self.write("\x1b[K")
    }

    /// `clearOutput()`.
    pub fn clear_output(&mut self) -> Result<&mut Self> {
        self.write("\x1b[0J")
    }

    /// `clearScreen()`.
    pub fn clear_screen(&mut self) -> Result<&mut Self> {
        self.write("\x1b[2J")
    }

    /// `getCurrentPosition()`: `[column, row]`.
    pub fn get_current_position(&mut self) -> Result<[i64; 2]> {
        static IS_TTY_SUPPORTED: OnceLock<bool> = OnceLock::new();
        if !*IS_TTY_SUPPORTED.get_or_init(|| cfg!(unix) && std::io::stdout().is_terminal()) {
            return Ok([1, 1]);
        }

        let stty_mode = shell_exec("stty -g").unwrap_or_default();
        shell_exec("stty -icanon -echo");

        // @fwrite(): a failed write is silent
        let _ = self.input.fwrite(b"\x1b[6n");

        let read = self.input.fread(1024)?.unwrap_or_default();
        let code = string::trim(&read);

        shell_exec(&format!("stty {stty_mode}"));

        // sscanf($code, "\033[%d;%dR", $row, $col): unmatched is null (0)
        let (row, col) = parse_position(code);
        Ok([col, row])
    }
}

/// `sscanf($code, "\033[%d;%dR")`.
fn parse_position(code: &[u8]) -> (i64, i64) {
    fn number(bytes: &[u8]) -> (Option<i64>, &[u8]) {
        let sign = usize::from(bytes.first().is_some_and(|b| *b == b'-' || *b == b'+'));
        let digits = bytes[sign..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
        if digits == 0 {
            return (None, bytes);
        }
        let text = String::from_utf8_lossy(&bytes[..sign + digits]);
        (text.parse().ok(), &bytes[sign + digits..])
    }
    let Some(rest) = code.strip_prefix(b"\x1b[") else {
        return (0, 0);
    };
    let (row, rest) = number(rest);
    let col = rest.strip_prefix(b";").and_then(|rest| number(rest).0);
    (row.unwrap_or(0), col.unwrap_or(0))
}
