//! Port of Symfony\Component\HttpKernel\EventListener\RateLimitAttributeListener.php
//! and Attribute/RateLimit.php: consumes tokens of a rate limiter for a
//! controller marked `#[RateLimit]`, and throws a 429 with `Retry-After`
//! when the limit is reached.
//!
//! The limiters (`ServiceProviderInterface` in PHP) are a
//! [`RateLimiterProvider`]; [`RateLimiters`] is one over a list.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/RateLimitAttributeListener.php Attribute/RateLimit.php

use std::net::Ipv6Addr;
use std::sync::{Arc, LazyLock};

use php_value::url::{rawurldecode, rawurlencode};
use php_value::{Key, PhpArray, PhpString, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_http_foundation::ip_utils::anonymize;
use symfony_rate_limiter::rate_limiter_factory_interface::RateLimiterFactoryInterface;

use crate::attribute::http_methods;
use crate::controller_attribute_event::{AttributeKernelEvent, ControllerAttributeEvent};
use crate::controller_attributes_listener;
use crate::event::ControllerArgumentsEvent;
use crate::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};
use crate::http_kernel::KernelEvents;

/// `Symfony\Component\HttpKernel\EventListener\RateLimitAttributeListener`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\EventListener\\RateLimitAttributeListener";

/// `#[RateLimit($limiter, $key, $tokens, $methods)]`.
#[derive(Debug, Clone)]
pub struct RateLimit {
    /// The name of the rate limiter.
    pub limiter: String,
    /// `string|Expression|\Closure|null`: the key of the limiter (the
    /// client IP, or its /64 network for IPv6, and the path when null).
    pub key: Option<Value>,
    /// The tokens to consume.
    pub tokens: i64,
    /// The upper-cased methods, with `HEAD` after them when `GET` is one.
    pub methods: Vec<String>,
}

impl RateLimit {
    /// `Symfony\Component\HttpKernel\Attribute\RateLimit`.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\Attribute\\RateLimit";

    /// `new RateLimit($limiter, $key, $tokens, $methods)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for fewer than one token.
    pub fn new(
        limiter: &str,
        key: Option<Value>,
        tokens: i64,
        methods: &[&str],
    ) -> Result<Self, Throwable> {
        if tokens < 1 {
            return Err(PhpException::new(
                PhpClass::InvalidArgumentException,
                format!(
                    "The \"$tokens\" argument of \"{}\" must be greater than 0, \"{tokens}\" given.",
                    Self::CLASS
                ),
            )
            .throwable());
        }

        Ok(Self {
            limiter: limiter.to_owned(),
            key,
            tokens,
            methods: http_methods(methods),
        })
    }

    /// As an attribute object.
    pub fn object(self) -> Value {
        Value::Object(Arc::new(self))
    }
}

impl php_value::PhpObject for RateLimit {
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
        properties.insert("limiter", Value::string(self.limiter.as_str()));
        properties.insert("key", self.key.clone().unwrap_or(Value::Null));
        properties.insert("tokens", Value::Int(self.tokens));
        properties
    }
}

/// The rate limiter factories by name (`ServiceProviderInterface`).
pub trait RateLimiterProvider: Send + Sync {
    /// `has($id)`.
    fn has(&self, id: &str) -> bool;

    /// `get($id)`.
    ///
    /// # Errors
    ///
    /// The provider's exception for an unknown limiter.
    fn get(&self, id: &str) -> Result<Arc<dyn RateLimiterFactoryInterface>, Throwable>;

    /// `array_keys(getProvidedServices())`.
    fn provided_services(&self) -> Vec<String>;
}

/// A [`RateLimiterProvider`] over named factories.
#[derive(Clone, Default)]
pub struct RateLimiters(pub Vec<(String, Arc<dyn RateLimiterFactoryInterface>)>);

impl RateLimiterProvider for RateLimiters {
    fn has(&self, id: &str) -> bool {
        self.0.iter().any(|(name, _)| name == id)
    }

