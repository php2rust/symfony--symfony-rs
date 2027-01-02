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

use php2rs_compatibility_tools::value::url::{rawurldecode, rawurlencode};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_http_foundation::header_bag::HeaderValues;
use symfony_http_foundation::ip_utils::anonymize;
use symfony_http_foundation::request::Request;
use symfony_rate_limiter::rate_limiter_factory_interface::RateLimiterFactoryInterface;
use symfony_rate_limiter::{Error, RateLimitExceededEvent};

use crate::applied_rate_limit::AppliedRateLimit;
use crate::attribute::http_methods;
use crate::controller_attribute_event::{AttributeKernelEvent, ControllerAttributeEvent};
use crate::controller_attributes_listener;
use crate::event::{ControllerArgumentsEvent, ResponseEvent};
use crate::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable, from_box};
use crate::http_kernel::KernelEvents;
use crate::key_placeholder_resolver::resolve;
use crate::lock_attribute_listener::{argument_error, contains, kernel_event_of, reads_arguments};
use crate::weak_map::WeakMap;

/// `Symfony\Component\HttpKernel\EventListener\RateLimitAttributeListener`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\EventListener\\RateLimitAttributeListener";

/// The request attribute that holds the [`AppliedRateLimit`]s
/// (`RateLimitAttributeListener::RATE_LIMIT_ATTRIBUTE`, internal).
pub const RATE_LIMIT_ATTRIBUTE: &str = "_rate_limit";

/// `#[RateLimit($limiter, $key, $tokens, $methods, $exposeHeaders, $if)]`.
#[derive(Debug, Clone)]
pub struct RateLimit {
    /// The attribute's class: [`RateLimit::CLASS`] or a subclass.
    pub class: String,
    /// The name of the rate limiter.
    pub limiter: String,
    /// `string|Expression|\Closure|null`: the key of the limiter (the
    /// client IP, or its /64 network for IPv6, and the path when null).
    pub key: Option<Value>,
    /// The tokens to consume.
    pub tokens: i64,
    /// The upper-cased methods, with `HEAD` after them when `GET` is one.
    pub methods: Vec<String>,
    /// Whether the `X-RateLimit-*` response headers may show the state of
    /// this limiter.
    pub expose_headers: bool,
    /// `bool|Expression|\Closure`: whether the rate limit applies.
    pub condition: Value,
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
        Self::new_of_class(Self::CLASS, limiter, key, tokens, methods)
    }

    /// `new $class(...)` of a subclass.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for fewer than one token.
    pub fn new_of_class(
        class: &str,
        limiter: &str,
        key: Option<Value>,
        tokens: i64,
        methods: &[&str],
    ) -> Result<Self, Throwable> {
        if tokens < 1 {
            return Err(PhpException::new(
                PhpClass::InvalidArgumentException,
                format!(
                    "The \"$tokens\" argument of \"{class}\" must be greater than 0, \"{tokens}\" given."
                ),
            )
            .throwable());
        }

        Ok(Self {
            class: class.to_owned(),
            limiter: limiter.to_owned(),
            key,
            tokens,
            methods: http_methods(methods),
            expose_headers: false,
            condition: Value::Bool(true),
        })
    }

    /// With `$exposeHeaders`.
    #[must_use]
    pub fn expose_headers(mut self, expose_headers: bool) -> Self {
        self.expose_headers = expose_headers;
        self
    }

    /// With `$if`.
    #[must_use]
    pub fn when(mut self, condition: Value) -> Self {
        self.condition = condition;
        self
    }

    /// As an attribute object.
    pub fn object(self) -> Value {
        Value::Object(Arc::new(self))
    }
}

