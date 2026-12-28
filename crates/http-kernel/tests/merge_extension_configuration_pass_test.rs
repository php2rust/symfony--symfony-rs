//! Tests/DependencyInjection/MergeExtensionConfigurationPassTest.php.
//! Names and assertions are PHPUnit's. `AcmeFooBundle` is an
//! [`AbstractBundle`] over a Rust subclass declared in upstream's fixture
//! file, whose PHP imports (`Resources/config/definition.php` and
//! `services.php`) are Rust ports registered under their paths; the test
//! skips with a note when upstream/ is not fetched.
//!
//! Upstream: symfony/http-kernel Tests/DependencyInjection/MergeExtensionConfigurationPassTest.php Tests/Fixtures/AcmeFooBundle/AcmeFooBundle.php
//! Upstream: symfony/http-kernel Tests/Fixtures/AcmeFooBundle/Resources/config/definition.php Tests/Fixtures/AcmeFooBundle/Resources/config/services.php

use std::path::PathBuf;
use std::sync::PoisonError;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::bundle::AbstractBundle;
use php2rs_rustfony_http_kernel::dependency_injection::MergeExtensionConfigurationPass;
use symfony_config::Error as ConfigError;
use symfony_config::definition::configurator::definition_configurator::CLASS as CONFIGURATOR;
use symfony_config::definition::loader::{DefinitionCallable, DefinitionFile};
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_config::resource::FileResource;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::{
    ConfigurableExtensionInterface, Extension, ExtensionInterface,
};
use symfony_dependency_injection::kernel::{AbstractBundleSubclass, BundleInterface as _};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{
    ConfigCallable, IgnoreErrors, PhpFile, SharedContainer,
};
use symfony_dependency_injection::parameter_bag::ParameterBag;

/// `LoadedExtension` and `NotLoadedExtension`: `load()` registers a
/// service.
pub struct TestExtension {
    base: Extension,
    service: &'static str,
}

impl TestExtension {
    pub fn loaded() -> Self {
        Self {
            base: Extension::new(
                "Symfony\\Component\\HttpKernel\\Tests\\DependencyInjection\\LoadedExtension",
            ),
            service: "loaded.foo",
        }
    }

    pub fn not_loaded() -> Self {
        Self {
            base: Extension::new(
                "Symfony\\Component\\HttpKernel\\Tests\\DependencyInjection\\NotLoadedExtension",
            ),
            service: "not_loaded.bar",
        }
    }
}

impl ExtensionInterface for TestExtension {
    fn class(&self) -> &str {
        self.base.class()
    }

    fn load(&self, _configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        container.register(self.service, None)?;
        Ok(())
    }

    fn get_alias(&self) -> String {
        self.base.get_alias().unwrap_or_default()
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_processed_configs(&self) -> Option<Vec<PhpArray>> {
        Some(self.base.get_processed_configs())
    }
}

#[allow(deprecated, reason = "the deprecated class is the one under test")]
fn pass(extensions: &[&str]) -> MergeExtensionConfigurationPass {
    MergeExtensionConfigurationPass::new(extensions.iter().map(ToString::to_string).collect())
}

#[test]
fn testAutoloadMainExtension() {
    let mut container = ContainerBuilder::new();
    container.register_extension(std::sync::Arc::new(TestExtension::loaded()));
    container.register_extension(std::sync::Arc::new(TestExtension::not_loaded()));
    container
        .load_from_extension("loaded", Some(PhpArray::new()))
        .unwrap();

    let mut config_pass = pass(&["loaded", "not_loaded"]);
    config_pass.process(&mut container).unwrap();

    assert!(container.has_definition("loaded.foo"));
    assert!(container.has_definition("not_loaded.bar"));
}

/// `Tests/Fixtures/AcmeFooBundle`, realpath'd as PHP's `__DIR__`, when
/// upstream/ is fetched.
fn acme_foo_dir() -> Option<String> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/http-kernel/Tests/Fixtures/AcmeFooBundle");
    let real = dir
        .is_dir()
        .then(|| FileResource::new(dir.to_string_lossy().as_bytes()).ok())
        .flatten();
    if real.is_none() {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
    }
    real.map(|real| String::from_utf8_lossy(real.get_resource()).into_owned())
}

/// `AcmeFooBundle extends AbstractBundle`.
pub struct AcmeFooBundle {
    pub dir: String,
}

