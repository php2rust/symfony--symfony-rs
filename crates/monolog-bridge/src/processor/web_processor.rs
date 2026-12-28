//! Port of Symfony\Bridge\Monolog\Processor\WebProcessor.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Processor/WebProcessor.php
//!
//! Upstream sets the protected `$serverData` of Monolog's `WebProcessor`;
//! here the Monolog processor is made again over the request's server
//! data, with the extra fields the constructor chose (for no server
//! data: no `unique_id`).

use std::sync::{Mutex, MutexGuard, PoisonError};

use monolog::LogRecord;
use monolog::processor::{ProcessorInterface, ServerData, WebProcessor as BaseWebProcessor};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::http_kernel::KernelEvents;

use super::listener_type_error;

/// `Symfony\Bridge\Monolog\Processor\WebProcessor`.
pub const CLASS: &str = "Symfony\\Bridge\\Monolog\\Processor\\WebProcessor";

/// The fields Monolog's `WebProcessor` keeps by default for server data
/// without `UNIQUE_ID`.
const DEFAULT_FIELDS: [&str; 5] = ["url", "ip", "http_method", "server", "referrer"];

/// `WebProcessor`.
#[derive(Debug)]
pub struct WebProcessor {
    extra_fields: PhpArray,
    inner: Mutex<BaseWebProcessor>,
}

impl Default for WebProcessor {
    fn default() -> Self {
        Self::new(None)
    }
}

impl WebProcessor {
    /// `new WebProcessor($extraFields)`.
    pub fn new(extra_fields: Option<PhpArray>) -> Self {
        // Pass an empty array as the default null value would access $_SERVER
        let extra_fields = extra_fields
            .unwrap_or_else(|| PhpArray::list(DEFAULT_FIELDS.into_iter().map(Value::from)));
        let inner = BaseWebProcessor::new(
            ServerData::Array(PhpArray::new()),
            Some(extra_fields.clone()),
        );
        Self {
            extra_fields,
            inner: Mutex::new(inner),
        }
    }

    fn inner(&self) -> MutexGuard<'_, BaseWebProcessor> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `onKernelRequest($event)`.
    ///
    /// # Errors
    ///
    /// What `getClientIp()` throws for untrusted forwarded headers.
    pub fn on_kernel_request(&self, event: &RequestEvent) -> Result<(), Thrown> {
        if event.is_main_request() {
            let server_data = event.get_request().with_mut(|request| {
                let mut server_data = request.server().all().clone();
                let ip = request
                    .get_client_ip()
                    .map_err(|e| Thrown::new(e.class().name(), e.message().clone(), e.code()))?;
                server_data.insert("REMOTE_ADDR", ip.map_or(Value::Null, Value::String));
                Ok::<_, Thrown>(server_data)
            })?;
            *self.inner() = BaseWebProcessor::new(
                ServerData::Array(server_data),
                Some(self.extra_fields.clone()),
            );
        }
        Ok(())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            KernelEvents::REQUEST,
            Subscription::Prioritized("onKernelRequest", 4096),
        )]
    }
}

impl ProcessorInterface for WebProcessor {
    fn process(&self, record: LogRecord) -> Result<LogRecord, Thrown> {
        self.inner().process(record)
    }
}

impl Callable for WebProcessor {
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
                let event = event
                    .downcast_ref::<RequestEvent>()
                    .ok_or_else(|| listener_type_error(CLASS, method, RequestEvent::CLASS))?;
                self.on_kernel_request(event).map_err(|e| Box::new(e) as _)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for WebProcessor {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
