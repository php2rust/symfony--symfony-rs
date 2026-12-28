//! Port of Symfony\Bundle\FrameworkBundle\Test\WebTestCase.php: the base
//! of tests that send requests to the application through a
//! [`KernelBrowser`].
//!
//! The kernel's `test.client` service is a `KernelBrowser` over the
//! kernel, a new `History` and a new `CookieJar`; `createClient()` then
//! replaces its server parameters. Here the browser is made from the same
//! parts once the container is checked for `test.client` (the container
//! cannot build a Rust browser). The client is shared with the assertions
//! ([`web_test_assertions`]) as PHP's `getClient()` keeps it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Test/WebTestCase.php

use std::ops::Deref;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use symfony_browser_kit::test::constraint::Browser;
use symfony_browser_kit::{AbstractBrowser, Error as BrowserError};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::exception::{from_thrown, to_thrown};
use symfony_dependency_injection::{Error, ErrorKind, Result};
use symfony_dom_crawler::crawler::Crawler;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;

use super::kernel_test_case::{KernelTestCase, KernelTestCaseHooks};
use super::phpunit::AssertionError;
use super::web_test_assertions::{self, WebClient};
use crate::kernel_browser::{KernelBrowser, KernelBrowserMethods as _};

/// The browser `createClient()` returns, which the test and the
/// assertions share.
pub type SharedClient = Handle<AbstractBrowser<KernelBrowser>>;

/// [`SharedClient`] as the assertions read it.
struct SharedWebClient(SharedClient);

impl WebClient for SharedWebClient {
    fn get_response(&self) -> std::result::Result<Option<Response>, AssertionError> {
        self.0.with(WebClient::get_response)
    }

    fn get_request(&self) -> std::result::Result<Option<Request>, AssertionError> {
        self.0.with(WebClient::get_request)
    }

    fn get_crawler(&self) -> std::result::Result<Option<Crawler>, AssertionError> {
        self.0.with(WebClient::get_crawler)
    }

    fn with_browser(&mut self, f: &mut dyn FnMut(&mut (dyn Browser + 'static))) {
        self.0.with_mut(|browser| f(browser));
    }
}

/// `abstract class WebTestCase extends KernelTestCase`, over a test
/// class's hooks `H`.
pub struct WebTestCase<H> {
    base: KernelTestCase<H>,
    /// `self::$runtimeModeSet`.
    runtime_mode_set: AtomicBool,
}

impl<H> Deref for WebTestCase<H> {
    type Target = KernelTestCase<H>;

    fn deref(&self) -> &KernelTestCase<H> {
        &self.base
    }
}

fn global(class: &str, message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Other(class.to_owned()), message)
}

const APP_RUNTIME_MODE: &str = "APP_RUNTIME_MODE";

impl<H: KernelTestCaseHooks> WebTestCase<H> {
    /// The test case over `base`.
    pub fn new(base: KernelTestCase<H>) -> Self {
        Self {
            base,
            runtime_mode_set: AtomicBool::new(false),
        }
    }

    /// `tearDown()`: the kernel's, then the client forgotten and
    /// `$_SERVER['APP_RUNTIME_MODE']` removed if `createClient()` set it.
    ///
    /// # Errors
    ///
    /// What `KernelTestCase::tearDown()` throws.
    pub fn tear_down(&self) -> Result<()> {
        let result = self.base.tear_down();
        web_test_assertions::get_client(None);

        if self.runtime_mode_set.swap(false, Ordering::SeqCst) {
            self.base
                .globals()
                .server
                .remove(&Key::from(APP_RUNTIME_MODE));
        }
        result
    }

    /// `createClient($options, $server)`: boots the kernel and returns a
    /// `KernelBrowser` over it, which the assertions then read.
    ///
    /// The `configure_container` option accepts a closure that receives the
    /// container returned by `KernelBrowser::getContainer()`. It is applied
    /// after every kernel boot, so that services replaced by the closure
    /// survive the reboots that happen between requests. All other options
    /// are passed to the `createKernel()` method.
    ///
    /// # Errors
    ///
    /// `LogicException`: the kernel was booted before, or the container
    /// has no `test.client` (`framework.test` is not true); what booting
    /// throws.
    pub fn create_client(&self, options: &PhpArray, server: &PhpArray) -> Result<SharedClient> {
        if self.base.booted() {
            return Err(global(
                "LogicException",
                "Booting the kernel before calling \"Symfony\\Bundle\\FrameworkBundle\\Test\\WebTestCase::createClient()\" is not supported, the kernel should only be booted once. To set up services before the requests, use the \"configure_container\" option instead.",
            ));
        }

        let mut options = options.clone();
        let configurator = options
            .remove(&Key::from("configure_container"))
            .unwrap_or_default();
        let configurator = match Closure::from_value(&configurator) {
            Some(closure) => Some(closure.clone()),
            None if configurator.is_null() => None,
            None => {
                return Err(global(
                    "InvalidArgumentException",
                    format!(
                        "The \"configure_container\" option must be a closure, \"{}\" given.",
                        configurator.debug_type()
                    ),
                ));
            }
        };

        {
            let mut globals = self.base.globals();
            let key = Key::from(APP_RUNTIME_MODE);
            if globals.server.get(&key).is_none_or(Value::is_null) {
                globals.server.insert(key, Value::string("web=1"));
                self.runtime_mode_set.store(true, Ordering::SeqCst);
            }
        }

        let kernel = self.base.boot_kernel(&options)?;

        let container = kernel.get_container()?;
        if !container.has("test.client") {
            return Err(global(
                "LogicException",
                "You cannot create the client used in functional tests if the \"framework.test\" config is not set to true.",
            ));
        }
        let class = match container.get("kernel", InvalidBehavior::Exception)? {
            Some(Value::Object(object)) => object.class().to_string(),
            _ => self.base.class().unwrap_or_default(),
        };
        // `test.client`'s constructor; `setServerParameters($server)`
        // replaces its `%test.client.parameters%`.
        let client = KernelBrowser::browser(&class, kernel, &PhpArray::new(), None, None);
        let client = Handle::new(client);
        client.with_mut(|browser| browser.set_server_parameters(server));

        if let Some(configurator) = configurator {
            client
                .with_mut(|browser| {
                    browser.set_container_configurator(Arc::new(move |container| {
                        configurator
                            .invoke(&[container.to_value()?])
                            .map(drop)
                            .map_err(|e| BrowserError::Thrown(to_thrown(e)))
                    }))
                })
                .map_err(|e| match e {
                    BrowserError::Thrown(thrown) => {
                        from_thrown(&thrown.class, &thrown.message.to_string_lossy())
                    }
                    error => global("LogicException", error.to_string()),
                })?;
        }

        web_test_assertions::get_client(Some(Box::new(SharedWebClient(client.clone()))));
        Ok(client)
    }
}
