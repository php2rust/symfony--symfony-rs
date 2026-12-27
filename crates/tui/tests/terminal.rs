//! The tests of `Symfony\Component\Tui\Terminal`.
//!
//! Upstream: none

mod bell_test;
mod program_status;
mod screen_buffer_recorded;
mod screen_buffer_test;
mod tee_terminal_test;
#[cfg(unix)]
pub(crate) mod terminal_test;
mod virtual_terminal_test;
