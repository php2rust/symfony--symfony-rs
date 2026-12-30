//! Port of Symfony\Component\HttpKernel\EventListener\AbstractSessionListener.php
//! and SessionListener.php: sets the session factory on the main request,
//! and on its response saves a started session, writes or clears the
//! session cookie, makes the response private and checks the request's
//! `_stateless` attribute.
//!
//! `AbstractSessionListener` is [`AbstractSessionListener`] over the
//! subclass's `getSession()` ([`SessionSource`]); `SessionListener` is the
//! one whose session comes from the container's `session_factory`
//! ([`SessionListener`]). PHP's native session (`session_id()`,
//! `session_status()`, `$_SESSION`, `session_get_cookie_params()`) is
//! http-foundation's `php_session`.
//!
//! The request's session factory gets the request whose `getSession()`
//! calls it (http-foundation's `SessionFactory`), which is borrowed
//! meanwhile: the closure reads that request's cookies (PHP's reads the
//! captured request's: the same request unless it was cloned), and sets
//! the session on the captured request when another request asks (the
//! asking request sets it itself).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/AbstractSessionListener.php EventListener/SessionListener.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, TimeZone};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, clock};
use psr_container::ContainerInterface;
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::service_object::call_method;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::cookie::{Cookie, Options};
use symfony_http_foundation::header_bag::ClearCookie;
use symfony_http_foundation::php_session::{self, Status};
use symfony_http_foundation::request::{Request, SessionFactory};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::session::session_factory::for_main_request;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::session::session_utils;
use symfony_http_foundation::session_object::{SessionFactoryObject, SessionObject};

use crate::event::{RequestEvent, ResponseEvent};
use crate::exception::{PhpClass, PhpException, Throwable};
use crate::http_kernel::KernelEvents;

/// `Symfony\Component\HttpKernel\EventListener\SessionListener`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\EventListener\\SessionListener";

/// `AbstractSessionListener::NO_AUTO_CACHE_CONTROL_HEADER`.
pub const NO_AUTO_CACHE_CONTROL_HEADER: &str = "Symfony-Session-NoAutoCacheControl";

/// `Session was used while the request was declared stateless.`
const STATELESS_MESSAGE: &str = "Session was used while the request was declared stateless.";

/// A session as `getSession()` gives it.
pub type SessionResult = Result<Option<Arc<dyn SessionInterface>>, Throwable>;

/// What a subclass of `AbstractSessionListener` implements:
/// `getSession()`, which may read the listener's container.
pub trait SessionSource: Send + Sync + 'static {
    /// `getSession()`.
    fn get_session(&self, container: Option<&Arc<dyn ContainerInterface>>) -> SessionResult;
}

/// `SessionListener::getSession()`: the container's `session_factory`'s
/// `createSession()`, or `null` without one.
#[derive(Debug, Clone, Copy, Default)]
pub struct ContainerSessionSource;

impl SessionSource for ContainerSessionSource {
    fn get_session(&self, container: Option<&Arc<dyn ContainerInterface>>) -> SessionResult {
        let Some(container) = container else {
            return Err(PhpException::new(
                PhpClass::Error,
                "Call to a member function has() on null",
            )
            .throwable());
        };
        if !container.has(b"session_factory") {
            return Ok(None);
        }
        let factory = container.get(b"session_factory")?;
        if let Some(factory) = SessionFactoryObject::factory(&factory) {
            return factory.create_session().map(Some).map_err(foundation);
        }
        let session = call_method(&factory, "createSession", &[]).map_err(di)?;
        SessionObject::session(&session).map(Some).ok_or_else(|| {
            PhpException::new(
                PhpClass::TypeError,
                format!(
                    "{CLASS}::getSession(): Return value must be of type ?Symfony\\Component\\HttpFoundation\\Session\\SessionInterface, {} returned",
                    session.debug_type()
                ),
            )
            .throwable()
        })
    }
}

/// `SessionListener`.
pub type SessionListener = AbstractSessionListener<ContainerSessionSource>;

