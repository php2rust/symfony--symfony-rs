//! Port of Symfony\Bundle\FrameworkBundle\Tests\Test\WebTestCaseTearDownTest.php.
//!
//! `tearDownAfterClass()` is `KernelTestCase::tear_down()` here: a Rust
//! test case has no static state apart from its own.
//!
//! Upstream: symfony/framework-bundle Tests/Test/WebTestCaseTearDownTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, Value};
use php2rs_rustfony_framework_bundle::test::{
    KernelTestCase, KernelTestCaseHooks, TestKernel, WebTestCase,
};
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_dotenv::Globals;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::{AppKernel, HttpKernelObject, Kernel, KernelSubclass};

use super::micro_kernel_trait::TempDir;

const KERNEL_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\KernelInterface";
const NAMESPACE: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Test\\";

/// `class OkHttpKernel implements HttpKernelInterface`.
struct OkHttpKernel;

impl HttpKernelInterface for OkHttpKernel {
    fn handle(
        &self,
        _: &RequestHandle,
        _: i64,
        _: bool,
    ) -> std::result::Result<Handle<Response>, Throwable> {
        let response = Response::new(Some("OK"), 200, ResponseHeaderBag::empty())
            .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(Handle::new(response))
    }
}

/// `class FailingServicesResetKernel extends Kernel`.
struct FailingServicesResetKernel {
    base_dir: String,
}

impl KernelSubclass for FailingServicesResetKernel {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Test\\FailingServicesResetKernel"
    }

    fn register_bundles(&self, _: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(Vec::new())
    }

    fn register_container_configuration(
        &self,
        _: &AppKernel<Self>,
        container: &SharedContainer,
        _: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        let mut container = container.lock().unwrap_or_else(PoisonError::into_inner);
        container
            .register("kernel", Some(KERNEL_INTERFACE))?
            .set_synthetic(true)
            .set_public(true);
        for (id, class) in [
            ("http_kernel", format!("{NAMESPACE}OkHttpKernel")),
            (
                "services_resetter",
                format!("{NAMESPACE}FailingServicesResetter"),
            ),
            (
                "test.client",
                "Symfony\\Bundle\\FrameworkBundle\\KernelBrowser".to_owned(),
            ),
        ] {
            container.register(id, Some(&class))?.set_public(true);
        }
        Ok(())
    }

    fn get_project_dir(&self, _: &AppKernel<Self>) -> Result<String> {
        Ok(self.base_dir.clone())
    }

    fn get_cache_dir(&self, _: &AppKernel<Self>) -> Result<String> {
        Ok(format!("{}/cache", self.base_dir))
    }

    fn get_log_dir(&self, _: &AppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/log", self.base_dir)))
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        let mut classes = ClassRegistry::new();
        classes.add_class(ClassMetadata::interface(KERNEL_INTERFACE));
        let ok = format!("{NAMESPACE}OkHttpKernel");
        classes.add_class(ClassMetadata::class(&ok).with_constructor(move |_| {
            Ok(HttpKernelObject::new(ok.as_str(), Arc::new(OkHttpKernel)).into_value())
        }));
        let resetter = format!("{NAMESPACE}FailingServicesResetter");
        classes.add_class(ClassMetadata::class(&resetter).with_constructor(move |_| {
            Ok(ServiceObject::new(&resetter)
                .implements("Symfony\\Contracts\\Service\\ResetInterface")
                .method("reset", |_, _| {
                    Err(Error::new(
                        ErrorKind::Other("RuntimeException".to_owned()),
                        "Resetting the services failed.",
                    ))
                })
                .into_value())
        }));
        Some(Arc::new(classes))
    }
}

/// The test class.
struct TearDownTest {
    base_dir: String,
}

impl KernelTestCaseHooks for TearDownTest {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Test\\WebTestCaseTearDownTest"
    }

    fn create_kernel(&self, _: &KernelTestCase<Self>, _: &PhpArray) -> Result<TestKernel> {
        let kernel: TestKernel = Kernel::create(
            "test",
            true,
            FailingServicesResetKernel {
                base_dir: self.base_dir.clone(),
            },
        )?;
        Ok(kernel)
    }
}

/// The test case after `static::createClient()->request('GET', '/')`.
fn requested(dir: &TempDir) -> WebTestCase<TearDownTest> {
    let case = WebTestCase::new(KernelTestCase::with_globals(
        TearDownTest {
            base_dir: dir.0.clone(),
        },
        Arc::new(Mutex::new(Globals::new())),
    ));
    let client = case
        .create_client(&PhpArray::new(), &PhpArray::new())
        .unwrap();
    client
        .with_mut(|browser| browser.request("GET", "/", RequestOptions::default()))
        .unwrap();
    case
}

fn has_runtime_mode(case: &WebTestCase<TearDownTest>) -> bool {
    case.globals()
        .server
        .get(&Key::from("APP_RUNTIME_MODE"))
        .is_some_and(|mode| *mode != Value::Null)
}

/// `$this->assertInstanceOf(KernelBrowser::class, static::createClient())`.
fn assert_creates_a_client(case: &WebTestCase<TearDownTest>) {
    assert!(
        case.create_client(&PhpArray::new(), &PhpArray::new())
            .is_ok()
    );
}

#[test]
fn testTearDownLeavesACleanStateWhenTheKernelShutdownFails() {
    let dir = TempDir::new("sf_web_test_case_tear_down");
    let case = requested(&dir);
    assert!(has_runtime_mode(&case));

    let error = case.tear_down().unwrap_err();

    assert_eq!("RuntimeException", error.class());
    assert_eq!("Resetting the services failed.", error.message());
    assert!(!has_runtime_mode(&case));
    assert_creates_a_client(&case);
}

#[test]
fn testTearDownAfterClassLeavesACleanStateWhenTheKernelShutdownFails() {
    let dir = TempDir::new("sf_web_test_case_tear_down_after_class");
    let case = requested(&dir);
    let error = KernelTestCase::tear_down(&case).unwrap_err();

    assert_eq!("Resetting the services failed.", error.message());
    assert_creates_a_client(&case);
}
