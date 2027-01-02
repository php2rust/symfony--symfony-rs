//! Port of Symfony\Component\HttpKernel\EventListener\LockAttributeListener.php:
//! acquires the lock of a controller marked `#[Lock]`, answers a 409 when a
//! concurrent request holds it, and releases it once the response is ready
//! (or sent, for a streamed one).
//!
//! The factories (`ServiceProviderInterface` in PHP) are a
//! [`LockFactoryProvider`]. The locks are kept by weak references to the
//! requests, as PHP's `\WeakMap`s do.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/LockAttributeListener.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, WeakHandle};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_expression_language::Expression;
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_expression_language::parser::IGNORE_UNKNOWN_FUNCTIONS;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::streamed_response::Stream;

use crate::controller_attribute_event::{AttributeKernelEvent, ControllerAttributeEvent};
use crate::controller_attributes_listener;
use crate::event::{
    ControllerArgumentsEvent, ControllerEvent, ExceptionEvent, FinishRequestEvent, ResponseEvent,
};
use crate::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable, instance_of};
use crate::http_kernel::KernelEvents;
use crate::key_placeholder_resolver::{int_or_stringable, resolve};
use crate::lock_attribute::Lock;
use crate::request_lock::{
    LOCK_RELEASING_EXCEPTION, LockFactoryProvider, RequestLock, is_conflicted, lock_conflicted,
};
use crate::weak_map::WeakMap;

/// `Symfony\Component\HttpKernel\EventListener\LockAttributeListener`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\EventListener\\LockAttributeListener";

/// The names of the kernel events of the `Lock` attribute.
static ATTRIBUTE_EVENTS: LazyLock<[(String, &str); 5]> = LazyLock::new(|| {
    [
        (KernelEvents::CONTROLLER, "onKernelControllerAttribute"),
        (
            KernelEvents::CONTROLLER_ARGUMENTS,
            "onKernelControllerAttribute",
        ),
        (KernelEvents::RESPONSE, "releaseLocks"),
        (KernelEvents::EXCEPTION, "releaseLocks"),
        (KernelEvents::FINISH_REQUEST, "releaseLocks"),
    ]
    .map(|(event, method)| (format!("{event}.{}", Lock::CLASS), method))
});

/// A lock that a request holds.
#[derive(Clone)]
struct Entry {
    /// The factory and the key.
    id: (String, PhpString),
    lock: Arc<dyn RequestLock>,
    /// The request that acquired it.
    owner: WeakHandle<Request>,
    /// Whether only a read lock is held.
    read: bool,
}

/// The state that the callback of a streamed response shares.
#[derive(Default)]
struct State {
    /// The locks of each main request.
    locks: WeakMap<Request, Vec<Entry>>,
    /// The requests whose locks are released once their streamed response
    /// has been sent.
    streamed_requests: WeakMap<Request, ()>,
    acquired_before_arguments: WeakMap<Request, Vec<Value>>,
}

impl State {
    /// `releaseRequestLocks($mainRequest, $request)`: the locks that the
    /// request acquired, not the ones of the other requests of the stack.
    fn release_request_locks(
        &self,
        main_request: &RequestHandle,
        request: &RequestHandle,
    ) -> Result<(), Throwable> {
        let (released, kept): (Vec<_>, Vec<_>) = self
            .locks
            .take(main_request)
            .unwrap_or_default()
            .into_iter()
            .partition(|entry| entry.owner.is(request));
        if !kept.is_empty() {
            self.locks.set(main_request, kept);
        }
        release(&released)
    }
}

