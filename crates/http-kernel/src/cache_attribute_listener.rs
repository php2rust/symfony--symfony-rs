//! Port of Symfony\Component\HttpKernel\EventListener\CacheAttributeListener.php:
//! sets the HTTP cache headers that `#[Cache]` attributes describe, and
//! answers `304 Not Modified` before the controller runs when the
//! attribute's `lastModified` or `etag` matches the request.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/CacheAttributeListener.php
//!
//! `getSubscribedEvents()` asks whether `ControllerAttributesListener` is
//! loaded (`class_exists($class, false)`): here, whether one was made
//! ([`crate::controller_attributes_listener::is_loaded`]). `strtotime()`
//! and `idate('Z')` use the default time zone, through `DateTimeImmutable`.

use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, WeakHandle};
use sha2::{Digest, Sha256};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_expression_language::ConstantFunctionProvider;
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::targeted_cache_control::TargetedCacheControl;

use crate::cache_attribute::{self, Cache, CacheObject, Dynamic, Time};
use crate::controller::{Controller, ControllerResult, ResponseHandle};
use crate::controller_attribute_event::{AttributeKernelEvent, ControllerAttributeEvent};
use crate::controller_attributes_listener;
use crate::event::{ControllerArgumentsEvent, ResponseEvent};
use crate::exception::{PhpClass, PhpException, Throwable};
use crate::http_kernel::KernelEvents;

/// `Symfony\Component\HttpKernel\EventListener\CacheAttributeListener`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\EventListener\\CacheAttributeListener";

/// The status codes whose responses get the headers.
/// `KernelEvents::CONTROLLER_ARGUMENTS.'.'.Cache::class`.
static CONTROLLER_ARGUMENTS_EVENT: LazyLock<String> = LazyLock::new(|| {
    format!(
        "{}.{}",
        KernelEvents::CONTROLLER_ARGUMENTS,
        cache_attribute::CLASS
    )
});

/// `KernelEvents::RESPONSE.'.'.Cache::class`.
static RESPONSE_EVENT: LazyLock<String> =
    LazyLock::new(|| format!("{}.{}", KernelEvents::RESPONSE, cache_attribute::CLASS));

const CACHEABLE_STATUSES: [i64; 9] = [200, 203, 300, 301, 302, 304, 308, 404, 410];

fn error(e: impl std::error::Error + Send + Sync + 'static) -> Throwable {
    Arc::new(e)
}

fn type_error(message: String) -> Throwable {
    PhpException::new(PhpClass::TypeError, message).throwable()
}

/// The targeted fields that copy `Cache-Control`, for a response that the
/// controller made private or no-store; `None` (`false`) for the others.
type RestrictedFields = Option<Vec<String>>;

/// `CacheAttributeListener`.
#[derive(Default)]
pub struct CacheAttributeListener {
    expression_language: OnceLock<Arc<ExpressionLanguage>>,
    /// `$hasPublicOrPrivateCacheControlDirective`: whether the public or
    /// private directive of a response was set by the controller or by a
    /// more specific attribute.
    has_visibility: Mutex<Vec<(WeakHandle<Response>, bool)>>,
    restricted_targeted_fields: Mutex<Vec<(WeakHandle<Response>, RestrictedFields)>>,
}

impl CacheAttributeListener {
    /// `new CacheAttributeListener()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `new CacheAttributeListener($expressionLanguage)`.
    pub fn with_expression_language(
        expression_language: impl Into<Arc<ExpressionLanguage>>,
    ) -> Self {
        let listener = Self::default();
        let _ = listener.expression_language.set(expression_language.into());
        listener
    }

