//! Port of Symfony\Bundle\WebProfilerBundle\EventListener\ProfilerLinkLogListener.php:
//! logs the URL of the profile of each main request.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle EventListener/ProfilerLinkLogListener.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, php_array};
use psr_log::LoggerInterface;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::http_kernel::KernelEvents;
use symfony_routing::exception::Class;
use symfony_routing::url_generator::ReferenceType;

use super::web_debug_toolbar_listener::SharedUrlGenerator;

/// `ProfilerLinkLogListener::class`.
pub const CLASS: &str =
    "Symfony\\Bundle\\WebProfilerBundle\\EventListener\\ProfilerLinkLogListener";

/// A logger that requests of several threads share.
pub type SharedLogger = Arc<dyn LoggerInterface>;

/// `final class ProfilerLinkLogListener implements EventSubscriberInterface`.
#[derive(Clone, Default)]
pub struct ProfilerLinkLogListener {
    logger: Option<SharedLogger>,
    url_generator: Option<SharedUrlGenerator>,
}

impl fmt::Debug for ProfilerLinkLogListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProfilerLinkLogListener")
            .finish_non_exhaustive()
    }
}

impl ProfilerLinkLogListener {
    /// `new ProfilerLinkLogListener($logger, $urlGenerator)`.
    pub const fn new(
        logger: Option<SharedLogger>,
        url_generator: Option<SharedUrlGenerator>,
    ) -> Self {
        Self {
            logger,
            url_generator,
        }
    }

    /// `onKernelResponse($event)`.
    ///
    /// # Errors
    ///
    /// What generating the URL throws, other than a
    /// `RouteNotFoundException`, and what the logger throws.
    pub fn on_kernel_response(&self, event: &ResponseEvent) -> Result<(), Throwable> {
        let (Some(logger), Some(url_generator)) = (&self.logger, &self.url_generator) else {
            return Ok(());
        };
        if !event.is_main_request() {
            return Ok(());
        }

        let Some(token) = event
            .get_response()
            .with(|response| response.headers().get("X-Debug-Token", None))
        else {
            return Ok(());
        };

        // the "X-Debug-Token-Link" header holds the same URL, but it is set by
        // WebDebugToolbarListener, which is only registered when the toolbar is enabled
        let url = match url_generator.generate(
            b"_profiler",
            php_array!["token" => Value::String(token)],
            ReferenceType::AbsoluteUrl,
        ) {
            Ok(url) => url,
            Err(e) if e.class() == Class::RouteNotFound => return Ok(()),
            Err(e) => return Err(Arc::new(e)),
        };

        logger.debug(
            "See profiler at {profiler_url}",
            vec![("profiler_url".to_owned(), Value::String(url).into())],
        );
        Ok(())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            KernelEvents::RESPONSE,
            Subscription::Prioritized("onKernelResponse", -2048),
        )]
    }
}

impl Callable for ProfilerLinkLogListener {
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
        if method != "onKernelResponse" {
            return Err(UndefinedMethod::error(CLASS, method));
        }
        let Some(event) = event.downcast_mut::<ResponseEvent>() else {
            return Err(Box::new(
                PhpException::new(
                    PhpClass::TypeError,
                    format!(
                        "{CLASS}::{method}(): Argument #1 ($event) must be of type {}",
                        ResponseEvent::CLASS
                    ),
                )
                .throwable(),
            ));
        };
        self.on_kernel_response(event)
            .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
    }
}

impl EventSubscriber for ProfilerLinkLogListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
