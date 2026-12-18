//! `Symfony\Component\Tui\Event`: the events of the TUI.
//!
//! The widget events extend `AbstractEvent`, which carries their target
//! widget.
//!
//! Upstream: none

pub mod abstract_event;
pub mod cancel_event;
pub mod change_event;
pub mod event_dispatcher;
pub mod focus_event;
pub mod input_event;
pub mod quit_event;
pub mod submit_event;
pub mod tick_event;

pub use abstract_event::{AbstractEvent, EventClass};
pub use cancel_event::CancelEvent;
pub use change_event::ChangeEvent;
pub use event_dispatcher::EventDispatcher;
pub use focus_event::FocusEvent;
pub use input_event::InputEvent;
pub use quit_event::QuitEvent;
pub use submit_event::SubmitEvent;
pub use tick_event::TickEvent;