    /// `onKernelControllerAttribute($event)`.
    ///
    /// # Errors
    ///
    /// What an expression or a closure throws, or a `\TypeError` when
    /// `if` is not a bool.
    pub fn on_kernel_controller_attribute(
        &self,
        event: &ControllerAttributeEvent,
    ) -> Result<(), Throwable> {
        let Some(cache) = CacheObject::of(&event.attribute) else {
            return Ok(());
        };

        match &event.kernel_event {
            AttributeKernelEvent::ControllerArguments(_) => {
                // Evaluated by evaluate_attributes() once all the attributes of the controller have been handled,
                // so that the 304 response doesn't skip an attribute declared after this one, like #[IsGranted]
                if cache.evaluated().is_none() {
                    cache.set_evaluated(false);
                }
                Ok(())
            }
            AttributeKernelEvent::Response(kernel_event) => {
                // An attribute that wasn't evaluated before the controller doesn't apply,
                // e.g. when another attribute, like #[IsGranted], denied the request
                if cache.evaluated() != Some(true) {
                    return Ok(());
                }

                let response = kernel_event.get_response();
                if !CACHEABLE_STATUSES.contains(&response.with(Response::get_status_code)) {
                    return Ok(());
                }
                self.process_attribute_after_controller(&cache.get(), response)
            }
            _ => Ok(()),
        }
    }

    /// `evaluateAttributes($event)` (internal).
    ///
    /// # Errors
    ///
    /// See [`Self::on_kernel_controller_attribute`].
    pub fn evaluate_attributes(&self, event: &ControllerArgumentsEvent) -> Result<(), Throwable> {
        let request = event.get_request();
        let mut variables: Option<PhpArray> = None;
        let mut not_modified_response = None;

        let attributes = Value::Array(event.get_attributes(Some(cache_attribute::CLASS)));
        for cache in caches(&attributes) {
            if cache.evaluated() != Some(false) {
                continue;
            }

            if variables.is_none() {
                variables = self.get_variables(&cache.get(), &request, event);
            }
            if let Some(variables) = &variables {
                cache.with(|c| c.variables = Some(variables.clone()));
            }
            let response = self.process_attribute_before_controller(cache, &request)?;
            not_modified_response = not_modified_response.or(response);
            cache.set_evaluated(true);
        }

        let Some(response) = not_modified_response else {
            return Ok(());
        };

        // The failure of a recoverable attribute, like an invalid signature, was passed to the controller, which has to handle it
        if event
            .get_arguments()
            .iter()
            .any(|argument| matches!(argument, Value::Object(o) if o.instance_of("Throwable")))
        {
            return Ok(());
        }

        answer(event, response);
        Ok(())
    }

    /// `onKernelControllerArguments($event)` (internal since 8.1).
    ///
    /// # Errors
    ///
    /// See [`Self::on_kernel_controller_attribute`].
    pub fn on_kernel_controller_arguments(
        &self,
        event: &ControllerArgumentsEvent,
    ) -> Result<(), Throwable> {
        let request = event.get_request();

        let stored = request.with(|r| r.attributes().get("_cache", Value::Null));
        let attributes = match stored {
            Value::Null => Value::Array(event.get_attributes(Some(cache_attribute::CLASS))),
            other => other,
        };
        if !attributes.is_truthy() {
            return Ok(());
        }

        request.with_mut(|r| r.attributes_mut().set("_cache", attributes.clone()));
        let mut variables: Option<PhpArray> = None;

        for cache in caches(&attributes) {
            if variables.is_none() {
                variables = self.get_variables(&cache.get(), &request, event);
            }
            if let Some(variables) = &variables {
                cache.with(|c| c.variables = Some(variables.clone()));
            }

            if let Some(response) = self.process_attribute_before_controller(cache, &request)? {
                answer(event, response);
            }
        }
        Ok(())
    }

