//! Tests/Bundle/BundleTest.php. Names and assertions are PHPUnit's. The
//! fixture bundles are [`Bundle`]s over Rust subclasses; the class
//! `ExtensionPresentBundle\DependencyInjection\ExtensionPresentExtension`
//! is a Rust extension the subclass creates, as `class_exists()` and `new`
//! find it in PHP.
//!
//! In testBundleAsCompilerPass, `BundleAsCompilerPassBundle`'s
//! `CompilerPassInterface` side is a separate pass object the bundle's
//! subclass returns, and the anonymous kernel a [`KernelSubclass`] named
//! as PHP names it.
//!
//! Upstream: symfony/http-kernel Tests/Bundle/BundleTest.php Tests/Fixtures/ExtensionPresentBundle/ExtensionPresentBundle.php
//! Upstream: symfony/http-kernel Tests/Fixtures/BundleCompilerPass/BundleAsCompilerPassBundle.php
//! Upstream: symfony/http-kernel Tests/Fixtures/ExtensionPresentBundle/DependencyInjection/ExtensionPresentExtension.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_http_kernel::bundle::{
    AbstractBundle, Bundle, BundleInterface as _, BundleSubclass,
};
use php2rs_rustfony_http_kernel::kernel::{AppKernel, Kernel, KernelSubclass};
use symfony_config::definition::configurator::DefinitionConfigurator;
use symfony_config::definition::{ConfigurableInterface, Error as ConfigError};
use symfony_config::loader::LoaderInterface;
use symfony_console::application::Application;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::{
    ConfigurableExtensionInterface, Extension, ExtensionInterface,
};
use symfony_dependency_injection::kernel::{
    AbstractBundleSubclass, AbstractKernel, BundleInterface as BaseBundleInterface,
    KernelInterface as _,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dotenv::Globals;

const FIXTURES: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\";

/// `ExtensionPresentExtension extends Extension`: `load()` does nothing.
pub struct ExtensionPresentExtension(Extension);

impl ExtensionInterface for ExtensionPresentExtension {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn load(&self, _configs: &[Value], _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn get_alias(&self) -> String {
        self.0.get_alias().unwrap_or_default()
    }

    fn is_extension(&self) -> bool {
        true
    }
}

/// The bundles of the test: `ExtensionPresentBundle` (whose extension
/// class exists), and `NamedBundle`, `GuessedNameBundle` and the
/// anonymous `Bundle` (declared in the test, with none).
pub struct Subject {
    file: String,
    extension_present: bool,
}

impl BundleSubclass for Subject {
    fn file_name(&self) -> String {
        self.file.clone()
    }

    /// `class_exists($class) ? new $class() : null`.
    fn create_container_extension(
        bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        let class = bundle.get_container_extension_class();
        Ok(bundle.subject().extension_present.then(|| {
            Arc::new(ExtensionPresentExtension(Extension::new(class)))
                as Arc<dyn ExtensionInterface>
        }))
    }
}

fn test_bundle(class: &str) -> Bundle<Subject> {
    Bundle::new(
        format!("Symfony\\Component\\HttpKernel\\Tests\\Bundle\\{class}"),
        Subject {
            file: concat!(env!("CARGO_MANIFEST_DIR"), "/Tests/Bundle/BundleTest.php").to_owned(),
            extension_present: false,
        },
    )
}

#[test]
fn testGetContainerExtension() {
    let bundle = Bundle::new(
        format!("{FIXTURES}ExtensionPresentBundle\\ExtensionPresentBundle"),
        Subject {
            file: concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/Tests/Fixtures/ExtensionPresentBundle/ExtensionPresentBundle.php"
            )
            .to_owned(),
            extension_present: true,
        },
    );

    assert_eq!(
        format!("{FIXTURES}ExtensionPresentBundle\\DependencyInjection\\ExtensionPresentExtension"),
        bundle.get_container_extension().unwrap().unwrap().class()
    );
}

#[test]
fn testBundleNameIsGuessedFromClass() {
    let bundle = test_bundle("GuessedNameBundle");

    assert_eq!(
        "Symfony\\Component\\HttpKernel\\Tests\\Bundle",
        bundle.get_namespace()
    );
    assert_eq!("GuessedNameBundle", bundle.get_name());
}

#[test]
fn testBundleNameCanBeExplicitlyProvided() {
    // public function __construct() { $this->name = 'ExplicitlyNamedBundle'; }
    let bundle = test_bundle("NamedBundle").with_name("ExplicitlyNamedBundle");

    assert_eq!("ExplicitlyNamedBundle", bundle.get_name());
    assert_eq!(
        "Symfony\\Component\\HttpKernel\\Tests\\Bundle",
        bundle.get_namespace()
    );
    assert_eq!("ExplicitlyNamedBundle", bundle.get_name());
}

#[test]
#[expect(deprecated, reason = "the test of the deprecation")]
fn testRegisterCommandsIsDeprecated() {
    // new class extends Bundle {}
    let bundle = test_bundle("BundleTest@anonymous");

    let ((), deprecations) = symfony_deprecation_contracts::collect(|| {
        bundle.register_commands(&Application::new("UNKNOWN", "UNKNOWN"));
    });

    assert_eq!(
        vec![
            "Since symfony/http-kernel 8.1: The \"Symfony\\Component\\HttpKernel\\Bundle\\Bundle::registerCommands()\" method is deprecated, use the #[AsCommand] attribute or the \"console.command\" service tag instead of overriding this method"
        ],
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message).into_owned())
            .collect::<Vec<_>>()
    );
}

