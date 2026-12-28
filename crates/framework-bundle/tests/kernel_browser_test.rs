//! Port of Symfony\Bundle\FrameworkBundle\Tests\KernelBrowserTest.php.
//!
//! `getKernelMock()` (the test kernel class with `shutdown()`, `boot()`,
//! `handle()` and `getContainer()` mocked) is [`MockKernel`]: `handle()`
//! returns `new Response('foo')`, `shutdown()` calls are counted
//! (`expects($this->once())`, `never()`), and `terminate()` is the
//! kernel's, which does nothing on a kernel that was not booted. The
//! stubbed `KernelInterface` of `testGetProfileWithoutRequest` is the
//! same kind of kernel. `testRequestAfterKernelShutdownAndPerformedRequest`
//! runs on upstream's functional `AppKernel` (`functional_app`).
//!
//! Upstream: symfony/framework-bundle Tests/KernelBrowserTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_framework_bundle::kernel_browser::{KernelBrowser, KernelBrowserMethods};
use php2rs_rustfony_framework_bundle::test::SharedClient;
use symfony_browser_kit::{AbstractBrowser, RequestOptions};
use symfony_dependency_injection::container::Container;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::kernel::{BundleInterface, KernelInterface as BaseKernel};
use symfony_dependency_injection::{Error, Result as DiResult};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::php::{Globals, set_globals};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, TerminableInterface};
use symfony_http_kernel::kernel::KernelInterface;
use symfony_http_kernel::program;
use symfony_security_core::authentication::token::token_interface::token_of;
use symfony_security_core::user::InMemoryUser;

use super::functional_app::with_test_case;
use super::functional_security_controller::security_controller_program;

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\KernelBrowserTest";

/// `getKernelMock()`.
#[derive(Default)]
struct MockKernel {
    shutdowns: AtomicUsize,
}

impl HttpKernelInterface for MockKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        let response = Response::new(
            Some(PhpString::from("foo")),
            200,
            ResponseHeaderBag::empty(),
        )
        .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(Handle::new(response))
    }
}

impl TerminableInterface for MockKernel {
    /// `Kernel::terminate()` of a kernel that was not booted.
    fn terminate(&self, _: &RequestHandle, _: &ResponseHandle) -> Result<(), Throwable> {
        Ok(())
    }
}

impl BaseKernel for MockKernel {
    fn boot(&self) -> DiResult<()> {
        Ok(())
    }

    fn shutdown(&self) -> DiResult<()> {
        self.shutdowns.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn get_bundles(&self) -> Vec<(String, Arc<dyn BundleInterface>)> {
        Vec::new()
    }

    fn get_bundle(&self, name: &str) -> DiResult<Arc<dyn BundleInterface>> {
        Err(Error::invalid_argument(format!("no bundle {name}")))
    }

    fn locate_resource(&self, name: &str) -> DiResult<String> {
        Err(Error::invalid_argument(format!("no resource {name}")))
    }

    fn get_environment(&self) -> String {
        "test".to_owned()
    }

    fn is_debug(&self) -> bool {
        false
    }

    fn get_container(&self) -> DiResult<Arc<dyn ContainerInterface>> {
        Ok(Container::new(None))
    }

    fn get_start_time(&self) -> f64 {
        0.0
    }

    fn get_project_dir(&self) -> String {
        String::new()
    }

    fn get_cache_dir(&self) -> String {
        String::new()
    }

    fn get_build_dir(&self) -> String {
        String::new()
    }

    fn get_share_dir(&self) -> Option<String> {
        None
    }

    fn get_log_dir(&self) -> Option<String> {
        None
    }
}

impl KernelInterface for MockKernel {
    fn register_bundles(&self) -> DiResult<Vec<Arc<dyn BundleInterface>>> {
        Ok(Vec::new())
    }

    fn get_charset(&self) -> String {
        "UTF-8".to_owned()
    }