impl php2rs_compatibility_tools::value::PhpObject for RateLimit {
    fn class(&self) -> &str {
        &self.class
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class) || class.eq_ignore_ascii_case(Self::CLASS)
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
        properties.insert("exposeHeaders", Value::Bool(self.expose_headers));
        properties.insert("if", self.condition.clone());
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

/// The kernel events of the controller, and their names for the
/// `RateLimit` attribute.
static ATTRIBUTE_EVENTS: LazyLock<[String; 2]> = LazyLock::new(|| {
    [KernelEvents::CONTROLLER, KernelEvents::CONTROLLER_ARGUMENTS]
        .map(|event| format!("{event}.{}", RateLimit::CLASS))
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
        class: o.class().to_owned(),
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
        expose_headers: matches!(get("exposeHeaders"), Some(Value::Bool(true))),
        condition: get("if").unwrap_or(Value::Bool(true)),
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

/// `RateLimitAttributeListener`. Clones share their state.
#[derive(Clone)]
pub struct RateLimitAttributeListener {
    limiters: Arc<dyn RateLimiterProvider>,
    expression_language: Arc<ExpressionLanguage>,
    /// The attributes of a request that consumed tokens as soon as its
    /// controller was known.
    consumed_before_arguments: Arc<WeakMap<Request, Vec<Value>>>,
}

impl std::fmt::Debug for RateLimitAttributeListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RateLimitAttributeListener")
            .finish_non_exhaustive()
    }
}

impl RateLimitAttributeListener {
    /// `new RateLimitAttributeListener($limiters, $expressionLanguage)`.
    pub fn new(
        limiters: Arc<dyn RateLimiterProvider>,
        expression_language: Option<Arc<ExpressionLanguage>>,
    ) -> Self {
        Self {
            limiters,
            expression_language: expression_language
                .unwrap_or_else(|| Arc::new(ExpressionLanguage::new())),
            consumed_before_arguments: Arc::default(),
        }
    }

