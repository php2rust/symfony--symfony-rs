//! Port of Symfony\Bundle\FrameworkBundle\KernelBrowser.php: a browser
//! over an application kernel, for functional tests.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle KernelBrowser.php
//!
//! [`KernelBrowser`] is the browser-kit client: it wraps http-kernel's
//! [`HttpKernelBrowser`] (the parent class) and adds the kernel reboot
//! between requests and the profiler switch. [`KernelBrowser::browser`]
//! gives the `AbstractBrowser`; [`KernelBrowserMethods`] holds the
//! methods upstream adds to it. `gc_collect_cycles()` has no counterpart:
//! a service is dropped when the container forgets it. `loginUser()`
//! takes a [`UserRef`] (a `UserInterface` by its type). Not ported: `getProfile()` of a kernel
//! with a profiler (no `profiler` service) and the insulated
//! `doRequestInProcess()`.
//!
//! Requests are never insulated here, so `setContainerConfigurator()` has
//! no such refusal. The container configurator is called with
//! [`KernelBrowser::get_container`]'s answer.

use std::sync::{Arc, Weak};

use php_value::serialize::try_serialize;
use php_value::{Key, PhpArray, PhpString, Thrown, Value, php_array};
use symfony_browser_kit::{
    AbstractBrowser, Client, Cookie, CookieJar, Error, History, Request, RequestOptions, Response,
};
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_dom_crawler::crawler::Crawler;
use symfony_http_foundation::request::ContentValue;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::session_object::SessionObject;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::to_thrown;
use symfony_http_kernel::http_kernel_browser::HttpKernelBrowser;
use symfony_http_kernel::kernel::{HttpKernelObject, KernelInterface};
use symfony_http_kernel::profiler::services::{ProfileObject, ProfilerObject};
use symfony_security_core::authentication::token::abstract_token::AbstractTokenSubclass as _;
use symfony_security_core::authentication::token::token_interface::token_value;
use symfony_security_core::user::UserRef;
use symfony_security_core::user::user_interface::user_value;
use symfony_webhook::bundle::services::request_factory_of;

use crate::test::{TestBrowserToken, TestContainer};

const ROUTE_NOT_FOUND_EXCEPTION: &str =
    "Symfony\\Component\\Routing\\Exception\\RouteNotFoundException";

/// `Symfony\Bundle\FrameworkBundle\KernelBrowser`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\KernelBrowser";

/// `getContainer()`'s answer: the kernel's `test.service_container`, or
/// the kernel's container when it has none.
#[derive(Clone)]
pub enum BrowserContainer {
    /// `test.service_container` (a [`TestContainer`]).
    Test(Value),
    /// `$this->kernel->getContainer()`.
    Kernel(Arc<dyn ContainerInterface>),
}

impl BrowserContainer {
    /// `has($id)`.
    ///
    /// # Errors
    ///
    /// What the test container throws.
    pub fn has(&self, id: &str) -> Result<bool, Error> {
        match self {
            Self::Test(value) => test_container(value)?.has(id).map_err(|e| thrown(&e)),
            Self::Kernel(container) => Ok(container.has(id)),
        }
    }

    /// `get($id)`.
    ///
    /// # Errors
    ///
    /// What the container throws (`ServiceNotFoundException`, ...).
    pub fn get(&self, id: &str) -> Result<Value, Error> {
        let service = match self {
            Self::Test(value) => test_container(value)?.get(id, InvalidBehavior::Exception),
            Self::Kernel(container) => container.get(id, InvalidBehavior::Exception),
        };
        Ok(service.map_err(|e| thrown(&e))?.unwrap_or_default())
    }

    /// `set($id, $service)`.
    ///
    /// # Errors
    ///
    /// What the container throws (a service that is initialized already,
    /// ...).
    pub fn set(&self, id: &str, service: Value) -> Result<(), Error> {
        match self {
            Self::Test(value) => test_container(value)?.set(id, service),
            Self::Kernel(container) => container.set(id, Some(service)),
        }
        .map_err(|e| thrown(&e))
    }

    /// The container as a PHP value.
    ///
    /// # Errors
    ///
    /// The kernel's container has no object.
    pub fn to_value(&self) -> Result<Value, Error> {
        match self {
            Self::Test(value) => Ok(value.clone()),
            Self::Kernel(container) => container
                .as_container()
                .map(
                    symfony_dependency_injection::container_interface::ContainerProtected::to_value,
                )
                .ok_or_else(|| {
                    Error::Thrown(Thrown::new(
                        "LogicException",
                        "The kernel's container has no object.",
                        0,
                    ))
                }),
        }
    }
}