    fn as_terminable(&self) -> Option<&dyn TerminableInterface> {
        Some(self)
    }
}

/// `$this->getKernelMock()`.
fn get_kernel_mock() -> Arc<MockKernel> {
    set_globals(Globals::default());
    Arc::new(MockKernel::default())
}

/// `new KernelBrowser($mock)`.
fn browser(mock: &Arc<MockKernel>) -> AbstractBrowser<KernelBrowser> {
    KernelBrowser::browser(
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\app\\AppKernel",
        mock.clone(),
        &PhpArray::new(),
        None,
        None,
    )
}

fn get(client: &mut AbstractBrowser<KernelBrowser>) {
    client
        .request("GET", "/", RequestOptions::default())
        .unwrap();
}

fn shutdowns(mock: &MockKernel) -> usize {
    mock.shutdowns.load(Ordering::SeqCst)
}

#[test]
fn testRebootKernelBetweenRequests() {
    let mock = get_kernel_mock();

    let mut client = browser(&mock);
    get(&mut client);
    get(&mut client);

    assert_eq!(1, shutdowns(&mock));
}

#[test]
fn testDisabledRebootKernel() {
    let mock = get_kernel_mock();

    let mut client = browser(&mock);
    client.disable_reboot();
    get(&mut client);
    get(&mut client);

    assert_eq!(0, shutdowns(&mock));
}

#[test]
fn testEnableRebootKernel() {
    let mock = get_kernel_mock();

    let mut client = browser(&mock);
    client.disable_reboot();
    get(&mut client);
    get(&mut client);
    client.enable_reboot();
    get(&mut client);

    assert_eq!(1, shutdowns(&mock));
}

#[test]
fn testRequestAfterKernelShutdownAndPerformedRequest() {
    with_test_case(
        CLASS,
        "testRequestAfterKernelShutdownAndPerformedRequest",
        |case| {
            let client = case
                .create_client(
                    &php_array!["test_case" => "TestServiceContainer"],
                    &PhpArray::new(),
                )
                .expect("createClient");
            client
                .with_mut(|browser| browser.request("GET", "/", RequestOptions::default()))
                .expect("request");
            case.ensure_kernel_shutdown().expect("ensureKernelShutdown");
            client
                .with_mut(|browser| browser.request("GET", "/", RequestOptions::default()))
                .expect("request after ensureKernelShutdown()");
        },
    );
}

#[test]
fn testGetProfileWithoutRequest() {
    let browser = browser(&get_kernel_mock());

    assert_eq!(None, browser.get_profile().unwrap());
}

/// `['stateless' => $token]`: the test tokens of the last request.
fn test_tokens(client: &SharedClient) -> Option<Value> {
    client.with(|browser| {
        browser.get_request().expect("getRequest").with(|request| {
            let tokens = request
                .attributes()
                .get("_security_test_tokens", Value::Null);
            (!tokens.is_null()).then_some(tokens)
        })
    })
}

#[test]
fn testLoginUserPassesTheTokenWithEachRequest() {
    program::declare(security_controller_program());
    with_test_case(
        CLASS,
        "testLoginUserPassesTheTokenWithEachRequest",
        |case| {
            let client = case
                .create_client(
                    &php_array!["test_case" => "Security", "root_config" => "config.yml"],
                    &PhpArray::new(),
                )
                .expect("createClient");
            let user = InMemoryUser::new(
                Some("stateless-username"),
                Some("the-password"),
                vec!["ROLE_FOO".to_owned()],
                true,
            )
            .expect("user");
            let request = || {
                client
                    .with_mut(|browser| {
                        browser.request("GET", "/stateless/user_profile", RequestOptions::default())
                    })
                    .expect("request");
            };
            client
                .with_mut(|browser| {
                    browser.login_user(Arc::new(user), "stateless", php_array!["foo" => "bar"])
                })
                .expect("loginUser");

            request();
            request();

            let tokens = test_tokens(&client).expect("_security_test_tokens");
            let token = token_of(
                tokens
                    .as_array()
                    .and_then(|t| t.get(&Key::from("stateless")))
                    .expect("a token"),
            )
            .expect("a token");
            assert_eq!(
                "Symfony\\Bundle\\FrameworkBundle\\Test\\TestBrowserToken",
                token.class()
            );
            assert_eq!(Some("stateless".to_owned()), token.firewall_name());
            assert_eq!("stateless-username", token.get_user_identifier());
            assert_eq!(php_array!["foo" => "bar"], token.get_attributes());

            client.with_mut(AbstractBrowser::restart);
            request();

            assert_eq!(None, test_tokens(&client));
        },
    );
}
