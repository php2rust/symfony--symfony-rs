//! `Symfony\Component\Tui\Event`: the events of the TUI.
//!
//! The widget events (`AbstractEvent` and the events that extend it) carry
//! their target widget and come with the widgets.
//!
//! Upstream: none

pub mod input_event;
pub mod tick_event;

pub use input_event::InputEvent;
pub use tick_event::TickEvent;