    /// `onKernelResponse($event)` (internal since 8.1): the attributes in
    /// the request's `_cache`, the last one first.
    ///
    /// # Errors
    ///
    /// A `\TypeError` when an attribute's `lastModified` or `etag` was not
    /// evaluated, or what the response refuses.
    pub fn on_kernel_response(&self, event: &ResponseEvent) -> Result<(), Throwable> {
        let request = event.get_request();

        let attributes = request.with(|r| r.attributes().get("_cache", Value::Null));
        if !matches!(attributes, Value::Array(_)) {
            return Ok(());
        }
        let response = event.get_response();

        if !CACHEABLE_STATUSES.contains(&response.with(Response::get_status_code)) {
            return Ok(());
        }

        let caches: Vec<&CacheObject> = caches(&attributes).collect();
        for cache in caches.iter().rev() {
            self.process_attribute_after_controller(&cache.get(), response)?;
        }
        Ok(())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        if !controller_attributes_listener::is_loaded() {
            return vec![
                (
                    KernelEvents::CONTROLLER_ARGUMENTS,
                    Subscription::Prioritized("onKernelControllerArguments", 10),
                ),
                (
                    KernelEvents::RESPONSE,
                    Subscription::Prioritized("onKernelResponse", -10),
                ),
            ];
        }

        vec![
            (
                CONTROLLER_ARGUMENTS_EVENT.as_str(),
                Subscription::Method("onKernelControllerAttribute"),
            ),
            // after ControllerAttributesListener and before RequestPayloadValueResolver
            (
                KernelEvents::CONTROLLER_ARGUMENTS,
                Subscription::Prioritized("evaluateAttributes", -10001),
            ),
            (
                RESPONSE_EVENT.as_str(),
                Subscription::Method("onKernelControllerAttribute"),
            ),
        ]
    }

    /// `reset()`.
    #[expect(
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn reset(&self) {}

    fn process_attribute_before_controller(
        &self,
        cache: &CacheObject,
        request: &RequestHandle,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let current = cache.get();
        let variables = current.variables.clone().unwrap_or_default();
        let condition = match &current.r#if {
            Dynamic::Value(Value::Bool(condition)) => *condition,
            dynamic => match self.evaluate(dynamic, &variables)? {
                Value::Bool(condition) => {
                    cache.with(|c| c.r#if = Dynamic::Value(Value::Bool(condition)));
                    condition
                }
                other => {
                    return Err(type_error(format!(
                        "The value of the \"$if\" option of the \"{}\" attribute must evaluate to a boolean, \"{}\" given.",
                        cache_attribute::CLASS,
                        other.debug_type()
                    )));
                }
            },
        };

        if !condition {
            return Ok(None);
        }

        let mut response: Option<Response> = None;

        if let Some(last_modified) = &current.last_modified
            && !is_date(last_modified)
        {
            let value = self.evaluate(last_modified, &variables)?;
            set_last_modified(response.get_or_insert_with(Response::default), &value)?;
            cache.with(|c| c.last_modified = Some(Dynamic::Value(value)));
        }

        if let Some(etag) = &current.etag {
            let value = self.evaluate(etag, &variables)?;
            let source = value.to_php_string().unwrap_or_default();
            let etag = sha256_hex(source.as_bytes());
            response
                .get_or_insert_with(Response::default)
                .set_etag(Some(etag.as_bytes()), false)
                .map_err(error)?;
            cache.with(|c| c.etag = Some(Dynamic::Value(Value::from(etag.as_str()))));
        }

        let Some(mut response) = response else {
            return Ok(None);
        };
        let not_modified = request
            .with_mut(|r| response.is_not_modified(r))
            .map_err(error)?;
        Ok(not_modified.then(|| php2rs_compatibility_tools::value::Handle::new(response)))
    }

    /// `$this->hasPublicOrPrivateCacheControlDirective[$response] ??=
    /// $default()`.
    fn has_visibility(&self, response: &ResponseHandle, default: impl FnOnce() -> bool) -> bool {
        let mut known = self.visibilities();
        known.retain(|(known, _)| known.upgrade().is_some());
        if let Some((_, has)) = known.iter().find(|(known, _)| known.is(response)) {
            return *has;
        }
        let has = default();
        known.push((response.downgrade(), has));
        has
    }

    fn restricted_fields(&self) -> MutexGuard<'_, Vec<(WeakHandle<Response>, RestrictedFields)>> {
        self.restricted_targeted_fields
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `$this->restrictedTargetedFields[$response] ??= $default`.
    fn restricted_fields_of(
        &self,
        response: &ResponseHandle,
        default: RestrictedFields,
    ) -> RestrictedFields {
        let mut known = self.restricted_fields();
        known.retain(|(known, _)| known.upgrade().is_some());
        if let Some((_, fields)) = known.iter().find(|(known, _)| known.is(response)) {
            return fields.clone();
        }
        known.push((response.downgrade(), default.clone()));
        default
    }

