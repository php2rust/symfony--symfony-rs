//! Port of Symfony\Bundle\FrameworkBundle\Tests\Test\KernelTestCaseHttpCacheTest.php.
//!
//! `HttpCacheTestKernel` boots on the class registry of a recorded
//! install (`functional_app`), with `DynamicHttpKernel` added.
//!
//! Upstream: symfony/framework-bundle Tests/Test/KernelTestCaseHttpCacheTest.php

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_framework_bundle::FrameworkBundle;
use php2rs_rustfony_framework_bundle::dependency_injection::configuration::Platform;
use php2rs_rustfony_framework_bundle::test::{KernelTestCase, KernelTestCaseHooks, TestKernel};
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{BundleClasses, BundleInterface, KernelInterface as _};
use symfony_dependency_injection::loader::{SharedContainer, lock};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::{AppKernel, HttpKernelObject, Kernel, KernelSubclass};

use crate::functional_app::recorded_kernel_parts;
use crate::micro_kernel_trait::TempDir;

const DYNAMIC_HTTP_KERNEL: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Test\\DynamicHttpKernel";

/// `DynamicHttpKernel::$counter`.
static COUNTER: AtomicI64 = AtomicI64::new(0);

/// `class DynamicHttpKernel implements HttpKernelInterface`.
struct DynamicHttpKernel;

impl HttpKernelInterface for DynamicHttpKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        let count = COUNTER.fetch_add(1, Ordering::SeqCst) + 1;
        let mut response = Response::new(
            Some(PhpString::from(format!("count: {count}"))),
            200,
            ResponseHeaderBag::empty(),
        )
        .map_err(|e| Arc::new(e) as Throwable)?;
        response
            .set_public()
            .map_err(|e| Arc::new(e) as Throwable)?
            .set_max_age(60)
            .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(Handle::new(response))
    }
}

/// `class HttpCacheStoreDirPass implements CompilerPassInterface`.
struct HttpCacheStoreDirPass {
    /// `$storeDir`.
    store_dir: String,
}

impl CompilerPassInterface for HttpCacheStoreDirPass {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Test\\HttpCacheStoreDirPass"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        container
            .get_definition("http_cache.store")?
            .replace_argument(0, self.store_dir.as_str())?;
        Ok(())
    }
}

/// `class HttpCacheTestKernel extends Kernel`.
struct HttpCacheTestKernel {
    /// `$baseDir`.
    base_dir: String,
    /// `$httpCache`.
    http_cache: bool,
    /// `$storeDir`.
    store_dir: Option<String>,
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
    platform: Platform,
}

impl KernelSubclass for HttpCacheTestKernel {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Test\\HttpCacheTestKernel"
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![Arc::new(FrameworkBundle::new(self.platform.clone()))])
    }

    fn build(&self, _kernel: &AppKernel<Self>, container: &mut ContainerBuilder) -> Result<()> {
        if let Some(store_dir) = &self.store_dir {
            container.add_compiler_pass(
                Pass::new(HttpCacheStoreDirPass {
                    store_dir: store_dir.clone(),
                }),
                PassType::BeforeOptimization,
                0,
            )?;
        }
        Ok(())
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        let mut container = lock(container);
        container.load_from_extension(
            "framework",
            Some(php_array!["test" => true, "http_cache" => self.http_cache]),
        )?;
        container
            .register("http_kernel", Some(DYNAMIC_HTTP_KERNEL))?
            .set_public(true);
        Ok(())
    }

    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(self.base_dir.clone())
    }

    fn get_cache_dir(&self, kernel: &AppKernel<Self>) -> Result<String> {
        Ok(format!(
            "{}/cache/{}",
            self.base_dir,
            kernel.get_environment()
        ))
    }

    fn get_log_dir(&self, _kernel: &AppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/log", self.base_dir)))
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `class KernelTestCaseHttpCacheTest extends KernelTestCase`.
struct KernelTestCaseHttpCacheTest {
    /// `self::$baseDir`.
    base_dir: String,
}

impl KernelTestCaseHooks for KernelTestCaseHttpCacheTest {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Test\\KernelTestCaseHttpCacheTest"
    }

    fn create_kernel(
        &self,
        _test: &KernelTestCase<Self>,
        options: &PhpArray,
    ) -> Result<TestKernel> {
        let option = |name: &str| options.get(&Key::from(name));
        let string = |name: &str| {
            option(name)
                .and_then(Value::to_php_string)
                .map(|value| value.to_string_lossy().into_owned())
        };
        let (mut classes, bundle_classes, platform) =
            recorded_kernel_parts("TestServiceContainer").expect("upstream/ is fetched");
        symfony_http_kernel::log::register_classes(&mut classes);
        classes.add_class(
            ClassMetadata::class(DYNAMIC_HTTP_KERNEL)
                .with_interfaces(&["Symfony\\Component\\HttpKernel\\HttpKernelInterface"])
                .with_constructor(|_| {
                    Ok(
                        HttpKernelObject::new(DYNAMIC_HTTP_KERNEL, Arc::new(DynamicHttpKernel))
                            .into_value(),
                    )
                }),
        );
        let kernel: TestKernel = Kernel::create(
            &string("environment").unwrap_or_else(|| "test".to_owned()),
            option("debug").is_none_or(Value::is_truthy),
            HttpCacheTestKernel {
                base_dir: self.base_dir.clone(),
                http_cache: option("http_cache").is_none_or(Value::is_truthy),
                store_dir: string("store_dir"),
                classes: Arc::new(classes),
                bundle_classes,
                platform,
            },
        )?;
        Ok(kernel)
    }
}

