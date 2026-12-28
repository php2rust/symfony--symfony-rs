//! Tests/Kernel/AbstractBundleTest.php. Names and assertions are
//! PHPUnit's. The fixture bundles (declared in the test file, so their
//! class file is `Tests/Kernel/AbstractBundleTest.php`) are
//! [`AbstractBundle`]s over Rust subclasses.
//!
//! Upstream: symfony/dependency-injection Tests/Kernel/AbstractBundleTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_dependency_injection::container::Container;
use php2rs_rustfony_dependency_injection::container_builder::ContainerBuilder;
use php2rs_rustfony_dependency_injection::container_interface::ContainerInterface;
use php2rs_rustfony_dependency_injection::exception::Result;
use php2rs_rustfony_dependency_injection::extension::ConfigurableExtensionInterface;
use php2rs_rustfony_dependency_injection::kernel::bundle_extension::CLASS as BUNDLE_EXTENSION;
use php2rs_rustfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, BundleInterface,
};
use php2rs_rustfony_dependency_injection::loader::SharedContainer;
use php2rs_rustfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};

const NS: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Kernel\\";

/// `__DIR__`: upstream's Tests/Kernel, wherever it would be.
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/Tests/Kernel");

/// The fixture subclasses: `FooBarBundle`, `ExplicitlyNamedBundle`,
/// `LoadExtensionBundle` and `BuildBundle`, which differ in the methods
/// they override.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fixture {
    FooBar,
    ExplicitlyNamed,
    LoadExtension,
    Build,
}

impl ConfigurableInterface for Fixture {
    fn configure(
        &self,
        _definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        format!("{DIR}/AbstractBundleTest.php").into_bytes()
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
        if *self == Self::LoadExtension {
            builder
                .lock()
                .unwrap()
                .set_parameter("load_extension.called", true)?;
        }
        Ok(())
    }
}

impl AbstractBundleSubclass for Fixture {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        if *self == Self::Build {
            container.set_parameter("build.called", true)?;
        }
        Ok(())
    }
}

fn bundle(fixture: Fixture) -> AbstractBundle<Fixture> {
    let class = match fixture {
        Fixture::FooBar => "FooBarBundle",
        Fixture::ExplicitlyNamed => "ExplicitlyNamedBundle",
        Fixture::LoadExtension => "LoadExtensionBundle",
        Fixture::Build => "BuildBundle",
    };
    let bundle = AbstractBundle::new(format!("{NS}{class}"), fixture);
    match fixture {
        // public function __construct() { $this->name = 'CustomName'; }
        Fixture::ExplicitlyNamed => bundle.with_name("CustomName"),
        _ => bundle,
    }
}

#[test]
fn testGetNameIsGuessedFromClass() {
    let bundle = bundle(Fixture::FooBar);

    assert_eq!("FooBarBundle", bundle.get_name());
}

#[test]
fn testGetNameExplicit() {
    let bundle = bundle(Fixture::ExplicitlyNamed);

    assert_eq!("CustomName", bundle.get_name());
}

#[test]
fn testGetPath() {
    let bundle = bundle(Fixture::FooBar);

    // AbstractBundle assumes modern directory structure: dirname($file, 2)
    assert_eq!(
        php2rs_compatibility_tools::value::path::dirname_str(DIR),
        bundle.get_path()
    );
}

#[test]
fn testGetContainerExtension() {
    let bundle = bundle(Fixture::FooBar);
    let extension = bundle.get_container_extension().unwrap().unwrap();

    assert_eq!(BUNDLE_EXTENSION, extension.class());
    assert_eq!("foo_bar", extension.get_alias());
}

#[test]
fn testGetContainerExtensionIsCached() {
    let bundle = bundle(Fixture::FooBar);

    assert!(Arc::ptr_eq(
        &bundle.get_container_extension().unwrap().unwrap(),
        &bundle.get_container_extension().unwrap().unwrap()
    ));
}

#[test]
fn testSetContainer() {
    let bundle = bundle(Fixture::FooBar);
    let container: Arc<dyn ContainerInterface> = Container::new(None);

    bundle.set_container(Some(container));
    bundle.set_container(None);

    // No assertion needed; verifies no error is thrown
    assert!(bundle.container().is_none());
}

#[test]
fn testLoadExtensionHookIsCalled() {
    let bundle = bundle(Fixture::LoadExtension);
    let extension = bundle.get_container_extension().unwrap().unwrap();

    let mut container = ContainerBuilder::new();
    container
        .set_parameter("kernel.environment", "test")
        .unwrap();
    extension.load(&[], &mut container).unwrap();

    assert!(container.has_parameter("load_extension.called"));
}

#[test]
fn testBuildHook() {
    let bundle = bundle(Fixture::Build);
    let mut container = ContainerBuilder::new();
    bundle.build(&mut container).unwrap();

    assert!(container.has_parameter("build.called"));
}
