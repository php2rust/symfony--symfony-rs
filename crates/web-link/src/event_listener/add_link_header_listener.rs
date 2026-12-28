//! Port of Symfony\Component\WebLink\EventListener\AddLinkHeaderListener.php:
//! adds the links of the main request's `_links` attribute (a
//! [`GenericLinkProvider`]) to the response as `Link` headers, and the
//! templated ones as `Link-Template` headers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-link EventListener/AddLinkHeaderListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::header_bag::HeaderValues;
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::http_kernel::KernelEvents;

use crate::generic_link_provider::GenericLinkProvider;
use crate::http_header_serializer::HttpHeaderSerializer;
use crate::link_template_header_serializer::LinkTemplateHeaderSerializer;

/// `Symfony\Component\WebLink\EventListener\AddLinkHeaderListener`.
pub const CLASS: &str = "Symfony\\Component\\WebLink\\EventListener\\AddLinkHeaderListener";

/// `AddLinkHeaderListener`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AddLinkHeaderListener {
    serializer: HttpHeaderSerializer,
    template_serializer: LinkTemplateHeaderSerializer,
}

impl AddLinkHeaderListener {
    /// `new AddLinkHeaderListener($serializer, $templateSerializer)`.
    #[must_use]
    pub const fn new(
        serializer: HttpHeaderSerializer,
        template_serializer: LinkTemplateHeaderSerializer,
    ) -> Self {
        Self {
            serializer,
            template_serializer,
        }
    }

    /// `onKernelResponse($event)`.
    ///
    /// # Errors
    ///
    /// An attribute value of a link that PHP cannot make a string of.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn on_kernel_response(&self, event: &ResponseEvent) -> Result<(), Throwable> {
        if !event.is_main_request() {
            return Ok(());
        }

        let provider = event
            .get_request()
            .with(|request| request.attributes().get("_links", Value::Null));
        let Some(provider) = GenericLinkProvider::of(&provider) else {
            return Ok(());
        };
        let links = provider.get_links();
        if links.is_empty() {
            return Ok(());
        }

        let set = |name: &[u8], header: PhpString| {
            event.get_response().with_mut(|response| {
                response
                    .headers_mut()
                    .set(name, HeaderValues::One(Some(header)), false)
                    .map_err(|e| Arc::new(e) as Throwable)
            })
        };
        let header = self
            .serializer
            .serialize(links.iter().map(AsRef::as_ref))
            .map_err(|e| Arc::new(e) as Throwable)?;
        if let Some(header) = header {
            set(b"Link", header)?;
        }
        let header = self
            .template_serializer
            .serialize(links.iter().map(AsRef::as_ref))
            .map_err(|e| Arc::new(e) as Throwable)?;
        if let Some(header) = header {
            set(b"Link-Template", PhpString::from(header))?;
        }
        Ok(())
    }

    /// `getSubscribedEvents()`.
    #[must_use]
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            KernelEvents::RESPONSE,
            Subscription::Method("onKernelResponse"),
        )]
    }
}

impl Callable for AddLinkHeaderListener {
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
        if !method.eq_ignore_ascii_case("onKernelResponse") {
            return Err(UndefinedMethod::error(CLASS, method));
        }
        let Some(event) = event.downcast_ref::<ResponseEvent>() else {
            return Err(Box::new(
                PhpException::new(
                    PhpClass::TypeError,
                    format!(
                        "{CLASS}::onKernelResponse(): Argument #1 ($event) must be of type {}",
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

impl EventSubscriber for AddLinkHeaderListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