impl SessionListener {
    /// `new SessionListener($container, $debug, $sessionOptions)`.
    pub fn new(
        container: Option<Arc<dyn ContainerInterface>>,
        debug: bool,
        session_options: PhpArray,
    ) -> Self {
        Self::with_source(ContainerSessionSource, container, debug, session_options)
    }
}

struct Inner<S> {
    container: Option<Arc<dyn ContainerInterface>>,
    debug: bool,
    session_options: PhpArray,
    source: S,
}

/// `abstract class AbstractSessionListener implements
/// EventSubscriberInterface, ResetInterface`, over its subclass's
/// `getSession()`. Clones are the same listener.
pub struct AbstractSessionListener<S> {
    inner: Arc<Inner<S>>,
}

impl<S> Clone for AbstractSessionListener<S> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<S> std::fmt::Debug for AbstractSessionListener<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AbstractSessionListener")
            .field("debug", &self.inner.debug)
            .finish_non_exhaustive()
    }
}

impl<S: SessionSource> AbstractSessionListener<S> {
    /// `new static($container, $debug, $sessionOptions)` of the subclass
    /// whose `getSession()` is `source`'s.
    pub fn with_source(
        source: S,
        container: Option<Arc<dyn ContainerInterface>>,
        debug: bool,
        session_options: PhpArray,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                container,
                debug,
                session_options,
                source,
            }),
        }
    }

    /// `getSession()`.
    fn get_session(&self) -> SessionResult {
        self.inner.source.get_session(self.inner.container.as_ref())
    }

    /// `onKernelRequest($event)`: a main request without a session gets a
    /// factory that asks `getSession()` once and gives the session the
    /// request's cookie id when PHP's own session is not active.
    pub fn on_kernel_request(&self, event: &RequestEvent) {
        if !event.is_main_request() {
            return;
        }

        let request = event.get_request();
        if request.with(|r| r.has_session(false)) {
            return;
        }
        let listener = self.clone();
        // The request the closure captures, and where it is: the factory
        // gets the request that asks, which is borrowed meanwhile. The
        // request holds the factory, so the factory holds it weakly: PHP's
        // garbage collector frees such a cycle, an `Arc` is never freed.
        let captured = request.downgrade();
        let captured_at = request.with(|r| std::ptr::from_ref(r) as usize);
        // `static $sess`: the session the factory made, once made.
        let made: Mutex<Option<Arc<dyn SessionInterface>>> = Mutex::new(None);
        let factory: SessionFactory = Arc::new(move |request: &Request| {
            let mut made = made.lock().unwrap_or_else(PoisonError::into_inner);
            if made.is_none() {
                // PHP keeps the id of the previous request when it cannot be reset, e.g. once some output has been sent
                let previous_session_id = php_session::session_id();
                let is_captured = std::ptr::from_ref(request) as usize == captured_at;
                let session = if is_captured {
                    for_main_request(request, || listener.get_session())
                } else {
                    listener.get_session()
                };
                let session =
                    session.map_err(symfony_http_foundation::exception::Error::from_throwable)?;
                // `$request->setSession($sess)`: the request that asks
                // gets it from `getSession()`.
                if let Some(session) = &session
                    && !is_captured
                    && let Some(captured) = captured.upgrade()
                {
                    captured.with_mut(|r| r.set_session(Arc::clone(session)));
                }

                // For supporting sessions in php runtime with runners like roadrunner or swoole, the session
                // cookie needs to be read from the cookie bag and set on the session storage.
                //
                // Do not set it when a native php session is active.
                if let Some(session) = &session
                    && !session.is_started()
                    && php_session::session_status() != Status::Active
                {
                    let mut session_id = session.get_id();
                    if session_id.is_empty()
                        || previous_session_id.as_bytes() == session_id.as_bytes()
                    {
                        session_id = text(
                            &request
                                .cookies()
                                .get(&session.get_name(), Value::from(""))?,
                        );
                    }
                    session.set_id(&session_id)?;
                }
                *made = session;
            }
            Ok(made.clone())
        });
        request.with_mut(|r| r.set_session_factory(factory));
    }

    /// `onKernelResponse($event)`.
    ///
    /// # Errors
    ///
    /// What saving the session throws, and the
    /// `UnexpectedSessionUsageException` of a stateless request that used
    /// the session, in debug mode.
    #[expect(
        clippy::too_many_lines,
        reason = "one PHP method, kept in upstream's order"
    )]
    pub fn on_kernel_response(&self, event: &mut ResponseEvent) -> Result<(), Throwable> {
        if !event.is_main_request() {
            return Ok(());
        }

        let response = event.get_response().clone();
        let request = event.get_request().clone();
        let auto_cache_control = response.with(|r| !r.headers().has(NO_AUTO_CACHE_CONTROL_HEADER));
        // Always remove the internal header if present
        response.with_mut(|r| r.headers_mut().remove(NO_AUTO_CACHE_CONTROL_HEADER));
        if !request.with(|r| r.has_session(true)) {
            return Ok(());
        }
        let session = request.with_mut(Request::get_session).map_err(foundation)?;

        if session.is_started() {
            // Saves the session, in case it is still open, before sending the response/headers.
            //
            // This listener should be executed as one of the last listeners, so that previous listeners
            // can still operate on the open session. This prevents the overhead of restarting it.
            // Listeners after closing the session can still work with the session as usual because
            // Symfonys session implementation starts the session on demand. So writing to it after
            // it is saved will just restart it.
            session.save().map_err(foundation)?;

            // For supporting sessions in php runtime with runners like roadrunner or swoole the session
            // cookie need to be written on the response object and should not be written by PHP itself.
            let session_name = session.get_name();
            let session_id = session.get_id();
            let options = session_options(&self.inner.session_options);
            let option = |name: &str| options.get(&Key::from(name)).filter(|v| !v.is_null());
            let session_cookie_path = option("cookie_path").map_or_else(|| "/".to_owned(), text);
            let session_cookie_domain = option("cookie_domain").map(text);
            let session_cookie_secure = option("cookie_secure").is_some_and(Value::is_truthy);
            let session_cookie_http_only = option("cookie_httponly").is_none_or(Value::is_truthy);
            let session_cookie_same_site = option("cookie_samesite")
                .map_or_else(|| PhpString::from("lax"), |v| PhpString::from(text(v)));
            let session_use_cookies = option("use_cookies").is_none_or(Value::is_truthy);

            session_utils::pop_session_cookie(session_name.as_bytes(), session_id.as_bytes());

            if session_use_cookies {
                let request_session_cookie_id = request
                    .with(|r| r.cookies().get(&session_name, Value::Null))
                    .map_err(foundation)?;

                // checking $_SESSION to keep compatibility with native sessions
                let is_session_empty = match session.session_is_empty() {
                    Some(empty) => empty,
                    None => session.all().map_err(foundation)?.is_empty(),
                } && !php_session::with_session_var(|var| var.is_truthy());
                if request_session_cookie_id.is_truthy() && is_session_empty {
                    // PHP internally sets the session cookie value to "deleted" when setcookie() is called with empty string $value argument
                    // which happens in \Symfony\Component\HttpFoundation\Session\Storage\Handler\AbstractSessionHandler::destroy
                    // when the session gets invalidated (for example on logout) so we must handle this case here too
                    // otherwise we would send two Set-Cookie headers back with the response
                    session_utils::pop_session_cookie(session_name.as_bytes(), b"deleted");
                    response
                        .with_mut(|r| {
                            r.headers_mut().clear_cookie(
                                &session_name,
                                Some(&session_cookie_path),
                                session_cookie_domain.as_deref(),
                                ClearCookie {
                                    secure: session_cookie_secure,
                                    http_only: session_cookie_http_only,
                                    same_site: Some(session_cookie_same_site.clone()),
                                    partitioned: false,
                                },
                            )
                        })
                        .map_err(foundation)?;
                } else if !is_session_empty
                    && request_session_cookie_id
                        .to_php_string()
                        .is_none_or(|id| id.as_bytes() != session_id.as_bytes())
                {
                    let expire =
                        option("cookie_lifetime")
                            .filter(|v| v.is_truthy())
                            .map_or(0, |lifetime| {
                                clock::time()
                                    + php2rs_compatibility_tools::value::ops::to_int(lifetime)
                            });

                    let cookie = Cookie::create(
                        session_name.as_str(),
                        Options {
                            value: Some(PhpString::from(session_id.as_str())),
                            expire: expire.into(),
                            path: Some(PhpString::from(session_cookie_path.as_str())),
                            domain: session_cookie_domain.as_deref().map(PhpString::from),
                            secure: Some(session_cookie_secure),
                            http_only: session_cookie_http_only,
                            raw: false,
                            same_site: Some(session_cookie_same_site),
                            partitioned: false,
                        },
                    )
                    .map_err(foundation)?;
                    response.with_mut(|r| r.headers_mut().set_cookie(cookie));
                }
            }
        }

        let used = match session.session_usage_index() {
            Some(usage_index) => usage_index != 0,
            None => session.is_started(),
        };
        if !used {
            return Ok(());
        }

        if auto_cache_control {
            response
                .with_mut(|r| -> symfony_http_foundation::exception::Result<()> {
                    let max_age = if r.headers().has_cache_control_directive("public") {
                        0
                    } else {
                        r.get_max_age()?.unwrap_or(0)
                    };
                    let expires = DateTimeImmutable::from_timestamp(
                        clock::time() + max_age,
                        0,
                        TimeZone::Offset(0),
                    );
                    r.set_expires(Some(&expires))?;
                    r.set_private()?;
                    r.set_max_age(max_age)?;
                    r.headers_mut()
                        .add_cache_control_directive("must-revalidate", true)?;

                    // Fields like CDN-Cache-Control replace Cache-Control for the caches they target (RFC 9213).
                    // We overwrite these fields instead of removing them, so that a 304 also updates the copy a CDN may have stored before.
                    let cache_control = r.headers().get("Cache-Control", None).unwrap_or_default();
                    let targeted: Vec<_> = r
                        .headers()
                        .all_preserve_case()
                        .keys()
                        .map(|name| name.bytes().to_vec())
                        .filter(|name| name.to_ascii_lowercase().ends_with(b"-cache-control"))
                        .collect();
                    for name in targeted {
                        r.headers_mut().set(&name, cache_control.clone(), true)?;
                    }
                    Ok(())
                })
                .map_err(foundation)?;
        }

        if !request.with(|r| {
            r.attributes()
                .get("_stateless", Value::Bool(false))
                .is_truthy()
        }) {
            return Ok(());
        }

        if self.inner.debug {
            return Err(unexpected_session_usage());
        }

        if let Some(container) = &self.inner.container
            && container.has(b"logger")
        {
            let logger = container.get(b"logger")?;
            match logger_of(&logger) {
                Some(logger) => logger.warning(STATELESS_MESSAGE, Vec::new()),
                None => {
                    call_method(&logger, "warning", &[Value::from(STATELESS_MESSAGE)])
                        .map_err(di)?;
                }
            }
        }
        Ok(())
    }

    /// `onSessionUsage()`: in debug mode, tells the `session_collector`,
    /// then throws for a session used by a stateless request (saving it
    /// first when it is started).
    ///
    /// # Errors
    ///
    /// The `UnexpectedSessionUsageException`, and what the services throw.
    pub fn on_session_usage(&self) -> Result<(), Throwable> {
        if !self.inner.debug {
            return Ok(());
        }
        let container = self.inner.container.as_ref();

        if let Some(container) = container
            && container.has(b"session_collector")
        {
            let collector = container.get(b"session_collector")?;
            match Closure::from_value(&collector) {
                Some(closure) => {
                    closure.invoke(&[]).map_err(di)?;
                }
                None => {
                    call_method(&collector, "__invoke", &[]).map_err(di)?;
                }
            }
        }

        let request_stack = match container {
            Some(container) if container.has(b"request_stack") => {
                RequestStackObject::stack(&container.get(b"request_stack")?)
            }
            _ => None,
        };
        let Some(request_stack) = request_stack else {
            return Ok(());
        };

        let mut stateless = false;
        let cloned_request_stack = RequestStack::new(request_stack.all());
        while !stateless {
            let Some(request) = cloned_request_stack.pop() else {
                break;
            };
            stateless = request.with(|r| r.attributes().get("_stateless", Value::Null).is_truthy());
        }

        if !stateless {
            return Ok(());
        }

        let Some(current) = request_stack.get_current_request() else {
            return Err(PhpException::new(
                PhpClass::Error,
                "Call to a member function getSession() on null",
            )
            .throwable());
        };
        let session = current.with_mut(Request::get_session).map_err(foundation)?;

        if session.is_started() {
            session.save().map_err(foundation)?;
        }

        Err(unexpected_session_usage())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                KernelEvents::REQUEST,
                Subscription::Methods(vec![("onKernelRequest", 128)]),
            ),
            // low priority to come after regular response listeners
            (
                KernelEvents::RESPONSE,
                Subscription::Methods(vec![("onKernelResponse", -1000)]),
            ),
        ]
    }

    /// `reset()`: PHP's session aborted and emptied, and its id unset
    /// when no headers were sent.
    ///
    /// # Errors
    ///
    /// What closing PHP's session raises.
    #[expect(
        clippy::unused_self,
        reason = "PHP's reset() is a ResetInterface instance method"
    )]
    pub fn reset(&self) -> Result<(), Throwable> {
        if php_session::session_status() == Status::Active {
            php_session::session_abort().map_err(|e| Arc::new(e) as Throwable)?;
        }

        php_session::session_unset();
        php_session::with_session_var(|var| {
            *var = php_session::SessionVar::from_value(Value::Array(PhpArray::new()));
        });

        // session id can only be reset when no headers were so we check for headers_sent first
        if !php_session::headers_sent() {
            php_session::set_session_id("");
        }
        Ok(())
    }
}

