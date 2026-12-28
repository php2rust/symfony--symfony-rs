//! Port of Symfony\Bridge\Monolog\Processor\RouteProcessor.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Processor/RouteProcessor.php
//!
//! The route data is kept by request (`spl_object_id($request)`
//! upstream), here by the request's handle, in the order it was added.

use std::sync::{Mutex, MutexGuard, PoisonError};

use monolog::processor::ProcessorInterface;
use monolog::{LogRecord, ResettableInterface};
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::{FinishRequestEvent, RequestEvent};
use symfony_http_kernel::http_kernel::KernelEvents;

use super::listener_type_error;

/// `Symfony\Bridge\Monolog\Processor\RouteProcessor`.
pub const CLASS: &str = "Symfony\\Bridge\\Monolog\\Processor\\RouteProcessor";

/// `RouteProcessor`.
#[derive(Debug)]
pub struct RouteProcessor {
    include_params: bool,
    route_data: Mutex<Vec<(RequestHandle, PhpArray)>>,
}

impl Default for RouteProcessor {
    fn default() -> Self {
        Self::new(true)
    }
}

impl RouteProcessor {
    /// `new RouteProcessor($includeParams)`.
    pub fn new(include_params: bool) -> Self {
        Self {
            include_params,
            route_data: Mutex::default(),
        }
    }

    fn route_data(&self) -> MutexGuard<'_, Vec<(RequestHandle, PhpArray)>> {
        self.route_data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `__invoke($record)`.
    pub fn invoke(&self, mut record: LogRecord) -> LogRecord {
        let route_data = self.route_data();
        if !route_data.is_empty() && !isset(&record.extra, "requests") {
            let requests = PhpArray::list(
                route_data
                    .iter()
                    .map(|(_, data)| Value::Array(data.clone())),
            );
            record.extra.insert("requests", Value::Array(requests));
        }
        record
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.route_data().clear();
    }

    /// `addRouteData($event)`.
    pub fn add_route_data(&self, event: &RequestEvent) {
        if event.is_main_request() {
            self.reset();
        }

        let request = event.get_request();
        let current_request_data = request.with(|request| {
            let attributes = request.attributes();
            if !attributes.has("_controller") {
                return None;
            }
            let mut data = PhpArray::new();
            data.insert("controller", attributes.get("_controller", Value::Null));
            data.insert("route", attributes.get("_route", Value::Null));
            if self.include_params {
                data.insert("route_params", attributes.get("_route_params", Value::Null));
            }
            Some(data)
        });
        let Some(current_request_data) = current_request_data else {
            return;
        };

        let mut route_data = self.route_data();
        match route_data.iter_mut().find(|(r, _)| r.same(request)) {
            Some((_, data)) => *data = current_request_data,
            None => route_data.push((request.clone(), current_request_data)),
        }
    }

    /// `removeRouteData($event)`.
    pub fn remove_route_data(&self, event: &FinishRequestEvent) {
        let request = event.get_request();
        self.route_data().retain(|(r, _)| !r.same(request));
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                KernelEvents::REQUEST,
                Subscription::Prioritized("addRouteData", 1),
            ),
            (
                KernelEvents::FINISH_REQUEST,
                Subscription::Prioritized("removeRouteData", 1),
            ),
        ]
    }
}

/// `isset($array[$key])`.
fn isset(array: &PhpArray, key: &str) -> bool {
    array.get(&Key::from(key)).is_some_and(|v| !v.is_null())
}

impl ProcessorInterface for RouteProcessor {
    fn process(&self, record: LogRecord) -> Result<LogRecord, Thrown> {
        Ok(self.invoke(record))
    }

    fn reset(&self) {
        Self::reset(self);
    }
}

impl ResettableInterface for RouteProcessor {
    fn reset(&self) {
        Self::reset(self);
    }
}

impl Callable for RouteProcessor {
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
            "addRouteData" => {
                let event = event
                    .downcast_ref::<RequestEvent>()
                    .ok_or_else(|| listener_type_error(CLASS, method, RequestEvent::CLASS))?;
                self.add_route_data(event);
                Ok(())
            }
            "removeRouteData" => {
                let event = event
                    .downcast_ref::<FinishRequestEvent>()
                    .ok_or_else(|| listener_type_error(CLASS, method, FinishRequestEvent::CLASS))?;
                self.remove_route_data(event);
                Ok(())
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for RouteProcessor {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
