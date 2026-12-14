//! Port of Symfony\Bundle\FrameworkBundle\Tests\Test\KernelTestCaseHttpCacheTest.php.
//!
//! `HttpCacheTestKernel` registers its services in
//! `registerContainerConfiguration()` straight on the container, as the
//! closure upstream gives the loader does. Its classes (`DynamicHttpKernel`,
//! `Store`, `HttpCache`) are constructors in its class registry.
//! `ensureKernelShutdown()` removes the share directory's `http_cache`:
//! without it, the second kernel's `HttpCache` would answer from the first
//! one's store (`count: 1`).
//!
//! Upstream: symfony/framework-bundle Tests/Test/KernelTestCaseHttpCacheTest.php

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, PoisonError};

use php_value::value::PhpObject;
use php_value::{Handle, Key, PhpArray, PhpString, Value};
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::reference::Reference;
use symfony_framework_bundle::test::{KernelTestCase, KernelTestCaseHooks, TestKernel};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_cache::http_cache::{HttpCache, Options};
use symfony_http_kernel::http_cache::store::Store;
use symfony_http_kernel::http_cache::store_interface::StoreInterface;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::{AppKernel, HttpKernelObject, Kernel, KernelSubclass};

const DYNAMIC_HTTP_KERNEL: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Test\\DynamicHttpKernel";
const KERNEL_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\KernelInterface";
const HTTP_CACHE: &str = "Symfony\\Component\\HttpKernel\\HttpCache\\HttpCache";
const STORE: &str = "Symfony\\Component\\HttpKernel\\HttpCache\\Store";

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

/// A `Store` service.
struct StoreObject(Arc<Store>);

impl std::fmt::Debug for StoreObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Store")
    }
}

impl PhpObject for StoreObject {
    fn class(&self) -> &str {
        STORE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `class HttpCacheTestKernel extends Kernel`.
struct HttpCacheTestKernel {
    /// `$baseDir`.
    base_dir: String,
    classes: Arc<ClassRegistry>,
}

impl HttpCacheTestKernel {
    fn new(base_dir: &str) -> Self {
        let mut classes = ClassRegistry::new();
        classes.add_class(ClassMetadata::interface(KERNEL_INTERFACE));
        classes.add_class(
            ClassMetadata::class(DYNAMIC_HTTP_KERNEL).with_constructor(|_| {
                Ok(
                    HttpKernelObject::new(DYNAMIC_HTTP_KERNEL, Arc::new(DynamicHttpKernel))
                        .into_value(),
                )
            }),
        );
        classes.add_class(ClassMetadata::class(STORE).with_constructor(|arguments| {
            let root = arguments
                .get(&Key::Int(0))
                .and_then(Value::to_php_string)
                .unwrap_or_default();
            let store = Store::new(root, None).map_err(|e| {
                symfony_dependency_injection::Error::new(
                    symfony_dependency_injection::ErrorKind::Other("RuntimeException".to_owned()),
                    e.to_string(),
                )
            })?;
            Ok(Value::Object(Arc::new(StoreObject(Arc::new(store)))))
        }));
        classes.add_class(
            ClassMetadata::class(HTTP_CACHE).with_constructor(|arguments| {
                let kernel: Arc<dyn HttpKernelInterface> = match arguments.get(&Key::Int(0)) {
                    Some(Value::Object(object)) => object
                        .downcast_ref::<AppKernel<Self>>()
                        .expect("HttpCacheTestKernel")
                        .arc()?,
                    other => panic!("not a kernel: {other:?}"),
                };
                let store: Arc<dyn StoreInterface> = match arguments.get(&Key::Int(1)) {
                    Some(Value::Object(object)) => object
                        .downcast_ref::<StoreObject>()
                        .expect("Store")
                        .0
                        .clone(),
                    other => panic!("not a store: {other:?}"),
                };
                let http_cache = HttpCache::new(kernel, store, None, Options::default());
                Ok(HttpKernelObject::terminable(HTTP_CACHE, http_cache).into_value())
            }),
        );
        Self {
            base_dir: base_dir.to_owned(),
            classes: Arc::new(classes),
        }
    }
}

impl KernelSubclass for HttpCacheTestKernel {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Test\\HttpCacheTestKernel"
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(Vec::new())
    }

    fn register_container_configuration(
        &self,
        kernel: &AppKernel<Self>,
        container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        let cache_dir = self.get_cache_dir(kernel)?;
        let mut container = container.lock().unwrap_or_else(PoisonError::into_inner);
        container
            .register("kernel", Some(KERNEL_INTERFACE))?
            .set_synthetic(true)
            .set_public(true);
        container
            .register("http_kernel", Some(DYNAMIC_HTTP_KERNEL))?
            .set_public(true);
        container
            .register("http_cache.store", Some(STORE))?
            .set_public(true)
            .set_arguments(PhpArray::list(vec![Value::from(format!(
                "{cache_dir}/http_cache"
            ))]));
        container
            .register("http_cache", Some(HTTP_CACHE))?
            .set_public(true)
            .set_arguments(PhpArray::list(vec![
                Value::from(Reference::new("kernel")),
                Value::from(Reference::new("http_cache.store")),
                Value::Null,
                Value::Array(PhpArray::new()),
            ]));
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
        _options: &PhpArray,
    ) -> Result<TestKernel> {
        let kernel: TestKernel =
            Kernel::create("test", true, HttpCacheTestKernel::new(&self.base_dir))?;
        Ok(kernel)
    }
}

/// `bootKernelForHttpCache()`.
fn boot_kernel_for_http_cache(case: &KernelTestCase<KernelTestCaseHttpCacheTest>) -> TestKernel {
    let kernel = case
        .hooks()
        .create_kernel(case, &PhpArray::new())
        .expect("createKernel");
    kernel.boot().expect("boot");
    case.set_kernel(Some(kernel.clone()), true);
    kernel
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

#[test]
fn testHttpCacheIsClearedBetweenKernelShutdowns() {
    // `setUpBeforeClass()`.
    let base_dir = std::env::temp_dir()
        .join(format!(
            "sf_http_cache_kernel_testcase_{}",
            std::process::id()
        ))
        .to_string_lossy()
        .replace('\\', "/");
    let case = KernelTestCase::new(KernelTestCaseHttpCacheTest {
        base_dir: base_dir.clone(),
    });

    COUNTER.store(0, Ordering::SeqCst);

    let kernel = boot_kernel_for_http_cache(&case);
    assert_eq!("count: 1", handle(&kernel));

    case.ensure_kernel_shutdown().expect("ensureKernelShutdown");

    let kernel = boot_kernel_for_http_cache(&case);
    assert_eq!("count: 2", handle(&kernel));

    // `tearDownAfterClass()`.
    case.tear_down().expect("tearDown");
    let _ = std::fs::remove_dir_all(&base_dir);
}