    /// `onKernelControllerAttribute($event, $eventName, $dispatcher)`:
    /// consumes tokens as soon as the controller is known, or once its
    /// arguments are resolved when the key or the condition reads them.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an unknown limiter, `\TypeError` for
    /// a key that is not a string, `TooManyRequestsHttpException` when the
    /// limit is reached, the limiter's exceptions.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    pub fn on_kernel_controller_attribute(
        &self,
        event: &ControllerAttributeEvent,
        dispatcher: Option<&dyn EventDispatcherInterface>,
    ) -> Result<(), Throwable> {
        let request = event.kernel_event.get_request();
        let Some(attribute) = attribute_of(&event.attribute) else {
            return Ok(());
        };

        if matches!(event.kernel_event, AttributeKernelEvent::Controller(_)) {
            let language = &self.expression_language;
            if attribute
                .key
                .iter()
                .chain([&attribute.condition])
                .any(|value| reads_arguments(language, value))
            {
                return Ok(());
            }
            self.consumed_before_arguments
                .push(&request, event.attribute.clone());
        } else if contains(
            self.consumed_before_arguments.get(&request),
            &event.attribute,
        ) {
            return Ok(());
        }

        if !attribute.methods.is_empty() {
            let method = request.with_mut(Request::get_method).map_err(foundation)?;
            if !attribute
                .methods
                .iter()
                .any(|m| m.as_bytes() == method.as_bytes())
            {
                return Ok(());
            }
        }

        match event.evaluate(&attribute.condition, None)? {
            Value::Bool(true) => {}
            Value::Bool(false) => return Ok(()),
            condition => {
                return Err(PhpException::new(
                    PhpClass::TypeError,
                    format!(
                        "The value of the \"$if\" option of the \"{}\" attribute must evaluate to a boolean, \"{}\" given.",
                        attribute.class,
                        condition.debug_type()
                    ),
                )
                .throwable());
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
            Some(Value::String(key)) if key.as_bytes().contains(&b'{') => resolve(key, event)?,
            Some(key) => match event.evaluate(key, None)? {
                Value::String(key) => key,
                other => {
                    return Err(PhpException::new(
                        PhpClass::TypeError,
                        format!(
                            "The value of the \"$key\" option of the \"{}\" attribute must evaluate to a string, \"{}\" given.",
                            attribute.class,
                            other.debug_type()
                        ),
                    )
                    .throwable());
                }
            },
        };

        let key = key.to_string_lossy().into_owned();
        let rate_limit = self
            .limiters
            .get(&attribute.limiter)?
            .create(Some(&key))
            .map_err(rate_limiter_error)?
            .consume(attribute.tokens)
            .map_err(rate_limiter_error)?;

        let candidate = AppliedRateLimit {
            rate_limit: rate_limit.clone(),
            tokens: attribute.tokens,
            expose_headers: attribute.expose_headers,
        };
        request.with_mut(|r| {
            let applied = r.attributes().get(RATE_LIMIT_ATTRIBUTE, Value::Null);
            let applied = match &applied {
                Value::Array(applied) => applied.values().cloned().collect(),
                _ => Vec::new(),
            };
            let applied = applied.into_iter().chain([Value::new_object(candidate)]);
            r.attributes_mut()
                .set(RATE_LIMIT_ATTRIBUTE, Value::Array(PhpArray::list(applied)));
        });

        if !rate_limit.is_accepted() {
            if let Some(dispatcher) = dispatcher {
                let mut exceeded = RateLimitExceededEvent::new(
                    rate_limit.clone(),
                    Some(attribute.limiter),
                    Some(key),
                );
                dispatcher.dispatch(&mut exceeded, None).map_err(from_box)?;
            }

            let retry_after = (rate_limit.get_retry_after().get_timestamp()
                - php2rs_compatibility_tools::value::clock::time())
            .max(0);
            return Err(HttpException::too_many_requests(
                Value::Int(retry_after),
                HttpArgs {
                    previous: Some(rate_limiter_error(Error::RateLimitExceeded(Box::new(
                        rate_limit,
                    )))),
                    ..HttpArgs::default()
                },
            )
            .throwable());
        }
        Ok(())
    }

    /// `onKernelController($event, $eventName, $dispatcher)` (internal): without a
    /// `ControllerAttributesListener`, the `RateLimit` attributes of the
    /// controller.
    ///
    /// # Errors
    ///
    /// See [`Self::on_kernel_controller_attribute`].
    pub fn on_kernel_controller(
        &self,
        event: &AttributeKernelEvent,
        dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        let attributes = match event {
            AttributeKernelEvent::Controller(e) => e.get_attributes(Some(RateLimit::CLASS)),
            AttributeKernelEvent::ControllerArguments(e) => {
                e.get_attributes(Some(RateLimit::CLASS))
            }
            _ => return Ok(()),
        };
        for attribute in attributes.values() {
            let attribute_event = ControllerAttributeEvent::new(attribute.clone(), event.clone())
                .with_expression_language(self.expression_language.clone());
            self.on_kernel_controller_attribute(&attribute_event, Some(dispatcher))?;
        }
        Ok(())
    }

    /// `onKernelResponse($event)`: adds the `X-RateLimit-*` headers.
    ///
    /// # Errors
    ///
    /// What the response throws.
    pub fn on_kernel_response(event: &ResponseEvent) -> Result<(), Throwable> {
        if !event.is_main_request() {
            return Ok(());
        }
        let applied = event
            .get_request()
            .with(|r| r.attributes().get(RATE_LIMIT_ATTRIBUTE, Value::Null));
        let applied = AppliedRateLimit::list_of(&applied);
        let Some((applied, reset_at)) = most_restrictive_exposed(&applied) else {
            return Ok(());
        };

        #[expect(
            clippy::cast_possible_truncation,
            reason = "PHP's (int) of a small float"
        )]
        let remaining = (applied.get_remaining_calls() as i64).max(0);
        let headers = [
            (
                "X-RateLimit-Limit",
                applied.rate_limit.get_limit() / applied.tokens,
            ),
            ("X-RateLimit-Remaining", remaining),
            ("X-RateLimit-Reset", reset_at),
        ];
        event.get_response().with_mut(|response| {
            if headers.iter().any(|(name, _)| response.headers().has(name)) {
                return Ok(());
            }

            response.set_private().map_err(foundation)?;

            // Fields like CDN-Cache-Control replace Cache-Control for the caches they target (RFC 9213)
            let cache_control = response.headers().get("Cache-Control", None);
            let targeted: Vec<Key> = response
                .headers()
                .all_preserve_case()
                .iter()
                .map(|(name, _)| name.clone())
                .filter(|name| {
                    let name = name.bytes().to_ascii_lowercase();
                    name.ends_with(b"-cache-control")
                })
                .collect();
            for name in targeted {
                response
                    .headers_mut()
                    .set(
                        &name.bytes(),
                        HeaderValues::One(cache_control.clone()),
                        true,
                    )
                    .map_err(foundation)?;
            }

            for (name, value) in headers {
                response
                    .headers_mut()
                    .set(name.as_bytes(), value.to_string().as_str(), true)
                    .map_err(foundation)?;
            }
            Ok(())
        })
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        if !controller_attributes_listener::is_loaded() {
            return vec![
                (
                    KernelEvents::CONTROLLER,
                    Subscription::Prioritized("onKernelController", -10000),
                ),
                (
                    KernelEvents::CONTROLLER_ARGUMENTS,
                    Subscription::Prioritized("onKernelController", -10000),
                ),
                (
                    KernelEvents::RESPONSE,
                    Subscription::Method("onKernelResponse"),
                ),
            ];
        }