/// `$containerConfigurator`: what sets up the container of a client.
pub type ContainerConfigurator = Arc<dyn Fn(&BrowserContainer) -> Result<(), Error> + Send + Sync>;

/// `KernelBrowser`'s own state over the parent's.
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP class's bool properties"
)]
pub struct KernelBrowser {
    parent: HttpKernelBrowser,
    kernel: Arc<dyn KernelInterface>,
    has_performed_request: bool,
    profiler: bool,
    reboot: bool,
    container_configurator: Option<ContainerConfigurator>,
    /// `$configuredContainer`, a `\WeakReference`.
    configured_container: Option<Weak<dyn ContainerInterface>>,
    /// `$tokens`: the `TestBrowserToken`s by firewall context.
    tokens: PhpArray,
}

impl KernelBrowser {
    /// The client side of `new KernelBrowser($kernel)`; `class` is the
    /// kernel's class, as `instanceof` checks see it.
    pub fn new(class: &str, kernel: Arc<dyn KernelInterface>) -> Self {
        Self {
            parent: HttpKernelBrowser::new(HttpKernelObject::from_kernel(class, kernel.clone())),
            kernel,
            has_performed_request: false,
            profiler: false,
            reboot: true,
            container_configurator: None,
            configured_container: None,
            tokens: PhpArray::new(),
        }
    }

    /// `new KernelBrowser($kernel, $server, $history, $cookieJar)`:
    /// redirects are not followed, as the parent's constructor sets.
    pub fn browser(
        class: &str,
        kernel: Arc<dyn KernelInterface>,
        server: &php_value::PhpArray,
        history: Option<History>,
        cookie_jar: Option<CookieJar>,
    ) -> AbstractBrowser<Self> {
        let mut browser =
            AbstractBrowser::new(Self::new(class, kernel), server, history, cookie_jar);
        browser.follow_redirects(false);
        browser
    }

    /// The parent class's state (`catchExceptions()`).
    pub fn parent_mut(&mut self) -> &mut HttpKernelBrowser {
        &mut self.parent
    }

    /// `getKernel()`.
    pub fn get_kernel(&self) -> &Arc<dyn KernelInterface> {
        &self.kernel
    }

    /// `getContainer()`.
    ///
    /// # Errors
    ///
    /// The kernel is not booted, or `test.service_container` cannot be
    /// built.
    pub fn get_container(&self) -> Result<BrowserContainer, Error> {
        let container = self.kernel.get_container().map_err(|e| thrown(&e))?;
        if container.has("test.service_container") {
            let test = container
                .get("test.service_container", InvalidBehavior::Exception)
                .map_err(|e| thrown(&e))?
                .unwrap_or_default();
            return Ok(BrowserContainer::Test(test));
        }
        Ok(BrowserContainer::Kernel(container))
    }

    /// `enableProfiler()`: the profiler for the very next request; nothing
    /// without a `profiler` service.
    ///
    /// # Errors
    ///
    /// What `getContainer()` throws.
    pub fn enable_profiler(&mut self) -> Result<(), Error> {
        if self.get_container()?.has("profiler")? {
            self.profiler = true;
        }
        Ok(())
    }

    /// `disableReboot()`: the same kernel across requests.
    pub fn disable_reboot(&mut self) {
        self.reboot = false;
    }

    /// `enableReboot()`: the kernel rebooted for each request (the
    /// default).
    pub fn enable_reboot(&mut self) {
        self.reboot = true;
    }

    /// `setContainerConfigurator($configurator)`: configures the container
    /// for the lifetime of this client. The configurator is applied right
    /// away and then again after each kernel reboot, before the container
    /// has been used to handle a request.
    ///
    /// # Errors
    ///
    /// What the configurator throws; the kernel is not booted.
    pub fn set_container_configurator(
        &mut self,
        configurator: ContainerConfigurator,
    ) -> Result<(), Error> {
        let configure = Arc::clone(&configurator);
        self.container_configurator = Some(configurator);
        let container = self.kernel.get_container().map_err(|e| thrown(&e))?;
        self.configured_container = Some(Arc::downgrade(&container));
        configure(&self.get_container()?)
    }

