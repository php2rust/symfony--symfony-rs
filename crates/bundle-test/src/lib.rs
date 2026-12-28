//! What the tests of the components' bundles share. Upstream's tests
//! declare the same two things in each file:
//!
//! - a kernel (`class TestLockKernel extends AbstractKernel { use
//!   KernelTrait; ... }`) that registers the bundle under test, with a
//!   directory of its own: [`TestKernel`];
//! - `createContainerFromFile($file)`: a container with the bundle's
//!   extension and a configuration file, compiled with few passes:
//!   [`container_from`].
//!
//! The class registry stands in for the autoloader. [`registry`] has the
//! run-time classes every kernel needs; a test adds its component's.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::missing_panics_doc,
    clippy::panic,
    reason = "test helpers; a panic is a test failure"
)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::FileLocator;
use symfony_config::definition::{ConfigurableInterface, Configuration, Processor};
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{Pass, ResolveChildDefinitionsPass};
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, BundleInterface, KernelInterface, KernelSubclass,
    RequiredBundle, SERVICES_BUNDLE, ServicesBundle,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{
    ConfigArguments, ConfigCallable, PhpFile, PhpFileLoader, SharedContainer, from_config_error,
    shared,
};
use symfony_dependency_injection::{
    ContainerBuilder, Error, InvalidBehavior, Reference, Result, bundle_support,
};

const LOADER_INTERFACE: &str = "Symfony\\Component\\Config\\Loader\\LoaderInterface";

/// `$this->varDir`: a directory of the test's own, removed when dropped
/// (`tearDown()`).
#[derive(Debug)]
pub struct VarDir(PathBuf);

impl VarDir {
    /// `sys_get_temp_dir().'/sf_lock_bundle_test'`, with a part that no
    /// other test has.
    #[expect(
        clippy::new_without_default,
        reason = "each call gives another directory"
    )]
    pub fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "sf_bundle_test_{}_{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }

    /// The directory as PHP writes it.
    pub fn path(&self) -> String {
        self.0.to_string_lossy().replace('\\', "/")
    }
}

impl Drop for VarDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The classes a kernel's container creates, and those `register` adds.
pub fn registry(register: impl FnOnce(&mut ClassRegistry)) -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    symfony_event_dispatcher::dependency_injection::register_classes(&mut registry);
    bundle_support::register_run_time_classes(&mut registry);
    // symfony/config is installed
    registry.add_class(ClassMetadata::interface(LOADER_INTERFACE));
    register(&mut registry);
    Arc::new(registry)
}

type Build = dyn Fn(&mut ContainerBuilder) -> Result<()> + Send + Sync;
type Configure = dyn Fn(&ContainerConfigurator) -> Result<()> + Send + Sync;
type Bundles = dyn Fn() -> Vec<Arc<dyn BundleInterface>> + Send + Sync;

/// `class TestXKernel extends AbstractKernel { use KernelTrait; ... }`.
pub struct TestKernel {
    class: String,
    var_dir: Arc<VarDir>,
    classes: BundleClasses,
    registry: Arc<ClassRegistry>,
    debug: bool,
    bundles: Box<Bundles>,
    build: Option<Box<Build>>,
    configure: Option<Box<Configure>>,
}

impl TestKernel {
    /// A kernel of class `class` whose `registerBundles()` gives
    /// `ServicesBundle`, which each component bundle requires, and what
    /// `bundles` does. The caller lists other required bundles.
    pub fn new<B, I>(class: &str, registry: &Arc<ClassRegistry>, bundles: B) -> Self
    where
        B: Fn() -> I + Send + Sync + 'static,
        I: IntoIterator<Item = Arc<dyn BundleInterface>>,
    {
        Self {
            class: class.to_owned(),
            var_dir: Arc::new(VarDir::new()),
            classes: BundleClasses::new().with(SERVICES_BUNDLE, Vec::new(), || {
                Arc::new(ServicesBundle::bundle())
            }),
            registry: Arc::clone(registry),
            debug: true,
            bundles: Box::new(move || bundles().into_iter().collect()),
            build: None,
            configure: None,
        }
    }

    /// `#[RequiredBundle(...)]` attributes of the bundle class `class`,
    /// and `new $class()`.
    #[must_use]
    pub fn with_bundle_class(
        mut self,
        class: &str,
        required: Vec<RequiredBundle>,
        bundle: impl Fn() -> Arc<dyn BundleInterface> + Send + Sync + 'static,
    ) -> Self {
        self.classes = self.classes.with(class, required, bundle);
        self
    }

