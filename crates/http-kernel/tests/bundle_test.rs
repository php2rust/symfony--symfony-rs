//! Tests/Bundle/BundleTest.php. Names and assertions are PHPUnit's. The
//! fixture bundles are [`Bundle`]s over Rust subclasses; the class
//! `ExtensionPresentBundle\DependencyInjection\ExtensionPresentExtension`
//! is a Rust extension the subclass creates, as `class_exists()` and `new`
//! find it in PHP.
//!
//! testBundleAsCompilerPass needs a bundle that is a compiler pass, which
//! the kernel does not register.
//!
//! Upstream: symfony/http-kernel Tests/Bundle/BundleTest.php Tests/Fixtures/ExtensionPresentBundle/ExtensionPresentBundle.php
//! Upstream: symfony/http-kernel Tests/Fixtures/ExtensionPresentBundle/DependencyInjection/ExtensionPresentExtension.php

use std::sync::Arc;

use php_value::PhpArray;
use symfony_console::application::Application;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_http_kernel::bundle::{Bundle, BundleInterface as _, BundleSubclass};

const FIXTURES: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\";

/// `ExtensionPresentExtension extends Extension`: `load()` does nothing.
pub struct ExtensionPresentExtension(Extension);

impl ExtensionInterface for ExtensionPresentExtension {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn load(&self, _configs: &[PhpArray], _container: &mut ContainerBuilder) -> Result<()> {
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
