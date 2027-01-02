//! Tests/KernelTest.php. Names and assertions are PHPUnit's.
//!
//! The fixture kernels (`KernelForTest`, `CustomProjectDirKernel`,
//! `KernelWithoutBundles` and the mocks of `getKernel()`) are
//! [`AppKernel`]s over one Rust subclass, [`TestKernel`]; a mocked method
//! is a hook override that counts its calls. The mocked bundles are
//! [`MockBundle`]s, and the HTTP kernels [`HttpKernelObject`]s over the
//! fixture classes. A kernel that writes its cache gets a project
//! directory of its own instead of upstream's `Tests/Fixtures`, which the
//! tests must not write to; the locateResource tests read upstream's
//! `Fixtures/Bundle1Bundle` and are skipped when `upstream/` is not
//! fetched. The globals start empty.
//!
//! n/a: the kernel keeps its compiled container in memory and dumps
//! nothing (see `kernel.rs`), so testInitializeContainerClearsOldContainers,
//! testContainerBuildLockIsReleasedWhenContainerFailsToBuild,
//! testContainerBuildLockIsHeldWhileDumpingAndReleasedAfterBoot,
//! testBundleCacheIsDumpedByParentDumpContainer,
//! testStaleContainerIsReusedWhenAConcurrentProcessAlreadyRebuiltIt,
//! testKernelReset and testWarmupIsNotRunOnSubsequentBoot are not ported.
//!
//! A kernel that is an `ExtensionInterface` or a `CompilerPassInterface`
//! (the anonymous kernel of testKernelExtension, `PassKernel`) is a
//! [`TestKernel`] whose hooks return a separate extension or pass object.
//! The services the tests' containers create (`HttpCache`, `Store`,
//! `ResettableService`, `FragmentRenderingHttpCache`) are constructors in
//! the kernel's class registry; `ResettableService::$counter` is a
//! counter of the test's own.
//!
//! Upstream: symfony/http-kernel Tests/KernelTest.php Tests/Fixtures/KernelWithoutBundles.php
#![allow(
    clippy::struct_excessive_bools,
    clippy::fn_params_excessive_bools,
    clippy::option_option,
    clippy::unnecessary_literal_bound,
    reason = "the fixtures mirror upstream's flags and properties"
)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value};
use php2rs_rustfony_http_kernel::bundle::{
    BUNDLE_INTERFACE, Bundle, BundleAdapter, BundleSubclass,
};
use php2rs_rustfony_http_kernel::controller::ResponseHandle;
use php2rs_rustfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use php2rs_rustfony_http_kernel::http_cache::http_cache::{HttpCache, Options};
use php2rs_rustfony_http_kernel::http_cache::store::Store;
use php2rs_rustfony_http_kernel::http_cache::store_interface::StoreInterface;
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernelInterface, TerminableInterface};
use php2rs_rustfony_http_kernel::kernel::{
    AppKernel, HttpKernelObject, Kernel, KernelMethods, KernelSubclass,
};
use rstest::rstest;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, Pass, PassType, ResettableServicePass,
};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_dependency_injection::definition::Definition;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::{ConfigurableExtensionInterface, ExtensionInterface};
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, AbstractKernel, BundleClasses,
    BundleInterface as BaseBundleInterface, KernelInterface as _,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::services_resetter::{self, SERVICES_RESETTER_CLASS};
use symfony_dotenv::Globals;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;
const NS: &str = "Symfony\\Component\\HttpKernel\\Tests\\";

/// `__DIR__` of upstream's test.
fn tests_dir() -> String {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../upstream/symfony/http-kernel/Tests"
    )
    .replace('\\', "/")
}

/// Upstream's `Tests/Fixtures`, or `None` (with a note) when `upstream/`
/// is not fetched.
fn fixtures_dir() -> Option<String> {
    let dir = format!("{}/Fixtures", tests_dir());
    if std::path::Path::new(&dir).is_dir() {
        Some(dir)
    } else {
        eprintln!("skipped: upstream/ is not fetched ({dir})");
        None
    }
}

/// A project directory of the test's own, removed when dropped.
struct VarDir(PathBuf);

impl VarDir {
    fn new(test: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sf_kernel_test_{test}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> String {
        self.0.to_string_lossy().replace('\\', "/")
    }
}

impl Drop for VarDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// ---- HTTP kernels ----

fn response(content: &str) -> ResponseHandle {
    Handle::new(Response::new(Some(content), 200, ResponseHeaderBag::empty()).unwrap())
}

fn content(response: &ResponseHandle) -> String {
    response.with(|r| {
        r.get_content()
            .cloned()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    })
}

fn path_info(request: &RequestHandle) -> String {
    request.with_mut(|r| r.get_path_info().unwrap().to_string_lossy().into_owned())
}

fn create(uri: &str) -> RequestHandle {
    Handle::new(Request::create(uri).unwrap())
}

/// A mocked `HttpKernel` (or `HttpKernelInterface`): records `handle()`
/// and `terminate()` calls.
#[derive(Default)]
struct MockHttpKernel {
    handled: Mutex<Vec<(RequestHandle, i64, bool)>>,
    terminated: AtomicUsize,
}

impl HttpKernelInterface for MockHttpKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        request_type: i64,
        catch: bool,
    ) -> std::result::Result<ResponseHandle, Throwable> {
        self.handled
            .lock()
            .unwrap()
            .push((request.clone(), request_type, catch));
        Ok(response(""))
    }
}

impl TerminableInterface for MockHttpKernel {
    fn terminate(
        &self,
        _request: &RequestHandle,
        _response: &ResponseHandle,
    ) -> std::result::Result<(), Throwable> {
        self.terminated.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// `class TestKernel implements HttpKernelInterface`, with a
/// `terminate()` method that is not `TerminableInterface`'s.
#[derive(Default)]
struct NonTerminableKernel {
    terminate_called: AtomicBool,
}

impl NonTerminableKernel {
    #[allow(
        dead_code,
        reason = "upstream's method, which the kernel must not call"
    )]
    fn terminate(&self) {
        self.terminate_called.store(true, Ordering::SeqCst);
    }
}

impl HttpKernelInterface for NonTerminableKernel {
    fn handle(
        &self,
        _request: &RequestHandle,
        _request_type: i64,
        _catch: bool,
    ) -> std::result::Result<ResponseHandle, Throwable> {
        Ok(response(""))
    }
}

/// `RecordingHttpCache`.
#[derive(Default)]
struct RecordingHttpCache {
    handled_paths: Mutex<Vec<(String, i64)>>,
}

impl HttpKernelInterface for RecordingHttpCache {
    fn handle(
        &self,
        request: &RequestHandle,
        request_type: i64,
        _catch: bool,
    ) -> std::result::Result<ResponseHandle, Throwable> {
        let path = path_info(request);
        self.handled_paths
            .lock()
            .unwrap()
            .push((path.clone(), request_type));
        Ok(response(&format!("cached: {path}")))
    }
}

/// `ThrowingHttpKernel`.
struct ThrowingHttpKernel;

impl HttpKernelInterface for ThrowingHttpKernel {
    fn handle(
        &self,
        _request: &RequestHandle,
        _request_type: i64,
        _catch: bool,
    ) -> std::result::Result<ResponseHandle, Throwable> {
        Err(PhpException::new(
            PhpClass::LogicException,
            "The worker HTTP kernel should not be reached when the http_cache service handles the request.",
        )
        .throwable())
    }
}

/// `RoutingTerminableHttpKernel`.
#[derive(Default)]
struct RoutingTerminableHttpKernel {
    handle_count: AtomicUsize,
    terminated_routes: Mutex<Vec<Value>>,
}

impl HttpKernelInterface for RoutingTerminableHttpKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        _request_type: i64,
        _catch: bool,
    ) -> std::result::Result<ResponseHandle, Throwable> {
        self.handle_count.fetch_add(1, Ordering::SeqCst);
        request.with_mut(|r| r.attributes_mut().set("_route", Value::from("page")));
        let response = response("page");
        response.with_mut(|r| {
            r.set_public().unwrap();
            r.set_shared_max_age(60).unwrap();
        });
        Ok(response)
    }
}

impl TerminableInterface for RoutingTerminableHttpKernel {
    fn terminate(
        &self,
        request: &RequestHandle,
        _response: &ResponseHandle,
    ) -> std::result::Result<(), Throwable> {
        let route = request.with(|r| r.attributes().get("_route", Value::Null));
        self.terminated_routes.lock().unwrap().push(route);
        Ok(())
    }
}

// ---- bundles ----

/// `$this->createMock(Bundle::class)` (or a stubbed `BundleInterface`):
/// counts `boot()`, `shutdown()` and `setContainer()` calls.
#[derive(Default)]
struct MockBundle {
    name: String,
    path: String,
    boots: AtomicUsize,
    shutdowns: AtomicUsize,
    set_containers: Mutex<Vec<bool>>,
}

impl MockBundle {
    fn named(name: &str, path: &str) -> Arc<Self> {
        Arc::new(Self {
            name: name.to_owned(),
            path: path.to_owned(),
            ..Self::default()
        })
    }
}

impl BaseBundleInterface for MockBundle {
    fn class(&self) -> &str {
        "Mock_Bundle"
    }