fn release(entries: &[Entry]) -> Result<(), Throwable> {
    for entry in entries {
        match entry.lock.release() {
            // already logged by the lock, and the TTL bounds the damage
            Err(e) if !instance_of(&*e, LOCK_RELEASING_EXCEPTION) => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

/// `LockAttributeListener`.
#[derive(Clone)]
pub struct LockAttributeListener {
    lock_factories: Arc<dyn LockFactoryProvider>,
    request_stack: RequestStack,
    expression_language: Arc<ExpressionLanguage>,
    state: Arc<State>,
}

impl std::fmt::Debug for LockAttributeListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LockAttributeListener")
            .finish_non_exhaustive()
    }
}

impl LockAttributeListener {
    /// `new LockAttributeListener($lockFactories, $requestStack,
    /// $expressionLanguage)`.
    pub fn new(
        lock_factories: Arc<dyn LockFactoryProvider>,
        request_stack: RequestStack,
        expression_language: Option<Arc<ExpressionLanguage>>,
    ) -> Self {
        Self {
            lock_factories,
            request_stack,
            expression_language: expression_language
                .unwrap_or_else(|| Arc::new(ExpressionLanguage::new())),
            state: Arc::default(),
        }
    }

    fn main_request(&self, request: &RequestHandle) -> RequestHandle {
        self.request_stack
            .get_main_request()
            .unwrap_or_else(|| request.clone())
    }

    /// `onKernelControllerAttribute($event)`.
    ///
    /// # Errors
    ///
    /// `ConcurrentRequestHttpException` when another request holds the
    /// lock, `\InvalidArgumentException` for an unknown factory,
    /// `\TypeError` for a key of a wrong type, and what the evaluation or
    /// the lock throws.
    pub fn on_kernel_controller_attribute(
        &self,
        event: &ControllerAttributeEvent,
    ) -> Result<(), Throwable> {
        let Some(attribute) = Lock::of(&event.attribute) else {
            return Ok(());
        };
        let request = event.kernel_event.get_request();

        if matches!(event.kernel_event, AttributeKernelEvent::Controller(_)) {
            if reads_arguments(&self.expression_language, &attribute.key) {
                return Ok(());
            }
            self.state
                .acquired_before_arguments
                .push(&request, event.attribute.clone());
        } else if contains(
            self.state.acquired_before_arguments.get(&request),
            &event.attribute,
        ) {
            return Ok(());
        }

        if !attribute.methods.is_empty() {
            let method = request
                .with_mut(Request::get_method)
                .map_err(|e| -> Throwable { Arc::new(e) })?;
            if !attribute
                .methods
                .iter()
                .any(|m| m.as_bytes() == method.as_bytes())
            {
                return Ok(());
            }
        }

        if !self.lock_factories.has(&attribute.factory) {
            return Err(PhpException::new(
                PhpClass::InvalidArgumentException,
                format!(
                    "Lock factory \"{}\" does not exist. Did you forget to configure it? Available factories: \"{}\".",
                    attribute.factory,
                    self.lock_factories.provided_services().join("\", \"")
                ),
            )
            .throwable());
        }

        let key = lock_key(event, attribute)?;
        self.lock(&request, attribute, &key)
    }

    /// The part of `onKernelControllerAttribute()` that knows the key.
    fn lock(
        &self,
        request: &RequestHandle,
        attribute: &Lock,
        key: &PhpString,
    ) -> Result<(), Throwable> {
        let main_request = self.main_request(request);
        let id = (attribute.factory.clone(), key.clone());
        let held = |entries: &[Entry]| entries.iter().position(|entry| entry.id == id);

        // the same lock is already held for the main request, e.g. when the attribute is set on both the class and the method,
        // or when a fragment is rendered from a controller locked with the same key
        let mut entries = self.state.locks.get(&main_request).unwrap_or_default();
        if let Some(at) = held(&entries)
            && entries[at].lock.is_acquired()?
        {
            // a write lock is needed while only a read lock is held: promote it without waiting,
            // as two requests promoting their read locks would wait for each other
            if !attribute.read && entries[at].read {
                acquire(&*entries[at].lock, attribute, key, false)?;
                entries[at].read = false;
                self.state.locks.set(&main_request, entries);
            }
            return Ok(());
        }

        let lock = self
            .lock_factories
            .get(&attribute.factory)?
            .create_lock(&key.to_string_lossy(), attribute.ttl);
        acquire(&*lock, attribute, key, attribute.blocking)?;

        let entry = Entry {
            id: id.clone(),
            lock,
            owner: request.downgrade(),
            read: attribute.read,
        };
        match held(&entries) {
            Some(at) => entries[at] = entry,
            None => entries.push(entry),
        }
        self.state.locks.set(&main_request, entries);
        Ok(())
    }

    /// `onKernelController($event)` (internal): without a
    /// `ControllerAttributesListener`, the `Lock` attributes of the
    /// controller.
    ///
    /// # Errors
    ///
    /// See [`Self::on_kernel_controller_attribute`].
    pub fn on_kernel_controller(&self, event: &AttributeKernelEvent) -> Result<(), Throwable> {
        let attributes = match event {
            AttributeKernelEvent::Controller(e) => e.get_attributes(Some(Lock::CLASS)),
            AttributeKernelEvent::ControllerArguments(e) => e.get_attributes(Some(Lock::CLASS)),
            _ => return Ok(()),
        };
        for attribute in attributes.values() {
            let event = ControllerAttributeEvent::new(attribute.clone(), event.clone())
                .with_expression_language(self.expression_language.clone());
            self.on_kernel_controller_attribute(&event)?;
        }
        Ok(())
    }

    /// `releaseLocks($event)`: releases the locks acquired for the
    /// request; those of a streamed response once it is sent.
    ///
    /// # Errors
    ///
    /// What a lock throws, but a `LockReleasingException`.
    pub fn release_locks(&self, event: &AttributeKernelEvent) -> Result<(), Throwable> {
        let request = event.get_request();
        let main_request = self.main_request(&request);

        // nothing to release for this request, or its locks are handed over to a streamed response that releases them once sent
        if self.state.streamed_requests.get(&request).is_some()
            || !self
                .state
                .locks
                .get(&main_request)
                .is_some_and(|entries| entries.iter().any(|entry| entry.owner.is(&request)))
        {
            return Ok(());
        }

        if let AttributeKernelEvent::Response(event) = event {
            let response = event.get_response();
            // the callback never runs for HEAD requests and empty responses
            let is_head = request
                .with_mut(|r| r.is_method("HEAD"))
                .map_err(|e| Arc::new(e) as Throwable)?;
            let callback = response.with(|r| {
                let stream = r.stream().filter(|_| !is_head && !r.is_empty());
                stream.and_then(Stream::get_callback)
            });
            if let Some(callback) = callback {
                self.state.streamed_requests.set(&request, ());
                let state = Arc::clone(&self.state);
                response.with_mut(|r| {
                    if let Some(stream) = r.stream_mut() {
                        stream.set_callback(Arc::new(move || {
                            let sent = callback();
                            state.streamed_requests.take(&request);
                            state.release_request_locks(&main_request, &request)?;
                            sent
                        }));
                    }
                });
                return Ok(());
            }
        }

        self.state.release_request_locks(&main_request, &request)
    }

    /// `reset()`.
    ///
    /// # Errors
    ///
    /// What a lock throws, but a `LockReleasingException`.
    pub fn reset(&self) -> Result<(), Throwable> {
        let locks = self.state.locks.drain().concat();
        self.state.streamed_requests.drain();
        release(&locks)
    }

    /// `getAcquiredLocks($request)` (internal): the locks that the request
    /// acquired.
    pub fn get_acquired_locks(&self, request: &RequestHandle) -> Vec<Arc<dyn RequestLock>> {
        self.state
            .locks
            .get(&self.main_request(request))
            .unwrap_or_default()
            .into_iter()
            .filter(|entry| entry.owner.is(request))
            .map(|entry| entry.lock)
            .collect()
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
                    Subscription::Prioritized("releaseLocks", 10000),
                ),
                (
                    KernelEvents::EXCEPTION,
                    Subscription::Prioritized("releaseLocks", 10000),
                ),
                (
                    KernelEvents::FINISH_REQUEST,
                    Subscription::Prioritized("releaseLocks", 10000),
                ),
            ];
        }

        ATTRIBUTE_EVENTS
            .iter()
            .map(|(event, method)| (event.as_str(), Subscription::Method(method)))
            .collect()
    }
}

