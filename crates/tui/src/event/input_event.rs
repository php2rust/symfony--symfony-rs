//! `Symfony\Component\Tui\Event\InputEvent`: dispatched when raw terminal
//! input is received.
//!
//! Dispatched before focus navigation and before the focused widget
//! receives input. Call [`InputEvent::stop_propagation()`] to consume the
//! input and prevent further processing.
//!
//! Upstream: symfony/tui Event/InputEvent.php

use symfony_event_dispatcher_contracts::{Event, EventObject};

/// `InputEvent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputEvent {
    event: Event,
    data: Vec<u8>,
}

impl InputEvent {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Tui\\Event\\InputEvent";

    /// `new InputEvent($data)`.
    #[must_use]
    pub fn new(data: impl Into<Vec<u8>>) -> Self {
        Self {
            event: Event::new(),
            data: data.into(),
        }
    }

    /// The raw input data from the terminal.
    #[must_use]
    pub fn get_data(&self) -> &[u8] {
        &self.data
    }

    /// `isPropagationStopped()`.
    #[must_use]
    pub fn is_propagation_stopped(&self) -> bool {
        self.event.is_propagation_stopped()
    }

    /// Stops the propagation of the event to further event listeners.
    pub fn stop_propagation(&mut self) {
        self.event.stop_propagation();
    }
}

impl super::EventClass for InputEvent {
    const CLASS: &'static str = Self::CLASS;
}

impl EventObject for InputEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.event.is_propagation_stopped()
    }
}