    fn boot(&self) -> Result<()> {
        self.boots.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn shutdown(&self) -> Result<()> {
        self.shutdowns.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn build(&self, _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn get_container_extension(&self) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(None)
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn get_path(&self) -> String {
        self.path.clone()
    }

    fn set_container(&self, container: Option<Arc<dyn ContainerInterface>>) {
        self.set_containers
            .lock()
            .unwrap()
            .push(container.is_some());
    }

    /// A mock of `Bundle` is an `HttpKernel` bundle.
    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case(BUNDLE_INTERFACE)
    }
}

/// `DuplicateNameBundleA` and `DuplicateNameBundleB`: `$name =
/// 'DuplicateName'`.
struct DuplicateName;

impl BundleSubclass for DuplicateName {
    fn file_name(&self) -> String {
        format!("{}/KernelTest.php", tests_dir())
    }
}

fn duplicate_name_bundle(suffix: &str) -> Arc<dyn BaseBundleInterface> {
    Arc::new(
        Bundle::new(format!("{NS}DuplicateNameBundle{suffix}"), DuplicateName)
            .with_name("DuplicateName"),
    )
}

// ---- kernels ----

type BuildFn = Arc<dyn Fn(&mut ContainerBuilder) -> Result<()> + Send + Sync>;

/// The methods `getKernel()` mocks, and what they return.
#[derive(Default)]
struct Mocks {
    initialize_bundles: bool,
    boot: bool,
    get_bundles: Option<Vec<(String, Arc<dyn BaseBundleInterface>)>>,
    get_bundle: Option<Arc<dyn BaseBundleInterface>>,
    get_http_kernel: Option<HttpKernelObject>,
}

/// Calls of the mocked methods.
#[derive(Default)]
struct Calls {
    initialize_bundles: AtomicUsize,
    boot: AtomicUsize,
    get_bundles: AtomicUsize,
    get_bundle: AtomicUsize,
    get_http_kernel: AtomicUsize,
    do_load_class_cache: AtomicUsize,
}

/// The fixture kernels.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Variant {
    /// `KernelForTest`.
    ForTest,
    /// `KernelForTestWithLoadClassCache`.
    ForTestWithLoadClassCache,
    /// `CustomProjectDirKernel`.
    CustomProjectDir,
    /// `KernelWithoutBundles`.
    WithoutBundles,
    /// `LazyBundleKernel`, booted from its dumped container.
    LazyBundle,
}

/// `LazyDiBundle::class`.
const LAZY_DI_BUNDLE: &str = "Symfony\\Component\\HttpKernel\\Tests\\LazyDiBundle";

/// `LazyDiBundle`, an `AbstractBundle` that overrides nothing.
struct LazyDiBundle;

impl ConfigurableInterface for LazyDiBundle {
    fn configure(
        &self,
        _definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), symfony_config::Error> {
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        file!().as_bytes().to_vec()
    }
}

impl ConfigurableExtensionInterface for LazyDiBundle {
    fn prepend_extension(&self, _: &ContainerConfigurator, _: &SharedContainer) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        _: &PhpArray,
        _: &ContainerConfigurator,
        _: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }
}

impl AbstractBundleSubclass for LazyDiBundle {}

struct TestKernel {
    variant: Variant,
    project_dir: String,
    /// `KernelForTest`'s `$fakeContainer`.
    fake_container: bool,
    /// `KernelForTest`'s `$registeredBundles`.
    registered_bundles: Vec<Arc<dyn BaseBundleInterface>>,
    /// `CustomProjectDirKernel`'s `$buildContainer`.
    build_container: Option<BuildFn>,
    /// `CustomProjectDirKernel`'s `$httpKernel`.
    http_kernel: Option<HttpKernelObject>,
    /// `CustomProjectDirKernel`'s `$warmedUp` and `$warmedUpBuildDir`.
    warmed_up: Mutex<Option<Option<String>>>,
    mocks: Mocks,
    calls: Calls,
    classes: Option<Arc<ClassRegistry>>,
    /// `$this`, for a kernel that implements `ExtensionInterface`.
    extension: Option<Arc<dyn ExtensionInterface>>,
    /// `$this`, for a kernel that implements `CompilerPassInterface`.
    compiler_pass: Option<Pass>,
    /// The class of a subclass of the variant's class.
    class: Option<String>,
}

impl TestKernel {
    fn new(variant: Variant, project_dir: &str) -> Self {
        Self {
            variant,
            project_dir: project_dir.to_owned(),
            fake_container: true,
            registered_bundles: Vec::new(),
            build_container: None,
            http_kernel: None,
            warmed_up: Mutex::new(None),
            mocks: Mocks::default(),
            calls: Calls::default(),
            classes: None,
            extension: None,
            compiler_pass: None,
            class: None,
        }
    }

    /// `clone $kernel`: the same properties, with fresh call counts.
    fn copy(&self) -> Self {
        Self {
            variant: self.variant,
            project_dir: self.project_dir.clone(),
            fake_container: self.fake_container,
            registered_bundles: self.registered_bundles.clone(),
            build_container: self.build_container.clone(),
            http_kernel: self.http_kernel.clone(),
            warmed_up: Mutex::new(self.warmed_up.lock().unwrap().clone()),
            mocks: Mocks::default(),
            calls: Calls::default(),
            classes: self.classes.clone(),
            extension: self.extension.clone(),
            compiler_pass: self.compiler_pass.clone(),
            class: self.class.clone(),
        }
    }

    /// `KernelForTestWithLoadClassCache::doLoadClassCache()`.
    #[allow(
        dead_code,
        reason = "upstream's method, which the kernel must not call"
    )]
    fn do_load_class_cache(&self) {
        self.calls
            .do_load_class_cache
            .fetch_add(1, Ordering::SeqCst);
    }
}

impl Clone for TestKernel {
    fn clone(&self) -> Self {
        self.copy()
    }
}

impl KernelSubclass for TestKernel {
    fn class(&self) -> &str {
        if let Some(class) = &self.class {
            return class;
        }
        match self.variant {
            Variant::ForTest => "Symfony\\Component\\HttpKernel\\Tests\\KernelForTest",
            Variant::ForTestWithLoadClassCache => {
                "Symfony\\Component\\HttpKernel\\Tests\\KernelForTestWithLoadClassCache"
            }
            Variant::CustomProjectDir => {
                "Symfony\\Component\\HttpKernel\\Tests\\CustomProjectDirKernel"
            }
            Variant::WithoutBundles => {
                "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\KernelWithoutBundles"
            }
            Variant::LazyBundle => "Symfony\\Component\\HttpKernel\\Tests\\LazyBundleKernel",
        }
    }

    fn instance_of(&self, class: &str) -> bool {
        self.variant == Variant::CustomProjectDir
            && class.eq_ignore_ascii_case(
                "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface",
            )
    }

    fn boot(&self, kernel: &AppKernel<Self>) -> Result<()> {
        if self.mocks.boot {
            self.calls.boot.fetch_add(1, Ordering::SeqCst);
            return Ok(());
        }
        kernel.parent_kernel_boot()
    }

    fn get_bundles(&self, kernel: &AppKernel<Self>) -> Vec<(String, Arc<dyn BaseBundleInterface>)> {
        if let Some(bundles) = &self.mocks.get_bundles {
            self.calls.get_bundles.fetch_add(1, Ordering::SeqCst);
            return bundles.clone();
        }
        kernel.bundles()
    }

    fn get_bundle(
        &self,
        kernel: &AppKernel<Self>,
        name: &str,
    ) -> Result<Arc<dyn BaseBundleInterface>> {
        if let Some(bundle) = &self.mocks.get_bundle {
            self.calls.get_bundle.fetch_add(1, Ordering::SeqCst);
            return Ok(bundle.clone());
        }
        kernel.bundle(name)
    }

    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(self.project_dir.clone())
    }

    fn initialize_bundles(&self, kernel: &AppKernel<Self>) -> Result<()> {
        if self.mocks.initialize_bundles {
            self.calls.initialize_bundles.fetch_add(1, Ordering::SeqCst);
            return Ok(());
        }
        if self.variant == Variant::LazyBundle {
            let class = ("LazyDiBundle".to_owned(), LAZY_DI_BUNDLE.to_owned());
            kernel.set_bundle_classes(vec![class]);
            kernel.replace_bundles(Vec::new());
            return Ok(());
        }
        kernel.parent_initialize_bundles()
    }

    /// `KernelForTest::initializeContainer()`: a fake container unless
    /// `$fakeContainer` is false.
    fn initialize_container(&self, kernel: &AppKernel<Self>) -> Result<()> {
        if matches!(
            self.variant,
            Variant::ForTest | Variant::ForTestWithLoadClassCache | Variant::LazyBundle
        ) && self.fake_container
        {
            let container: Arc<dyn ContainerInterface> =
                Arc::new(Mutex::new(ContainerBuilder::new()));
            kernel.set_container(Some(container));
            return Ok(());
        }
        kernel.parent_initialize_container()
    }

    fn build(&self, _kernel: &AppKernel<Self>, container: &mut ContainerBuilder) -> Result<()> {
        match self.variant {
            Variant::WithoutBundles => container.set_parameter("test_executed", true),
            Variant::CustomProjectDir => match &self.build_container {
                Some(build) => build(container),
                None => Ok(()),
            },
            _ => Ok(()),
        }
    }

    fn bundle_classes(&self) -> &BundleClasses {
        static CLASSES: OnceLock<BundleClasses> = OnceLock::new();
        CLASSES.get_or_init(|| {
            BundleClasses::new().with(LAZY_DI_BUNDLE, Vec::new(), || {
                Arc::new(AbstractBundle::new(LAZY_DI_BUNDLE, LazyDiBundle))
            })
        })
    }

    fn register_bundles(
        &self,
        _kernel: &AppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BaseBundleInterface>>> {
        Ok(self.registered_bundles.clone())
    }

    /// Every fixture's `registerContainerConfiguration()` is empty.
    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        _container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        Ok(())
    }

    fn get_http_kernel(&self, kernel: &AppKernel<Self>) -> Result<HttpKernelObject> {
        if let Some(http_kernel) = &self.mocks.get_http_kernel {
            self.calls.get_http_kernel.fetch_add(1, Ordering::SeqCst);
            return Ok(http_kernel.clone());
        }
        match (&self.variant, &self.http_kernel) {
            (Variant::CustomProjectDir, Some(http_kernel)) => Ok(http_kernel.clone()),
            _ => kernel.parent_get_http_kernel(),
        }
    }

    /// `CustomProjectDirKernel implements WarmableInterface`.
    fn warm_up(
        &self,
        _kernel: &AppKernel<Self>,
        _cache_dir: &str,
        build_dir: Option<&str>,
    ) -> Option<Result<Vec<String>>> {
        if self.variant != Variant::CustomProjectDir {
            return None;
        }
        *self.warmed_up.lock().unwrap() = Some(build_dir.map(str::to_owned));
        Some(Ok(Vec::new()))
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        self.classes.clone()
    }

    fn extension(&self, _kernel: &AppKernel<Self>) -> Option<Arc<dyn ExtensionInterface>> {
        self.extension.clone()
    }

    fn compiler_pass(&self, _kernel: &AppKernel<Self>) -> Option<Pass> {
        self.compiler_pass.clone()
    }
}