    /// The kernel's `$dir`, shared with another kernel or read by the
    /// test.
    #[must_use]
    pub fn in_dir(mut self, var_dir: &Arc<VarDir>) -> Self {
        self.var_dir = Arc::clone(var_dir);
        self
    }

    /// `build(ContainerBuilder $container)`.
    #[must_use]
    pub fn with_build(
        mut self,
        build: impl Fn(&mut ContainerBuilder) -> Result<()> + Send + Sync + 'static,
    ) -> Self {
        self.build = Some(Box::new(build));
        self
    }

    /// `new TestXKernel('test', false)`.
    #[must_use]
    pub fn without_debug(mut self) -> Self {
        self.debug = false;
        self
    }

    /// `configureContainer(ContainerConfigurator $container)`.
    #[must_use]
    pub fn with_configuration(
        mut self,
        configure: impl Fn(&ContainerConfigurator) -> Result<()> + Send + Sync + 'static,
    ) -> Self {
        self.configure = Some(Box::new(configure));
        self
    }

    /// `new TestXKernel('test', true)`.
    pub fn create(self) -> Arc<AbstractKernel<Self>> {
        AbstractKernel::new("test", self.debug, self).expect("new TestKernel()")
    }

    /// The kernel booted, or what `boot()` throws.
    pub fn try_boot(self) -> Result<Arc<AbstractKernel<Self>>> {
        let kernel = self.create();
        kernel.boot()?;
        Ok(kernel)
    }

    /// The booted kernel.
    pub fn boot(self) -> Arc<AbstractKernel<Self>> {
        self.try_boot()
            .unwrap_or_else(|e| panic!("boot(): {}: {}", e.class(), e.message()))
    }
}

impl KernelSubclass for TestKernel {
    fn class(&self) -> &str {
        &self.class
    }

    fn get_project_dir(&self, _kernel: &AbstractKernel<Self>) -> Result<String> {
        Ok(self.var_dir.path())
    }

    fn register_bundles(
        &self,
        _kernel: &AbstractKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        // Every component bundle has `#[RequiredBundle(ServicesBundle::class)]`.
        let mut bundles = vec![Arc::new(ServicesBundle::bundle()) as Arc<dyn BundleInterface>];
        bundles.extend((self.bundles)());
        Ok(bundles)
    }

    fn build(&self, _kernel: &AbstractKernel<Self>, c: &mut ContainerBuilder) -> Result<()> {
        self.build.as_ref().map_or(Ok(()), |build| build(c))
    }

    fn configure_container(
        &self,
        kernel: &AbstractKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        match &self.configure {
            Some(configure) => configure(container),
            None => kernel.do_configure_container(container),
        }
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.classes
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(Arc::clone(&self.registry))
    }
}

/// `$container->services()->alias($id, $target)->public()` for each pair.
pub fn public_aliases(container: &ContainerConfigurator, aliases: &[(&str, &str)]) -> Result<()> {
    let services = container.services()?;
    for (id, target) in aliases {
        let _ = services.alias(id, target)?.public();
    }
    Ok(())
}

/// `$kernel->getContainer()->get($id)`.
pub fn get(kernel: &Arc<AbstractKernel<TestKernel>>, id: &str) -> Value {
    try_get(kernel, id).unwrap_or_else(|e| panic!("{id}: {}: {}", e.class(), e.message()))
}

/// `$kernel->getContainer()->get($id)`, or what it throws.
pub fn try_get(kernel: &Arc<AbstractKernel<TestKernel>>, id: &str) -> Result<Value> {
    Ok(kernel
        .container()?
        .get(id, InvalidBehavior::Exception)?
        .expect("a service"))
}

/// `$this->assertInstanceOf($class, $value)`.
#[track_caller]
pub fn assert_instance_of(class: &str, value: &Value) {
    let object = value.as_object().unwrap_or_else(|| {
        panic!(
            "Failed asserting that {} is an instance of {class}.",
            value.debug_type()
        )
    });
    assert!(
        object.class() == class || object.instance_of(class),
        "Failed asserting that an instance of {} is an instance of {class}.",
        object.class()
    );
}

