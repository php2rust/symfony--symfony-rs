//! Port of Symfony\Component\HttpKernel\EventListener\ProfilerListener.php:
//! collects data for the current request by listening to the kernel
//! events.
//!
//! The profiler is a [`ProfilerListenerTarget`] (what the listener calls
//! on `Profiler`), so a test can give a mock of it; a shared [`Profiler`]
//! is one behind a `Mutex`. PHP's `\SplObjectStorage`s of requests are
//! lists keyed by the request handle's identity.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/ProfilerListener.php

use std::fmt;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::Value;
use php_value::filter::{FILTER_VALIDATE_BOOL, filter_var};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;

use crate::event::{ExceptionEvent, ResponseEvent, TerminateEvent};
use crate::exception::{PhpClass, PhpException, Throwable};
use crate::http_kernel::KernelEvents;
use crate::profiler::{ProfileRef, Profiler};

/// `Symfony\Component\HttpKernel\EventListener\ProfilerListener`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\EventListener\\ProfilerListener";

/// The `Profiler` methods the listener calls.
pub trait ProfilerListenerTarget: Send + Sync {
    /// `enable()`.
    fn enable(&self);

    /// `disable()`.
    fn disable(&self);

    /// `collect($request, $response, $exception)`.
    ///
    /// # Errors
    ///
    /// What the profiler throws.
    fn collect(
        &self,
        request: &RequestHandle,
        response: &mut Response,
        exception: Option<&Throwable>,
    ) -> Result<Option<ProfileRef>, Throwable>;

    /// `saveProfile($profile)`.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    fn save_profile(&self, profile: &ProfileRef) -> Result<bool, Throwable>;
}

impl ProfilerListenerTarget for Mutex<Profiler> {
    fn enable(&self) {
        self.lock().unwrap_or_else(PoisonError::into_inner).enable();
    }

    fn disable(&self) {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .disable();
    }

    fn collect(
        &self,
        request: &RequestHandle,
        response: &mut Response,
        exception: Option<&Throwable>,
    ) -> Result<Option<ProfileRef>, Throwable> {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .collect(request, response, exception)
    }

    fn save_profile(&self, profile: &ProfileRef) -> Result<bool, Throwable> {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .save_profile(profile)
    }
}

/// The listener's mutable properties.
#[derive(Default)]
struct State {
    exception: Option<Throwable>,
    /// `$profiles` and `$parents`, in insertion order.
    profiles: Vec<(RequestHandle, ProfileRef, Option<RequestHandle>)>,
}

/// `ProfilerListener` (`@final`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's $onlyException and $onlyMainRequests"
)]
pub struct ProfilerListener {
    profiler: Arc<dyn ProfilerListenerTarget>,
    request_stack: RequestStack,
    matcher: Option<Arc<dyn RequestMatcherInterface>>,
    only_exception: bool,
    only_main_requests: bool,
    collect_parameter: Option<String>,
    state: Mutex<State>,
}

impl fmt::Debug for ProfilerListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProfilerListener")
            .field("only_exception", &self.only_exception)
            .field("only_main_requests", &self.only_main_requests)
            .field("collect_parameter", &self.collect_parameter)
            .finish_non_exhaustive()
    }
}