fn empty_globals() -> Arc<Mutex<Globals>> {
    Arc::new(Mutex::new(Globals::default()))
}

fn app(environment: &str, debug: bool, subclass: TestKernel) -> Result<Arc<AppKernel<TestKernel>>> {
    AbstractKernel::with_globals(environment, debug, Kernel::wrap(subclass), empty_globals())
}

/// `KernelWithoutBundles::__unserialize($data)`, for
/// `KernelUnserializeTrampolineTest`.
pub(crate) fn unserialize_kernel_without_bundles(
    data: &PhpArray,
) -> Result<php2rs_compatibility_tools::value::Object> {
    let kernel = AbstractKernel::unserialize(
        data,
        Kernel::wrap(TestKernel::new(Variant::WithoutBundles, &tests_dir())),
    )?;
    Ok(kernel)
}

/// `new KernelForTest($environment, $debug, $fakeContainer, $bundles)`.
fn kernel_for_test(
    environment: &str,
    debug: bool,
    fake_container: bool,
    bundles: Vec<Arc<dyn BaseBundleInterface>>,
) -> Result<Arc<AppKernel<TestKernel>>> {
    let mut subclass = TestKernel::new(Variant::ForTest, &tests_dir());
    subclass.fake_container = fake_container;
    subclass.registered_bundles = bundles;
    app(environment, debug, subclass)
}

/// `getKernel($methods, $bundles, $debug, $kernelClass)`: a
/// `KernelForTest` in `test` with `mocks` mocked.
fn get_kernel(mocks: Mocks, debug: bool, variant: Variant) -> Arc<AppKernel<TestKernel>> {
    let mut subclass = TestKernel::new(variant, &tests_dir());
    subclass.mocks = mocks;
    app("test", debug, subclass).unwrap()
}

/// A `KernelForTest` whose `getBundles()` returns `bundles`.
pub(crate) fn kernel_with_bundles(
    bundles: Vec<(String, Arc<dyn BaseBundleInterface>)>,
) -> Arc<dyn php2rs_rustfony_http_kernel::data_collector::config_data_collector::KernelInfo> {
    let mocks = Mocks {
        get_bundles: Some(bundles),
        ..Mocks::default()
    };
    get_kernel(mocks, true, Variant::ForTest)
}

/// `new CustomProjectDirKernel($buildContainer, $httpKernel, $env)`.
fn custom_project_dir_kernel(
    dir: &VarDir,
    build: Option<BuildFn>,
    http_kernel: Option<HttpKernelObject>,
    environment: &str,
) -> Arc<AppKernel<TestKernel>> {
    let mut subclass = TestKernel::new(
        Variant::CustomProjectDir,
        &format!("{}/Fixtures", dir.path()),
    );
    subclass.build_container = build;
    subclass.http_kernel = http_kernel;
    app(environment, true, subclass).unwrap()
}

fn calls(kernel: &AppKernel<TestKernel>) -> &Calls {
    &kernel.subclass().subclass().calls
}

fn exception(error: &symfony_dependency_injection::exception::Error) -> (String, String) {
    (error.class(), error.message())
}

// ---- tests ----

#[test]
fn testConstructor() {
    let env = "test_env";
    let debug = true;
    let kernel = kernel_for_test(env, debug, true, Vec::new()).unwrap();

    assert_eq!(env, kernel.get_environment());
    assert_eq!(debug, kernel.is_debug());
    assert!(!kernel.is_booted());
    assert!(kernel.get_start_time() <= microtime());
}

fn microtime() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
}

#[test]
fn testEmptyEnv() {
    let error = kernel_for_test("", false, true, Vec::new()).unwrap_err();
    assert_eq!(
        (
            "InvalidArgumentException".to_owned(),
            format!(
                "Invalid environment provided to \"{NS}KernelForTest\": the environment cannot be empty."
            )
        ),
        exception(&error)
    );
}

#[test]
fn testClone() {
    let env = "test_env";
    let debug = true;
    let mut subclass = TestKernel::new(Variant::ForTest, &tests_dir());
    subclass.fake_container = true;
    let kernel = app(env, debug, subclass).unwrap();

    let clone = kernel.try_clone();

    assert_eq!(env, clone.get_environment());
    assert_eq!(debug, clone.is_debug());
    assert!(!clone.is_booted());
    assert!(clone.get_start_time() <= microtime());
}

#[test]
fn testClassNameValidityGetter() {
    // We check the classname that will be generated by using a $env that
    // contains invalid characters.
    let env = "test.env";
    let kernel = kernel_for_test(env, false, false, Vec::new()).unwrap();

    let error = kernel.boot().unwrap_err();
    assert_eq!(
        (
            "InvalidArgumentException".to_owned(),
            "The environment \"test.env\" contains invalid characters, it can only contain characters allowed in PHP class names.".to_owned()
        ),
        exception(&error)
    );
}

#[test]
fn testBootInitializesBundlesAndContainer() {
    let kernel = get_kernel(
        Mocks {
            initialize_bundles: true,
            ..Mocks::default()
        },
        false,
        Variant::ForTest,
    );

    kernel.boot().unwrap();

    assert_eq!(1, calls(&kernel).initialize_bundles.load(Ordering::SeqCst));
}

#[test]
fn testBootSetsTheContainerToTheBundles() {
    let bundle = MockBundle::named("Bundle", "");
    let kernel = kernel_for_test("test", false, true, vec![bundle.clone()]).unwrap();

    kernel.boot().unwrap();

    assert_eq!(1, bundle.set_containers.lock().unwrap().len());
}

/// No bundle is lazy here: the kernel keeps every bundle it makes. Only a
/// kernel that has the class of a bundle alone makes it on demand, which
/// this kernel's `initializeBundles()` does as PHP's dumped container.
#[test]
fn testBundlesWithNothingToDoAtRuntimeAreInstantiatedOnDemand() {
    let kernel = get_kernel(Mocks::default(), false, Variant::LazyBundle);
    kernel.boot().unwrap();

    assert_eq!(0, kernel.loaded_bundles().len());

    let bundle = kernel.get_bundle("LazyDiBundle").unwrap();

    assert!(bundle.instance_of(BUNDLE_INTERFACE));
    let adapter = bundle
        .as_any()
        .and_then(|b| b.downcast_ref::<BundleAdapter>())
        .unwrap();
    assert_eq!(LAZY_DI_BUNDLE, adapter.get_inner_bundle().class());
    let bundles = kernel.get_bundles();
    assert_eq!(1, bundles.len());
    assert_eq!("LazyDiBundle", bundles[0].0);
    assert!(Arc::ptr_eq(&bundle, &bundles[0].1));
}

#[test]
fn testDebugBootSetsShellVerbosity() {
    let globals = empty_globals();
    let kernel = AbstractKernel::with_globals(
        "test",
        true,
        Kernel::wrap(TestKernel::new(Variant::ForTest, &tests_dir())),
        globals.clone(),
    )
    .unwrap();
    kernel.boot().unwrap();

    let globals = globals.lock().unwrap();
    let key = Key::from("SHELL_VERBOSITY");
    assert!(globals.env.get(&key).unwrap().identical(&Value::from(3)));
    assert!(globals.server.get(&key).unwrap().identical(&Value::from(3)));
    assert_eq!(Some(b"3".to_vec()), globals.getenv(b"SHELL_VERBOSITY"));
}

#[test]
fn testBootSetsTheBootedFlagToTrue() {
    // use test kernel to access isBooted()
    let kernel = kernel_for_test("test", false, true, Vec::new()).unwrap();
    kernel.boot().unwrap();

    assert!(kernel.is_booted());
}