/// `$bundle->getContainerExtension()->load($configs, $container)`.
pub fn load(
    bundle: &dyn BundleInterface,
    configs: &[Value],
    mut container: ContainerBuilder,
) -> Result<ContainerBuilder> {
    let extension = bundle.get_container_extension()?.expect("an extension");
    extension.load(configs, &mut container)?;
    Ok(container)
}

/// `(new Processor())->processConfiguration(new Configuration($bundle,
/// null, $alias), $configs)`.
pub fn process<B: ConfigurableInterface + 'static>(
    bundle: B,
    alias: &str,
    configs: Vec<Value>,
) -> std::result::Result<PhpArray, symfony_config::Error> {
    Processor::new().process_configuration(
        &Configuration::new(Arc::new(bundle), None, alias),
        &PhpArray::list(configs),
    )
}

/// `$this->expectException(InvalidConfigurationException::class)` and
/// `$this->expectExceptionMessage($message)`.
#[track_caller]
pub fn assert_invalid_configuration(
    message: &str,
    processed: std::result::Result<PhpArray, symfony_config::Error>,
) {
    let e = processed.expect_err("an InvalidConfigurationException");
    assert!(e.class().is_invalid_configuration(), "{}", e.class().name());
    assert!(e.to_string().contains(message), "{e}");
}

/// PHPUnit's `assertEquals($expected, $actual)`: objects, such as
/// references, are compared by their class and properties.
#[track_caller]
pub fn assert_equals(expected: &Value, actual: &Value, message: &str) {
    assert!(
        php2rs_compatibility_tools::value::compare::loose_equals(expected, actual),
        "{message}: {expected:?} is expected, {actual:?} given"
    );
}

/// The id of the reference `value`.
#[track_caller]
pub fn reference_id(value: &Value) -> String {
    let reference = Reference::from_value(value).expect("a reference");
    reference.id().to_owned()
}

/// The arguments with a reference written as `@id`.
pub fn plain(arguments: &PhpArray) -> PhpArray {
    arguments
        .iter()
        .map(|(key, value)| {
            let value = match (Reference::from_value(value), value) {
                (Some(reference), _) => Value::from(format!("@{}", reference.id())),
                (None, Value::Array(array)) => Value::Array(plain(array)),
                (None, value) => value.clone(),
            };
            (key.clone(), value)
        })
        .collect()
}

/// What the compiler runs in [`container_from`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Passes {
    /// Only `ResolveChildDefinitionsPass` (and the extensions).
    ChildDefinitions,
    /// Only the extensions.
    None,
    /// What the container has.
    Default,
}

/// `createContainerFromFile($file)`: a container that has the
/// extensions of `bundles`, configured by `file` (the Rust port of the
/// PHP file, whose `$container` is the configurator or the builder of its
/// argument) and compiled with `passes`.
pub fn container_from(
    bundles: &[&dyn BundleInterface],
    container: ContainerBuilder,
    passes: Passes,
    file: impl Fn(&ConfigArguments) -> Result<()> + Send + Sync + 'static,
) -> Result<ContainerBuilder> {
    let mut container = configured(bundles, container, file)?;
    if passes != Passes::Default {
        let config = container.get_compiler_pass_config();
        config.set_before_optimization_passes(Vec::new());
        config.set_optimization_passes(match passes {
            Passes::ChildDefinitions => vec![Pass::new(ResolveChildDefinitionsPass::default())],
            _ => Vec::new(),
        });
        config.set_before_removing_passes(Vec::new());
        config.set_removing_passes(Vec::new());
        config.set_after_removing_passes(Vec::new());
    }
    container.compile(false)?;
    Ok(container)
}

/// [`container_from`] before `compile()`.
pub fn configured(
    bundles: &[&dyn BundleInterface],
    mut container: ContainerBuilder,
    file: impl Fn(&ConfigArguments) -> Result<()> + Send + Sync + 'static,
) -> Result<ContainerBuilder> {
    for bundle in bundles {
        container.register_extension(bundle.get_container_extension()?.expect("an extension"));
    }
    let container = shared(container);
    let path = symfony_finder::embedded::embed("symfony/bundle-test/fixture.php", b"");
    let loader = PhpFileLoader::new(
        container.clone(),
        Arc::new(FileLocator::new(Vec::<String>::new())),
        None,
        false,
    );
    loader.register(&path, PhpFile::callable(ConfigCallable::new(file)));
    let result = loader.load(&Value::from(path.as_str()), None);
    drop(loader);
    result.map_err(|e| from_config_error(&e))?;
    unshare(container)
}

