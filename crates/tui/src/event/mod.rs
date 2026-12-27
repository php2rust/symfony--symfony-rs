//! `Symfony\Component\Tui\Event`: the events of the TUI.
//!
//! The widget events extend `AbstractEvent`, which carries their target
//! widget.
//!
//! Upstream: none

pub mod abstract_event;
pub mod cancel_event;
pub mod change_event;
pub mod collapse_event;
pub mod event_dispatcher;
pub mod expand_event;
pub mod focus_event;
pub mod input_event;
pub mod multi_select_event;
pub mod paste_completed_event;
pub mod paste_started_event;
pub mod quit_event;
pub mod select_event;
pub mod selection_change_event;
pub mod selection_toggle_event;
pub mod setting_change_event;
pub mod submit_event;
pub mod tab_change_event;
pub mod tick_event;

pub use abstract_event::{AbstractEvent, EventClass};
pub use cancel_event::CancelEvent;
pub use change_event::ChangeEvent;
pub use collapse_event::CollapseEvent;
pub use event_dispatcher::{EventDispatcher, Listener};
pub use expand_event::ExpandEvent;
pub use focus_event::FocusEvent;
pub use input_event::InputEvent;
pub use multi_select_event::MultiSelectEvent;
pub use paste_completed_event::PasteCompletedEvent;
pub use paste_started_event::PasteStartedEvent;
pub use quit_event::QuitEvent;
pub use select_event::SelectEvent;
pub use selection_change_event::SelectionChangeEvent;
pub use selection_toggle_event::SelectionToggleEvent;
pub use setting_change_event::SettingChangeEvent;
pub use submit_event::SubmitEvent;
pub use tab_change_event::TabChangeEvent;
pub use tick_event::TickEvent;