#[test]
fn testClassCacheIsNotLoadedByDefault() {
    let kernel = get_kernel(
        Mocks {
            initialize_bundles: true,
            ..Mocks::default()
        },
        false,
        Variant::ForTestWithLoadClassCache,
    );

    kernel.boot().unwrap();

    assert_eq!(0, calls(&kernel).do_load_class_cache.load(Ordering::SeqCst));
}

#[test]
fn testBootKernelSeveralTimesOnlyInitializesBundlesOnce() {
    let kernel = get_kernel(
        Mocks {
            initialize_bundles: true,
            ..Mocks::default()
        },
        false,
        Variant::ForTest,
    );

    kernel.boot().unwrap();
    kernel.boot().unwrap();

    assert_eq!(1, calls(&kernel).initialize_bundles.load(Ordering::SeqCst));
}

#[test]
fn testShutdownCallsShutdownOnAllBundles() {
    let bundle = MockBundle::named("Bundle", "");

    let kernel = kernel_for_test("test", false, true, vec![bundle.clone()]).unwrap();

    kernel.boot().unwrap();
    kernel.shutdown().unwrap();

    assert_eq!(1, bundle.shutdowns.load(Ordering::SeqCst));
}

#[test]
fn testShutdownGivesNullContainerToAllBundles() {
    let bundle = MockBundle::named("Bundle", "");

    let kernel = kernel_for_test("test", false, true, vec![bundle.clone()]).unwrap();

    kernel.boot().unwrap();
    kernel.shutdown().unwrap();

    // a container, then null
    assert_eq!(vec![true, false], *bundle.set_containers.lock().unwrap());
}

#[test]
fn testHandleCallsHandleOnHttpKernel() {
    let request_type = MAIN_REQUEST;
    let catch = true;
    let request = Handle::new(Request::default());

    let http_kernel_mock = Arc::new(MockHttpKernel::default());

    let kernel = get_kernel(
        Mocks {
            get_http_kernel: Some(HttpKernelObject::terminable(
                "Symfony\\Component\\HttpKernel\\HttpKernel",
                http_kernel_mock.clone(),
            )),
            ..Mocks::default()
        },
        false,
        Variant::ForTest,
    );

    kernel
        .handle_request(&request, request_type, catch)
        .unwrap();

    assert_eq!(1, calls(&kernel).get_http_kernel.load(Ordering::SeqCst));
    let handled = http_kernel_mock.handled.lock().unwrap();
    assert_eq!(1, handled.len());
    assert!(handled[0].0.same(&request));
    assert_eq!((request_type, catch), (handled[0].1, handled[0].2));
}

#[test]
fn testHandleBootsTheKernel() {
    let request_type = MAIN_REQUEST;
    let catch = true;
    let request = Handle::new(Request::default());

    let http_kernel_mock = Arc::new(MockHttpKernel::default());

    let kernel = get_kernel(
        Mocks {
            boot: true,
            get_http_kernel: Some(HttpKernelObject::new(
                "Symfony\\Component\\HttpKernel\\HttpKernelInterface",
                http_kernel_mock,
            )),
            ..Mocks::default()
        },
        false,
        Variant::ForTest,
    );

    kernel
        .handle_request(&request, request_type, catch)
        .unwrap();

    assert_eq!(1, calls(&kernel).get_http_kernel.load(Ordering::SeqCst));
    assert_eq!(1, calls(&kernel).boot.load(Ordering::SeqCst));
}

#[test]
fn testSerialize() {
    let env = "test_env";
    let debug = true;
    let kernel = kernel_for_test(env, debug, true, Vec::new()).unwrap();
    let expected = format!(
        "O:48:\"{}\":2:{{s:11:\"environment\";s:8:\"test_env\";s:5:\"debug\";b:1;}}",
        format_args!("{NS}KernelForTest")
    );

    // serialize($kernel): the object's class and what __serialize() gives.
    let data =
        php2rs_compatibility_tools::value::serialize::serialize(&Value::Array(kernel.serialize()));
    let class = PhpObject::class(&*kernel);
    let serialized = format!(
        "O:{}:\"{class}\":{}",
        class.len(),
        data.to_string_lossy().trim_start_matches("a:")
    );
    assert_eq!(expected, serialized);
}

#[test]
fn testLocateResourceThrowsExceptionWhenNameIsNotValid() {
    let error = kernel_for_test("test", false, true, Vec::new())
        .unwrap()
        .locate_resource("Foo")
        .unwrap_err();
    assert_eq!("InvalidArgumentException", error.class());
}

#[test]
fn testLocateResourceThrowsExceptionWhenNameIsUnsafe() {
    let error = kernel_for_test("test", false, true, Vec::new())
        .unwrap()
        .locate_resource("@FooBundle/../bar")
        .unwrap_err();
    assert_eq!("RuntimeException", error.class());
}

#[test]
fn testLocateResourceThrowsExceptionWhenBundleDoesNotExist() {
    let error = kernel_for_test("test", false, true, Vec::new())
        .unwrap()
        .locate_resource("@FooBundle/config/routing.xml")
        .unwrap_err();
    assert_eq!("InvalidArgumentException", error.class());
}

#[test]
fn testLocateResourceThrowsExceptionWhenResourceDoesNotExist() {
    let Some(fixtures) = fixtures_dir() else {
        return;
    };
    let bundle = MockBundle::named("", &format!("{fixtures}/Bundle1Bundle"));
    let kernel = get_kernel(
        Mocks {
            get_bundle: Some(bundle),
            ..Mocks::default()
        },
        false,
        Variant::ForTest,
    );

    let error = kernel
        .locate_resource("@Bundle1Bundle/config/routing.xml")
        .unwrap_err();
    assert_eq!("InvalidArgumentException", error.class());
    assert_eq!(1, calls(&kernel).get_bundle.load(Ordering::SeqCst));
}

#[test]
fn testLocateResourceReturnsTheFirstThatMatches() {
    let Some(fixtures) = fixtures_dir() else {
        return;
    };
    let bundle = MockBundle::named("", &format!("{fixtures}/Bundle1Bundle"));
    let kernel = get_kernel(
        Mocks {
            get_bundle: Some(bundle),
            ..Mocks::default()
        },
        false,
        Variant::ForTest,
    );

    assert_eq!(
        format!("{fixtures}/Bundle1Bundle/foo.txt"),
        kernel.locate_resource("@Bundle1Bundle/foo.txt").unwrap()
    );
    assert_eq!(1, calls(&kernel).get_bundle.load(Ordering::SeqCst));
}

#[test]
fn testLocateResourceOnDirectories() {
    let Some(fixtures) = fixtures_dir() else {
        return;
    };
    let bundle = MockBundle::named("Bundle1Bundle", &format!("{fixtures}/Bundle1Bundle"));
    let kernel = get_kernel(
        Mocks {
            get_bundle: Some(bundle),
            ..Mocks::default()
        },
        false,
        Variant::ForTest,
    );

    assert_eq!(
        format!("{fixtures}/Bundle1Bundle/Resources/"),
        kernel.locate_resource("@Bundle1Bundle/Resources/").unwrap()
    );
    assert_eq!(
        format!("{fixtures}/Bundle1Bundle/Resources"),
        kernel.locate_resource("@Bundle1Bundle/Resources").unwrap()
    );
    assert_eq!(2, calls(&kernel).get_bundle.load(Ordering::SeqCst));
}

#[test]
fn testInitializeBundleThrowsExceptionWhenRegisteringTwoBundlesWithTheSameName() {
    let kernel = kernel_for_test(
        "test",
        false,
        true,
        vec![duplicate_name_bundle("A"), duplicate_name_bundle("B")],
    )
    .unwrap();
    let error = kernel.boot().unwrap_err();

    assert_eq!("LogicException", error.class());
    assert!(
        error
            .message()
            .contains("Trying to register two bundles with the same name \"DuplicateName\""),
        "{}",
        error.message()
    );
}

#[test]
fn testTerminateReturnsSilentlyIfKernelIsNotBooted() {
    let kernel = get_kernel(
        Mocks {
            get_http_kernel: Some(HttpKernelObject::new(
                "Symfony\\Component\\HttpKernel\\HttpKernel",
                Arc::new(MockHttpKernel::default()),
            )),
            ..Mocks::default()
        },
        false,
        Variant::ForTest,
    );

    kernel
        .terminate_request(&create("/"), &response(""))
        .unwrap();

    assert_eq!(0, calls(&kernel).get_http_kernel.load(Ordering::SeqCst));
}

#[test]
fn testTerminateDelegatesTerminationOnlyForTerminableInterface() {
    // does not implement TerminableInterface
    let http_kernel = Arc::new(NonTerminableKernel::default());

    let kernel = get_kernel(
        Mocks {
            get_http_kernel: Some(HttpKernelObject::new(
                "Symfony\\Component\\HttpKernel\\Tests\\TestKernel",
                http_kernel.clone(),
            )),
            ..Mocks::default()
        },
        false,
        Variant::ForTest,
    );

    kernel.boot().unwrap();
    kernel
        .terminate_request(&create("/"), &response(""))
        .unwrap();

    assert_eq!(1, calls(&kernel).get_http_kernel.load(Ordering::SeqCst));
    assert!(
        !http_kernel.terminate_called.load(Ordering::SeqCst),
        "terminate() is never called if the kernel class does not implement TerminableInterface"
    );

    // implements TerminableInterface
    let http_kernel_mock = Arc::new(MockHttpKernel::default());

    let kernel = get_kernel(
        Mocks {
            get_http_kernel: Some(HttpKernelObject::terminable(
                "Symfony\\Component\\HttpKernel\\HttpKernel",
                http_kernel_mock.clone(),
            )),
            ..Mocks::default()
        },
        false,
        Variant::ForTest,
    );

    kernel.boot().unwrap();
    kernel
        .terminate_request(&create("/"), &response(""))
        .unwrap();

    assert_eq!(2, calls(&kernel).get_http_kernel.load(Ordering::SeqCst));
    assert_eq!(1, http_kernel_mock.terminated.load(Ordering::SeqCst));
}

