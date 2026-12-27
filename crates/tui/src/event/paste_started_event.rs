//! `Symfony\Component\Tui\Event\PasteStartedEvent`: dispatched when the
//! terminal starts receiving a bracketed paste.
//!
//! Upstream: symfony/tui Event/PasteStartedEvent.php

use symfony_event_dispatcher_contracts::EventObject;

use super::EventClass;

/// `PasteStartedEvent`. It extends no class: its propagation cannot be stopped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PasteStartedEvent;

impl EventObject for PasteStartedEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        false
    }
}

impl EventClass for PasteStartedEvent {
    const CLASS: &'static str = "Symfony\\Component\\Tui\\Event\\PasteStartedEvent";
}