/// `in_array($attribute, $attributes, true)`.
pub(crate) fn contains(attributes: Option<Vec<Value>>, attribute: &Value) -> bool {
    let Value::Object(attribute) = attribute else {
        return false;
    };
    attributes
        .unwrap_or_default()
        .iter()
        .any(|known| matches!(known, Value::Object(known) if Arc::ptr_eq(known, attribute)))
}

/// The key of the lock, as a string.
fn lock_key(event: &ControllerAttributeEvent, attribute: &Lock) -> Result<PhpString, Throwable> {
    if let Value::String(key) = &attribute.key
        && key.as_bytes().contains(&b'{')
    {
        return resolve(key, event);
    }
    match event.evaluate(&attribute.key, None)? {
        Value::String(key) => Ok(key),
        key => int_or_stringable(&key).ok_or_else(|| {
            PhpException::new(
                PhpClass::TypeError,
                format!(
                    "The value of the \"$key\" option of the \"{}\" attribute must evaluate to a string, an integer or a \"Stringable\" object, \"{}\" given.",
                    attribute.class,
                    key.debug_type()
                ),
            )
            .throwable()
        }),
    }
}

fn acquire(
    lock: &dyn RequestLock,
    attribute: &Lock,
    key: &PhpString,
    blocking: bool,
) -> Result<(), Throwable> {
    let acquired = if attribute.read {
        lock.acquire_read(blocking)
    } else {
        lock.acquire(blocking)
    };
    let previous = match acquired {
        Ok(true) => return Ok(()),
        Ok(false) => lock_conflicted(),
        Err(e) if is_conflicted(&e) => e,
        Err(e) => return Err(e),
    };
    Err(HttpException::concurrent_request(
        key.clone(),
        attribute.factory.as_str(),
        HttpArgs {
            previous: Some(previous),
            ..HttpArgs::default()
        },
    )
    .throwable())
}

