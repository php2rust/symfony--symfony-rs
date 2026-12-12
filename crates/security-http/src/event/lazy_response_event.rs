//! Port of Symfony\Component\Security\Http\Event\LazyResponseEvent.php:
//! the request event lazy firewall listeners get, whose `setResponse()`
//! throws the response in a `LazyResponseException`.
//!
//! PHP's class wraps the original `RequestEvent`. Here the listeners get
//! a copy of the original event ([`LazyResponseEvent::run`]), and the
//! copy's response comes back as the exception once a listener sets it.
//! `$event instanceof LazyResponseEvent` is [`LazyResponseEvent::is_active`]:
//! whether the listener runs inside [`LazyResponseEvent::run`] on this
//! thread.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Event/LazyResponseEvent.php

use std::cell::Cell;
use std::sync::Arc;

use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::exception::Error;

use crate::firewall::firewall_listener_interface::FirewallListenerInterface;

thread_local! {
    /// How deep [`LazyResponseEvent::run`] calls nest on this thread.
    static ACTIVE: Cell<usize> = const { Cell::new(0) };
}

/// `final class LazyResponseEvent extends RequestEvent`.
pub struct LazyResponseEvent;

impl LazyResponseEvent {
    /// `LazyResponseEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Security\\Http\\Event\\LazyResponseEvent";

    /// `$listener->authenticate(new LazyResponseEvent($event))` for each
    /// listener, on a copy of `event`: a response a listener sets is
    /// thrown in a `LazyResponseException`.
    ///
    /// # Errors
    ///
    /// The `LazyResponseException`, or what a listener throws.
    pub fn run(
        event: &RequestEvent,
        listeners: &[Arc<dyn FirewallListenerInterface>],
    ) -> Result<(), Throwable> {
        struct Active;
        impl Drop for Active {
            fn drop(&mut self) {
                ACTIVE.with(|active| active.set(active.get().saturating_sub(1)));
            }
        }

        let mut event = event.clone();
        ACTIVE.with(|active| active.set(active.get() + 1));
        let _active = Active;
        for listener in listeners {
            listener.authenticate(&mut event)?;
            // setResponse(): stopPropagation() and throw
            if let Some(response) = event.get_response() {
                return Err(Arc::new(Error::lazy_response(response.clone())));
            }
        }
        Ok(())
    }

    /// `$event instanceof LazyResponseEvent`: whether the caller runs
    /// inside [`LazyResponseEvent::run`].
    pub fn is_active() -> bool {
        ACTIVE.with(Cell::get) > 0
    }
}