    /// `keepState()`: the copies that the test container keeps of its
    /// services' state.
    fn keep_state(&self) -> Result<PhpArray, Error> {
        let container = match self.get_container() {
            Ok(container) => container,
            // the kernel was shut down, its state is gone already
            Err(Error::Thrown(e)) if e.class == "LogicException" => return Ok(PhpArray::new()),
            Err(e) => return Err(e),
        };

        match &container {
            BrowserContainer::Test(value) => {
                test_container(value)?.keep_state().map_err(|e| thrown(&e))
            }
            BrowserContainer::Kernel(_) => Ok(PhpArray::new()),
        }
    }

    /// Applies the container configurator to a container that it did not
    /// configure yet.
    fn configure_container(&mut self) -> Result<(), Error> {
        let Some(configurator) = self.container_configurator.clone() else {
            return Ok(());
        };
        self.kernel.boot().map_err(|e| thrown(&e))?;

        let container = self.kernel.get_container().map_err(|e| thrown(&e))?;
        let is_configured = self
            .configured_container
            .as_ref()
            .and_then(Weak::upgrade)
            .is_some_and(|configured| Arc::ptr_eq(&configured, &container));
        if is_configured {
            return Ok(());
        }
        self.configured_container = Some(Arc::downgrade(&container));
        configurator(&self.get_container()?)
    }
}

impl Client for KernelBrowser {
    type Request = RequestHandle;
    type Response = ResponseHandle;

    /// `doRequest($request)`: the kernel is shut down between requests,
    /// not before the first (`WebTestCase::createClient()` boots it).
    fn do_request(&mut self, request: &RequestHandle) -> Result<ResponseHandle, Error> {
        if self.has_performed_request && self.reboot {
            let kept_state = self.keep_state()?;
            self.kernel.boot().map_err(|e| thrown(&e))?;
            self.kernel.shutdown().map_err(|e| thrown(&e))?;

            if !kept_state.is_empty() {
                self.kernel.boot().map_err(|e| thrown(&e))?;
                if let BrowserContainer::Test(container) = self.get_container()? {
                    test_container(&container)?.set_kept_state(kept_state);
                }
            }
        } else {
            self.has_performed_request = true;
        }

        self.configure_container()?;

        if self.profiler {
            self.profiler = false;

            self.kernel.boot().map_err(|e| thrown(&e))?;
            let profiler = self.get_container()?.get("profiler")?;
            call(&profiler, "enable")?;
        }

        self.parent.do_request(request)
    }

    fn filter_request(&mut self, request: &Request) -> Result<RequestHandle, Error> {
        let request = self.parent.filter_request(request)?;

        if !self.tokens.is_empty() {
            request.with_mut(|request| {
                request
                    .attributes_mut()
                    .set("_security_test_tokens", Value::Array(self.tokens.clone()));
            });
        }

        Ok(request)
    }

    /// Refuses requests in another process when a container configurator is
    /// registered.
    fn insulate(&mut self, insulated: bool) -> Result<(), Error> {
        if insulated && self.container_configurator.is_some() {
            return Err(Error::Logic(
                "Cannot insulate requests when a container configurator is registered, as closures cannot be passed to the insulated process.".to_owned(),
            ));
        }

        Ok(())
    }

    fn restart(&mut self) {
        self.tokens = PhpArray::new();
    }

    fn filter_response(&mut self, response: &ResponseHandle) -> Result<Response, Error> {
        self.parent.filter_response(response)
    }
}

/// The methods `KernelBrowser` adds to the browser.
pub trait KernelBrowserMethods {
    /// `getContainer()`.
    ///
    /// # Errors
    ///
    /// See [`KernelBrowser::get_container`].
    fn get_container(&self) -> Result<BrowserContainer, Error>;

    /// `getKernel()`.
    fn get_kernel(&self) -> Arc<dyn KernelInterface>;

    /// `getProfile()`: the `profiler` service's
    /// `loadProfileFromResponse()` of the last response (a `Profile`
    /// object, or `None` without one); `None` is also `false`, before a
    /// request or without a `profiler` service.
    ///
    /// # Errors
    ///
    /// What the container or the profiler storage throws.
    fn get_profile(&self) -> Result<Option<Value>, Error>;