/// The container after the last handle that shared it.
fn unshare(container: SharedContainer) -> Result<ContainerBuilder> {
    Ok(Arc::try_unwrap(container)
        .map_err(|_| Error::logic("the container is still shared"))?
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner))
}

/// `new ContainerBuilder(new ParameterBag($parameters))` that knows the
/// classes of `registry`.
pub fn container(registry: &Arc<ClassRegistry>, parameters: &PhpArray) -> Result<ContainerBuilder> {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::clone(registry));
    for (name, value) in parameters {
        let name = name.to_value().to_php_string().expect("a parameter's name");
        container.set_parameter(&name.to_string_lossy(), value.clone())?;
    }
    Ok(container)
}

/// The classes, with their interfaces, that
/// [`declare_later_classes`] declares.
const LATER_CLASSES: &[(&str, &[&str])] = &[
    (
        "Symfony\\Bundle\\FrameworkBundle\\ErrorHandler\\ErrorRenderer\\RuntimeModeErrorRendererSelector",
        &[],
    ),
    (
        "Symfony\\Component\\HttpKernel\\Controller\\ErrorController",
        &[],
    ),
    (
        "Symfony\\Component\\Security\\Http\\AccessMap",
        &["Symfony\\Component\\Security\\Http\\AccessMapInterface"],
    ),
    (
        "Symfony\\Bundle\\FrameworkBundle\\Test\\TestContainer",
        &["Symfony\\Component\\DependencyInjection\\ContainerInterface"],
    ),
    (
        "Symfony\\Component\\Cache\\CacheWarmer\\CachePoolClearerCacheWarmer",
        &["Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface"],
    ),
    (
        "Symfony\\Component\\Cache\\Marshaller\\DefaultMarshaller",
        &["Symfony\\Component\\Cache\\Marshaller\\MarshallerInterface"],
    ),
    (
        "Symfony\\Component\\HttpKernel\\HttpCache\\Store",
        &["Symfony\\Component\\HttpKernel\\HttpCache\\StoreInterface"],
    ),
    (
        "Symfony\\Bundle\\FrameworkBundle\\HttpCache\\HttpCache",
        &["Symfony\\Component\\HttpKernel\\HttpKernelInterface"],
    ),
    ("Symfony\\Component\\Console\\Command\\LazyCommand", &[]),
    (
        "Symfony\\Component\\Console\\CommandLoader\\ContainerCommandLoader",
        &["Symfony\\Component\\Console\\CommandLoader\\CommandLoaderInterface"],
    ),
    (
        "Symfony\\Component\\Form\\CacheWarmer\\TypeInfoFormTypeGuesserCacheWarmer",
        &["Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface"],
    ),
    (
        "Symfony\\Component\\HttpKernel\\CacheWarmer\\SerializeControllerResultCacheWarmer",
        &["Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface"],
    ),
    (
        "Symfony\\Component\\Messenger\\Handler\\HandlerDescriptor",
        &[],
    ),
    (
        "Symfony\\Component\\PropertyInfo\\CacheWarmer\\PropertyInfoCacheWarmer",
        &["Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface"],
    ),
    (
        "Symfony\\Component\\PropertyInfo\\PropertyInfoCacheExtractor",
        &[
            "Symfony\\Component\\PropertyInfo\\PropertyInfoExtractorInterface",
            "Symfony\\Component\\PropertyInfo\\PropertyInitializableExtractorInterface",
        ],
    ),
];

/// Declares, for a kernel with recorded classes, the classes that PHP
/// had not loaded when it recorded them: its autoloader loads them at
/// their first use, and here they come from the `FrameworkBundle`'s
/// `run_time_classes`. A class that the recording has stays as it is.
pub fn declare_later_classes(registry: &mut ClassRegistry, run_time_classes: &ClassRegistry) {
    for (class, interfaces) in LATER_CLASSES {
        if registry.class(class).is_some() {
            continue;
        }
        let Some(class) = run_time_classes.class(class) else {
            continue;
        };
        for interface in *interfaces {
            if registry.class(interface).is_none() {
                registry.add_class(ClassMetadata::interface(interface));
            }
        }
        registry.add_class((*class).clone().with_interfaces(interfaces));
    }
}
