//! `Symfony\Component\Tui\Widget\QuitableTrait`: a widget that asks to
//! quit: a `QuitEvent` when something listens for one, else the TUI stops.
//!
//! Upstream: symfony/tui Widget/QuitableTrait.php

use symfony_event_dispatcher_contracts::EventObject as _;

use super::AbstractWidget;
use crate::event::{EventClass, QuitEvent};

/// `QuitableTrait`: stateless, so its methods take the widget's base.
pub struct QuitableTrait;

impl QuitableTrait {
    /// `onQuit()`.
    pub fn on_quit(base: &AbstractWidget, callback: impl Fn(&mut QuitEvent) + 'static) {
        base.on(callback);
    }

    /// `dispatchQuit()`.
    pub fn dispatch_quit(base: &AbstractWidget) {
        let Some(context) = base.get_context() else {
            return;
        };

        let has_listeners = context
            .get_event_dispatcher()
            .has_listeners(QuitEvent::CLASS)
            || base.has_listeners(QuitEvent::CLASS);

        if has_listeners {
            if let Some(this) = base.this() {
                let mut event = QuitEvent::new(this);
                debug_assert_eq!(event.class(), QuitEvent::CLASS);
                base.dispatch(&mut event);
            }
        } else {
            // Default behavior: stop the TUI
            context.stop();
        }
    }
}
