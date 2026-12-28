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

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::filter::{FILTER_VALIDATE_BOOL, filter_var};
use php2rs_compatibility_tools::value::url::rawurldecode;
use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};

use crate::controller::ResponseHandle;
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
        response: &ResponseHandle,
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
        response: &ResponseHandle,
        exception: Option<&Throwable>,
    ) -> Result<Option<ProfileRef>, Throwable> {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .collect_shared(request, response, exception)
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
    excluded_paths_pattern: Option<Pcre>,
    /// `$excludedHttpCodePatterns`; `None` excludes every path.
    excluded_http_code_patterns: Vec<(i64, Option<Pcre>)>,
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
            excluded_paths_pattern: None,
            excluded_http_code_patterns: Vec::new(),
            state: Mutex::new(State::default()),
        }
    }

    /// The constructor's `$excludedPaths` (regular expressions matched
    /// against the url-decoded path info of the requests that must not be
    /// profiled) and `$excludedHttpCodes` (status codes with the regular
    /// expressions that restrict each exclusion to matching path infos; an
    /// empty list excludes every response with that status code).
    ///
    /// # Errors
    ///
    /// A `\LogicException` for an invalid regular expression.
    pub fn with_exclusions(
        mut self,
        excluded_paths: &[PhpString],
        excluded_http_codes: &[(i64, Vec<PhpString>)],
    ) -> Result<Self, Throwable> {
        if !excluded_paths.is_empty() {
            self.excluded_paths_pattern = Some(compile_pattern(excluded_paths, "excludedPaths")?);
        }
        for (code, paths) in excluded_http_codes {
            let pattern = if paths.is_empty() {
                None
            } else {
                Some(compile_pattern(paths, "excludedHttpCodes")?)
            };
            self.excluded_http_code_patterns.push((*code, pattern));
        }
        Ok(self)
    }

    /// `isExcluded($request, $response)`.
    fn is_excluded(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<bool, Throwable> {
        if self.excluded_paths_pattern.is_none() && self.excluded_http_code_patterns.is_empty() {
            return Ok(false);
        }

        let path_info = request
            .with_mut(symfony_http_foundation::request::Request::get_path_info)
            .map_err(foundation)?;
        let path_info = rawurldecode(path_info.as_bytes());
        // `preg_match()` gives `false`, with a warning, when it fails.
        let matches = |pattern: &Pcre| pattern.is_match(&path_info).unwrap_or(false);

        if self.excluded_paths_pattern.as_ref().is_some_and(matches) {
            return Ok(true);
        }

        let code = response.with(symfony_http_foundation::response::Response::get_status_code);
        Ok(self
            .excluded_http_code_patterns
            .iter()
            .find(|(excluded, _)| *excluded == code)
            .is_some_and(|(_, pattern)| pattern.as_ref().is_none_or(matches)))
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

        let exception = self.state().exception.take();

        if self.is_excluded(&request, event.get_response())? {
            return Ok(());
        }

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

        let profile = self
            .profiler
            .collect(&request, event.get_response(), exception.as_ref());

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

        // Upstream finishes the FastCGI (or LiteSpeed) response here, so that
        // the client does not wait for the profiles; those servers' PHP
        // functions have no counterpart.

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

/// `compilePattern($regexps, $argument)`.
fn compile_pattern(regexps: &[PhpString], argument: &str) -> Result<Pcre, Throwable> {
    let regexps: Vec<&[u8]> = regexps.iter().map(PhpString::as_bytes).collect();
    let source = [&b"{("[..], &regexps.join(&b"|"[..]), b")}"].concat();
    Pcre::new(&source).map_err(|_| {
        PhpException::new(
            PhpClass::LogicException,
            format!(
                "Invalid regular expression in the \"${argument}\" argument of \"{CLASS}\": \"{}\".",
                String::from_utf8_lossy(&regexps.join(&b"\", \""[..]))
            ),
        )
        .throwable()
    })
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