        ATTRIBUTE_EVENTS
            .iter()
            .map(|event| {
                (
                    event.as_str(),
                    Subscription::Method("onKernelControllerAttribute"),
                )
            })
            .chain([(
                KernelEvents::RESPONSE,
                Subscription::Method("onKernelResponse"),
            )])
            .collect()
    }
}

/// `getMostRestrictiveExposedRateLimit($applied)`, with the timestamp of
/// its reset.
fn most_restrictive_exposed(applied: &[AppliedRateLimit]) -> Option<(&AppliedRateLimit, i64)> {
    let exposed = |candidate: &AppliedRateLimit| {
        candidate
            .expose_headers
            .then(|| candidate.rate_limit.get_reset_at())
            .flatten()
            .map(php2rs_compatibility_tools::date::DateTimeImmutable::get_timestamp)
    };
    // the first rejection takes precedence: it either stopped attribute processing or was handed to the controller
    if let Some(rejected) = applied.iter().find(|a| !a.rate_limit.is_accepted()) {
        return exposed(rejected).map(|reset_at| (rejected, reset_at));
    }

    let mut selected: Option<(&AppliedRateLimit, i64)> = None;
    for candidate in applied {
        if let Some(reset_at) = exposed(candidate)
            && selected.is_none_or(|(selected, _)| {
                candidate.get_remaining_calls() < selected.get_remaining_calls()
            })
        {
            selected = Some((candidate, reset_at));
        }
    }
    selected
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
        dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        let wrong = |class: &str| argument_error(CLASS, method, class);
        match method {
            "onKernelController" => kernel_event_of(event)
                .ok_or_else(|| wrong(ControllerArgumentsEvent::CLASS))
                .and_then(|event| self.on_kernel_controller(&event, dispatcher)),
            "onKernelControllerAttribute" => event
                .downcast_ref::<ControllerAttributeEvent>()
                .ok_or_else(|| wrong(ControllerAttributeEvent::CLASS))
                .and_then(|event| self.on_kernel_controller_attribute(event, Some(dispatcher))),
            "onKernelResponse" => event
                .downcast_ref::<ResponseEvent>()
                .ok_or_else(|| wrong(ResponseEvent::CLASS))
                .and_then(Self::on_kernel_response),
            other => return Err(UndefinedMethod::error(CLASS, other)),
        }
        .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
    }
}

impl EventSubscriber for RateLimitAttributeListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