    /// The part of `processAttributeAfterController()` for an attribute
    /// with a `$target`.
    fn process_targets(
        &self,
        cache: &Cache,
        response: &ResponseHandle,
        mut restricted: RestrictedFields,
    ) -> Result<(), Throwable> {
        for target in &cache.target {
            let name = format!("{target}-Cache-Control");
            response.with_mut(|r| {
                let has_field = r.headers().has(&name);
                let mut cache_control = r.cache_control(target).map_err(error)?;
                match &mut restricted {
                    // The attribute applies as usual to a field that the controller set itself
                    Some(names)
                        if !has_field || names.iter().any(|n| n.eq_ignore_ascii_case(&name)) =>
                    {
                        names.retain(|n| !n.eq_ignore_ascii_case(&name));
                        names.push(name);
                        Ok(())
                    }
                    _ => process_targeted(cache, &mut cache_control),
                }
            })?;
        }

        if let Some(names) = restricted.filter(|names| !names.is_empty()) {
            restrict_targeted_fields(response, &names)?;
            for (known, fields) in self.restricted_fields().iter_mut() {
                if known.is(response) {
                    *fields = Some(names.clone());
                }
            }
        }
        Ok(())
    }

    fn visibilities(&self) -> MutexGuard<'_, Vec<(WeakHandle<Response>, bool)>> {
        self.has_visibility
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `processAttributeAfterController()`.
    fn process_attribute_after_controller(
        &self,
        cache: &Cache,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        if !matches!(cache.r#if, Dynamic::Value(Value::Bool(true))) {
            return Ok(());
        }

        // `array_key_exists($key, $headerBag->cacheControl)`: a directive
        // set by hand, not a computed one.
        let has_directive =
            |key: &str| response.with(|r| r.headers().has_own_cache_control_directive(key));
        // Checked before the attributes are applied, since set_shared_max_age() makes the response public
        let has_visibility = self.has_visibility(response, || {
            has_directive("public") || has_directive("private")
        });

        // Fields like CDN-Cache-Control replace Cache-Control for the caches they target (RFC 9213).
        // They copy Cache-Control if the controller made the response private or no-store, as checked before any attribute is applied.
        let restricted = self.restricted_fields_of(
            response,
            (has_directive("private") || has_directive("no-store")).then(Vec::new),
        );

        if !cache.target.is_empty() {
            return self.process_targets(cache, response, restricted);
        }

        add_validators(cache, response)?;

        if let Some(smaxage) = &cache.smaxage
            && !has_directive("s-maxage")
        {
            let seconds = to_seconds(smaxage);
            // set_shared_max_age() would make public a response that the controller or a more specific attribute made private
            if has_directive("private") {
                add_directive(response, "s-maxage", Value::string(seconds.to_string()))?;
            } else {
                response
                    .with_mut(|r| r.set_shared_max_age(seconds).map(|_| ()))
                    .map_err(error)?;
            }
        }

        if cache.must_revalidate {
            add_directive(response, "must-revalidate", Value::Bool(true))?;
        }

        if let Some(maxage) = &cache.maxage
            && !has_directive("max-age")
        {
            let seconds = to_seconds(maxage);
            response
                .with_mut(|r| r.set_max_age(seconds).map(|_| ()))
                .map_err(error)?;
        }

        for (key, time) in [
            ("max-stale", &cache.max_stale),
            ("stale-while-revalidate", &cache.stale_while_revalidate),
            ("stale-if-error", &cache.stale_if_error),
        ] {
            if let Some(time) = time
                && !has_directive(key)
            {
                add_directive(response, key, Value::Int(to_seconds(time)))?;
            }
        }

        if let Some(expires) = &cache.expires
            && !response.with(|r| r.headers().has("Expires"))
        {
            let date = expires_date(expires)?;
            response
                .with_mut(|r| r.set_expires(Some(&date)).map(|_| ()))
                .map_err(error)?;
        }

        add_vary(response, &cache.vary)?;

        if let Some(public) = cache.public
            && !has_visibility
        {
            response
                .with_mut(|r| {
                    if public {
                        r.set_public()
                    } else {
                        r.set_private()
                    }
                    .map(|_| ())
                })
                .map_err(error)?;
            // The attributes are applied from the most specific one, which wins
            for (known, has) in self.visibilities().iter_mut() {
                *has |= known.is(response);
            }
        }

        if cache.no_store == Some(true) {
            add_directive(response, "no-store", Value::Bool(true))?;
        }

        if cache.no_store == Some(false) {
            response
                .with_mut(|r| r.headers_mut().remove_cache_control_directive("no-store"))
                .map_err(error)?;
        }

        if let Some(names) = restricted {
            restrict_targeted_fields(response, &names)?;
        }
        Ok(())
    }