/// `readsArguments($value)`: a closure, or an expression that needs more
/// than the request and the controller object.
pub(crate) fn reads_arguments(language: &ExpressionLanguage, value: &Value) -> bool {
    match Expression::of(value) {
        Some(expression) => {
            let names = PhpArray::list(["request", "this"].map(Value::from));
            language
                .lint(expression.clone(), &names, IGNORE_UNKNOWN_FUNCTIONS)
                .is_err()
        }
        None => crate::event::is_evaluable(value),
    }
}

/// The kernel event of a listener's event, as it is or in an attribute
/// event.
pub(crate) fn kernel_event_of(event: &dyn EventObject) -> Option<AttributeKernelEvent> {
    if let Some(event) = event.downcast_ref::<ControllerAttributeEvent>() {
        return Some(event.kernel_event.clone());
    }
    if let Some(event) = event.downcast_ref::<ControllerEvent>() {
        return Some(AttributeKernelEvent::Controller(event.clone()));
    }
    if let Some(event) = event.downcast_ref::<ControllerArgumentsEvent>() {
        return Some(AttributeKernelEvent::ControllerArguments(event.clone()));
    }
    if let Some(event) = event.downcast_ref::<ResponseEvent>() {
        return Some(AttributeKernelEvent::Response(event.clone()));
    }
    if let Some(event) = event.downcast_ref::<ExceptionEvent>() {
        return Some(AttributeKernelEvent::Exception(event.clone()));
    }
    event
        .downcast_ref::<FinishRequestEvent>()
        .map(|event| AttributeKernelEvent::FinishRequest(event.clone()))
}

pub(crate) fn argument_error(listener: &str, method: &str, class: &str) -> Throwable {
    PhpException::new(
        PhpClass::TypeError,
        format!("{listener}::{method}(): Argument #1 ($event) must be of type {class}"),
    )
    .throwable()
}

impl Callable for LockAttributeListener {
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
        let wrong = || argument_error(CLASS, method, "a kernel event");
        match method {
            "onKernelControllerAttribute" => event
                .downcast_ref::<ControllerAttributeEvent>()
                .ok_or_else(|| argument_error(CLASS, method, ControllerAttributeEvent::CLASS))
                .and_then(|event| self.on_kernel_controller_attribute(event)),
            "onKernelController" => kernel_event_of(event)
                .ok_or_else(wrong)
                .and_then(|event| self.on_kernel_controller(&event)),
            "releaseLocks" => kernel_event_of(event)
                .ok_or_else(wrong)
                .and_then(|event| self.release_locks(&event)),
            other => return Err(UndefinedMethod::error(CLASS, other)),
        }
        .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
    }
}

impl EventSubscriber for LockAttributeListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