/// `getSessionOptions($sessionOptions)`: PHP's cookie parameters as
/// `cookie_*`, then the listener's options but `cookie_secure: 'auto'`.
fn session_options(session_options: &PhpArray) -> PhpArray {
    let mut merged = PhpArray::new();

    for (key, value) in php_session::session_get_cookie_params().iter() {
        let key = match key {
            Key::Int(i) => format!("cookie_{i}"),
            Key::Str(s) => format!("cookie_{}", s.to_string_lossy()),
        };
        merged.insert(key.as_str(), value.clone());
    }

    for (key, value) in session_options.iter() {
        // do the same logic as in the NativeSessionStorage
        if matches!(key, Key::Str(k) if k.as_bytes() == b"cookie_secure")
            && matches!(value, Value::String(v) if v.as_bytes() == b"auto")
        {
            continue;
        }
        merged.insert(key.clone(), value.clone());
    }

    merged
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `new UnexpectedSessionUsageException('Session was used while the
/// request was declared stateless.')`.
fn unexpected_session_usage() -> Throwable {
    PhpException::new(PhpClass::UnexpectedSessionUsageException, STATELESS_MESSAGE).throwable()
}

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

fn di(error: symfony_dependency_injection::Error) -> Throwable {
    Arc::new(error)
}

fn boxed(e: Throwable) -> symfony_event_dispatcher::Throwable {
    Box::new(e)
}

fn type_error(method: &str, class: &str) -> symfony_event_dispatcher::Throwable {
    boxed(
        PhpException::new(
            PhpClass::TypeError,
            format!("{CLASS}::{method}(): Argument #1 ($event) must be of type {class}"),
        )
        .throwable(),
    )
}

impl<S: SessionSource> Callable for AbstractSessionListener<S> {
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
                let Some(event) = event.downcast_mut::<RequestEvent>() else {
                    return Err(type_error("onKernelRequest", RequestEvent::CLASS));
                };
                self.on_kernel_request(event);
                Ok(())
            }
            "onKernelResponse" => {
                let Some(event) = event.downcast_mut::<ResponseEvent>() else {
                    return Err(type_error("onKernelResponse", ResponseEvent::CLASS));
                };
                self.on_kernel_response(event).map_err(boxed)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl<S: SessionSource> EventSubscriber for AbstractSessionListener<S> {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