impl AcmeFooBundle {
    /// The paths the bundle's `Resources/config/<file>` is located at.
    fn paths(&self, file: &str) -> Vec<String> {
        let sep = std::path::MAIN_SEPARATOR;
        vec![
            format!("{}/Resources/config/{file}", self.dir),
            format!("{}{sep}Resources/config/{file}", self.dir),
        ]
    }
}

impl ConfigurableInterface for AcmeFooBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
            .root_node()
            .children()
            .scalar_node("foo")?
            .default_value(Value::from("bar"))?
            .end()
            .end();
        definition.import("Resources/config/definition.php", None, false)
    }

    fn file_name(&self) -> Vec<u8> {
        format!("{}/AcmeFooBundle.php", self.dir).into_bytes()
    }

    /// `Resources/config/definition.php`.
    fn definition_files(&self) -> Vec<(Vec<u8>, DefinitionFile)> {
        self.paths("definition.php")
            .into_iter()
            .map(|path| {
                let file = DefinitionFile::callable(DefinitionCallable::new(
                    &[(Some(CONFIGURATOR), "definition")],
                    |arguments| {
                        let definition = arguments[0].as_configurator().unwrap();
                        definition
                            .root_node()
                            .children()
                            .scalar_node("ping")?
                            .default_value(Value::from("pong"))?
                            .end()
                            .end();
                        Ok(())
                    },
                ));
                (path.into_bytes(), file)
            })
            .collect()
    }
}

impl ConfigurableExtensionInterface for AcmeFooBundle {
    fn prepend_extension(
        &self,
        _container: &ContainerConfigurator,
        builder: &SharedContainer,
    ) -> Result<()> {
        builder
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .prepend_extension_config("loaded", php_array! { "bar" => "baz" });
        Ok(())
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        container: &ContainerConfigurator,
        _builder: &SharedContainer,
    ) -> Result<()> {
        container
            .parameters()
            .set("acme_foo.config", Value::Array(config.clone()))?;
        container
            .services()?
            .set(Some("acme_foo.foo"), Some("stdClass"))?;
        container.import(
            "Resources/config/services.php",
            None,
            IgnoreErrors::Bool(false),
            &Value::Null,
        )
    }

    /// `Resources/config/services.php`.
    fn php_files(&self) -> Vec<(String, PhpFile)> {
        self.paths("services.php")
            .into_iter()
            .map(|path| {
                let file = PhpFile::callable(ConfigCallable::new(|arguments| {
                    arguments
                        .configurator
                        .services()?
                        .set(Some("acme_foo.bar"), Some("stdClass"))?;
                    Ok(())
                }));
                (path, file)
            })
            .collect()
    }
}

impl AbstractBundleSubclass for AcmeFooBundle {}

#[test]
fn testFooBundle() {
    let Some(dir) = acme_foo_dir() else {
        return;
    };
    let bundle = AbstractBundle::new(
        "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\AcmeFooBundle\\AcmeFooBundle",
        AcmeFooBundle { dir },
    );

    let mut parameters = PhpArray::new();
    parameters.insert(Key::from("kernel.environment"), Value::from("test"));
    parameters.insert(
        Key::from("kernel.build_dir"),
        Value::from(std::env::temp_dir().to_string_lossy().as_ref()),
    );
    let mut container =
        ContainerBuilder::with_parameter_bag(ParameterBag::new(&parameters).unwrap());
    container.register_extension(std::sync::Arc::new(TestExtension::loaded()));
    container.register_extension(bundle.get_container_extension().unwrap().unwrap());

    let mut config_pass = pass(&["loaded", "acme_foo"]);
    config_pass.process(&mut container).unwrap();

    assert_eq!(
        vec![
            Value::from(php_array! { "bar" => "baz" }),
            Value::from(PhpArray::new()),
        ],
        container.get_extension_config("loaded"),
        "->prependExtension() prepends an extension config"
    );
    assert!(
        container.has_definition("acme_foo.foo"),
        "->loadExtension() registers a service"
    );
    assert!(
        container.has_definition("acme_foo.bar"),
        "->loadExtension() imports a service"
    );
    assert!(
        container.has_parameter("acme_foo.config"),
        "->loadExtension() sets a parameter"
    );
    assert_eq!(
        Value::Array(php_array! { "foo" => "bar", "ping" => "pong" }),
        container.get_parameter("acme_foo.config").unwrap(),
        "->loadConfiguration() defines and loads configurations"
    );
}
