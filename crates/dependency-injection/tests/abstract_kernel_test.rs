//! Tests/AbstractKernelTest.php. Names and assertions are PHPUnit's.
//!
//! The fixture kernels are [`AbstractKernel`]s over one Rust subclass,
//! [`TestKernel`], whose variant is the PHP subclass; the fixture bundles
//! are [`AbstractBundle`]s, and the mocked `BundleInterface`s a
//! [`MockBundle`] that counts its calls. Each test has its own project
//! directory (upstream's tests share one and remove it after each test).
//! `config/bundles.php` is the kernel's Rust port of what the test
//! writes. The globals start empty.
//!
//! Pending: the kernel keeps its compiled container in memory, and
//! writes no container or bundle-list cache (see `kernel_trait.rs`), so
//! testContainerIsCachedOnDisk, testBundleCacheIsNotUsedInDebugWhenNotFresh,
//! testBundleCacheIsUsedInDebugWhenFresh,
//! testBundleCacheIsNotUsedInDebugWhenTheContainerIsStale,
//! testBootThrowsAgainWhenRebuildingStaleContainerFails,
//! testBundleCacheIsUsedInNoDebug and
//! testBundleCacheStaysPopulatedWhenContainerIsRebuilt are not ported,
//! nor are testBundlesCacheDumpedByAnOlderVersionIsIgnored,
//! testBundlesWithNothingToDoAtRuntimeAreInstantiatedOnDemand,
//! testBundlesWithSomethingToDoAtRuntimeAreInstantiatedOnBoot and
//! testCachedBundlesFileOnlyInstantiatesWhatIsNeededAtRuntime, about the
//! bundle classes that the cache lets PHP not create;
//! testShutdownDoesNotCollectCycles is about PHP's cycle collector.
//!
//! Upstream: symfony/dependency-injection Tests/AbstractKernelTest.php
#![allow(non_snake_case, clippy::unwrap_used)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value, php_array};
use php2rs_rustfony_dependency_injection::class_metadata::ClassMetadata;
use php2rs_rustfony_dependency_injection::compiler::{CompilerPassInterface, Pass};
use php2rs_rustfony_dependency_injection::container_builder::ContainerBuilder;
use php2rs_rustfony_dependency_injection::container_interface::ContainerInterface;
use php2rs_rustfony_dependency_injection::exception::Result;
use php2rs_rustfony_dependency_injection::extension::{
    ConfigurableExtensionInterface, ExtensionInterface,
};
use php2rs_rustfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, AbstractKernel, BundleClasses, BundleInterface,
    KernelSubclass, RequiredBundle,
};
use php2rs_rustfony_dependency_injection::loader::configurator::ContainerConfigurator;
use php2rs_rustfony_dependency_injection::loader::{
    PhpFile, PhpFileLoader, Returned, SharedContainer,
};
use php2rs_rustfony_dependency_injection::{InvalidBehavior, Reference, ServiceObject};
use rstest::rstest;
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dotenv::Globals;

const NS: &str = "Symfony\\Component\\DependencyInjection\\Tests\\";

/// A project directory of the test's own, removed when dropped.
struct VarDir(PathBuf);

impl VarDir {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sf_abstract_kernel_test_{test}_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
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

// ---- bundles ----

/// The fixture `AbstractBundle` subclasses, by class.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fixture {
    TestAbstract,
    Extension,
    ImplicitExtension,
    Child,
    MetaParent,
    Leaf,
    MiddleMeta,
    TopMeta,
    SecondMetaParent,
    IgnoreOnInvalid,
    SelfReferencingMeta,
    CircularMetaA,
    CircularMetaB,
    CompilerPass,
    Lazy,
}

const FIXTURES: [Fixture; 15] = [
    Fixture::TestAbstract,
    Fixture::Extension,
    Fixture::ImplicitExtension,
    Fixture::Child,
    Fixture::MetaParent,
    Fixture::Leaf,
    Fixture::MiddleMeta,
    Fixture::TopMeta,
    Fixture::SecondMetaParent,
    Fixture::IgnoreOnInvalid,
    Fixture::SelfReferencingMeta,
    Fixture::CircularMetaA,
    Fixture::CircularMetaB,
    Fixture::CompilerPass,
    Fixture::Lazy,
];

impl Fixture {
    fn short(self) -> &'static str {
        match self {
            Self::TestAbstract => "TestAbstractBundle",
            Self::Extension => "ExtensionBundle",
            Self::ImplicitExtension => "ImplicitExtensionBundle",
            Self::Child => "ChildBundle",
            Self::MetaParent => "MetaParentBundle",
            Self::Leaf => "LeafBundle",
            Self::MiddleMeta => "MiddleMetaBundle",
            Self::TopMeta => "TopMetaBundle",
            Self::SecondMetaParent => "SecondMetaParentBundle",
            Self::IgnoreOnInvalid => "IgnoreOnInvalidBundle",
            Self::SelfReferencingMeta => "SelfReferencingMetaBundle",
            Self::CircularMetaA => "CircularMetaBundleA",
            Self::CircularMetaB => "CircularMetaBundleB",
            Self::CompilerPass => "CompilerPassBundle",
            Self::Lazy => "LazyBundle",
        }
    }

    fn class(self) -> String {
        format!("{NS}{}", self.short())
    }

    /// The `#[RequiredBundle]` attributes.
    fn required(self) -> Vec<RequiredBundle> {
        let required = |f: Self| vec![RequiredBundle::new(f.class(), false)];
        match self {
            Self::MetaParent | Self::SecondMetaParent => required(Self::Child),
            Self::MiddleMeta => required(Self::Leaf),
            Self::TopMeta => required(Self::MiddleMeta),
            Self::IgnoreOnInvalid => vec![RequiredBundle::new(
                "NonExistent\\Bundle\\ThatDoesNotExist",
                true,
            )],
            Self::SelfReferencingMeta => required(Self::SelfReferencingMeta),
            Self::CircularMetaA => required(Self::CircularMetaB),
            Self::CircularMetaB => required(Self::CircularMetaA),
            _ => Vec::new(),
        }
    }

    fn bundle(self) -> Arc<dyn BundleInterface> {
        Arc::new(AbstractBundle::new(self.class(), self))
    }
}