impl ProfilerListener {
    /// `new ProfilerListener($profiler, $requestStack, $matcher,
    /// $onlyException, $onlyMainRequests, $collectParameter)`.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's constructor arguments"
    )]
    pub fn new(
        profiler: Arc<dyn ProfilerListenerTarget>,
        request_stack: RequestStack,
        matcher: Option<Arc<dyn RequestMatcherInterface>>,
        only_exception: bool,
        only_main_requests: bool,
        collect_parameter: Option<String>,
    ) -> Self {
        Self {
            profiler,
            request_stack,
            matcher,
            only_exception,
            only_main_requests,
            collect_parameter,
            state: Mutex::new(State::default()),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `onKernelException($event)`.
    pub fn on_kernel_exception(&self, event: &ExceptionEvent) {
        if self.only_main_requests && !event.is_main_request() {
            return;
        }

        self.state().exception = Some(event.get_throwable().clone());
    }

    /// `onKernelResponse($event)`.
    ///
    /// # Errors
    ///
    /// What the matcher, the request's session or the profiler throws.
    pub fn on_kernel_response(&self, event: &ResponseEvent) -> Result<(), Throwable> {
        if self.only_main_requests && !event.is_main_request() {
            return Ok(());
        }

        if self.only_exception && self.state().exception.is_none() {
            return Ok(());
        }

        let request = event.get_request().clone();
        if let Some(parameter) = &self.collect_parameter
            && let Some(value) = Self::collect_parameter_value(&request, parameter)?
        {
            if matches!(
                filter_var(&value, FILTER_VALIDATE_BOOL, &Value::Null),
                Ok(Value::Bool(true))
            ) {
                self.profiler.enable();
            } else {
                self.profiler.disable();
            }
        }

        let exception = self.state().exception.take();

        if let Some(matcher) = &self.matcher
            && !request.with_mut(|r| matcher.matches(r))?
        {
            return Ok(());
        }

        let session = request.with_mut(|r| -> Result<_, Throwable> {
            let stateless = r
                .attributes()
                .get_boolean("_stateless", false)
                .map_err(foundation)?;
            if !stateless && r.has_previous_session().map_err(foundation)? {
                Ok(Some(r.get_session().map_err(foundation)?))
            } else {
                Ok(None)
            }
        })?;

        // the session's usage index, set to PHP_INT_MIN while collecting
        let usage_index = session
            .as_ref()
            .and_then(|session| session.as_session())
            .map(symfony_http_foundation::session::Session::get_usage_index);
        let usage_index_value = usage_index
            .as_ref()
            .map(|index| index.swap(i64::MIN, Ordering::SeqCst));

        let profile = event.get_response().with_mut(|response| {
            self.profiler
                .collect(&request, response, exception.as_ref())
        });

        if let (Some(index), Some(value)) = (usage_index, usage_index_value) {
            index.store(value, Ordering::SeqCst);
        }

        let Some(profile) = profile? else {
            return Ok(());
        };

        let parent = self.request_stack.get_parent_request();
        let mut state = self.state();
        match state.profiles.iter_mut().find(|(r, _, _)| r.same(&request)) {
            Some(entry) => {
                entry.1 = profile;
                entry.2 = parent;
            }
            None => state.profiles.push((request, profile, parent)),
        }
        Ok(())
    }

    /// `$request->attributes->get($p) ?? $request->query->get($p) ??
    /// $request->request->get($p)`, `None` when all are null.
    fn collect_parameter_value(
        request: &RequestHandle,
        parameter: &str,
    ) -> Result<Option<Value>, Throwable> {
        request.with(|r| {
            let value = r.attributes().get(parameter, Value::Null);
            if !value.is_null() {
                return Ok(Some(value));
            }
            let value = r.query().get(parameter, Value::Null).map_err(foundation)?;
            if !value.is_null() {
                return Ok(Some(value));
            }
            let value = r
                .request()
                .get(parameter, Value::Null)
                .map_err(foundation)?;
            Ok((!value.is_null()).then_some(value))
        })
    }

    /// `onKernelTerminate($event)`.
    ///
    /// # Errors
    ///
    /// What saving a profile throws.
    pub fn on_kernel_terminate(&self, _event: &TerminateEvent) -> Result<(), Throwable> {
        let profiles = std::mem::take(&mut self.state().profiles);

        // attach children to parents
        for (_, profile, parent) in &profiles {
            if let Some(parent) = parent
                && let Some((_, parent_profile, _)) =
                    profiles.iter().find(|(r, _, _)| r.same(parent))
            {
                parent_profile.add_child(profile);
            }
        }

        // save profiles
        let result = profiles
            .iter()
            .try_for_each(|(_, profile, _)| self.profiler.save_profile(profile).map(drop));

        self.reset();
        result
    }

    /// `reset()`.
    pub fn reset(&self) {
        let mut state = self.state();
        state.profiles.clear();
        state.exception = None;
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            // low priority to come after listeners that could change the response
            (
                KernelEvents::RESPONSE,
                Subscription::Prioritized("onKernelResponse", -1024),
            ),
            (
                KernelEvents::EXCEPTION,
                Subscription::Prioritized("onKernelException", 0),
            ),
            (
                KernelEvents::TERMINATE,
                Subscription::Prioritized("onKernelTerminate", -1024),
            ),
        ]
    }
}

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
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

impl Callable for ProfilerListener {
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
            "onKernelResponse" => match event.downcast_ref::<ResponseEvent>() {
                Some(event) => self.on_kernel_response(event).map_err(boxed),
                None => Err(type_error(method, ResponseEvent::CLASS)),
            },
            "onKernelException" => match event.downcast_ref::<ExceptionEvent>() {
                Some(event) => {
                    self.on_kernel_exception(event);
                    Ok(())
                }
                None => Err(type_error(method, ExceptionEvent::CLASS)),
            },
            "onKernelTerminate" => match event.downcast_ref::<TerminateEvent>() {
                Some(event) => self.on_kernel_terminate(event).map_err(boxed),
                None => Err(type_error(method, TerminateEvent::CLASS)),
            },
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for ProfilerListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
