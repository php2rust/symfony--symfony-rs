//! `Symfony\Component\Tui\Event\PasteCompletedEvent`: dispatched when the
//! terminal stops receiving a bracketed paste, whether the content was
//! forwarded, truncated on overflow, or discarded on stop.
//!
//! Upstream: symfony/tui Event/PasteCompletedEvent.php

use symfony_event_dispatcher_contracts::EventObject;

use super::EventClass;

/// `PasteCompletedEvent`. It extends no class: its propagation cannot be stopped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PasteCompletedEvent;

impl EventObject for PasteCompletedEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        false
    }
}

impl EventClass for PasteCompletedEvent {
    const CLASS: &'static str = "Symfony\\Component\\Tui\\Event\\PasteCompletedEvent";
}
