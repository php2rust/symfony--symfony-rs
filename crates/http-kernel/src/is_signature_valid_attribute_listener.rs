//! Port of Symfony\Component\HttpKernel\EventListener\IsSignatureValidAttributeListener.php
//! and Attribute/IsSignatureValid.php: verifies the signature of the
//! request of a controller marked `#[IsSignatureValid]`, for the
//! attribute's HTTP methods (all when none is given; `HEAD` with `GET`).
//!
//! The signer is a [`RequestVerifier`] (http-foundation's `UriSigner` is
//! one), so a test can mock `verify()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/IsSignatureValidAttributeListener.php Attribute/IsSignatureValid.php

use std::sync::{Arc, LazyLock};

use php_value::{Key, PhpArray, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::uri_signer::{UriOrRequest, UriSigner};

use crate::controller_attribute_event::{AttributeKernelEvent, ControllerAttributeEvent};
use crate::controller_attributes_listener;
use crate::event::ControllerArgumentsEvent;
use crate::exception::{PhpClass, PhpException, Throwable};
use crate::fragment::LazyUriSigner;
use crate::http_kernel::KernelEvents;

/// `Symfony\Component\HttpKernel\EventListener\IsSignatureValidAttributeListener`.
pub const CLASS: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\IsSignatureValidAttributeListener";

/// `#[IsSignatureValid($methods)]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsSignatureValid {
    /// The upper-cased methods, with `HEAD` after them when `GET` is one.
    pub methods: Vec<String>,
}

impl IsSignatureValid {
    /// `Symfony\Component\HttpKernel\Attribute\IsSignatureValid`.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\Attribute\\IsSignatureValid";

    /// `new IsSignatureValid($methods)`.
    pub fn new(methods: &[&str]) -> Self {
        let mut methods: Vec<String> = methods.iter().map(|m| m.to_ascii_uppercase()).collect();
        if methods.iter().any(|m| m == "GET") {
            methods.push("HEAD".to_owned());
        }
        Self { methods }
    }

    /// As an attribute object.
    pub fn object(self) -> Value {
        Value::Object(Arc::new(self))
    }

    /// The attribute's methods, from the ported struct or another object's
    /// `methods` property.
    fn methods_of(attribute: &Value) -> Vec<String> {
        let Value::Object(o) = attribute else {
            return Vec::new();
        };
        if let Some(a) = o.downcast_ref::<Self>() {
            return a.methods.clone();
        }
        match o.properties().get(&Key::from("methods")) {
            Some(Value::Array(methods)) => methods
                .iter()
                .filter_map(|(_, m)| m.to_php_string())
                .map(|m| m.to_string_lossy().into_owned())
                .collect(),
            _ => Vec::new(),
        }
    }
}

impl php_value::PhpObject for IsSignatureValid {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            "methods",
            Value::Array(PhpArray::list(
                self.methods.iter().map(|m| Value::string(m.as_str())),
            )),
        );
        properties
    }
}

/// `UriSigner::verify($request)`.
pub trait RequestVerifier: Send + Sync {
    /// # Errors
    ///
    /// The signer's exception for a request that is not signed, not
    /// verified or expired.
    fn verify(&self, request: &Request) -> Result<(), Throwable>;
}

impl RequestVerifier for UriSigner {
    fn verify(&self, request: &Request) -> Result<(), Throwable> {
        Self::verify(self, UriOrRequest::Request(request)).map_err(|e| -> Throwable { Arc::new(e) })
    }
}

impl RequestVerifier for LazyUriSigner {
    fn verify(&self, request: &Request) -> Result<(), Throwable> {
        RequestVerifier::verify(&*self.get()?, request)
    }
}

/// `KernelEvents::CONTROLLER_ARGUMENTS.'.'.IsSignatureValid::class`.
static CONTROLLER_ARGUMENTS_EVENT: LazyLock<String> = LazyLock::new(|| {
    format!(
        "{}.{}",
        KernelEvents::CONTROLLER_ARGUMENTS,
        IsSignatureValid::CLASS
    )
});

/// `IsSignatureValidAttributeListener`.
#[derive(Clone)]
pub struct IsSignatureValidAttributeListener {
    uri_signer: Arc<dyn RequestVerifier>,
}

impl std::fmt::Debug for IsSignatureValidAttributeListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IsSignatureValidAttributeListener")
            .finish_non_exhaustive()
    }
}

impl IsSignatureValidAttributeListener {
    /// `new IsSignatureValidAttributeListener($uriSigner)`.
    pub fn new(uri_signer: Arc<dyn RequestVerifier>) -> Self {
        Self { uri_signer }
    }

    /// `onKernelControllerAttribute($event)`: for a
    /// `ControllerArgumentsEvent` only.
    ///
    /// # Errors
    ///
    /// The signer's exception.
    pub fn on_kernel_controller_attribute(
        &self,
        event: &ControllerAttributeEvent,
    ) -> Result<(), Throwable> {
        let AttributeKernelEvent::ControllerArguments(kernel_event) = &event.kernel_event else {
            return Ok(());
        };

        self.process_attribute(&event.attribute, &kernel_event.get_request())
    }

    /// `onKernelControllerArguments($event)`: every `#[IsSignatureValid]`
    /// of the controller.
    ///
    /// # Errors
    ///
    /// The signer's exception.
    pub fn on_kernel_controller_arguments(
        &self,
        event: &ControllerArgumentsEvent,
    ) -> Result<(), Throwable> {
        let request = event.get_request();

        for (_, attribute) in event.get_attributes(Some(IsSignatureValid::CLASS)).iter() {
            self.process_attribute(attribute, &request)?;
        }
        Ok(())
    }

    fn process_attribute(
        &self,
        attribute: &Value,
        request: &RequestHandle,
    ) -> Result<(), Throwable> {
        let methods = IsSignatureValid::methods_of(attribute);
        request.with_mut(|request| {
            if !methods.is_empty() {
                let method = request
                    .get_method()
                    .map_err(|e| -> Throwable { Arc::new(e) })?;
                if !methods.iter().any(|m| m.as_bytes() == method.as_bytes()) {
                    return Ok(());
                }
            }

            self.uri_signer.verify(request)
        })
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        if !controller_attributes_listener::is_loaded() {
            return vec![(
                KernelEvents::CONTROLLER_ARGUMENTS,
                Subscription::Prioritized("onKernelControllerArguments", 30),
            )];
        }

        vec![(
            CONTROLLER_ARGUMENTS_EVENT.as_str(),
            Subscription::Method("onKernelControllerAttribute"),
        )]
    }
}

fn type_error(method: &str, class: &str) -> symfony_event_dispatcher::Throwable {
    Box::new(
        PhpException::new(
            PhpClass::TypeError,
            format!("{CLASS}::{method}(): Argument #1 ($event) must be of type {class}"),
        )
        .throwable(),
    )
}

impl Callable for IsSignatureValidAttributeListener {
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
        let boxed = |e: Throwable| Box::new(e) as symfony_event_dispatcher::Throwable;
        match method {
            "onKernelControllerAttribute" => {
                let Some(event) = event.downcast_ref::<ControllerAttributeEvent>() else {
                    return Err(type_error(method, ControllerAttributeEvent::CLASS));
                };
                self.on_kernel_controller_attribute(event).map_err(boxed)
            }
            "onKernelControllerArguments" => {
                let Some(event) = event.downcast_ref::<ControllerArgumentsEvent>() else {
                    return Err(type_error(method, ControllerArgumentsEvent::CLASS));
                };
                self.on_kernel_controller_arguments(event).map_err(boxed)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for IsSignatureValidAttributeListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