impl ConfigurableInterface for Fixture {
    fn configure(
        &self,
        _definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        concat!(env!("CARGO_MANIFEST_DIR"), "/Tests/AbstractKernelTest.php")
            .as_bytes()
            .to_vec()
    }
}

impl ConfigurableExtensionInterface for Fixture {
    fn prepend_extension(&self, _: &ContainerConfigurator, _: &SharedContainer) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        _config: &PhpArray,
        _container: &ContainerConfigurator,
        builder: &SharedContainer,
    ) -> Result<()> {
        let parameter = match self {
            Self::Extension => "extension_bundle.loaded",
            Self::ImplicitExtension => "implicit_extension.loaded",
            _ => return Ok(()),
        };
        builder.lock().unwrap().set_parameter(parameter, true)
    }
}

impl AbstractBundleSubclass for Fixture {
    /// `CompilerPassBundle implements CompilerPassInterface`.
    fn compiler_pass(&self) -> Option<Pass> {
        (*self == Self::CompilerPass).then(|| Pass::new(CompilerPassBundle))
    }
}

/// `CompilerPassBundle::process()`.
struct CompilerPassBundle;

impl CompilerPassInterface for CompilerPassBundle {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Tests\\CompilerPassBundle"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        container.set_parameter("compiler_pass.processed", true)
    }
}

fn bundle_classes() -> BundleClasses {
    FIXTURES.iter().fold(BundleClasses::new(), |classes, &f| {
        classes.with(&f.class(), f.required(), move || f.bundle())
    })
}

/// `$this->createMock(BundleInterface::class)` named `name`, counting
/// `boot()`, `shutdown()` and `setContainer()` calls.
#[derive(Default)]
struct MockBundle {
    name: String,
    boots: AtomicUsize,
    shutdowns: AtomicUsize,
    set_containers: Mutex<Vec<bool>>,
}

impl MockBundle {
    fn named(name: &str) -> Arc<Self> {
        Arc::new(Self {
            name: name.to_owned(),
            ..Self::default()
        })
    }
}

impl BundleInterface for MockBundle {
    #[expect(clippy::unnecessary_literal_bound, reason = "the trait's signature")]
    fn class(&self) -> &str {
        "Mock_BundleInterface"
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
        String::new()
    }

    fn set_container(&self, container: Option<Arc<dyn ContainerInterface>>) {
        self.set_containers
            .lock()
            .unwrap()
            .push(container.is_some());
    }
}

// ---- kernels ----

/// The PHP kernel subclasses.
#[derive(Clone)]
enum Variant {
    /// `ParentBuildContainerKernel`, whose config directory is `etc`.
    ParentBuildContainer,
    Test,
    BuildHook,
    PercentProjectDir,
    ConfigureContainer,
    /// `ContainerReferencingKernel`: `ContainerReferencingService::$destructed`.
    ContainerReferencing(Arc<AtomicBool>),
    /// Counts the calls of `build()`.
    Counting(Arc<AtomicUsize>),
    /// `BundleTestKernel`: its bundles, set by `initializeBundles()`.
    BundleTest(Vec<Arc<dyn BundleInterface>>),
    /// `RequiredBundleKernel`: its bundles definition.
    RequiredBundle(Vec<(String, PhpArray)>),
    /// `CustomBundlesKernel`: what its `registerBundles()` returns.
    CustomBundles(Vec<Arc<dyn BundleInterface>>),
    /// `BundleReadingKernel`: its `$registeredBundles`, as names.
    BundleReading(Arc<Mutex<Vec<Vec<String>>>>),
}

#[derive(Clone)]
struct TestKernel {
    variant: Variant,
    dir: String,
    /// The Rust port of `config/bundles.php`, as the test writes it.
    bundles_php: Option<PhpArray>,
}

fn classes() -> &'static BundleClasses {
    static CLASSES: std::sync::OnceLock<BundleClasses> = std::sync::OnceLock::new();
    CLASSES.get_or_init(bundle_classes)
}

impl KernelSubclass for TestKernel {
    fn class(&self) -> &str {
        match self.variant {
            Variant::Test | Variant::Counting(_) => {
                "Symfony\\Component\\DependencyInjection\\Tests\\TestKernel"
            }
            Variant::BuildHook => "Symfony\\Component\\DependencyInjection\\Tests\\BuildHookKernel",
            Variant::PercentProjectDir => {
                "Symfony\\Component\\DependencyInjection\\Tests\\PercentProjectDirKernel"
            }
            Variant::ConfigureContainer => {
                "Symfony\\Component\\DependencyInjection\\Tests\\ConfigureContainerKernel"
            }
            Variant::ContainerReferencing(_) => {
                "Symfony\\Component\\DependencyInjection\\Tests\\ContainerReferencingKernel"
            }
            Variant::BundleTest(_) => {
                "Symfony\\Component\\DependencyInjection\\Tests\\BundleTestKernel"
            }
            Variant::ParentBuildContainer => {
                "Symfony\\Component\\DependencyInjection\\Tests\\ParentBuildContainerKernel"
            }
            Variant::RequiredBundle(_) => {
                "Symfony\\Component\\DependencyInjection\\Tests\\RequiredBundleKernel"
            }
            Variant::CustomBundles(_) => {
                "Symfony\\Component\\DependencyInjection\\Tests\\CustomBundlesKernel"
            }
            Variant::BundleReading(_) => {
                "Symfony\\Component\\DependencyInjection\\Tests\\BundleReadingKernel"
            }
        }
    }

    fn get_project_dir(&self, _kernel: &AbstractKernel<Self>) -> Result<String> {
        Ok(if self.dir.is_empty() {
            format!(
                "{}/sf_abstract_kernel_test",
                std::env::temp_dir().to_string_lossy()
            )
        } else {
            self.dir.clone()
        })
    }

    fn initialize_bundles(&self, kernel: &AbstractKernel<Self>) -> Result<()> {
        let Variant::BundleTest(test_bundles) = &self.variant else {
            return kernel.do_initialize_bundles();
        };
        let mut bundles: Vec<(String, Arc<dyn BundleInterface>)> = Vec::new();
        for bundle in test_bundles {
            let name = bundle.get_name();
            if bundles.iter().any(|(n, _)| *n == name) {
                return Err(php2rs_rustfony_dependency_injection::Error::new(
                    php2rs_rustfony_dependency_injection::ErrorKind::Other(
                        "LogicException".to_owned(),
                    ),
                    format!("Trying to register two bundles with the same name \"{name}\"."),
                ));
            }
            bundles.push((name, bundle.clone()));
        }
        kernel.set_bundles(bundles);
        Ok(())
    }

