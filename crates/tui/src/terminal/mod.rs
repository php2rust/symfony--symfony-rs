//! Port of `Symfony\Component\Tui\Terminal`.
//!
//! Upstream: none

pub mod screen_buffer;
pub mod tee_terminal;
pub mod terminal_interface;
pub mod virtual_terminal;

pub use screen_buffer::ScreenBuffer;
pub use tee_terminal::TeeTerminal;
pub use terminal_interface::{Callback, InputCallback, SharedTerminal, TerminalInterface};
pub use virtual_terminal::VirtualTerminal;