// ---- testBundleAsCompilerPass ----

const BUNDLE_AS_COMPILER_PASS_BUNDLE: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\BundleCompilerPass\\BundleAsCompilerPassBundle";

/// `BundleAsCompilerPassBundle extends AbstractBundle implements
/// CompilerPassInterface`.
struct BundleAsCompilerPassBundle;

impl ConfigurableInterface for BundleAsCompilerPassBundle {
    fn configure(
        &self,
        _definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        format!(
            "{}/../../upstream/symfony/http-kernel/Tests/Fixtures/BundleCompilerPass/BundleAsCompilerPassBundle.php",
            env!("CARGO_MANIFEST_DIR")
        )
        .into_bytes()
    }
}

impl ConfigurableExtensionInterface for BundleAsCompilerPassBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        _config: &PhpArray,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }
}

impl AbstractBundleSubclass for BundleAsCompilerPassBundle {
    fn compiler_pass(&self) -> Option<Pass> {
        Some(Pass::new(BundleAsCompilerPass))
    }
}

/// The bundle's `process()`.
struct BundleAsCompilerPass;

impl CompilerPassInterface for BundleAsCompilerPass {
    fn class(&self) -> &str {
        BUNDLE_AS_COMPILER_PASS_BUNDLE
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        container
            .register("foo", Some("stdClass"))?
            .set_public(true);
        Ok(())
    }
}

/// The test's anonymous `Kernel`.
struct BundleAsCompilerPassKernel {
    class: String,
    classes: Arc<ClassRegistry>,
}

impl BundleAsCompilerPassKernel {
    fn new() -> Self {
        let class = format!(
            "Symfony\\Component\\HttpKernel\\Kernel@anonymous\0{}/../../upstream/symfony/http-kernel/Tests/Bundle/BundleTest.php:55$0",
            env!("CARGO_MANIFEST_DIR")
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

impl KernelSubclass for BundleAsCompilerPassKernel {
    fn class(&self) -> &str {
        &self.class
    }

    fn register_bundles(
        &self,
        _kernel: &AppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BaseBundleInterface>>> {
        Ok(vec![Arc::new(AbstractBundle::new(
            BUNDLE_AS_COMPILER_PASS_BUNDLE,
            BundleAsCompilerPassBundle,
        ))])
    }

    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        _container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        Ok(())
    }

    /// `sys_get_temp_dir().'/bundle_as_compiler_pass'`.
    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(format!(
            "{}/bundle_as_compiler_pass",
            std::env::temp_dir().to_string_lossy()
        ))
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

#[test]
fn testBundleAsCompilerPass() {
    let kernel = AbstractKernel::with_globals(
        "test",
        true,
        Kernel::wrap(BundleAsCompilerPassKernel::new()),
        Arc::new(Mutex::new(Globals::default())),
    )
    .unwrap();

    kernel.boot().unwrap();

    assert!(kernel.get_container().unwrap().has("foo"));
}