    fn register_bundles(
        &self,
        kernel: &AbstractKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        match &self.variant {
            Variant::CustomBundles(bundles) => Ok(bundles.clone()),
            Variant::BundleReading(registered) => {
                let names = kernel.bundles().into_iter().map(|(name, _)| name).collect();
                registered.lock().unwrap().push(names);
                Ok(vec![Fixture::TestAbstract.bundle()])
            }
            _ => kernel.do_register_bundles(),
        }
    }

    fn build(
        &self,
        _kernel: &AbstractKernel<Self>,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        match &self.variant {
            Variant::ContainerReferencing(destructed) => {
                container_referencing_service(container, destructed)
            }
            Variant::Counting(builds) => {
                builds.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
            Variant::BuildHook => container.set_parameter("build_hook_called", true),
            Variant::PercentProjectDir => {
                container.set_parameter("percent.interpolated", "%kernel.project_dir%/config")
            }
            _ => Ok(()),
        }
    }

    fn configure_container(
        &self,
        kernel: &AbstractKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn symfony_config::loader::LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        if matches!(self.variant, Variant::ConfigureContainer) {
            container.parameters().set("configured", true)?;
            return Ok(());
        }
        kernel.do_configure_container(container)
    }

    fn get_bundles_definition(
        &self,
        kernel: &AbstractKernel<Self>,
    ) -> Result<Vec<(String, PhpArray)>> {
        match &self.variant {
            Variant::RequiredBundle(definition) => Ok(definition.clone()),
            _ => kernel.do_get_bundles_definition(),
        }
    }

    fn get_config_dir(&self, kernel: &AbstractKernel<Self>) -> Result<String> {
        match self.variant {
            Variant::ParentBuildContainer => Ok(format!("{}/etc", kernel.project_dir()?)),
            _ => kernel.do_get_config_dir(),
        }
    }

    /// The Rust port of the `config/services.php` a test writes.
    fn register_php_files(&self, loader: &PhpFileLoader) {
        let path = PathBuf::from(&self.dir).join("config/services.php");
        if path.is_file() {
            let path = php2rs_compatibility_tools::value::path::realpath(
                path.to_string_lossy().as_bytes(),
            )
            .unwrap();
            loader.register(
                &String::from_utf8_lossy(&path),
                PhpFile::new(|scope| {
                    let mut container = scope.container.lock().unwrap();
                    container.set_parameter("from_php", true)?;
                    Ok(Returned::Nothing)
                }),
            );
        }
    }

    fn bundle_classes(&self) -> &BundleClasses {
        classes()
    }

    fn bundles_file(&self, _path: &str) -> Option<PhpArray> {
        match self.variant {
            Variant::ParentBuildContainer => Some(PhpArray::new()),
            _ => self.bundles_php.clone(),
        }
    }
}

type Kernel = Arc<AbstractKernel<TestKernel>>;

/// `ContainerReferencingService::__destruct()`.
struct Destructor(Arc<AtomicBool>);

impl Drop for Destructor {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// `ContainerReferencingKernel::build()`, with the service's class.
fn container_referencing_service(
    container: &mut ContainerBuilder,
    destructed: &Arc<AtomicBool>,
) -> Result<()> {
    let class = format!("{NS}ContainerReferencingService");
    let mut classes = (*container.class_registry()).clone();
    let destructed = Arc::clone(destructed);
    let constructed = class.clone();
    classes.add_class(
        ClassMetadata::class(&class).with_constructor(move |arguments| {
            let destructor = Destructor(Arc::clone(&destructed));
            Ok(ServiceObject::new(&constructed)
                .with_property(
                    "container",
                    arguments.values().next().cloned().unwrap_or_default(),
                )
                .method("__destruct", move |_, _| {
                    let _ = &destructor;
                    Ok(Value::Null)
                })
                .into_value())
        }),
    );
    container.set_class_registry(Arc::new(classes));
    container
        .register("container_referencing", Some(&class))?
        .set_public(true)
        .add_argument(Reference::new("service_container"));
    Ok(())
}

fn kernel_of(variant: Variant, env: &str, debug: bool, dir: &str) -> Result<Kernel> {
    AbstractKernel::with_globals(
        env,
        debug,
        TestKernel {
            variant,
            dir: dir.to_owned(),
            bundles_php: None,
        },
        Arc::new(Mutex::new(Globals::new())),
    )
}

/// `$this->createKernel($env, $debug)`.
fn create_kernel(var_dir: &VarDir, env: &str, debug: bool) -> Kernel {
    kernel_of(Variant::Test, env, debug, &var_dir.path()).unwrap()
}

/// `$this->createKernelWithBundles($bundles)`.
fn create_kernel_with_bundles(var_dir: &VarDir, bundles: Vec<Arc<dyn BundleInterface>>) -> Kernel {
    kernel_of(Variant::BundleTest(bundles), "test", true, &var_dir.path()).unwrap()
}

/// A `TestKernel` with the Rust port of `config/bundles.php`, which the
/// test writes (an empty file, so that it exists).
fn kernel_with_bundles_php(var_dir: &VarDir, env: &str, bundles: &[(Fixture, &str)]) -> Kernel {
    let config = var_dir.0.join("config");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("bundles.php"), "<?php return [];").unwrap();
    let mut definition = PhpArray::new();
    for (fixture, env) in bundles {
        let mut envs = PhpArray::new();
        envs.insert(Key::from(*env), Value::Bool(true));
        definition.insert(Key::from(fixture.class().as_str()), Value::Array(envs));
    }
    AbstractKernel::with_globals(
        env,
        true,
        TestKernel {
            variant: Variant::Test,
            dir: var_dir.path(),
            bundles_php: Some(definition),
        },
        Arc::new(Mutex::new(Globals::new())),
    )
    .unwrap()
}

fn required_bundle_kernel(var_dir: &VarDir, bundles: &[Fixture]) -> Kernel {
    let definition = bundles
        .iter()
        .map(|f| {
            let mut envs = PhpArray::new();
            envs.insert(Key::from("all"), Value::Bool(true));
            (f.class(), envs)
        })
        .collect();
    kernel_of(
        Variant::RequiredBundle(definition),
        "test",
        true,
        &var_dir.path(),
    )
    .unwrap()
}

fn bundle_names(kernel: &Kernel) -> Vec<String> {
    kernel.bundles().into_iter().map(|(name, _)| name).collect()
}

fn parameter(kernel: &Kernel, name: &str) -> Value {
    kernel.container().unwrap().get_parameter(name).unwrap()
}

fn is_class(e: &php2rs_rustfony_dependency_injection::Error, class: &str) -> bool {
    e.instance_of(class)
}

#[test]
fn testBootBuildsAndCachesContainer() {
    let var_dir = VarDir::new("boot_builds");
    let kernel = create_kernel(&var_dir, "test", true);
    kernel.parent_boot().unwrap();

    assert!(kernel.container().is_ok());
    assert_eq!(
        Value::from("test"),
        parameter(&kernel, "kernel.environment")
    );
    assert_eq!(Value::Bool(true), parameter(&kernel, "kernel.debug"));
}

#[test]
fn testBootIsIdempotent() {
    let var_dir = VarDir::new("idempotent");
    let kernel = create_kernel(&var_dir, "test", true);
    kernel.parent_boot().unwrap();
    let container1 = kernel.container().unwrap();

    kernel.parent_boot().unwrap();
    assert!(Arc::ptr_eq(&container1, &kernel.container().unwrap()));
}

#[test]
fn testShutdownClearsContainer() {
    let var_dir = VarDir::new("shutdown_clears");
    let kernel = create_kernel(&var_dir, "test", true);
    kernel.parent_boot().unwrap();
    kernel.parent_shutdown().unwrap();

    let Err(e) = kernel.container() else {
        panic!("a LogicException")
    };
    assert!(is_class(&e, "LogicException"));
}

/// A booted `ContainerReferencingKernel` whose service was created.
fn boot_container_referencing(var_dir: &VarDir) -> (Kernel, Arc<AtomicBool>) {
    let destructed = Arc::new(AtomicBool::new(false));
    let variant = Variant::ContainerReferencing(Arc::clone(&destructed));
    let kernel = kernel_of(variant, "test", true, &var_dir.path()).unwrap();
    kernel.parent_boot().unwrap();
    kernel
        .container()
        .unwrap()
        .get("container_referencing", InvalidBehavior::Exception)
        .unwrap();
    assert!(!destructed.load(Ordering::SeqCst));
    (kernel, destructed)
}

/// The container of `kernel` and its service, after `boot()`.
fn booted(kernel: &Kernel) -> (Arc<dyn ContainerInterface>, Value) {
    kernel.parent_boot().unwrap();
    let container = kernel.container().unwrap();
    let service = container
        .get("container_referencing", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    (container, service)
}

/// Not upstream's: PHP makes the services of each request in a new
/// process, or after `shutdown()` and `boot()`.
#[rstest]
#[case::with_debug(true)]
#[case::without_debug(false)]
fn a_boot_after_shutdown_makes_the_services_again(#[case] debug: bool) {
    let var_dir = VarDir::new(&format!("boots_again_{debug}"));
    let variant = Variant::ContainerReferencing(Arc::new(AtomicBool::new(false)));
    let kernel = kernel_of(variant, "test", debug, &var_dir.path()).unwrap();
    let (_, first) = booted(&kernel);
    kernel.parent_shutdown().unwrap();

    let (_, second) = booted(&kernel);

    assert!(!Arc::ptr_eq(
        first.as_object().unwrap(),
        second.as_object().unwrap()
    ));
}

/// Not upstream's: without debug PHP takes the dumped container again.
#[rstest]
#[case::with_debug(true, 2)]
#[case::without_debug(false, 1)]
fn a_boot_after_shutdown_compiles_the_container_only_with_debug(
    #[case] debug: bool,
    #[case] expected: usize,
) {
    let var_dir = VarDir::new(&format!("compiles_again_{debug}"));
    let builds = Arc::new(AtomicUsize::new(0));
    let variant = Variant::Counting(Arc::clone(&builds));
    let kernel = kernel_of(variant, "test", debug, &var_dir.path()).unwrap();
    kernel.parent_boot().unwrap();
    kernel.parent_shutdown().unwrap();

    kernel.parent_boot().unwrap();

    assert_eq!(expected, builds.load(Ordering::SeqCst));
}

/// Not upstream's: a service that an application sets is in the container
/// of that boot only.
#[rstest]
#[case::with_debug(true)]
#[case::without_debug(false)]
fn a_boot_after_shutdown_forgets_the_services_that_were_set(#[case] debug: bool) {
    let var_dir = VarDir::new(&format!("forgets_{debug}"));
    let variant = Variant::ContainerReferencing(Arc::new(AtomicBool::new(false)));
    let kernel = kernel_of(variant, "test", debug, &var_dir.path()).unwrap();
    kernel.parent_boot().unwrap();
    let container = kernel.container().unwrap();
    container
        .set("container_referencing", Some(Value::from("set")))
        .unwrap();
    drop(container);
    kernel.parent_shutdown().unwrap();

    let (_, service) = booted(&kernel);

    assert!(service.as_object().is_some());
}

#[test]
fn testShutdownDestroysServicesThatReferenceTheContainer() {
    let var_dir = VarDir::new("shutdown_destroys");
    let (kernel, destructed) = boot_container_referencing(&var_dir);

    kernel.parent_shutdown().unwrap();

    assert!(destructed.load(Ordering::SeqCst));
}

#[test]
fn testShutdownDestroysServicesWhileTheContainerIsStillReferenced() {
    let var_dir = VarDir::new("shutdown_destroys_referenced");
    let (kernel, destructed) = boot_container_referencing(&var_dir);
    let container = kernel.container().unwrap();

    kernel.parent_shutdown().unwrap();

    assert!(destructed.load(Ordering::SeqCst));
    assert!(!container.initialized("container_referencing"));
}

/// A container of another class: `ContainerInterface::shutdown()` is
/// where it takes the kernel's flag, or not.
#[derive(Default)]
struct MockContainer(AtomicUsize);

impl ContainerInterface for MockContainer {
    fn set(&self, _id: &str, _service: Option<Value>) -> Result<()> {
        Ok(())
    }

    fn get(&self, _id: &str, _behavior: InvalidBehavior) -> Result<Option<Value>> {
        Ok(None)
    }

    fn has(&self, _id: &str) -> bool {
        false
    }

    fn initialized(&self, _id: &str) -> bool {
        false
    }

    fn get_parameter(&self, _name: &str) -> Result<Value> {
        Ok(Value::Null)
    }

    fn has_parameter(&self, _name: &str) -> bool {
        false
    }

    fn set_parameter(&self, _name: &str, _value: Value) -> Result<()> {
        Ok(())
    }

    fn shutdown(&self) -> Result<()> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// The three container classes of upstream's rows are one trait here; the
/// flag that a `Container` gives its services is in `container_test.rs`.
#[test]
fn testShutdownPassesFlagOnlyToSupportedContainers() {
    let var_dir = VarDir::new("shutdown_flag");
    let container = Arc::new(MockContainer::default());

    let kernel = create_kernel(&var_dir, "test", true);
    kernel.parent_boot().unwrap();
    kernel.set_container(Some(container.clone()));
    kernel.parent_shutdown().unwrap();

    assert_eq!(1, container.0.load(Ordering::SeqCst));
}

/// PHP's cycle collector frees the container, with the loaders that
/// filled it, once the kernel forgets it (the port's own test).
#[test]
fn shutdown_frees_the_container() {
    let var_dir = VarDir::new("shutdownFreesTheContainer");
    let kernel = create_kernel(&var_dir, "test", true);
    kernel.parent_boot().unwrap();
    let container = Arc::downgrade(&kernel.container().unwrap());

    kernel.parent_shutdown().unwrap();

    assert!(container.upgrade().is_none());
}

#[test]
fn testRebootAfterShutdown() {
    // `$kernel->getContainer()::class` is the compiled `ContainerBuilder`'s
    // on each boot: a container is there again after the reboot.
    let var_dir = VarDir::new("reboot");
    let kernel = create_kernel(&var_dir, "test", true);
    kernel.parent_boot().unwrap();
    assert!(kernel.container().is_ok());

    kernel.parent_shutdown().unwrap();
    kernel.parent_boot().unwrap();

    assert!(kernel.container().is_ok());
}

#[test]
fn testGetContainerThrowsBeforeBoot() {
    let var_dir = VarDir::new("before_boot");
    let kernel = create_kernel(&var_dir, "test", true);

    let Err(e) = kernel.container() else {
        panic!("a LogicException")
    };
    assert!(is_class(&e, "LogicException"));
}

#[test]
fn testGetEnvironmentAndDebug() {
    let var_dir = VarDir::new("env_debug");
    let kernel = create_kernel(&var_dir, "prod", false);
    assert_eq!("prod", kernel.environment());
    assert!(!kernel.debug());
}

#[test]
fn testEmptyEnvironmentThrows() {
    let Err(e) = kernel_of(Variant::Test, "", true, "") else {
        panic!("an InvalidArgumentException")
    };
    assert!(is_class(&e, "InvalidArgumentException"));
}

#[test]
fn testBuildHookIsCalled() {
    let kernel = kernel_of(Variant::BuildHook, "test", true, "").unwrap();
    kernel.parent_boot().unwrap();
    assert_eq!(Value::Bool(true), parameter(&kernel, "build_hook_called"));
}

#[test]
fn testKernelParametersAreSet() {
    let var_dir = VarDir::new("parameters");
    let kernel = create_kernel(&var_dir, "test", true);
    kernel.parent_boot().unwrap();
    let container = kernel.container().unwrap();

    assert!(container.has_parameter("kernel.project_dir"));
    assert_eq!(
        Value::from("test"),
        container.get_parameter("kernel.environment").unwrap()
    );
    assert_eq!(
        Value::Bool(true),
        container.get_parameter("kernel.debug").unwrap()
    );
    assert!(container.has_parameter("kernel.build_dir"));
    assert!(container.has_parameter("kernel.cache_dir"));
    assert!(container.has_parameter("kernel.logs_dir"));
    assert!(container.has_parameter("kernel.container_class"));
    assert_eq!(
        Value::Array(PhpArray::new()),
        container.get_parameter("kernel.bundles").unwrap()
    );
    assert_eq!(
        Value::Array(PhpArray::new()),
        container.get_parameter("kernel.bundles_metadata").unwrap()
    );
}

#[test]
fn testProjectDirContainingAPercentSign() {
    // two percent signs are required: "%2Fother%" is what the parameter bag reads as a reference
    let var_dir = VarDir(std::env::temp_dir().join(format!(
        "sf_percent_my%2Fother%2Fbranch_{}",
        std::process::id()
    )));
    std::fs::create_dir_all(&var_dir.0).unwrap();

    let kernel = kernel_of(Variant::PercentProjectDir, "percent", true, &var_dir.path()).unwrap();
    kernel.parent_boot().unwrap();

    let real = String::from_utf8(symfony_finder::fs::realpath(var_dir.path().as_bytes()).unwrap())
        .unwrap();
    assert_eq!(
        Value::from(real.as_str()),
        parameter(&kernel, "kernel.project_dir")
    );
    assert_eq!(
        Value::from(format!("{real}/config").as_str()),
        parameter(&kernel, "percent.interpolated")
    );
}

#[test]
fn testKernelIsSyntheticService() {
    let var_dir = VarDir::new("synthetic");
    let kernel = create_kernel(&var_dir, "test", true);
    kernel.parent_boot().unwrap();

    let service = kernel
        .container()
        .unwrap()
        .get("kernel", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    assert!(kernel.to_value().unwrap().identical(&service));
}

#[test]
fn testClone() {
    let var_dir = VarDir::new("clone");
    let kernel = create_kernel(&var_dir, "test", true);
    kernel.parent_boot().unwrap();

    let clone = kernel.try_clone();

    assert!(!clone.is_booted());
    let Err(e) = clone.container() else {
        panic!("a LogicException")
    };
    assert!(is_class(&e, "LogicException"));
}

#[test]
fn testSerialize() {
    let kernel = kernel_of(Variant::Test, "test", true, "").unwrap();

    let unserialized = AbstractKernel::unserialize(
        &kernel.serialize(),
        TestKernel {
            variant: Variant::Test,
            dir: String::new(),
            bundles_php: None,
        },
    )
    .unwrap();

    assert_eq!("test", unserialized.environment());
    assert!(unserialized.debug());
}

/// `AbstractKernelTestToStringGadget`: `$fired` is set by `__toString()`.
#[derive(Debug, Default)]
struct AbstractKernelTestToStringGadget {
    fired: AtomicBool,
}

impl PhpObject for AbstractKernelTestToStringGadget {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Tests\\AbstractKernelTestToStringGadget"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        self.fired.store(true, Ordering::SeqCst);
        Some(PhpString::from("test"))
    }
}

#[test]
fn testUnserializeRejectsStringableEnvironment() {
    let gadget = Arc::new(AbstractKernelTestToStringGadget::default());
    let mut data = PhpArray::new();
    data.insert("environment", Value::Object(gadget.clone()));
    data.insert("debug", Value::Bool(true));

    let Err(e) = AbstractKernel::unserialize(
        &data,
        TestKernel {
            variant: Variant::Test,
            dir: String::new(),
            bundles_php: None,
        },
    ) else {
        panic!("Expected BadMethodCallException.")
    };

    assert!(is_class(&e, "BadMethodCallException"));
    assert!(
        !gadget.fired.load(Ordering::SeqCst),
        "__toString gadget must not fire during unserialize"
    );
}

#[test]
fn testBootSetsContainerOnBundles() {
    let var_dir = VarDir::new("sets_container");
    let bundle = MockBundle::named("TestBundle");

    let kernel = create_kernel_with_bundles(&var_dir, vec![bundle.clone()]);
    kernel.parent_boot().unwrap();

    assert_eq!(1, bundle.boots.load(Ordering::SeqCst));
    let calls = bundle.set_containers.lock().unwrap().clone();
    assert_ne!(0, calls.len());
    assert!(calls.iter().all(|&is_container| is_container));
}

#[test]
fn testShutdownCallsShutdownOnBundles() {
    let var_dir = VarDir::new("shutdown_bundles");
    let bundle = MockBundle::named("TestBundle");

    let kernel = create_kernel_with_bundles(&var_dir, vec![bundle.clone()]);
    kernel.parent_boot().unwrap();
    kernel.parent_shutdown().unwrap();

    assert_eq!(1, bundle.shutdowns.load(Ordering::SeqCst));
    assert_eq!(
        [true, false],
        bundle.set_containers.lock().unwrap().as_slice()
    );
}

#[test]
fn testGetBundlesAndGetBundle() {
    let var_dir = VarDir::new("get_bundles");
    let bundle: Arc<dyn BundleInterface> = MockBundle::named("FooBundle");

    let kernel = create_kernel_with_bundles(&var_dir, vec![bundle.clone()]);
    kernel.parent_boot().unwrap();

    assert_eq!(1, kernel.bundles().len());
    assert!(Arc::ptr_eq(&bundle, &kernel.bundle("FooBundle").unwrap()));
}

/// The kernel as a PHP object (the `kernel` service): `getBundles()`
/// gives name => bundle, and a bundle answers `getName()` and
/// `getPath()`, as run-time code such as `TwigBundle`'s `TemplateIterator`
/// calls them.
#[test]
fn the_kernel_object_answers_get_bundles() {
    let var_dir = VarDir::new("kernel_object");
    let bundle: Arc<dyn BundleInterface> = MockBundle::named("FooBundle");
    let kernel = create_kernel_with_bundles(&var_dir, vec![bundle.clone()]);
    kernel.parent_boot().unwrap();

    let Value::Object(object) = kernel.to_value().unwrap() else {
        panic!("an object")
    };
    let Value::Array(bundles) = object.call_method("getBundles", &[]).unwrap().unwrap() else {
        panic!("an array")
    };
    let Some(Value::Object(foo)) = bundles.get(&Key::from("FooBundle")) else {
        panic!("FooBundle")
    };
    assert_eq!(bundle.class(), foo.class());
    assert_eq!(
        Value::from(bundle.get_name()),
        foo.call_method("getName", &[]).unwrap().unwrap()
    );
    assert_eq!(
        Value::from(bundle.get_path()),
        foo.call_method("getPath", &[]).unwrap().unwrap()
    );
    assert_eq!(
        Value::from("test"),
        object.call_method("getEnvironment", &[]).unwrap().unwrap()
    );
    assert_eq!(
        Value::Bool(true),
        object.call_method("isDebug", &[]).unwrap().unwrap()
    );
    let error = object
        .call_method("getBundle", &[Value::from("NonExistentBundle")])
        .unwrap()
        .unwrap_err();
    assert_eq!("InvalidArgumentException", error.class);
}

#[test]
fn testGetBundleThrowsOnUnknownBundle() {
    let var_dir = VarDir::new("unknown_bundle");
    let kernel = create_kernel(&var_dir, "test", true);
    kernel.parent_boot().unwrap();

    let Err(e) = kernel.bundle("NonExistentBundle") else {
        panic!("an InvalidArgumentException")
    };
    assert!(is_class(&e, "InvalidArgumentException"));
}

#[test]
fn testDuplicateBundleNameThrows() {
    let var_dir = VarDir::new("duplicate");
    let bundle1: Arc<dyn BundleInterface> = MockBundle::named("DuplicateName");
    let bundle2: Arc<dyn BundleInterface> = MockBundle::named("DuplicateName");

    let kernel = create_kernel_with_bundles(&var_dir, vec![bundle1, bundle2]);
    let e = kernel.parent_boot().unwrap_err();
    assert!(is_class(&e, "LogicException"));
    assert!(
        e.message()
            .contains("Trying to register two bundles with the same name \"DuplicateName\"")
    );
}

#[test]
fn testBundleKernelParameters() {
    let var_dir = VarDir::new("bundle_parameters");
    let bundle = Fixture::TestAbstract.bundle();

    let kernel = create_kernel_with_bundles(&var_dir, vec![bundle]);
    kernel.parent_boot().unwrap();

    let Value::Array(bundles) = parameter(&kernel, "kernel.bundles") else {
        panic!("an array")
    };
    let Value::Array(metadata) = parameter(&kernel, "kernel.bundles_metadata") else {
        panic!("an array")
    };

    assert_eq!(
        Some(&Value::from(Fixture::TestAbstract.class().as_str())),
        bundles.get(&Key::from("TestAbstractBundle"))
    );
    let Some(Value::Array(metadata)) = metadata.get(&Key::from("TestAbstractBundle")) else {
        panic!("TestAbstractBundle's metadata")
    };
    assert!(metadata.get(&Key::from("path")).is_some());
}

#[test]
fn testGetStartTime() {
    let var_dir = VarDir::new("start_time");
    let kernel = create_kernel(&var_dir, "test", false);
    assert_eq!(f64::NEG_INFINITY, kernel.start_time());
}

#[test]
fn testContainerClassValidity() {
    let var_dir = VarDir::new("class_validity");
    let kernel = create_kernel(&var_dir, "test.env", true);
    let e = kernel.parent_boot().unwrap_err();
    assert!(is_class(&e, "InvalidArgumentException"));
}

#[test]
fn testRegisterBundlesFromFile() {
    let var_dir = VarDir::new("bundles_from_file");
    let kernel = kernel_with_bundles_php(&var_dir, "test", &[(Fixture::TestAbstract, "all")]);
    kernel.parent_boot().unwrap();

    assert_eq!(1, kernel.bundles().len());
    assert_eq!(
        Fixture::TestAbstract.class(),
        kernel.bundle("TestAbstractBundle").unwrap().class()
    );
}

#[test]
fn testRegisterBundlesRespectsEnvironment() {
    let var_dir = VarDir::new("bundles_env");
    let kernel = kernel_with_bundles_php(&var_dir, "prod", &[(Fixture::TestAbstract, "dev")]);
    kernel.parent_boot().unwrap();

    assert_eq!(0, kernel.bundles().len());
}

/// `LazyBundle` in the bundles file; every bundle is created on boot here.
#[test]
fn testLazyBundleIsGivenTheContainerAndKeptAround() {
    let var_dir = VarDir::new("lazy_bundle");
    let kernel = kernel_with_bundles_php(&var_dir, "test", &[(Fixture::Lazy, "all")]);
    kernel.parent_boot().unwrap();
    kernel.parent_shutdown().unwrap();

    let kernel = kernel_with_bundles_php(&var_dir, "test", &[(Fixture::Lazy, "all")]);
    kernel.parent_boot().unwrap();

    let bundle = kernel.bundle("LazyBundle").unwrap();
    let lazy_bundle = bundle
        .as_any()
        .unwrap()
        .downcast_ref::<AbstractBundle<Fixture>>();
    let bound = lazy_bundle.unwrap().container().unwrap();
    assert!(Arc::ptr_eq(&kernel.container().unwrap(), &bound));
    assert!(Arc::ptr_eq(&bundle, &kernel.bundle("LazyBundle").unwrap()));
    let bundles = kernel.bundles();
    assert_eq!("LazyBundle", bundles[0].0);
    assert!(Arc::ptr_eq(&bundle, &bundles[0].1));
}

#[test]
fn testLazyBundleIsRegisteredInTheContainerParameters() {
    let var_dir = VarDir::new("lazy_bundle_parameters");
    let kernel = kernel_with_bundles_php(&var_dir, "test", &[(Fixture::Lazy, "all")]);
    kernel.parent_boot().unwrap();

    let expected = Value::Array(php_array!["LazyBundle" => Fixture::Lazy.class()]);
    let bundles = parameter(&kernel, "kernel.bundles");
    assert!(expected.identical(&bundles), "{bundles:?}");
    let metadata = parameter(&kernel, "kernel.bundles_metadata");
    let lazy = metadata.as_array().unwrap().get(&Key::from("LazyBundle"));
    let lazy = lazy.and_then(Value::as_array).unwrap();
    assert!(lazy.get(&Key::from("path")).is_some());
}

#[test]
fn testConfigureContainerHook() {
    let kernel = kernel_of(Variant::ConfigureContainer, "test", true, "").unwrap();
    kernel.parent_boot().unwrap();
    assert_eq!(Value::Bool(true), parameter(&kernel, "configured"));
}

#[test]
fn testDefaultContainerConfigurationLoadsServicesYaml() {
    let var_dir = VarDir::new("services_yaml");
    std::fs::create_dir_all(var_dir.0.join("config")).unwrap();
    std::fs::write(
        var_dir.0.join("config/services.yaml"),
        "parameters:\n    from_yaml: true\n",
    )
    .unwrap();

    let kernel = create_kernel(&var_dir, "test", true);
    kernel.parent_boot().unwrap();

    assert_eq!(Value::Bool(true), parameter(&kernel, "from_yaml"));
}

#[test]
fn testOverriddenBuildContainerCallingParentTracksTheBundlesFileOfTheKernel() {
    let var_dir = VarDir::new("parent_build_container");
    std::fs::create_dir_all(var_dir.0.join("etc")).unwrap();
    let bundles = var_dir.0.join("etc/bundles.php");
    std::fs::write(&bundles, "<?php return [];").unwrap();

    let kernel = kernel_of(Variant::ParentBuildContainer, "test", true, &var_dir.path()).unwrap();
    let container = kernel.build_container().unwrap();

    let expected =
        php2rs_compatibility_tools::value::path::realpath(bundles.to_string_lossy().as_bytes())
            .unwrap();
    assert!(
        container
            .lock()
            .unwrap()
            .get_resources()
            .iter()
            .any(|resource| resource.to_string() == expected)
    );
}

/// The Rust kernel builds its container at each boot; the resource that
/// makes PHP's container stale is checked too.
#[test]
fn testAddingServicesYamlNextToServicesPhpInvalidatesTheContainer() {
    let var_dir = VarDir::new("services_yaml_added");
    let config = var_dir.0.join("config");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("services.php"), "<?php").unwrap();

    let kernel = create_kernel(&var_dir, "test", true);
    kernel.parent_boot().unwrap();
    assert_eq!(Value::Bool(true), parameter(&kernel, "from_php"));
    kernel.parent_shutdown().unwrap();

    let services = format!("existence.{}/config/services.yaml", var_dir.path());
    let container = create_kernel(&var_dir, "test", true)
        .build_container()
        .unwrap();
    assert!(
        container
            .lock()
            .unwrap()
            .get_resources()
            .iter()
            .any(|resource| resource.to_string() == services.as_bytes())
    );

    std::fs::write(
        config.join("services.yaml"),
        "parameters:\n    added_yaml: true\n",
    )
    .unwrap();

    let kernel = create_kernel(&var_dir, "test", true);
    kernel.parent_boot().unwrap();

    assert_eq!(Value::Bool(true), parameter(&kernel, "added_yaml"));
}

#[test]
fn testBundleExtensionIsRegistered() {
    let var_dir = VarDir::new("extension_registered");
    let kernel = create_kernel_with_bundles(&var_dir, vec![Fixture::Extension.bundle()]);
    kernel.parent_boot().unwrap();

    assert!(
        kernel
            .container()
            .unwrap()
            .has_parameter("extension_bundle.loaded")
    );
}

#[test]
fn testBundleAsCompilerPass() {
    let var_dir = VarDir::new("compiler_pass_bundle");
    let kernel = create_kernel_with_bundles(&var_dir, vec![Fixture::CompilerPass.bundle()]);
    kernel.parent_boot().unwrap();

    assert!(
        kernel
            .container()
            .unwrap()
            .has_parameter("compiler_pass.processed")
    );
}

#[test]
fn testBundleExtensionIsLoadedWithoutExplicitConfig() {
    let var_dir = VarDir::new("implicit_extension");
    let kernel = create_kernel_with_bundles(&var_dir, vec![Fixture::ImplicitExtension.bundle()]);
    kernel.parent_boot().unwrap();

    assert!(
        kernel
            .container()
            .unwrap()
            .has_parameter("implicit_extension.loaded")
    );
}

#[test]
fn testRequiredBundleChildrenAreRegisteredBeforeParent() {
    let var_dir = VarDir::new("required_children");
    let kernel = required_bundle_kernel(&var_dir, &[Fixture::MetaParent]);
    kernel.parent_boot().unwrap();

    assert_eq!(
        vec!["ChildBundle", "MetaParentBundle"],
        bundle_names(&kernel)
    );
}

#[test]
fn testRequiredBundleDeduplicatesByClass() {
    // ChildBundle is listed explicitly AND required by MetaParentBundle
    let var_dir = VarDir::new("required_dedup");
    let kernel = required_bundle_kernel(&var_dir, &[Fixture::Child, Fixture::MetaParent]);
    kernel.parent_boot().unwrap();

    assert_eq!(
        vec!["ChildBundle", "MetaParentBundle"],
        bundle_names(&kernel)
    );
}

#[test]
fn testNestedRequiredBundles() {
    let var_dir = VarDir::new("required_nested");
    let kernel = required_bundle_kernel(&var_dir, &[Fixture::TopMeta]);
    kernel.parent_boot().unwrap();

    assert_eq!(
        vec!["LeafBundle", "MiddleMetaBundle", "TopMetaBundle"],
        bundle_names(&kernel)
    );
}

#[test]
fn testTwoRequiredBundlesWithSameChild() {
    let var_dir = VarDir::new("required_same_child");
    let kernel =
        required_bundle_kernel(&var_dir, &[Fixture::MetaParent, Fixture::SecondMetaParent]);
    kernel.parent_boot().unwrap();

    assert_eq!(
        vec!["ChildBundle", "MetaParentBundle", "SecondMetaParentBundle"],
        bundle_names(&kernel)
    );
}

#[test]
fn testRequiredBundleSelfReferenceIsDeduped() {
    let var_dir = VarDir::new("required_self");
    let kernel = required_bundle_kernel(&var_dir, &[Fixture::SelfReferencingMeta]);
    kernel.parent_boot().unwrap();

    assert_eq!(vec!["SelfReferencingMetaBundle"], bundle_names(&kernel));
}

#[test]
fn testRequiredBundleCircularReferenceIsDeduped() {
    let var_dir = VarDir::new("required_circular");
    let kernel = required_bundle_kernel(&var_dir, &[Fixture::CircularMetaA]);
    kernel.parent_boot().unwrap();

    // Both bundles are registered (circular reference doesn't cause infinite loop)
    assert_eq!(
        vec!["CircularMetaBundleB", "CircularMetaBundleA"],
        bundle_names(&kernel)
    );
}

#[test]
fn testRequiredBundleIgnoreOnInvalid() {
    let var_dir = VarDir::new("required_ignore");
    let kernel = required_bundle_kernel(&var_dir, &[Fixture::IgnoreOnInvalid]);
    kernel.parent_boot().unwrap();

    assert_eq!(vec!["IgnoreOnInvalidBundle"], bundle_names(&kernel));
}

#[test]
fn testBundlesKeepTheirConstructorArgumentsOnWarmBoot() {
    // one case for upstream's two: a bundle object has no constructor
    // here, and the kernel keeps the objects it is given
    let var_dir = VarDir::new("constructor_arguments");
    let boot = || {
        let bundle: Arc<dyn BundleInterface> = MockBundle::named("RequiredArgumentBundle");
        let kernel = kernel_of(
            Variant::CustomBundles(vec![bundle.clone()]),
            "test",
            false,
            &var_dir.path(),
        )
        .unwrap();
        php2rs_rustfony_dependency_injection::kernel::KernelInterface::boot(&*kernel).unwrap();
        (kernel, bundle)
    };
    let (kernel, _) = boot();
    php2rs_rustfony_dependency_injection::kernel::KernelInterface::shutdown(&*kernel).unwrap();

    let (kernel, bundle) = boot();

    assert!(Arc::ptr_eq(&bundle, &kernel.bundles()[0].1));
}

#[test]
fn testRegisterBundlesCanCallGetBundlesOnReboot() {
    let var_dir = VarDir::new("bundle_reading");
    let registered = Arc::new(Mutex::new(Vec::new()));
    let kernel = kernel_of(
        Variant::BundleReading(Arc::clone(&registered)),
        "test",
        true,
        &var_dir.path(),
    )
    .unwrap();
    php2rs_rustfony_dependency_injection::kernel::KernelInterface::boot(&*kernel).unwrap();
    php2rs_rustfony_dependency_injection::kernel::KernelInterface::shutdown(&*kernel).unwrap();
    php2rs_rustfony_dependency_injection::kernel::KernelInterface::boot(&*kernel).unwrap();

    assert_eq!(
        [Vec::<String>::new(), Vec::new()],
        **registered.lock().unwrap()
    );
    assert_eq!(["TestAbstractBundle"], *bundle_names(&kernel));
}