#[test]
fn testKernelWithoutBundles() {
    let dir = VarDir::new("without_bundles");
    let kernel = app(
        "test",
        true,
        TestKernel::new(Variant::WithoutBundles, &dir.path()),
    )
    .unwrap();
    kernel.boot().unwrap();

    assert!(
        kernel
            .get_container()
            .unwrap()
            .get_parameter("test_executed")
            .unwrap()
            .identical(&Value::Bool(true))
    );
}

#[test]
fn testProjectDirExtension() {
    let dir = VarDir::new("project_dir_extension");
    std::fs::create_dir_all(dir.0.join("Fixtures")).unwrap();
    let kernel = custom_project_dir_kernel(&dir, None, None, "custom");
    kernel.boot().unwrap();

    let fixtures = format!("{}/Fixtures", dir.path());
    assert_eq!(fixtures, kernel.get_project_dir());
    let real = symfony_finder::fs::realpath(fixtures.as_bytes()).unwrap();
    assert!(
        kernel
            .get_container()
            .unwrap()
            .get_parameter("kernel.project_dir")
            .unwrap()
            .identical(&Value::from(String::from_utf8(real).unwrap()))
    );
}

#[test]
fn testWarmup() {
    let dir = VarDir::new("warmup");
    let kernel = custom_project_dir_kernel(&dir, None, None, "custom");
    kernel.boot().unwrap();

    let warmed_up = kernel
        .subclass()
        .subclass()
        .warmed_up
        .lock()
        .unwrap()
        .clone();
    assert!(warmed_up.is_some());
    let build_dir = kernel.get_build_dir();
    let real =
        symfony_finder::fs::realpath(build_dir.as_bytes()).map(|p| String::from_utf8(p).unwrap());
    assert_eq!(real, warmed_up.unwrap());
}

/// As in PHP, where the cached container of the first boot skips the
/// warmers of the next one.
#[test]
fn a_kernel_that_boots_again_does_not_warm_up_again() {
    let dir = VarDir::new("warmup-again");
    let project = format!("{}/Fixtures", dir.path());
    let kernel = app(
        "custom",
        false,
        TestKernel::new(Variant::CustomProjectDir, &project),
    )
    .unwrap();
    kernel.boot().unwrap();
    let warmed_up = &kernel.subclass().subclass().warmed_up;
    assert!(warmed_up.lock().unwrap().take().is_some());

    kernel.shutdown().unwrap();
    kernel.boot().unwrap();

    assert_eq!(*warmed_up.lock().unwrap(), None);
}

/// `$container->register('http_cache', $class)->setPublic(true)`, with
/// the class's constructor returning `http_cache`.
fn register_http_cache(container: &mut ContainerBuilder, class: &str) -> Result<()> {
    container
        .register("http_cache", Some(class))?
        .set_public(true);
    Ok(())
}

/// A class registry where `class`'s constructor returns `object`.
fn classes_with(class: &str, object: HttpKernelObject) -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    registry.add_class(
        ClassMetadata::class(class).with_constructor(move |_| Ok(object.clone().into_value())),
    );
    Arc::new(registry)
}