    fn get(&self, id: &str) -> Result<Arc<dyn RateLimiterFactoryInterface>, Throwable> {
        self.0
            .iter()
            .find(|(name, _)| name == id)
            .map(|(_, factory)| Arc::clone(factory))
            .ok_or_else(|| {
                PhpException::new(
                    PhpClass::InvalidArgumentException,
                    format!("Rate limiter \"{id}\" does not exist."),
                )
                .throwable()
            })
    }

    fn provided_services(&self) -> Vec<String> {
        self.0.iter().map(|(name, _)| name.clone()).collect()
    }
}

/// `KernelEvents::CONTROLLER_ARGUMENTS.'.'.RateLimit::class`.
static CONTROLLER_ARGUMENTS_EVENT: LazyLock<String> = LazyLock::new(|| {
    format!(
        "{}.{}",
        KernelEvents::CONTROLLER_ARGUMENTS,
        RateLimit::CLASS
    )
});

fn rate_limiter_error(error: symfony_rate_limiter::exception::Error) -> Throwable {
    Arc::new(error)
}

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

/// The attribute, from the ported struct or another object's properties.
fn attribute_of(attribute: &Value) -> Option<RateLimit> {
    let Value::Object(o) = attribute else {
        return None;
    };
    if let Some(a) = o.downcast_ref::<RateLimit>() {
        return Some(a.clone());
    }
    let properties = o.properties();
    let get = |name: &str| properties.get(&Key::from(name)).cloned();
    Some(RateLimit {
        limiter: get("limiter")?
            .to_php_string()?
            .to_string_lossy()
            .into_owned(),
        key: get("key").filter(|k| !k.is_null()),
        tokens: match get("tokens") {
            Some(Value::Int(tokens)) => tokens,
            _ => 1,
        },
        methods: match get("methods") {
            Some(Value::Array(methods)) => methods
                .iter()
                .filter_map(|(_, m)| m.to_php_string())
                .map(|m| m.to_string_lossy().into_owned())
                .collect(),
            _ => Vec::new(),
        },
    })
}

/// `strtr(rawurlencode(rawurldecode($path)), ['%2F' => '/'])`: the path
/// with one percent-encoding.
fn normalized_path(path: &[u8]) -> Vec<u8> {
    rawurldecode(path)
        .split(|&byte| byte == b'/')
        .map(rawurlencode)
        .collect::<Vec<_>>()
        .join(&b'/')
}

/// `RateLimitAttributeListener`.
#[derive(Clone)]
pub struct RateLimitAttributeListener {
    limiters: Arc<dyn RateLimiterProvider>,
}

impl std::fmt::Debug for RateLimitAttributeListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RateLimitAttributeListener")
            .finish_non_exhaustive()
    }
}

impl RateLimitAttributeListener {
    /// `new RateLimitAttributeListener($limiters)`.
    pub fn new(limiters: Arc<dyn RateLimiterProvider>) -> Self {
        Self { limiters }
    }

