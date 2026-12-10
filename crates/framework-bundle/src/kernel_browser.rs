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
//! a service is dropped when the container forgets it. Not ported:
//! `getProfile()` of a kernel with a profiler (no `profiler` service),
//! `getSession()` and `loginUser()` (sessions and symfony/security-core
//! are not in a container here), and the insulated `doRequestInProcess()`.

use std::sync::Arc;

use php_value::{Thrown, Value};
use symfony_browser_kit::{AbstractBrowser, Client, CookieJar, Error, History, Request, Response};
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::http_kernel_browser::HttpKernelBrowser;
use symfony_http_kernel::kernel::{HttpKernelObject, KernelInterface};

use crate::test::TestContainer;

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
}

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
}

impl Client for KernelBrowser {
    type Request = RequestHandle;
    type Response = ResponseHandle;

    /// `doRequest($request)`: the kernel is shut down between requests,
    /// not before the first (`WebTestCase::createClient()` boots it).
    fn do_request(&mut self, request: &RequestHandle) -> Result<ResponseHandle, Error> {
        if self.has_performed_request && self.reboot {
            self.kernel.boot().map_err(|e| thrown(&e))?;
            self.kernel.shutdown().map_err(|e| thrown(&e))?;
        } else {
            self.has_performed_request = true;
        }

        if self.profiler {
            self.profiler = false;

            self.kernel.boot().map_err(|e| thrown(&e))?;
            let profiler = self.get_container()?.get("profiler")?;
            call(&profiler, "enable")?;
        }

        self.parent.do_request(request)
    }

    fn filter_request(&mut self, request: &Request) -> Result<RequestHandle, Error> {
        self.parent.filter_request(request)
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

    /// `getProfile()`: `None` is `false`, before a request or without a
    /// `profiler` service.
    ///
    /// # Errors
    ///
    /// A kernel with a `profiler` service: profiles are not ported.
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
}

impl KernelBrowserMethods for AbstractBrowser<KernelBrowser> {
    fn get_container(&self) -> Result<BrowserContainer, Error> {
        self.client().get_container()
    }

    fn get_kernel(&self) -> Arc<dyn KernelInterface> {
        self.client().get_kernel().clone()
    }

    fn get_profile(&self) -> Result<Option<Value>, Error> {
        if self.get_response().is_err() || !self.get_container()?.has("profiler")? {
            return Ok(None);
        }
        Err(Error::Thrown(Thrown::new(
            "LogicException",
            "KernelBrowser::getProfile(): the profiler is not ported",
            0,
        )))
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
        .call_method(method, &[])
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
