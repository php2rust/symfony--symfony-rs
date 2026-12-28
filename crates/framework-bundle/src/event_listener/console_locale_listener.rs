//! Port of Symfony\Bundle\FrameworkBundle\EventListener\ConsoleLocaleListener.php:
//! sets the default locale of the intl extension when a command starts,
//! like HTTP requests do.
//!
//! Commands run by another command or during an HTTP request keep the
//! current locale.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle EventListener/ConsoleLocaleListener.php

use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::PhpString;
use symfony_console::application::SharedCommand;
use symfony_console::event::console_command_event::ConsoleCommandEvent;
use symfony_console::event::console_terminate_event::ConsoleTerminateEvent;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::request::set_php_default_locale;
use symfony_http_foundation::request_stack::RequestStack;

/// `ConsoleLocaleListener::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\EventListener\\ConsoleLocaleListener";

/// `ConsoleLocaleListener`.
pub struct ConsoleLocaleListener {
    default_locale: PhpString,
    request_stack: RequestStack,
    command: Mutex<Option<SharedCommand>>,
}

impl std::fmt::Debug for ConsoleLocaleListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConsoleLocaleListener")
            .field("default_locale", &self.default_locale)
            .finish_non_exhaustive()
    }
}

impl ConsoleLocaleListener {
    /// `new ConsoleLocaleListener($defaultLocale, $requestStack)`.
    pub fn new(default_locale: impl Into<PhpString>, request_stack: RequestStack) -> Self {
        Self {
            default_locale: default_locale.into(),
            request_stack,
            command: Mutex::new(None),
        }
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                "console.command",
                Subscription::Prioritized("onCommand", 250),
            ),
            (
                "console.terminate",
                Subscription::Prioritized("onTerminate", -1024),
            ),
        ]
    }

    fn command(&self) -> MutexGuard<'_, Option<SharedCommand>> {
        self.command.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `onCommand($event)`.
    pub fn on_command(&self, event: &ConsoleCommandEvent) {
        let mut command = self.command();
        if command.is_some() || self.request_stack.get_main_request().is_some() {
            return;
        }

        *command = event.get_command().cloned();

        // nothing when the intl extension is not loaded
        set_php_default_locale(&self.default_locale);
    }

    /// `onTerminate($event)`.
    pub fn on_terminate(&self, event: &ConsoleTerminateEvent) {
        let mut command = self.command();
        let is_same = match (&*command, event.get_command()) {
            (Some(current), Some(command)) => current.ptr_eq(command),
            (current, command) => current.is_none() && command.is_none(),
        };
        if is_same {
            *command = None;
        }
    }
}

/// PHP's `TypeError` of a method that gets another event.
fn type_error(method: &str, class: &str) -> symfony_event_dispatcher::Throwable {
    Box::new(symfony_console::ConsoleError::Thrown(
        php2rs_compatibility_tools::value::value::Thrown::new(
            "TypeError",
            format!("{CLASS}::{method}(): Argument #1 ($event) must be of type {class}"),
            0,
        ),
    ))
}

impl Callable for ConsoleLocaleListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> std::result::Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "onCommand" => {
                let event = event.downcast_mut::<ConsoleCommandEvent>().ok_or_else(|| {
                    type_error(
                        method,
                        "Symfony\\Component\\Console\\Event\\ConsoleCommandEvent",
                    )
                })?;
                self.on_command(event);
                Ok(())
            }
            "onTerminate" => {
                let event = event
                    .downcast_mut::<ConsoleTerminateEvent>()
                    .ok_or_else(|| {
                        type_error(
                            method,
                            "Symfony\\Component\\Console\\Event\\ConsoleTerminateEvent",
                        )
                    })?;
                self.on_terminate(event);
                Ok(())
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for ConsoleLocaleListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
