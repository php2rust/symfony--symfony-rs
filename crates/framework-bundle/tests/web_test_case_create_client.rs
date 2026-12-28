//! `WebTestCase::createClient()` and `tearDown()` on a small kernel: the
//! client over the booted kernel, `$_SERVER['APP_RUNTIME_MODE']`, and the
//! two `LogicException`s. Not upstream tests: `FrameworkBundle` tests
//! `createClient()` through its functional test applications, which need
//! services this port does not have yet.
//!
//! Upstream: none

use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_framework_bundle::test::{
    KernelTestCase, KernelTestCaseHooks, TestKernel, WebTestCase, web_test_assertions,
};
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dotenv::Globals;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelSubclass};

const KERNEL_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\KernelInterface";
const KERNEL_CLASS: &str = "App\\Kernel";

/// A kernel with the `test.client` service (`framework.test: true`) or
/// without it.
struct ClientKernel {
    base_dir: String,
    test: bool,
}

impl KernelSubclass for ClientKernel {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(Vec::new())
    }

    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        let mut container = container.lock().unwrap_or_else(PoisonError::into_inner);
        container
            .register("kernel", Some(KERNEL_INTERFACE))?
            .set_synthetic(true)
            .set_public(true);
        if self.test {
            container
                .register(
                    "test.client",
                    Some("Symfony\\Bundle\\FrameworkBundle\\KernelBrowser"),
                )?
                .set_shared(false)
                .set_public(true);
        }
        Ok(())
    }

    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(self.base_dir.clone())
    }

    fn get_cache_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(format!("{}/cache", self.base_dir))
    }

    fn get_log_dir(&self, _kernel: &AppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/log", self.base_dir)))
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        let mut classes = ClassRegistry::new();
        classes.add_class(ClassMetadata::interface(KERNEL_INTERFACE));
        Some(Arc::new(classes))
    }
}

/// The test class.
struct ClientTest {
    base_dir: String,
    test: bool,
}

impl KernelTestCaseHooks for ClientTest {
    fn class(&self) -> &'static str {
        "App\\Tests\\ClientTest"
    }

    fn create_kernel(
        &self,
        _test: &KernelTestCase<Self>,
        _options: &PhpArray,
    ) -> Result<TestKernel> {
        let kernel: TestKernel = Kernel::create(
            "test",
            true,
            ClientKernel {
                base_dir: self.base_dir.clone(),
                test: self.test,
            },
        )?;
        Ok(kernel)
    }
}

/// The test case, its test, then `tearDown()`.
fn with_test_case(name: &str, test: bool, run: impl FnOnce(&WebTestCase<ClientTest>)) {
    let base_dir = std::env::temp_dir()
        .join(format!("sf_web_testcase_{name}_{}", std::process::id()))
        .to_string_lossy()
        .replace('\\', "/");
    let globals = Arc::new(std::sync::Mutex::new(Globals::from_process(false)));
    let case = WebTestCase::new(KernelTestCase::with_globals(
        ClientTest {
            base_dir: base_dir.clone(),
            test,
        },
        globals,
    ));
    run(&case);
    case.tear_down().unwrap();
    let _ = std::fs::remove_dir_all(&base_dir);
}

fn runtime_mode(case: &WebTestCase<ClientTest>) -> Option<Value> {
    case.globals()
        .server
        .get(&Key::from("APP_RUNTIME_MODE"))
        .cloned()
}

#[test]
fn create_client_boots_the_kernel_and_shares_the_client() {
    with_test_case("client", true, |case| {
        let mut server = PhpArray::new();
        server.insert("HTTP_HOST", Value::string("example.com"));

        let client = case.create_client(&PhpArray::new(), &server).unwrap();

        assert!(case.booted());
        assert_eq!(Some(Value::string("web=1")), runtime_mode(case));
        client.with(|browser| {
            assert!(!browser.is_following_redirects());
            assert_eq!(
                Value::string("example.com"),
                browser.get_server_parameter("HTTP_HOST", Value::Null)
            );
            assert_eq!(
                Value::string("Symfony BrowserKit"),
                browser.get_server_parameter("HTTP_USER_AGENT", Value::Null)
            );
        });
        // The assertions read this client: no request was made yet.
        let error = web_test_assertions::assert_response_is_successful("", None).unwrap_err();
        assert!(!error.is_assertion_failed(), "{error:?}");
    });
}

#[test]
fn tear_down_forgets_the_client_and_the_runtime_mode() {
    with_test_case("teardown", true, |case| {
        case.create_client(&PhpArray::new(), &PhpArray::new())
            .unwrap();
        case.tear_down().unwrap();

        assert_eq!(None, runtime_mode(case));
        let error = web_test_assertions::assert_response_is_successful("", None).unwrap_err();
        assert_eq!(
            "A client must be set to make assertions on it. Did you forget to call \"Symfony\\Bundle\\FrameworkBundle\\Test\\WebTestCase::createClient()\"?",
            error.message()
        );
    });
}

#[test]
fn create_client_after_booting_the_kernel_fails() {
    with_test_case("booted", true, |case| {
        case.boot_kernel(&PhpArray::new()).unwrap();

        let Err(error) = case.create_client(&PhpArray::new(), &PhpArray::new()) else {
            panic!("LogicException expected");
        };
        assert_eq!("LogicException", error.class());
        assert_eq!(
            "Booting the kernel before calling \"Symfony\\Bundle\\FrameworkBundle\\Test\\WebTestCase::createClient()\" is not supported, the kernel should only be booted once. To set up services before the requests, use the \"configure_container\" option instead.",
            error.message()
        );
    });
}

#[test]
fn create_client_without_framework_test_fails() {
    with_test_case("notest", false, |case| {
        let Err(error) = case.create_client(&PhpArray::new(), &PhpArray::new()) else {
            panic!("LogicException expected");
        };
        assert_eq!("LogicException", error.class());
        assert_eq!(
            "You cannot create the client used in functional tests if the \"framework.test\" config is not set to true.",
            error.message()
        );
    });
}