    /// `onKernelControllerAttribute($event)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an unknown limiter, `\TypeError` for
    /// a key that is not a string, `TooManyRequestsHttpException` when the
    /// limit is reached, the limiter's exceptions.
    pub fn on_kernel_controller_attribute(
        &self,
        event: &ControllerAttributeEvent,
    ) -> Result<(), Throwable> {
        let request = match &event.kernel_event {
            AttributeKernelEvent::Controller(e) => e.get_request(),
            AttributeKernelEvent::ControllerArguments(e) => e.get_request(),
            AttributeKernelEvent::View(e) => e.get_request().clone(),
            AttributeKernelEvent::Response(e) => e.get_request().clone(),
            AttributeKernelEvent::Exception(e) => e.get_request().clone(),
            AttributeKernelEvent::FinishRequest(e) => e.get_request().clone(),
        };
        let Some(attribute) = attribute_of(&event.attribute) else {
            return Ok(());
        };

        if !attribute.methods.is_empty() {
            let method = request
                .with_mut(symfony_http_foundation::request::Request::get_method)
                .map_err(foundation)?;
            if !attribute
                .methods
                .iter()
                .any(|m| m.as_bytes() == method.as_bytes())
            {
                return Ok(());
            }
        }

        if !self.limiters.has(&attribute.limiter) {
            return Err(PhpException::new(
                PhpClass::InvalidArgumentException,
                format!(
                    "Rate limiter \"{}\" does not exist. Did you forget to configure it? Available limiters: \"{}\".",
                    attribute.limiter,
                    self.limiters.provided_services().join("\", \"")
                ),
            )
            .throwable());
        }

        let key: PhpString = match &attribute.key {
            None => request.with_mut(|r| -> Result<PhpString, Throwable> {
                let ip = r.get_client_ip().map_err(foundation)?;
                let path_info = r.get_path_info().map_err(foundation)?;
                let ip = ip.map_or_else(
                    || "unknown".to_owned(),
                    |ip| ip.to_string_lossy().into_owned(),
                );
                // An IPv6 client commonly gets a whole /64 network, so limit it by that network
                let ip = if ip.parse::<Ipv6Addr>().is_ok() {
                    anonymize(&ip, 0, 8).map_err(foundation)?
                } else {
                    ip
                };
                let mut key = ip.into_bytes();
                key.push(b'~');
                key.extend(normalized_path(path_info.as_bytes()));
                Ok(PhpString::from(key))
            })?,
            Some(key) => match event.evaluate(key, None)? {
                Value::String(key) => key,
                other => {
                    return Err(PhpException::new(
                        PhpClass::TypeError,
                        format!(
                            "The value of the \"$key\" option of the \"{}\" attribute must evaluate to a string, \"{}\" given.",
                            RateLimit::CLASS,
                            other.debug_type()
                        ),
                    )
                    .throwable());
                }
            },
        };

        let rate_limit = self
            .limiters
            .get(&attribute.limiter)?
            .create(Some(&key.to_string_lossy()))
            .map_err(rate_limiter_error)?
            .consume(attribute.tokens)
            .map_err(rate_limiter_error)?;

        if !rate_limit.is_accepted() {
            let retry_after =
                (rate_limit.get_retry_after().get_timestamp() - php_value::clock::time()).max(0);
            return Err(HttpException::too_many_requests(
                Value::Int(retry_after),
                HttpArgs::default(),
            )
            .throwable());
        }
        Ok(())
    }

    /// `onKernelControllerArguments($event)` (internal): without a
    /// `ControllerAttributesListener`, the `RateLimit` attributes of the
    /// controller.
    ///
    /// # Errors
    ///
    /// See [`Self::on_kernel_controller_attribute`].
    pub fn on_kernel_controller_arguments(
        &self,
        event: &ControllerArgumentsEvent,
    ) -> Result<(), Throwable> {
        for attribute in event.get_attributes(Some(RateLimit::CLASS)).values() {
            let attribute_event = ControllerAttributeEvent::new(
                attribute.clone(),
                AttributeKernelEvent::ControllerArguments(event.clone()),
            )
            .with_expression_language(Arc::new(ExpressionLanguage::new()));
            self.on_kernel_controller_attribute(&attribute_event)?;
        }
        Ok(())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        if !controller_attributes_listener::is_loaded() {
            return vec![(
                KernelEvents::CONTROLLER_ARGUMENTS,
                Subscription::Prioritized("onKernelControllerArguments", -10000),
            )];
        }

        vec![(
            CONTROLLER_ARGUMENTS_EVENT.as_str(),
            Subscription::Method("onKernelControllerAttribute"),
        )]
    }
}

fn argument_error(method: &str, class: &str) -> Throwable {
    PhpException::new(
        PhpClass::TypeError,
        format!("{CLASS}::{method}(): Argument #1 ($event) must be of type {class}"),
    )
    .throwable()
}

impl Callable for RateLimitAttributeListener {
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
            "onKernelControllerArguments" => {
                let Some(event) = event.downcast_ref::<ControllerArgumentsEvent>() else {
                    return Err(Box::new(argument_error(
                        method,
                        ControllerArgumentsEvent::CLASS,
                    )));
                };
                self.on_kernel_controller_arguments(event)
                    .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
            }
            "onKernelControllerAttribute" => {
                let Some(event) = event.downcast_ref::<ControllerAttributeEvent>() else {
                    return Err(Box::new(argument_error(
                        method,
                        ControllerAttributeEvent::CLASS,
                    )));
                };
                self.on_kernel_controller_attribute(event)
                    .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for RateLimitAttributeListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
