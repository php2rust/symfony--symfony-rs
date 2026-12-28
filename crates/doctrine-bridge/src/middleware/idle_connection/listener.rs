//! Port of `Middleware\IdleConnection\Listener`: at the start of a main
//! request, closes each connection whose expiry has passed.
//!
//! The connection is the container's `doctrine.dbal.{name}_connection`
//! service; the listener calls its `close()` method. As upstream catches
//! only `\Exception`, a PHP `\Error` (such as a missing `close()` method)
//! goes to the caller.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Middleware/IdleConnection/Listener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::clock::time;
use php2rs_compatibility_tools::value::{Thrown, Value};
use symfony_dependency_injection::{ContainerInterface, InvalidBehavior};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, SubscribedMethod,
    Subscription, UndefinedMethod,
};
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents};
use symfony_http_kernel::session_listener;

use super::ConnectionExpiries;

/// `Symfony\Bridge\Doctrine\Middleware\IdleConnection\Listener`.
pub const CLASS: &str = "Symfony\\Bridge\\Doctrine\\Middleware\\IdleConnection\\Listener";

/// `final class Listener implements EventSubscriberInterface`.
#[derive(Clone)]
pub struct Listener {
    connection_expiries: ConnectionExpiries,
    container: Arc<dyn ContainerInterface>,
}

impl std::fmt::Debug for Listener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Listener")
            .field("connection_expiries", &self.connection_expiries)
            .finish_non_exhaustive()
    }
}

/// Whether `class` is `\Error` or one of PHP's own subclasses of it, the
/// throwables that `catch (\Exception)` does not take.
fn is_error(class: &str) -> bool {
    matches!(
        class,
        "Error"
            | "TypeError"
            | "ValueError"
            | "ArithmeticError"
            | "DivisionByZeroError"
            | "ArgumentCountError"
            | "AssertionError"
            | "CompileError"
            | "ParseError"
            | "UnhandledMatchError"
            | "FiberError"
    )
}

impl Listener {
    /// `new Listener($connectionExpiries, $container)`.
    #[must_use]
    pub fn new(
        connection_expiries: ConnectionExpiries,
        container: Arc<dyn ContainerInterface>,
    ) -> Self {
        Self {
            connection_expiries,
            container,
        }
    }

    /// `onKernelRequest($event)`.
    ///
    /// # Errors
    ///
    /// A PHP `\Error` that closing a connection threw.
    pub fn on_kernel_request(&self, event: &RequestEvent) -> Result<(), Thrown> {
        if event.get_request_type() != Some(<dyn HttpKernelInterface>::MAIN_REQUEST) {
            return Ok(());
        }
        let timestamp = time();

        // iterate over a copy: removing the current key would make the iterator skip the next one
        for (name, expiry) in self.connection_expiries.get_array_copy() {
            if timestamp >= expiry {
                // unset before so that we won't retry in case of any failure
                self.connection_expiries.offset_unset(&name);

                // exceptions are ignored to remain fail-safe
                let Ok(Some(connection)) = self.container.get(
                    &format!("doctrine.dbal.{name}_connection"),
                    InvalidBehavior::Exception,
                ) else {
                    continue;
                };
                if let Err(thrown) = close(&connection)
                    && is_error(&thrown.class)
                {
                    return Err(thrown);
                }
            }
        }
        Ok(())
    }

    /// `getSubscribedEvents()`.
    #[must_use]
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        // before session listeners since they could use the DB
        vec![(
            KernelEvents::REQUEST,
            Subscription::Keyed(SubscribedMethod {
                method: "onKernelRequest",
                priority: Some(192),
                before: vec![session_listener::CLASS],
                after: Vec::new(),
            }),
        )]
    }
}

/// `$connection->close()`.
fn close(connection: &Value) -> Result<Value, Thrown> {
    let Value::Object(object) = connection else {
        return Err(Thrown::new(
            "Error",
            format!(
                "Call to a member function close() on {}",
                connection.debug_type()
            ),
            0,
        ));
    };
    object.call_method("close", &[]).unwrap_or_else(|| {
        Err(Thrown::new(
            "Error",
            format!("Call to undefined method {}::close()", object.class()),
            0,
        ))
    })
}

impl Callable for Listener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "onKernelRequest" => {
                let Some(event) = event.downcast_ref::<RequestEvent>() else {
                    return Err(Box::new(Thrown::new(
                        "TypeError",
                        format!(
                            "{CLASS}::onKernelRequest(): Argument #1 ($event) must be of type {}",
                            RequestEvent::CLASS
                        ),
                        0,
                    )));
                };
                self.on_kernel_request(event)
                    .map_err(|thrown| Box::new(thrown) as _)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for Listener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