    /// `enableProfiler()`.
    ///
    /// # Errors
    ///
    /// See [`KernelBrowser::enable_profiler`].
    fn enable_profiler(&mut self) -> Result<(), Error>;

    /// `disableReboot()`.
    fn disable_reboot(&mut self);

    /// `enableReboot()`.
    fn enable_reboot(&mut self);

    /// `catchExceptions($catchExceptions)`.
    fn catch_exceptions(&mut self, catch_exceptions: bool);

    /// `getSession()`: the session of the container's `session.factory`,
    /// started, with the id of the client's session cookie (set when the
    /// client has none); `None` without a `session.factory`.
    ///
    /// # Errors
    ///
    /// What the container or the session throws.
    fn get_session(&mut self) -> Result<Option<Arc<dyn SessionInterface>>, Error>;

    /// `loginUser($user, $firewallContext, $tokenAttributes)`: a
    /// `TestBrowserToken` of the user in `security.untracked_token_storage`
    /// and, with a session, serialized in it.
    ///
    /// # Errors
    ///
    /// What the container, the token storage or the session throws; a
    /// `LogicException` when `serialize()` of the token throws (an object
    /// of a class that refuses it, in the user).
    fn login_user(
        &mut self,
        user: UserRef,
        firewall_context: &str,
        token_attributes: PhpArray,
    ) -> Result<(), Error>;

    /// `setContainerConfigurator($configurator)`.
    ///
    /// # Errors
    ///
    /// See [`KernelBrowser::set_container_configurator`].
    fn set_container_configurator(
        &mut self,
        configurator: ContainerConfigurator,
    ) -> Result<(), Error>;

    /// `sendWebhook($type, $event, $payload, $secret)`: posts a webhook to
    /// the application, signed as the "webhook.routing" entry `ty` expects
    /// it, or with `secret` instead of the configured one, to check that it
    /// is rejected.
    ///
    /// Only the routing entries that use the generic request parser of the
    /// Webhook component are supported.
    ///
    /// # Errors
    ///
    /// A `LogicException` when the Webhook component is not enabled or its
    /// route is missing; what making the request or the application throws.
    fn send_webhook(
        &mut self,
        ty: &str,
        event: &str,
        payload: PhpArray,
        secret: Option<&str>,
    ) -> Result<Crawler, Error>;
}

impl KernelBrowserMethods for AbstractBrowser<KernelBrowser> {
    fn get_container(&self) -> Result<BrowserContainer, Error> {
        self.client().get_container()
    }

    fn get_kernel(&self) -> Arc<dyn KernelInterface> {
        self.client().get_kernel().clone()
    }

    fn get_profile(&self) -> Result<Option<Value>, Error> {
        let Ok(response) = self.get_response() else {
            return Ok(None);
        };
        let container = self.get_container()?;
        if !container.has("profiler")? {
            return Ok(None);
        }
        let profiler_value = container.get("profiler")?;
        let Some(profiler) = ProfilerObject::of(&profiler_value) else {
            return Err(Error::Thrown(Thrown::new(
                "Error",
                format!(
                    "Call to undefined method {}::loadProfileFromResponse()",
                    profiler_value.debug_type()
                ),
                0,
            )));
        };
        let profile = response
            .with(|response| {
                profiler
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .load_profile_from_response(response)
            })
            .map_err(|e| Error::Thrown(to_thrown(&*e)))?;
        Ok(profile.map(|profile| Value::new_object(ProfileObject(profile))))
    }

    fn enable_profiler(&mut self) -> Result<(), Error> {
        self.client_mut().enable_profiler()
    }

    fn disable_reboot(&mut self) {
        self.client_mut().disable_reboot();
    }

    fn enable_reboot(&mut self) {
        self.client_mut().enable_reboot();
    }

    fn catch_exceptions(&mut self, catch_exceptions: bool) {
        self.client_mut()
            .parent_mut()
            .catch_exceptions(catch_exceptions);
    }