    /// `getVariables()`: `None` when nothing is evaluated.
    #[expect(
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    fn get_variables(
        &self,
        cache: &Cache,
        request: &RequestHandle,
        event: &ControllerArgumentsEvent,
    ) -> Option<PhpArray> {
        if matches!(cache.r#if, Dynamic::Value(Value::Bool(_)))
            && cache.last_modified.is_none()
            && cache.etag.is_none()
        {
            return None;
        }

        let controller = match event.get_controller().callable() {
            Some(Value::Object(object))
                if !object.instance_of("Closure")
                    && object.class()
                        != php2rs_compatibility_tools::value::object::Closure::CLASS =>
            {
                Value::Object(object.clone())
            }
            Some(Value::Array(callable)) => match callable.get(&Key::Int(0)) {
                Some(object @ Value::Object(_)) => object.clone(),
                _ => Value::Null,
            },
            _ => Value::Null,
        };

        let arguments = event.get_named_arguments();
        let mut variables = PhpArray::new();
        variables.insert("request", RequestObject::value(request.clone()));
        variables.insert("args", Value::Array(arguments.clone()));
        variables.insert("this", controller);
        let attributes = request.with(|r| r.attributes().all().clone());
        array_merge(&mut variables, &attributes);
        array_merge(&mut variables, &arguments);
        Some(variables)
    }

    /// `evaluate($closureOrExpression, $variables)`.
    fn evaluate(&self, dynamic: &Dynamic, variables: &PhpArray) -> Result<Value, Throwable> {
        let argument = |name: &str| variables.get(&Key::from(name)).cloned();
        match dynamic {
            Dynamic::Closure(closure) => {
                let arguments = match argument("args") {
                    Some(Value::Array(arguments)) => arguments,
                    _ => PhpArray::new(),
                };
                let request = argument("request")
                    .as_ref()
                    .and_then(RequestObject::handle)
                    .ok_or_else(|| {
                        type_error("{closure}(): Argument #2 ($request) must be of type Symfony\\Component\\HttpFoundation\\Request, null given".to_owned())
                    })?;
                let this = argument("this").unwrap_or(Value::Null);
                closure(&arguments, &request, &this).map_err(error)
            }
            Dynamic::Expression(expression) => self
                .expression_language()?
                .evaluate(expression, variables)
                .map_err(error),
            Dynamic::Value(value) => {
                let source = value.to_php_string().unwrap_or_default();
                self.expression_language()?
                    .evaluate(source, variables)
                    .map_err(error)
            }
        }
    }

    /// `getExpressionLanguage()`: with `constant()` and `enum()` of all the
    /// constants that [`symfony_routing::condition_constants`] knows.
    fn expression_language(&self) -> Result<&ExpressionLanguage, Throwable> {
        if let Some(language) = self.expression_language.get() {
            return Ok(language);
        }
        let constants = ConstantFunctionProvider::new(
            &["*", "*::*"],
            Arc::new(symfony_routing::condition_constants::current()),
        )
        .map_err(error)?;
        let language = ExpressionLanguage::with(None, &[&constants]).map_err(error)?;
        Ok(self.expression_language.get_or_init(|| Arc::new(language)))
    }
}

/// `Last-Modified` and `ETag`, when the response has none.
fn add_validators(cache: &Cache, response: &ResponseHandle) -> Result<(), Throwable> {
    response.with_mut(|r| -> Result<(), Throwable> {
        if let Some(last_modified) = &cache.last_modified
            && !r.headers().has("Last-Modified")
        {
            set_last_modified(r, &given_value(last_modified))?;
        }

        if let Some(etag) = &cache.etag
            && !r.headers().has("ETag")
        {
            let etag = etag_string(etag)?;
            r.set_etag(Some(etag.as_bytes()), false).map_err(error)?;
        }
        Ok(())
    })
}

/// `restrictTargetedFields($response, $names)`: called after each
/// attribute, so that the fields get the final `Cache-Control` of the
/// response.
fn restrict_targeted_fields(response: &ResponseHandle, names: &[String]) -> Result<(), Throwable> {
    response
        .with_mut(|r| {
            let cache_control = r.headers().get("Cache-Control", None).unwrap_or_default();
            for name in names {
                r.headers_mut()
                    .set(name.as_bytes(), cache_control.clone(), true)?;
            }
            Ok(())
        })
        .map_err(|e: symfony_http_foundation::exception::Error| error(e))
}

/// `processTargetedAttributeAfterController($cache, $cacheControl)`.
fn process_targeted(
    cache: &Cache,
    cache_control: &mut TargetedCacheControl<'_>,
) -> Result<(), Throwable> {
    let mut process = || -> symfony_http_foundation::exception::Result<()> {
        if cache.must_revalidate {
            cache_control.set("must-revalidate", true)?;
        }

        if let Some(maxage) = &cache.maxage
            && !cache_control.has("max-age")?
        {
            cache_control.set_max_age(to_seconds(maxage))?;
        }

        if let Some(time) = &cache.stale_while_revalidate
            && !cache_control.has("stale-while-revalidate")?
        {
            cache_control.set_stale_while_revalidate(to_seconds(time))?;
        }

        if let Some(time) = &cache.stale_if_error
            && !cache_control.has("stale-if-error")?
        {
            cache_control.set_stale_if_error(to_seconds(time))?;
        }

        if let Some(public) = cache.public
            && !cache_control.has("public")?
            && !cache_control.has("private")?
        {
            if public {
                cache_control.set_public()?;
            } else {
                cache_control.set_private()?;
            }
        }

        if let Some(no_store) = cache.no_store {
            cache_control.set_no_store(no_store)?;
        }
        Ok(())
    };
    process().map_err(error)
}

/// `$response->setVary($vary, false)` of the names of `$cache->vary` that
/// the response does not vary on yet.
fn add_vary(response: &ResponseHandle, names: &[String]) -> Result<(), Throwable> {
    let current = response.with(Response::get_vary);
    if names.is_empty() || current.iter().any(|name| name.as_bytes() == b"*") {
        return Ok(());
    }
    if names.iter().any(|name| name == "*") {
        return response
            .with_mut(|r| r.set_vary("*", true).map(|_| ()))
            .map_err(error);
    }
    let missing: Vec<&str> = names
        .iter()
        .map(String::as_str)
        .filter(|name| {
            !current
                .iter()
                .any(|known| known.as_bytes().eq_ignore_ascii_case(name.as_bytes()))
        })
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    response
        .with_mut(|r| r.set_vary(missing, false).map(|_| ()))
        .map_err(error)
}

/// `$event->setController(static fn () => $response,
/// $event->getAttributes('*'))` and `stopPropagation()`.
fn answer(event: &ControllerArgumentsEvent, response: ResponseHandle) {
    let controller = Controller::new(move |_| Ok(ControllerResult::Response(response.clone())));
    event.set_controller(controller, Some(event.get_attributes(Some("*"))));
    event.clone().stop_propagation();
}

/// The `Cache` attributes in a list of attributes.
fn caches(attributes: &Value) -> impl Iterator<Item = &CacheObject> {
    let list = match attributes {
        Value::Array(list) => Some(list),
        _ => None,
    };
    list.into_iter()
        .flat_map(PhpArray::iter)
        .filter_map(|(_, value)| CacheObject::of(value))
}

/// What an after-controller step reads: the evaluated value, or what was
/// given (an `Expression` or a `\Closure` object, which only a type
/// error shows).
fn given_value(dynamic: &Dynamic) -> Value {
    match dynamic {
        Dynamic::Value(value) => value.clone(),
        Dynamic::Expression(_) => {
            Value::new_object(Given("Symfony\\Component\\ExpressionLanguage\\Expression"))
        }
        Dynamic::Closure(_) => Value::new_object(Given("Closure")),
    }
}

/// An object of a class, for a type error's message.
#[derive(Debug)]
struct Given(&'static str);

impl php2rs_compatibility_tools::value::PhpObject for Given {
    fn class(&self) -> &str {
        self.0
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `$lastModified instanceof \DateTimeInterface`.
fn is_date(value: &Dynamic) -> bool {
    matches!(value, Dynamic::Value(Value::Object(o)) if o.instance_of("DateTimeInterface"))
}

/// `$response->setLastModified($value)`: `null` or a date.
fn set_last_modified(response: &mut Response, value: &Value) -> Result<(), Throwable> {
    let date = match value {
        Value::Null => None,
        Value::Object(object) => {
            if let Some(date) = object
                .downcast_ref::<php2rs_compatibility_tools::value::datetime::DateTimeImmutable>()
            {
                Some(date.clone())
            } else if let Some(date) =
                object.downcast_ref::<php2rs_compatibility_tools::value::datetime::DateTime>()
            {
                Some(date.get())
            } else {
                return Err(last_modified_type_error(value));
            }
        }
        _ => return Err(last_modified_type_error(value)),
    };
    response
        .set_last_modified(date.as_ref())
        .map(|_| ())
        .map_err(error)
}

fn last_modified_type_error(value: &Value) -> Throwable {
    type_error(format!(
        "Symfony\\Component\\HttpFoundation\\Response::setLastModified(): Argument #1 ($date) must be of type ?DateTimeInterface, {} given",
        value.debug_type()
    ))
}

/// The string `setEtag()` takes from an attribute's `etag`.
fn etag_string(etag: &Dynamic) -> Result<PhpString, Throwable> {
    let value = given_value(etag);
    match &value {
        Value::Object(_) | Value::Array(_) => Err(type_error(format!(
            "Symfony\\Component\\HttpFoundation\\Response::setEtag(): Argument #1 ($etag) must be of type ?string, {} given",
            value.debug_type()
        ))),
        other => Ok(other.to_php_string().unwrap_or_default()),
    }
}

/// `hash('sha256', $data)`.
fn sha256_hex(data: &[u8]) -> String {
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(data) {
        hex.push(char::from(b"0123456789abcdef"[usize::from(byte >> 4)]));
        hex.push(char::from(b"0123456789abcdef"[usize::from(byte & 15)]));
    }
    hex
}

/// `$response->headers->addCacheControlDirective($key, $value)`.
fn add_directive(response: &ResponseHandle, key: &str, value: Value) -> Result<(), Throwable> {
    response
        .with_mut(|r| r.headers_mut().add_cache_control_directive(key, value))
        .map_err(error)
}

/// `array_merge($into, $from)`: string keys are replaced, integer keys
/// appended.
fn array_merge(into: &mut PhpArray, from: &PhpArray) {
    for (key, value) in from.iter() {
        match key {
            Key::Int(_) => {
                // A list grown by appending always has its next index free.
                let _ = into.push(value.clone());
            }
            Key::Str(_) => {
                into.insert(key.clone(), value.clone());
            }
        }
    }
}

/// `strtotime($time, $now)` in the default time zone; `None` is `false`.
/// A text with a year, a month, a day or a time zone gives its own date; a
/// relative one is `modify()` of the current time, which keeps the DST
/// offset of the current time during the repeated hour of a DST change (see
/// [`expires_date`]; [`to_seconds`] takes the offsets out).
fn strtotime(time: &str, now: i64) -> Option<i64> {
    let zone = php2rs_compatibility_tools::date::date_default_timezone_get();
    let parsed = php2rs_compatibility_tools::date::date_parse(time).ok()?;
    let date = php2rs_compatibility_tools::date::DateTimeImmutable::new(time, Some(&zone)).ok()?;
    if parsed.year.is_some()
        || parsed.month.is_some()
        || parsed.day.is_some()
        || date.get_timezone().get_name() != zone.get_name()
    {
        return Some(date.get_timestamp());
    }
    php2rs_compatibility_tools::date::DateTimeImmutable::from_parts(now, 0, zone)
        .modify(time)
        .ok()
        .map(|date| date.get_timestamp())
}

/// `idate('Z', $timestamp)`: the default time zone's offset.
fn idate_z(timestamp: i64) -> i64 {
    let zone = php2rs_compatibility_tools::date::date_default_timezone_get();
    i64::from(
        php2rs_compatibility_tools::date::DateTimeImmutable::from_parts(timestamp, 0, zone)
            .get_offset(),
    )
}

/// `toSeconds($time)`: a number, or a relative time whose length ignores
/// daylight saving time changes ("1 day" is always 86400 seconds).
fn to_seconds(time: &Time) -> i64 {
    match time {
        Time::Seconds(seconds) => *seconds,
        Time::Text(text)
            if php2rs_compatibility_tools::value::numeric::is_numeric(text.as_bytes()) =>
        {
            php2rs_compatibility_tools::value::numeric::int_cast(&Value::from(text.as_str()))
        }
        Time::Text(text) => {
            let now = php2rs_compatibility_tools::value::clock::time();
            // `false - $now` is `-$now` in PHP.
            let then = strtotime(text, now).unwrap_or(0);
            then - now + idate_z(then) - idate_z(now)
        }
    }
}

/// `toDate($expires)`.
fn expires_date(
    expires: &str,
) -> Result<php2rs_compatibility_tools::value::datetime::DateTimeImmutable, Throwable> {
    let Some(timestamp) = strtotime(expires, php2rs_compatibility_tools::value::clock::time())
    else {
        // `'@'.false` is `'@'`, which the constructor refuses.
        return Err(
            match php2rs_compatibility_tools::date::DateTimeImmutable::new("@", None) {
                Err(e) => error(e),
                Ok(_) => type_error(format!("strtotime({expires}) failed")),
            },
        );
    };
    Ok(
        php2rs_compatibility_tools::value::datetime::DateTimeImmutable::from_timestamp(
            timestamp,
            0,
            php2rs_compatibility_tools::value::datetime::TimeZone::Offset(0),
        ),
    )
}

impl Callable for CacheAttributeListener {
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
        let result = match method {
            "onKernelControllerAttribute" => match event.downcast_ref::<ControllerAttributeEvent>()
            {
                Some(event) => self.on_kernel_controller_attribute(event),
                None => Err(argument_error(method, ControllerAttributeEvent::CLASS)),
            },
            "onKernelControllerArguments" => {
                match event.downcast_ref::<ControllerArgumentsEvent>() {
                    Some(event) => self.on_kernel_controller_arguments(event),
                    None => Err(argument_error(method, ControllerArgumentsEvent::CLASS)),
                }
            }
            "evaluateAttributes" => match event.downcast_ref::<ControllerArgumentsEvent>() {
                Some(event) => self.evaluate_attributes(event),
                None => Err(argument_error(method, ControllerArgumentsEvent::CLASS)),
            },
            "onKernelResponse" => match event.downcast_ref::<ResponseEvent>() {
                Some(event) => self.on_kernel_response(event),
                None => Err(argument_error(
                    method,
                    "Symfony\\Component\\HttpKernel\\Event\\ResponseEvent",
                )),
            },
            other => return Err(UndefinedMethod::error(CLASS, other)),
        };
        result.map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
    }
}

fn argument_error(method: &str, class: &str) -> Throwable {
    type_error(format!(
        "{CLASS}::{method}(): Argument #1 ($event) must be of type {class}"
    ))
}

impl EventSubscriber for CacheAttributeListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
