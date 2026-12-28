//! Port of Symfony\Bundle\FrameworkBundle\Tests\Test\KernelTestCaseTest.php.
//!
//! `EnvTestKernel` is created by the test case's `new_kernel()`, which is
//! `new static::$class($env, $debug)`. `$_SERVER` and `$_ENV` are the test
//! case's own. The garbage collector tests have no counterpart: Rust has
//! no cycle collector, so `ensureKernelShutdown()` starts none.
//!
//! One more test is what upstream checked before 8.2 of the shutdown: it
//! destroys the container's services. `SelfReferencingService` keeps `$this->self = $this` as a weak handle:
//! Rust has no cycle collector, so a strong one would keep the object
//! alive forever.
//!
//! Upstream: symfony/framework-bundle Tests/Test/KernelTestCaseTest.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_framework_bundle::test::{KernelTestCase, KernelTestCaseHooks, TestKernel};
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dotenv::Globals;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelSubclass};

const SELF_REFERENCING_SERVICE: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Test\\SelfReferencingService";
const KERNEL_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\KernelInterface";

/// `SelfReferencingService::$destructed`.
static DESTRUCTED: AtomicBool = AtomicBool::new(false);

/// `class SelfReferencingService`.
#[derive(Debug)]
struct SelfReferencingService {
    /// `$self`.
    this: Weak<Self>,
}

impl PhpObject for SelfReferencingService {
    fn class(&self) -> &str {
        SELF_REFERENCING_SERVICE
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        if let Some(this) = self.this.upgrade() {
            properties.insert("self", Value::Object(this));
        }
        properties
    }
}

/// `__destruct()`.
impl Drop for SelfReferencingService {
    fn drop(&mut self) {
        DESTRUCTED.store(true, Ordering::SeqCst);
    }
}

/// `class SelfReferencingServiceKernel extends Kernel`.
struct SelfReferencingServiceKernel {
    base_dir: String,
    classes: Arc<ClassRegistry>,
}

impl SelfReferencingServiceKernel {
    fn new(base_dir: &str) -> Self {
        let mut classes = ClassRegistry::new();
        classes.add_class(ClassMetadata::interface(KERNEL_INTERFACE));
        classes.add_class(
            ClassMetadata::class(SELF_REFERENCING_SERVICE).with_constructor(|_| {
                let service: Arc<dyn PhpObject> =
                    Arc::new_cyclic(|this| SelfReferencingService { this: this.clone() });
                Ok(Value::Object(service))
            }),
        );
        Self {
            base_dir: base_dir.to_owned(),
            classes: Arc::new(classes),
        }
    }
}

impl KernelSubclass for SelfReferencingServiceKernel {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Test\\SelfReferencingServiceKernel"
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
        container
            .register("self_referencing", Some(SELF_REFERENCING_SERVICE))?
            .set_public(true);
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

/// `class KernelTestCaseTest extends KernelTestCase`.
struct KernelTestCaseTest {
    /// `self::$baseDir`.
    base_dir: String,
}

impl KernelTestCaseHooks for KernelTestCaseTest {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Test\\KernelTestCaseTest"
    }

    fn create_kernel(
        &self,
        _test: &KernelTestCase<Self>,
        _options: &PhpArray,
    ) -> Result<TestKernel> {
        let kernel: TestKernel = Kernel::create(
            "test",
            true,
            SelfReferencingServiceKernel::new(&self.base_dir),
        )?;
        Ok(kernel)
    }
}

/// `setUpBeforeClass()`, the test, then `tearDownAfterClass()`.
fn with_test_case(test: impl FnOnce(&KernelTestCase<KernelTestCaseTest>)) {
    let base_dir = std::env::temp_dir()
        .join(format!("sf_kernel_testcase_{}", std::process::id()))
        .to_string_lossy()
        .replace('\\', "/");
    let case = KernelTestCase::new(KernelTestCaseTest {
        base_dir: base_dir.clone(),
    });
    test(&case);
    case.tear_down().unwrap();
    let _ = std::fs::remove_dir_all(&base_dir);
}

#[test]
fn ensure_kernel_shutdown_destroys_the_services() {
    with_test_case(|case| {
        case.boot_kernel(&PhpArray::new())
            .unwrap()
            .get_container()
            .unwrap()
            .get("self_referencing", InvalidBehavior::Exception)
            .unwrap();
        DESTRUCTED.store(false, Ordering::SeqCst);

        case.ensure_kernel_shutdown().unwrap();

        assert!(DESTRUCTED.load(Ordering::SeqCst));
    });
}

const ENV_TEST_KERNEL: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Test\\EnvTestKernel";

/// `class EnvTestKernel extends Kernel`.
struct EnvTestKernel;

impl KernelSubclass for EnvTestKernel {
    fn class(&self) -> &'static str {
        ENV_TEST_KERNEL
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(Vec::new())
    }

    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        _container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        Ok(())
    }
}

/// `KernelTestCaseTest` with `KernelTestCase`'s own `getKernelClass()`
/// and `createKernel()`.
struct EnvTestCase;

impl KernelTestCaseHooks for EnvTestCase {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Test\\KernelTestCaseTest"
    }

    fn new_kernel(
        &self,
        class: &str,
        environment: &str,
        debug: bool,
    ) -> Option<Result<TestKernel>> {
        (class == ENV_TEST_KERNEL).then(|| {
            let kernel: TestKernel = Kernel::create(environment, debug, EnvTestKernel)?;
            Ok(kernel)
        })
    }
}

/// The test case with these `$_SERVER` and `$_ENV`.
fn env_test_case(server: &[(&str, &str)], env: &[(&str, &str)]) -> KernelTestCase<EnvTestCase> {
    let mut globals = Globals::new();
    for (name, value) in server {
        globals.server.insert(*name, Value::from(*value));
    }
    for (name, value) in env {
        globals.env.insert(*name, Value::from(*value));
    }
    KernelTestCase::with_globals(EnvTestCase, Arc::new(Mutex::new(globals)))
}

#[test]
fn testGetKernelClassReadsServerBeforeEnv() {
    let case = env_test_case(
        &[("KERNEL_CLASS", ENV_TEST_KERNEL)],
        &[("KERNEL_CLASS", "Symfony\\Component\\HttpKernel\\Kernel")],
    );

    assert_eq!(ENV_TEST_KERNEL, case.do_get_kernel_class().unwrap());
}

#[test]
fn testCreateKernelReadsServerBeforeEnv() {
    let case = env_test_case(
        &[
            ("KERNEL_CLASS", ENV_TEST_KERNEL),
            ("APP_ENV", "test"),
            ("APP_DEBUG", "0"),
        ],
        &[("APP_ENV", "dev"), ("APP_DEBUG", "1")],
    );

    let kernel = case.do_create_kernel(&PhpArray::new()).unwrap();

    assert_eq!("test", kernel.get_environment());
    assert!(!kernel.is_debug());
}

#[test]
fn testCreateKernelFallsBackToEnv() {
    let case = env_test_case(
        &[],
        &[
            ("KERNEL_CLASS", ENV_TEST_KERNEL),
            ("APP_ENV", "dev"),
            ("APP_DEBUG", "0"),
        ],
    );

    let kernel = case.do_create_kernel(&PhpArray::new()).unwrap();

    assert_eq!(ENV_TEST_KERNEL, kernel.object().unwrap().debug_type());
    assert_eq!("dev", kernel.get_environment());
    assert!(!kernel.is_debug());
}