    fn get_session(&mut self) -> Result<Option<Arc<dyn SessionInterface>>, Error> {
        let container = self.get_container()?;

        if !container.has("session.factory")? {
            return Ok(None);
        }

        let factory = container.get("session.factory")?;
        let session = call(&factory, "createSession")?;
        let session = SessionObject::session(&session).ok_or_else(|| {
            Error::Thrown(Thrown::new(
                "TypeError",
                "session.factory's createSession() did not return a SessionInterface",
                0,
            ))
        })?;

        let name = session.get_name();
        let cookie_jar = self.get_cookie_jar();
        let cookie = cookie_jar.get(&name, "/", None);

        if let Some(cookie) = &cookie {
            session
                .set_id(&cookie.get_value().to_string_lossy())
                .map_err(|e| session_error(&e))?;
        }

        session.start().map_err(|e| session_error(&e))?;

        if cookie.is_none() {
            let mut domains: Vec<String> = Vec::new();
            for cookie in cookie_jar.all() {
                let domain = if cookie.get_name() == name {
                    cookie.get_domain().to_owned()
                } else {
                    String::new()
                };
                if !domains.contains(&domain) {
                    domains.push(domain);
                }
            }
            if domains.is_empty() {
                domains.push(String::new());
            }
            let id = session.get_id();
            for domain in domains {
                cookie_jar.set(Cookie::with(
                    &name,
                    Some(&id),
                    None,
                    None,
                    &domain,
                    false,
                    true,
                    false,
                    None,
                )?);
            }
        }

        Ok(Some(session))
    }

    fn login_user(
        &mut self,
        user: UserRef,
        firewall_context: &str,
        token_attributes: PhpArray,
    ) -> Result<(), Error> {
        let user_value = user_value(&user);
        let token = TestBrowserToken::new(user.get_roles(), Some(user), firewall_context);
        token.abstract_token().set_attributes(token_attributes);
        let token = token_value(&token.into_ref());

        // stateless firewalls don't read the session, so the token is also sent with each request
        self.client_mut()
            .tokens
            .insert(Key::from(firewall_context), token.clone());

        let container = self.get_container()?;
        let storage = container.get("security.untracked_token_storage")?;
        call_with(&storage, "setToken", std::slice::from_ref(&token))?;

        let Some(session) = self.get_session()? else {
            return Ok(());
        };

        let serialized = try_serialize(&token).map_err(|e| not_serializable(&user_value, e))?;
        session
            .set(
                &format!("_security_{firewall_context}"),
                Value::String(serialized),
            )
            .map_err(|e| session_error(&e))?;
        session.save().map_err(|e| session_error(&e))?;

        Ok(())
    }

    fn set_container_configurator(
        &mut self,
        configurator: ContainerConfigurator,
    ) -> Result<(), Error> {
        self.client_mut().set_container_configurator(configurator)
    }

    fn send_webhook(
        &mut self,
        ty: &str,
        event: &str,
        payload: PhpArray,
        secret: Option<&str>,
    ) -> Result<Crawler, Error> {
        let container = self.get_container()?;

        if !container.has("webhook.test.request_factory")? {
            return Err(Error::Thrown(Thrown::new(
                "LogicException",
                format!(
                    "\"{CLASS}::sendWebhook\" requires the Webhook component to be enabled. Try running \"composer require symfony/webhook\"."
                ),
                0,
            )));
        }

        let router = container.get("router")?;
        let uri = call_with(
            &router,
            "generate",
            &[
                Value::from("_webhook_controller"),
                Value::Array(php_array!["type" => ty]),
            ],
        )
        .map_err(|error| match error {
            Error::Thrown(previous) if previous.class == ROUTE_NOT_FOUND_EXCEPTION => {
                let mut thrown = Thrown::new(
                    "LogicException",
                    format!(
                        "\"{CLASS}::sendWebhook\" requires the \"_webhook_controller\" route. Did you forget to import \"@FrameworkBundle/Resources/config/routing/webhook.php\" in your routes?"
                    ),
                    0,
                );
                thrown.previous = Some(Box::new(previous));
                Error::Thrown(thrown)
            }
            error => error,
        })?;
        let uri = uri
            .to_php_string()
            .map_or_default(|uri| uri.to_string_lossy().into_owned());

        let factory = container.get("webhook.test.request_factory")?;
        let Some(factory) = request_factory_of(&factory) else {
            return Err(Error::Thrown(Thrown::new(
                "Error",
                format!(
                    "Call to undefined method {}::createRequest()",
                    factory.debug_type()
                ),
                0,
            )));
        };
        let mut request = factory
            .create_request(&uri, ty, event, payload, secret)
            .map_err(|error| Error::Thrown(webhook_thrown(&error)))?;
        let content = match request.get_content(false).map_err(|e| session_error(&e))? {
            ContentValue::String(content) => content,
            ContentValue::Resource(_) => PhpString::default(),
        };
        let mut server = PhpArray::new();

        for (name, values) in request.headers().all().iter() {
            let name = String::from_utf8_lossy(&name.bytes()).into_owned();
            let name = if name == "content-type" {
                "CONTENT_TYPE".to_owned()
            } else {
                format!("HTTP_{}", name.replace('-', "_").to_ascii_uppercase())
            };
            let values: Vec<String> = values
                .iter()
                .map(|value| {
                    value
                        .as_ref()
                        .map_or_default(|value| value.to_string_lossy().into_owned())
                })
                .collect();
            server.insert(Key::from(name.as_str()), Value::from(values.join(", ")));
        }

        self.request(
            "POST",
            &uri,
            RequestOptions {
                server,
                content: Some(content),
                ..RequestOptions::default()
            },
        )
    }
}