/// `$kernel->handle(Request::create('/'))->getContent()`.
fn handle(kernel: &TestKernel) -> String {
    let request = Handle::new(Request::create("/").expect("Request::create"));
    let response = kernel
        .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)
        .expect("handle");
    response.with(|r| {
        r.get_content()
            .map_or_default(|c| c.to_string_lossy().into_owned())
    })
}

/// `setUpBeforeClass()`, the test and `tearDownAfterClass()`, or a note
/// without `upstream/`. The tests share `DynamicHttpKernel::$counter`, so
/// one runs at a time.
fn with_test_case(
    name: &str,
    test: impl FnOnce(&KernelTestCase<KernelTestCaseHttpCacheTest>, &str),
) {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);

    if recorded_kernel_parts("TestServiceContainer").is_none() {
        eprintln!("skipped: upstream/ is not fetched");
        return;
    }
    let base_dir = TempDir::new(&format!("sf_http_cache_{name}"));
    let case = KernelTestCase::new(KernelTestCaseHttpCacheTest {
        base_dir: base_dir.0.clone(),
    });
    COUNTER.store(0, Ordering::SeqCst);
    test(&case, &base_dir.0);
    case.tear_down().expect("tearDown");
}

#[test]
fn testHttpCacheIsClearedBetweenKernelShutdowns() {
    with_test_case("cleared", |case, _| {
        let kernel = case.boot_kernel(&PhpArray::new()).expect("bootKernel");

        assert_eq!("count: 1", handle(&kernel));
        assert_eq!("count: 1", handle(&kernel));

        case.ensure_kernel_shutdown().expect("ensureKernelShutdown");

        let kernel = case.boot_kernel(&PhpArray::new()).expect("bootKernel");

        assert_eq!("count: 2", handle(&kernel));
    });
}

#[test]
fn testHttpCacheStoredOutsideTheShareDirIsCleared() {
    with_test_case("outside", |case, base_dir| {
        let store_dir = format!("{base_dir}/http_cache_store");
        let options = php_array!["environment" => "store_dir", "store_dir" => store_dir.as_str()];

        let kernel = case.boot_kernel(&options).expect("bootKernel");

        assert_eq!("count: 1", handle(&kernel));
        assert_eq!("count: 1", handle(&kernel));
        assert_ne!(0, std::fs::read_dir(&store_dir).expect("the store").count());

        case.ensure_kernel_shutdown().expect("ensureKernelShutdown");

        let kernel = case.boot_kernel(&options).expect("bootKernel");

        assert_eq!("count: 2", handle(&kernel));
    });
}

#[test]
fn testHttpCacheStoreIsNotCreatedWhenTheHttpCacheIsDisabled() {
    with_test_case("disabled", |case, _| {
        let kernel = case
            .boot_kernel(&php_array!["environment" => "no_http_cache", "http_cache" => false])
            .expect("bootKernel");
        let share_dir = kernel.get_share_dir().expect("getShareDir");

        assert_eq!("count: 1", handle(&kernel));

        case.ensure_kernel_shutdown().expect("ensureKernelShutdown");

        assert!(!std::path::Path::new(&format!("{share_dir}/http_cache")).exists());
    });
}