#[test]
fn testHttpCacheHandlesRequestsAfterKernelBoot() {
    let dir = VarDir::new("http_cache_worker");
    let class = "Symfony\\Component\\HttpKernel\\Tests\\RecordingHttpCache";
    let http_cache = Arc::new(RecordingHttpCache::default());
    let mut subclass = TestKernel::new(
        Variant::CustomProjectDir,
        &format!("{}/Fixtures", dir.path()),
    );
    subclass.build_container = Some(Arc::new(move |container| {
        register_http_cache(container, class)
    }));
    subclass.http_kernel = Some(HttpKernelObject::new(
        "Symfony\\Component\\HttpKernel\\Tests\\ThrowingHttpKernel",
        Arc::new(ThrowingHttpKernel),
    ));
    subclass.classes = Some(classes_with(
        class,
        HttpKernelObject::new(class, http_cache.clone()),
    ));
    let kernel = app("http_cache_worker", true, subclass).unwrap();

    kernel.boot().unwrap();

    let first_response = kernel
        .handle_request(&create("/worker-first"), MAIN_REQUEST, true)
        .unwrap();
    let second_response = kernel
        .handle_request(&create("/worker-second"), MAIN_REQUEST, true)
        .unwrap();

    let service = kernel
        .get_container()
        .unwrap()
        .get("http_cache", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let http_cache_object = HttpKernelObject::from_value(&service).unwrap();
    assert_eq!(class, PhpObject::class(&http_cache_object));

    assert_eq!(
        vec![
            ("/worker-first".to_owned(), MAIN_REQUEST),
            ("/worker-second".to_owned(), MAIN_REQUEST),
        ],
        *http_cache.handled_paths.lock().unwrap()
    );
    assert_eq!("cached: /worker-first", content(&first_response));
    assert_eq!("cached: /worker-second", content(&second_response));
}

#[test]
fn testTerminateFallsBackToHttpKernelWhenHttpCacheIsNotTerminable() {
    let dir = VarDir::new("http_cache_not_terminable");
    let class = "Symfony\\Component\\HttpKernel\\Tests\\RecordingHttpCache";
    let http_kernel = Arc::new(RoutingTerminableHttpKernel::default());
    let mut subclass = TestKernel::new(
        Variant::CustomProjectDir,
        &format!("{}/Fixtures", dir.path()),
    );
    subclass.build_container = Some(Arc::new(move |container| {
        register_http_cache(container, class)
    }));
    subclass.http_kernel = Some(HttpKernelObject::terminable(
        "Symfony\\Component\\HttpKernel\\Tests\\RoutingTerminableHttpKernel",
        http_kernel.clone(),
    ));
    subclass.classes = Some(classes_with(
        class,
        HttpKernelObject::new(class, Arc::new(RecordingHttpCache::default())),
    ));
    let kernel = app("http_cache_not_terminable", true, subclass).unwrap();

    kernel.boot().unwrap();

    let request = create("/page");
    let response = kernel.handle_request(&request, MAIN_REQUEST, true).unwrap();
    kernel.terminate_request(&request, &response).unwrap();

    assert_eq!(0, http_kernel.handle_count.load(Ordering::SeqCst));
    let routes = http_kernel.terminated_routes.lock().unwrap();
    assert_eq!(1, routes.len());
    assert!(routes[0].is_null());
}

#[test]
fn testKernelStartTimeIsResetWhileBootingAlreadyBootedKernel() {
    let kernel = kernel_for_test("test", true, true, Vec::new()).unwrap();
    kernel.boot().unwrap();
    let pre_re_boot = kernel.get_start_time();

    // ClockMock's sleep(3600) is a real (short) sleep here.
    std::thread::sleep(std::time::Duration::from_millis(5));
    kernel.reboot(None).unwrap();

    assert!(kernel.get_start_time() > pre_re_boot);
}

#[test]
fn testTrustedParameters() {
    let dir = VarDir::new("trusted_parameters");
    let kernel = custom_project_dir_kernel(
        &dir,
        Some(Arc::new(|container: &mut ContainerBuilder| {
            container.set_parameter("kernel.trusted_hosts", "^a{2,3}.com$, ^b{2,}.com$")?;
            container.set_parameter("kernel.trusted_proxies", "a,b")?;
            container.set_parameter("kernel.trusted_headers", "x-forwarded-for")
        })),
        None,
        "custom",
    );
    kernel.boot().unwrap();

    let hosts: Vec<String> = Request::get_trusted_hosts()
        .iter()
        .map(|h| h.to_string_lossy().into_owned())
        .collect();
    let proxies: Vec<String> = Request::get_trusted_proxies()
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    let header_set = Request::get_trusted_header_set();
    Request::set_trusted_hosts(Vec::<String>::new()).unwrap();
    Request::set_trusted_proxies(Vec::<String>::new(), 0).unwrap();

    assert_eq!(vec!["{^a{2,3}.com$}i", "{^b{2,}.com$}i"], hosts);
    assert_eq!(vec!["a", "b"], proxies);
    assert_eq!(Request::HEADER_X_FORWARDED_FOR, header_set);
}

/// `kernel.bundles_metadata` names each bundle's namespace, and a bundle
/// that is not an `HttpKernel` bundle is wrapped in a `BundleAdapter`
/// whose `kernel.bundles` entry is the inner bundle's class.
#[test]
fn kernel_parameters_name_bundle_namespaces() {
    let dir = VarDir::new("bundle_namespaces");
    let mut subclass = TestKernel::new(
        Variant::CustomProjectDir,
        &format!("{}/Fixtures", dir.path()),
    );
    subclass.registered_bundles = vec![
        MockBundle::named("Mock", ""),
        Arc::new(DiBundle),
        duplicate_name_bundle("A"),
    ];
    let kernel = app("custom", true, subclass).unwrap();
    kernel.boot().unwrap();

    let bundles = kernel.get_bundles();
    assert_eq!(
        "Symfony\\Component\\HttpKernel\\Bundle\\BundleAdapter",
        bundles[1].1.class()
    );
    let container = kernel.get_container().unwrap();
    let parameter = |name: &str| match container.get_parameter(name).unwrap() {
        Value::Array(array) => array,
        other => panic!("{other:?}"),
    };
    let classes = parameter("kernel.bundles");
    assert!(
        classes
            .get(&Key::from("DiBundle"))
            .unwrap()
            .identical(&Value::from("Acme\\Di\\DiBundle"))
    );
    let metadata = parameter("kernel.bundles_metadata");
    let namespace = |name: &str| match metadata.get(&Key::from(name)).unwrap() {
        Value::Array(entry) => string(entry.get(&Key::from("namespace")).unwrap()),
        other => panic!("{other:?}"),
    };
    assert_eq!("Acme\\Di", namespace("DiBundle"));
    assert_eq!(NS.trim_end_matches('\\'), namespace("DuplicateName"));
    assert!(
        container
            .get_parameter("kernel.charset")
            .unwrap()
            .identical(&Value::from("UTF-8"))
    );
}

fn string(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// A `DependencyInjection` bundle (not an `HttpKernel` one).
struct DiBundle;

impl BaseBundleInterface for DiBundle {
    fn class(&self) -> &str {
        "Acme\\Di\\DiBundle"
    }

    fn boot(&self) -> Result<()> {
        Ok(())
    }

    fn shutdown(&self) -> Result<()> {
        Ok(())
    }

    fn build(&self, _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn get_container_extension(&self) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(None)
    }

    fn get_name(&self) -> String {
        "DiBundle".to_owned()
    }

    fn get_path(&self) -> String {
        String::new()
    }

    fn set_container(&self, _container: Option<Arc<dyn ContainerInterface>>) {}
}

#[test]
fn http_kernel_service_must_be_an_http_kernel() {
    let dir = VarDir::new("http_kernel_type");
    let kernel = custom_project_dir_kernel(
        &dir,
        Some(Arc::new(|container: &mut ContainerBuilder| {
            container
                .register("http_kernel", Some("stdClass"))?
                .set_public(true);
            Ok(())
        })),
        None,
        "custom",
    );
    let error = kernel
        .handle_request(&create("/"), MAIN_REQUEST, true)
        .unwrap_err();
    assert_eq!(
        "Symfony\\Component\\HttpKernel\\Kernel::getHttpKernel(): Return value must be of type Symfony\\Component\\HttpKernel\\HttpKernelInterface, stdClass returned",
        exception(
            error
                .downcast_ref::<symfony_dependency_injection::exception::Error>()
                .unwrap()
        )
        .1
    );
}

/// `new class('test', true) extends Kernel { ... }`: no bundles, an empty
/// `registerContainerConfiguration()`. PHP names it `<parent>@anonymous`,
/// a NUL byte, its file and line.
struct AnonymousKernel {
    class: String,
    classes: Arc<ClassRegistry>,
}

impl AnonymousKernel {
    fn new() -> Self {
        let class = format!(
            "Symfony\\Component\\HttpKernel\\Kernel@anonymous\0{}/KernelTest.php:717$0",
            tests_dir()
        );
        let mut classes = ClassRegistry::new();
        classes.add_class(
            ClassMetadata::class(&class).with_parent("Symfony\\Component\\HttpKernel\\Kernel"),
        );
        Self {
            class,
            classes: Arc::new(classes),
        }
    }
}

impl KernelSubclass for AnonymousKernel {
    fn class(&self) -> &str {
        &self.class
    }

    fn register_bundles(
        &self,
        _kernel: &AppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BaseBundleInterface>>> {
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

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

#[test]
fn testAnonymousKernelGeneratesValidContainerClass() {
    let kernel = AbstractKernel::with_globals(
        "test",
        true,
        Kernel::wrap(AnonymousKernel::new()),
        empty_globals(),
    )
    .unwrap();

    // /^[a-zA-Z_\x80-\xff][a-zA-Z0-9_\x80-\xff]*TestDebugContainer$/
    let class = kernel.get_container_class().unwrap();
    let name = class.strip_suffix("TestDebugContainer").unwrap();
    assert!(
        name.bytes().enumerate().all(|(i, b)| b == b'_'
            || b >= 0x80
            || b.is_ascii_alphabetic()
            || (i > 0 && b.is_ascii_digit()))
            && !name.is_empty(),
        "{class}"
    );
}

// ---- kernels as extension or compiler pass ----

/// The anonymous kernel of testKernelExtension, as an extension.
struct KernelExtension;

impl ExtensionInterface for KernelExtension {
    fn class(&self) -> &str {
        "Symfony\\Component\\HttpKernel\\Tests\\CustomProjectDirKernel@anonymous"
    }

    fn load(&self, _configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        container.set_parameter("test.extension-registered", true)
    }

    fn get_alias(&self) -> String {
        "test-extension".to_owned()
    }
}

#[test]
fn testKernelExtension() {
    let dir = VarDir::new("kernel_extension");
    let mut subclass = TestKernel::new(
        Variant::CustomProjectDir,
        &format!("{}/Fixtures", dir.path()),
    );
    // PHP's name of the anonymous class.
    let class = format!(
        "Symfony\\Component\\HttpKernel\\Tests\\CustomProjectDirKernel@anonymous\0{}/KernelTest.php:506$0",
        tests_dir()
    );
    let mut classes = ClassRegistry::new();
    classes.add_class(
        ClassMetadata::class(&class)
            .with_parent("Symfony\\Component\\HttpKernel\\Tests\\CustomProjectDirKernel")
            .with_interfaces(&[
                "Symfony\\Component\\DependencyInjection\\Extension\\ExtensionInterface",
            ]),
    );
    subclass.classes = Some(Arc::new(classes));
    subclass.class = Some(class);
    subclass.extension = Some(Arc::new(KernelExtension));
    let kernel = app("custom", true, subclass).unwrap();
    kernel.boot().unwrap();

    assert!(
        kernel
            .get_container()
            .unwrap()
            .get_parameter("test.extension-registered")
            .unwrap()
            .identical(&Value::Bool(true))
    );
}

const PASS_KERNEL: &str = "Symfony\\Component\\HttpKernel\\Tests\\PassKernel";

/// `PassKernel`, as a compiler pass.
struct PassKernelPass;

impl CompilerPassInterface for PassKernelPass {
    fn class(&self) -> &str {
        PASS_KERNEL
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        container.set_parameter("test.processed", true)
    }
}

#[test]
fn testKernelPass() {
    let dir = VarDir::new("kernel_pass");
    let mut subclass = TestKernel::new(
        Variant::CustomProjectDir,
        &format!("{}/Fixtures", dir.path()),
    );
    subclass.class = Some(PASS_KERNEL.to_owned());
    subclass.compiler_pass = Some(Pass::new(PassKernelPass));
    let kernel = app("pass", true, subclass).unwrap();
    kernel.boot().unwrap();

    assert!(
        kernel
            .get_container()
            .unwrap()
            .get_parameter("test.processed")
            .unwrap()
            .identical(&Value::Bool(true))
    );
}

// ---- services the containers create ----

const HTTP_CACHE: &str = "Symfony\\Component\\HttpKernel\\HttpCache\\HttpCache";
const STORE: &str = "Symfony\\Component\\HttpKernel\\HttpCache\\Store";
const RESETTABLE_SERVICE: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\ResettableService";
const FRAGMENT_RENDERING_HTTP_CACHE: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\FragmentRenderingHttpCache";

/// The kernel a constructor argument (`new Reference('kernel')`) holds.
fn kernel_argument(arguments: &PhpArray) -> Result<Arc<AppKernel<TestKernel>>> {
    match arguments.get(&Key::Int(0)) {
        Some(Value::Object(object)) => match object.downcast_ref::<AppKernel<TestKernel>>() {
            Some(kernel) => kernel.arc(),
            None => panic!("not a test kernel: {}", object.class()),
        },
        other => panic!("not a kernel: {other:?}"),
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

/// `new HttpCache(new Reference('kernel'), new Definition(Store::class,
/// [$root]))`.
fn http_cache_classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class(STORE).with_constructor(|arguments| {
        let root = arguments
            .get(&Key::Int(0))
            .and_then(Value::to_php_string)
            .unwrap_or_default();
        let store = Store::new(root, None).unwrap();
        Ok(Value::Object(Arc::new(StoreObject(Arc::new(store)))))
    }));
    registry.add_class(
        ClassMetadata::class(HTTP_CACHE).with_constructor(|arguments| {
            let kernel: Arc<dyn HttpKernelInterface> = kernel_argument(arguments)?;
            let store: Arc<dyn StoreInterface> = match arguments.get(&Key::Int(1)) {
                Some(Value::Object(object)) => {
                    object.downcast_ref::<StoreObject>().unwrap().0.clone()
                }
                other => panic!("not a store: {other:?}"),
            };
            let http_cache = HttpCache::new(kernel, store, None, Options::default());
            Ok(HttpKernelObject::terminable(HTTP_CACHE, http_cache).into_value())
        }),
    );
    Arc::new(registry)
}

#[test]
fn testTerminateGoesThroughHttpCache() {
    let dir = VarDir::new("http_cache_terminate");
    let http_kernel = Arc::new(RoutingTerminableHttpKernel::default());
    let store_root = format!("{}/Fixtures/var/http_cache", dir.path());
    let mut subclass = TestKernel::new(
        Variant::CustomProjectDir,
        &format!("{}/Fixtures", dir.path()),
    );
    subclass.build_container = Some(Arc::new(move |container: &mut ContainerBuilder| {
        container
            .register(
                "kernel",
                Some("Symfony\\Component\\HttpKernel\\Tests\\CustomProjectDirKernel"),
            )?
            .set_synthetic(true)
            .set_public(true);
        container
            .register("http_cache", Some(HTTP_CACHE))?
            .set_public(true)
            .set_arguments(PhpArray::list([
                Value::from(Reference::new("kernel")),
                Definition::new(
                    Some(STORE),
                    PhpArray::list([Value::from(store_root.as_str())]),
                )
                .to_value(),
            ]));
        Ok(())
    }));
    subclass.http_kernel = Some(HttpKernelObject::terminable(
        "Symfony\\Component\\HttpKernel\\Tests\\RoutingTerminableHttpKernel",
        http_kernel.clone(),
    ));
    subclass.classes = Some(http_cache_classes());
    let kernel = app("http_cache_terminate", true, subclass).unwrap();

    let request = create("/page");
    let response = kernel.handle_request(&request, MAIN_REQUEST, true).unwrap();
    kernel.terminate_request(&request, &response).unwrap();

    assert_eq!(1, http_kernel.handle_count.load(Ordering::SeqCst));
    assert_eq!(
        vec![Value::from("page")],
        *http_kernel.terminated_routes.lock().unwrap()
    );

    let request = create("/page");
    let response = kernel.handle_request(&request, MAIN_REQUEST, true).unwrap();
    kernel.terminate_request(&request, &response).unwrap();

    assert_eq!(1, http_kernel.handle_count.load(Ordering::SeqCst));
    assert_eq!(
        vec![Value::from("page")],
        *http_kernel.terminated_routes.lock().unwrap()
    );
}

/// `ResettableService`: `reset()` increments `ResettableService::$counter`.
#[derive(Debug)]
struct ResettableService(Arc<AtomicUsize>);

impl PhpObject for ResettableService {
    fn class(&self) -> &str {
        RESETTABLE_SERVICE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["reset".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<std::result::Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        name.eq_ignore_ascii_case("reset").then(|| {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(Value::Null)
        })
    }
}

/// A registry with `ServicesResetter` and `ResettableService`, whose
/// instances share `counter`.
fn resetting_classes(counter: &Arc<AtomicUsize>) -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    services_resetter::register_classes(&mut registry);
    let counter = counter.clone();
    registry.add_class(
        ClassMetadata::class(RESETTABLE_SERVICE).with_constructor(move |_| {
            Ok(Value::Object(Arc::new(ResettableService(counter.clone()))))
        }),
    );
    registry
}

/// `addCompilerPass(new ResettableServicePass())`, the tagged `one`
/// service and `services_resetter`.
fn register_resettable_services(container: &mut ContainerBuilder) -> Result<()> {
    container.add_compiler_pass(
        Pass::new(ResettableServicePass),
        PassType::BeforeOptimization,
        0,
    )?;
    container
        .register("one", Some(RESETTABLE_SERVICE))?
        .set_public(true)
        .add_tag(
            "kernel.reset",
            php2rs_compatibility_tools::value::php_array!["method" => "reset"],
        );
    container
        .register("services_resetter", Some(SERVICES_RESETTER_CLASS))?
        .set_public(true);
    Ok(())
}

#[test]
fn testServicesResetter() {
    let dir = VarDir::new("resetting");
    let http_kernel_mock = Arc::new(MockHttpKernel::default());
    let counter = Arc::new(AtomicUsize::new(0));
    let mut subclass = TestKernel::new(
        Variant::CustomProjectDir,
        &format!("{}/Fixtures", dir.path()),
    );
    subclass.build_container = Some(Arc::new(register_resettable_services));
    subclass.http_kernel = Some(HttpKernelObject::new(
        "Symfony\\Component\\HttpKernel\\HttpKernelInterface",
        http_kernel_mock.clone(),
    ));
    subclass.classes = Some(Arc::new(resetting_classes(&counter)));
    let kernel = app("resetting", true, subclass).unwrap();

    let request = Handle::new(Request::default());

    kernel.handle_request(&request, MAIN_REQUEST, true).unwrap();
    kernel
        .get_container()
        .unwrap()
        .get("one", InvalidBehavior::Exception)
        .unwrap();

    assert_eq!(
        (0, false),
        (
            counter.load(Ordering::SeqCst),
            kernel
                .get_container()
                .unwrap()
                .initialized("services_resetter")
        )
    );

    kernel.handle_request(&request, MAIN_REQUEST, true).unwrap();

    assert_eq!(
        (1, 2),
        (
            counter.load(Ordering::SeqCst),
            http_kernel_mock.handled.lock().unwrap().len()
        )
    );
}

/// `FragmentHandlingKernel`.
struct FragmentHandlingKernel {
    handled_paths: Mutex<Vec<(String, i64)>>,
    reset_counters: Mutex<Vec<usize>>,
    counter: Arc<AtomicUsize>,
}

impl HttpKernelInterface for FragmentHandlingKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        request_type: i64,
        _catch: bool,
    ) -> std::result::Result<ResponseHandle, Throwable> {
        let path = path_info(request);
        self.handled_paths
            .lock()
            .unwrap()
            .push((path.clone(), request_type));
        self.reset_counters
            .lock()
            .unwrap()
            .push(self.counter.load(Ordering::SeqCst));
        Ok(response(&path))
    }
}

/// `FragmentRenderingHttpCache`, with `$trackedServiceId = 'one'`.
struct FragmentRenderingHttpCache {
    kernel: Arc<AppKernel<TestKernel>>,
    tracked_service_id: String,
}

impl HttpKernelInterface for FragmentRenderingHttpCache {
    fn handle(
        &self,
        _request: &RequestHandle,
        _request_type: i64,
        catch: bool,
    ) -> std::result::Result<ResponseHandle, Throwable> {
        let thrown = |e: symfony_dependency_injection::exception::Error| {
            PhpException::new(PhpClass::LogicException, e.message()).throwable()
        };
        self.kernel.boot().map_err(thrown)?;
        self.kernel
            .get_container()
            .map_err(thrown)?
            .get(&self.tracked_service_id, InvalidBehavior::Exception)
            .map_err(thrown)?;

        let mut contents = String::new();
        for path in ["/first-fragment", "/second-fragment"] {
            let response = self
                .kernel
                .handle_request(&create(path), MAIN_REQUEST, catch)?;
            contents.push_str(&content(&response));
        }
        Ok(response(&contents))
    }
}

#[test]
fn testServicesAreNotResetBetweenHttpCacheFragments() {
    let dir = VarDir::new("http_cache_fragments");
    let counter = Arc::new(AtomicUsize::new(0));
    let fragment_kernel = Arc::new(FragmentHandlingKernel {
        handled_paths: Mutex::new(Vec::new()),
        reset_counters: Mutex::new(Vec::new()),
        counter: counter.clone(),
    });
    let mut subclass = TestKernel::new(
        Variant::CustomProjectDir,
        &format!("{}/Fixtures", dir.path()),
    );
    subclass.build_container = Some(Arc::new(|container: &mut ContainerBuilder| {
        register_resettable_services(container)?;
        container
            .register(
                "kernel",
                Some("Symfony\\Component\\HttpKernel\\Tests\\CustomProjectDirKernel"),
            )?
            .set_synthetic(true)
            .set_public(true);
        container
            .register("http_cache", Some(FRAGMENT_RENDERING_HTTP_CACHE))?
            .set_public(true)
            .add_argument(Reference::new("kernel"));
        Ok(())
    }));
    subclass.http_kernel = Some(HttpKernelObject::new(
        "Symfony\\Component\\HttpKernel\\Tests\\FragmentHandlingKernel",
        fragment_kernel.clone(),
    ));
    let mut classes = resetting_classes(&counter);
    classes.add_class(
        ClassMetadata::class(FRAGMENT_RENDERING_HTTP_CACHE).with_constructor(|arguments| {
            let http_cache = FragmentRenderingHttpCache {
                kernel: kernel_argument(arguments)?,
                tracked_service_id: "one".to_owned(),
            };
            Ok(
                HttpKernelObject::new(FRAGMENT_RENDERING_HTTP_CACHE, Arc::new(http_cache))
                    .into_value(),
            )
        }),
    );
    subclass.classes = Some(Arc::new(classes));
    let kernel = app("http_cache_fragments", true, subclass).unwrap();

    kernel
        .handle_request(&Handle::new(Request::default()), MAIN_REQUEST, true)
        .unwrap();

    assert_eq!(
        (
            vec![
                ("/first-fragment".to_owned(), MAIN_REQUEST),
                ("/second-fragment".to_owned(), MAIN_REQUEST),
            ],
            vec![0, 0],
            0,
        ),
        (
            fragment_kernel.handled_paths.lock().unwrap().clone(),
            fragment_kernel.reset_counters.lock().unwrap().clone(),
            counter.load(Ordering::SeqCst),
        )
    );

    kernel.boot().unwrap();

    assert_eq!(1, counter.load(Ordering::SeqCst));
}

/// Globals whose `$_SERVER['SOURCE_DATE_EPOCH']` is `$sourceDateEpoch`.
fn source_date_epoch_globals(source_date_epoch: i64) -> Arc<Mutex<Globals>> {
    let globals = empty_globals();
    globals.lock().unwrap().server.insert(
        Key::from("SOURCE_DATE_EPOCH"),
        Value::from(source_date_epoch),
    );
    globals
}

fn build_time(kernel: &AppKernel<TestKernel>) -> Value {
    kernel
        .get_container()
        .unwrap()
        .get_parameter("container.build_time")
        .unwrap()
}

#[test]
fn testSourceDateEpoch() {
    let source_date_epoch = 1_609_459_200; // 2021-01-01 00:00:00 UTC

    // The anonymous kernel: no bundles, an empty configuration.
    let dir = VarDir::new("source_date_epoch");
    let kernel = AbstractKernel::with_globals(
        "test",
        true,
        Kernel::wrap(TestKernel::new(
            Variant::WithoutBundles,
            &format!("{}/Fixtures", dir.path()),
        )),
        source_date_epoch_globals(source_date_epoch),
    )
    .unwrap();

    kernel.boot().unwrap();

    assert!(build_time(&kernel).identical(&Value::from(source_date_epoch)));
}

#[test]
fn testSourceDateEpochWithKernelContainerBuildTime() {
    let source_date_epoch = 1_609_459_200; // 2021-01-01 00:00:00 UTC
    let kernel_build_time: i64 = 1_609_545_600; // 2021-01-02 00:00:00 UTC

    let dir = VarDir::new("source_date_epoch_build_time");
    let mut subclass = TestKernel::new(
        Variant::CustomProjectDir,
        &format!("{}/Fixtures", dir.path()),
    );
    subclass.build_container = Some(Arc::new(move |container: &mut ContainerBuilder| {
        container.set_parameter("kernel.container_build_time", kernel_build_time)
    }));
    let kernel = AbstractKernel::with_globals(
        "test",
        true,
        Kernel::wrap(subclass),
        source_date_epoch_globals(source_date_epoch),
    )
    .unwrap();

    kernel.boot().unwrap();

    // kernel.container_build_time should take precedence over SOURCE_DATE_EPOCH
    assert!(build_time(&kernel).identical(&Value::from(kernel_build_time)));
}

type Handling = Box<dyn Fn(&mut Request) + Send + Sync>;

/// `createStub(HttpKernelInterface::class)` whose `handle()` runs a
/// callback and returns `new Response()`.
struct StubHttpKernel(Handling);

impl HttpKernelInterface for StubHttpKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        _request_type: i64,
        _catch: bool,
    ) -> std::result::Result<ResponseHandle, Throwable> {
        request.with_mut(|r| (self.0)(r));
        Ok(response(""))
    }
}

/// A `CustomProjectDirKernel` that trusts `$proxies` for `$headers`.
fn trusting_kernel(
    dir: &VarDir,
    proxies: &'static str,
    headers: &'static str,
    handle: Handling,
) -> Arc<AppKernel<TestKernel>> {
    custom_project_dir_kernel(
        dir,
        Some(Arc::new(move |container: &mut ContainerBuilder| {
            container.set_parameter("kernel.trusted_proxies", proxies)?;
            container.set_parameter("kernel.trusted_headers", headers)
        })),
        Some(HttpKernelObject::new(
            "Symfony\\Component\\HttpKernel\\HttpKernelInterface",
            Arc::new(StubHttpKernel(handle)),
        )),
        "custom",
    )
}

/// `$_SERVER['REMOTE_ADDR']` and the trusted proxies of a test; the end of
/// the test removes them.
struct RemoteAddr;

impl RemoteAddr {
    fn new(remote_addr: Option<&str>) -> Self {
        Self::set(remote_addr);
        Self
    }

    fn set(remote_addr: Option<&str>) {
        symfony_http_foundation::php::with_globals(|g| {
            let key = Key::from("REMOTE_ADDR");
            g.server.remove(&key);
            if let Some(remote_addr) = remote_addr {
                g.server.insert(key, Value::string(remote_addr));
            }
        });
    }
}

impl Drop for RemoteAddr {
    fn drop(&mut self) {
        Self::set(None);
        let _ = Request::set_trusted_proxies(Vec::<String>::new(), 0);
    }
}

/// `Request::create('/', 'GET', [], [], [], $server)`.
fn server_request(server: &[(&str, &str)]) -> RequestHandle {
    crate::http_cache::create_with("/", "GET", server, None)
}

fn trusted_proxies() -> Vec<String> {
    Request::get_trusted_proxies()
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

#[rstest]
#[case::booted_by_the_first_request(false, Some("10.0.0.1"))]
#[case::booted_ahead_of_the_first_request(true, None)]
fn testRemoteAddrTrustedProxyIsResolvedForEachMainRequest(
    #[case] boot_ahead: bool,
    #[case] remote_addr: Option<&str>,
) {
    let dir = VarDir::new(&format!("remote_addr_{boot_ahead}"));
    let is_secure = Arc::new(Mutex::new(Vec::new()));
    let kernel = trusting_kernel(
        &dir,
        "192.0.2.1,REMOTE_ADDR",
        "x-forwarded-for,x-forwarded-proto",
        Box::new({
            let is_secure = is_secure.clone();
            move |request| is_secure.lock().unwrap().push(request.is_secure().unwrap())
        }),
    );
    let _server = RemoteAddr::new(remote_addr);

    if boot_ahead {
        kernel.boot().unwrap();
    }
    for remote_addr in ["10.0.0.1", "10.0.0.2"] {
        let request = server_request(&[
            ("REMOTE_ADDR", remote_addr),
            ("HTTP_X_FORWARDED_PROTO", "https"),
        ]);
        kernel.handle_request(&request, MAIN_REQUEST, true).unwrap();
    }

    assert_eq!([true, true], **is_secure.lock().unwrap());
    assert_eq!(["192.0.2.1", "10.0.0.2"], *trusted_proxies());
    assert_eq!(
        Request::HEADER_X_FORWARDED_FOR | Request::HEADER_X_FORWARDED_PROTO,
        Request::get_trusted_header_set()
    );
}

#[test]
fn testRemoteAddrTrustedProxyIsKeptForRequestsForwardedByHttpCache() {
    let dir = VarDir::new("remote_addr_http_cache");
    let client_ip = Arc::new(Mutex::new(None));
    let kernel = trusting_kernel(
        &dir,
        "REMOTE_ADDR",
        "x-forwarded-for",
        Box::new({
            let client_ip = client_ip.clone();
            move |request| *client_ip.lock().unwrap() = request.get_client_ip().unwrap()
        }),
    );
    let store = Store::new(format!("{}/http_cache", dir.path()), None).unwrap();
    let http_cache = HttpCache::new(kernel, Arc::new(store), None, Options::default());
    let _server = RemoteAddr::new(Some("10.0.0.1"));
    Request::set_trusted_proxies(["REMOTE_ADDR"], Request::HEADER_X_FORWARDED_FOR).unwrap();

    let request = server_request(&[
        ("REMOTE_ADDR", "10.0.0.1"),
        ("HTTP_X_FORWARDED_FOR", "203.0.113.7"),
    ]);
    http_cache
        .handle_request(&request, MAIN_REQUEST, true)
        .unwrap();

    assert_eq!(
        Some(PhpString::from("203.0.113.7")),
        client_ip.lock().unwrap().take()
    );
    assert_eq!(["10.0.0.1"], *trusted_proxies());
}

#[test]
fn testTrustedProxiesChangedAfterTheKernelSetThemAreKept() {
    let dir = VarDir::new("remote_addr_changed");
    let kernel = trusting_kernel(&dir, "REMOTE_ADDR", "x-forwarded-for", Box::new(|_| {}));
    let _server = RemoteAddr::new(None);

    kernel.boot().unwrap();
    let mut proxies = trusted_proxies();
    proxies.push("192.0.2.2".to_owned());
    Request::set_trusted_proxies(proxies, Request::get_trusted_header_set()).unwrap();

    let handle = |remote_addr: &str| {
        let request = server_request(&[("REMOTE_ADDR", remote_addr)]);
        kernel.handle_request(&request, MAIN_REQUEST, true).unwrap();
        trusted_proxies()
    };
    assert_eq!(["10.0.0.1", "192.0.2.2"], *handle("10.0.0.1"));

    Request::set_trusted_proxies(["192.0.2.3"], Request::get_trusted_header_set()).unwrap();
    assert_eq!(["192.0.2.3"], *handle("10.0.0.2"));
}

/// A server that keeps its kernel: each request is a PHP request of its
/// own, in which PHP would still have the settings of the boot.
#[test]
fn the_settings_of_the_boot_stay_in_each_php_request() {
    let dir = VarDir::new("request_settings");
    let kernel = trusting_kernel(
        &dir,
        "192.0.2.1,REMOTE_ADDR",
        "x-forwarded-for",
        Box::new(|_| {}),
    );
    let _server = RemoteAddr::new(None);
    kernel.boot().unwrap();

    for remote_addr in ["10.0.0.1", "10.0.0.2"] {
        Request::reset_statics();
        let request = server_request(&[("REMOTE_ADDR", remote_addr)]);
        kernel.handle_request(&request, MAIN_REQUEST, true).unwrap();
        assert_eq!(["192.0.2.1", remote_addr], *trusted_proxies());
    }
}
