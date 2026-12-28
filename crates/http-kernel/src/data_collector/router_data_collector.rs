//! Port of Symfony\Component\HttpKernel\DataCollector\RouterDataCollector.php:
//! whether a request ended in a redirect, its target URL, and the route
//! guessed from the request's controller.
//!
//! `$controllers` (an `SplObjectStorage` keyed by request) keeps each
//! request by identity: the address of the request its handle holds,
//! with the handle, so that the request stays alive while it is a key.
//! `guessRoute()`, which subclasses override, is a [`GuessRoute`] hook.
//!
//! Upstream: symfony/http-kernel DataCollector/RouterDataCollector.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

use super::{DataCollector, DataCollectorInterface};
use crate::controller::Controller;
use crate::event::ControllerEvent;
use crate::exception::Throwable;
use crate::profiler::ProfiledCollector;
use crate::profiler::collector::optional_string;
use crate::template_getters;

/// A subclass's `guessRoute($request, $controller)`: `None` calls the
/// parent's.
pub type GuessRoute = Arc<dyn Fn(&Request, &Controller) -> Option<PhpString> + Send + Sync>;

/// `RouterDataCollector::class`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\DataCollector\\RouterDataCollector";

/// `Symfony\Component\HttpKernel\DataCollector\RouterDataCollector`.
#[derive(Clone)]
pub struct RouterDataCollector {
    /// `DataCollector`'s `$data`.
    pub base: DataCollector,
    /// `$controllers`: the request's address, its handle, the controller.
    controllers: Vec<(usize, RequestHandle, Controller)>,
    guess_route: Option<GuessRoute>,
    /// The collector's class: this one, or a subclass.
    class: &'static str,
}

impl std::fmt::Debug for RouterDataCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RouterDataCollector")
            .field("data", &self.base.data)
            .field("controllers", &self.controllers.len())
            .finish_non_exhaustive()
    }
}

impl Default for RouterDataCollector {
    fn default() -> Self {
        Self::new()
    }
}

/// The address of a request, its identity as an `SplObjectStorage` key.
fn address(request: &Request) -> usize {
    std::ptr::from_ref(request) as usize
}

impl RouterDataCollector {
    /// `new RouterDataCollector()`.
    pub fn new() -> Self {
        let mut collector = Self {
            base: DataCollector::new(),
            controllers: Vec::new(),
            guess_route: None,
            class: CLASS,
        };
        collector.reset();
        collector
    }

    /// The collector as an object of the subclass `class`.
    #[must_use]
    pub const fn with_class(mut self, class: &'static str) -> Self {
        self.class = class;
        self
    }

    /// The class of the collector object (`RouterDataCollector` or a
    /// subclass).
    pub const fn class_name(&self) -> &'static str {
        self.class
    }

    /// The collector `unserialize()` gives from its `__serialize()` data,
    /// of class `class`.
    pub fn from_serialized(class: &'static str, data: &PhpArray) -> Self {
        let mut collector = Self::new().with_class(class);
        collector.base.unserialize(data);
        collector
    }

    /// A subclass of `RouterDataCollector` whose `guessRoute()` is
    /// `guess_route`.
    pub fn with_guess_route(guess_route: GuessRoute) -> Self {
        Self {
            guess_route: Some(guess_route),
            ..Self::new()
        }
    }

    /// The data of no redirect.
    fn reset_data(&mut self) {
        let mut data = PhpArray::new();
        data.insert("redirect", Value::Bool(false));
        data.insert("url", Value::Null);
        data.insert("route", Value::Null);
        self.base.data = Value::Array(data);
    }

    /// `guessRoute($request, $controller)`: the subclass's, else `'n/a'`.
    fn guess_route(&self, request: &Request, controller: &Controller) -> PhpString {
        self.guess_route
            .as_ref()
            .and_then(|guess| guess(request, controller))
            .unwrap_or_else(|| PhpString::from("n/a"))
    }

    /// `onKernelController($event)`: remembers the controller associated
    /// to each request.
    pub fn on_kernel_controller(&mut self, event: &ControllerEvent) {
        let request = event.get_request();
        let key = request.with(address);
        let controller = event.get_controller();
        match self.controllers.iter_mut().find(|(k, _, _)| *k == key) {
            Some(entry) => entry.2 = controller,
            None => self.controllers.push((key, request, controller)),
        }
    }

    fn data(&self, key: &str) -> Value {
        match &self.base.data {
            Value::Array(data) => data.get(&Key::from(key)).cloned().unwrap_or_default(),
            _ => Value::Null,
        }
    }

    fn set_data(&mut self, key: &str, value: Value) {
        if let Value::Array(data) = &mut self.base.data {
            data.insert(key, value);
        }
    }

    /// `getRedirect()`: whether this request will result in a redirect.
    pub fn get_redirect(&self) -> bool {
        self.data("redirect").is_truthy()
    }

    /// `getTargetUrl()`.
    pub fn get_target_url(&self) -> Option<PhpString> {
        match self.data("url") {
            Value::String(url) => Some(url),
            _ => None,
        }
    }

    /// `getTargetRoute()`.
    pub fn get_target_route(&self) -> Option<PhpString> {
        match self.data("route") {
            Value::String(route) => Some(route),
            _ => None,
        }
    }
}

impl DataCollectorInterface for RouterDataCollector {
    /// `collect($request, $response, $exception)`.
    fn collect(&mut self, request: &Request, response: &Response, _exception: Option<&Throwable>) {
        self.reset_data();

        let key = address(request);
        if let Some(url) = response.redirect_target_url() {
            self.set_data("redirect", Value::Bool(true));
            self.set_data("url", Value::String(url.clone()));

            let controller = self
                .controllers
                .iter()
                .find(|(k, _, _)| *k == key)
                .map(|(_, _, controller)| controller.clone());
            if let Some(controller) = controller {
                let route = self.guess_route(request, &controller);
                self.set_data("route", Value::String(route));
            }
        }

        self.controllers.retain(|(k, _, _)| *k != key);
    }

    /// `getName()`.
    fn get_name(&self) -> String {
        "router".to_owned()
    }

    /// `reset()`.
    fn reset(&mut self) {
        self.controllers.clear();
        self.reset_data();
    }
}

impl ProfiledCollector for RouterDataCollector {
    fn class(&self) -> &str {
        self.class
    }

    template_getters! { self, _arguments;
        "getRedirect" => Value::Bool(self.get_redirect()),
        "getTargetUrl" => optional_string(self.get_target_url()),
        "getTargetRoute" => optional_string(self.get_target_route()),
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