/// The `LogicException` `loginUser()` throws when `serialize()` of the
/// token threw `previous`: its hint depends on whether the user's class
/// has `__serialize()`.
fn not_serializable(user: &Value, previous: Thrown) -> Error {
    let has_magic_serialize = user.as_object().is_some_and(|user| {
        user.magic_serialize().is_some()
            || user
                .methods()
                .iter()
                .any(|m| m.eq_ignore_ascii_case("__serialize"))
    });
    let hint = if has_magic_serialize {
        "Review the \"__serialize()\" implementation to exclude any fields that cannot or should not be persisted there"
    } else {
        "Implement \"__serialize()\"/\"__unserialize()\" to control what is serialized into the session, and exclude any fields that should not be persisted there"
    };
    let mut thrown = Thrown::new(
        "LogicException",
        format!(
            "Cannot store the security token in the session: the user object of class \"{}\" (or one of its referenced objects) is not serializable. {hint} (e.g. Doctrine relations). See https://symfony.com/doc/current/security.html#understanding-how-users-are-refreshed-from-the-session for details.",
            user.as_object().map_or("", |user| user.class())
        ),
        0,
    );
    thrown.previous = Some(Box::new(previous));
    Error::Thrown(thrown)
}

/// What a webhook request factory threw, as browser-kit passes it on.
fn webhook_thrown(e: &symfony_webhook::exception::Error) -> Thrown {
    use symfony_webhook::exception::Error as WebhookError;

    match e {
        WebhookError::Php(thrown) => thrown.clone(),
        WebhookError::Webhook(e) => Thrown::new(e.class().name(), e.message(), 0),
        WebhookError::HttpFoundation(e) => Thrown::new(e.class().name(), e.message().clone(), 0),
        e => Thrown::new("Exception", e.message(), 0),
    }
}

/// An http-foundation error as browser-kit passes it on.
fn session_error(e: &symfony_http_foundation::exception::Error) -> Error {
    Error::Thrown(Thrown::new(e.class().name(), e.message().clone(), 0))
}

fn test_container(value: &Value) -> Result<&TestContainer, Error> {
    TestContainer::from_value(value).ok_or_else(|| {
        Error::Thrown(Thrown::new(
            "TypeError",
            "test.service_container is not a TestContainer",
            0,
        ))
    })
}

/// `$service->$method()`.
fn call(service: &Value, method: &str) -> Result<Value, Error> {
    call_with(service, method, &[])
}

/// `$service->$method(...$arguments)`.
fn call_with(service: &Value, method: &str, arguments: &[Value]) -> Result<Value, Error> {
    let Value::Object(object) = service else {
        return Err(Error::Thrown(Thrown::new(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                match service {
                    Value::Null => "null",
                    Value::Bool(_) => "bool",
                    Value::Int(_) => "int",
                    Value::Float(_) => "float",
                    Value::String(_) => "string",
                    _ => "array",
                }
            ),
            0,
        )));
    };
    object
        .call_method(method, arguments)
        .unwrap_or_else(|| {
            Err(Thrown::new(
                "Error",
                format!("Call to undefined method {}::{method}()", object.class()),
                0,
            ))
        })
        .map_err(Error::Thrown)
}

/// A `DependencyInjection` error as browser-kit passes it on.
fn thrown(e: &symfony_dependency_injection::Error) -> Error {
    Error::Thrown(Thrown::new(e.class(), e.message(), e.code()))
}
