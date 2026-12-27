//! Port of `Symfony\Component\Tui\Terminal`.
//!
//! Upstream: none

pub mod env;
pub mod program_status;
pub mod screen_buffer;
pub mod tee_terminal;
#[cfg(unix)]
#[expect(clippy::module_inception, reason = "upstream's Terminal/Terminal.php")]
pub mod terminal;
pub mod terminal_interface;
pub mod virtual_terminal;

pub use screen_buffer::ScreenBuffer;
pub use tee_terminal::TeeTerminal;
#[cfg(unix)]
pub use terminal::Terminal;
pub use terminal_interface::{Callback, InputCallback, SharedTerminal, TerminalInterface};
pub use virtual_terminal::VirtualTerminal;
