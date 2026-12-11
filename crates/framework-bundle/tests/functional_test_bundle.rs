//! `FrameworkBundle`'s functional test bundle, `TestBundle`, with its
//! extension (`TestExtension`, alias `test`), the extension's
//! `Configuration` and `CustomConfig`, and the test case `MimeType`'s
//! service `CustomMimeTypeGuesser`.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/Bundle/TestBundle/TestBundle.php Tests/Functional/Bundle/TestBundle/DependencyInjection/TestExtension.php Tests/Functional/Bundle/TestBundle/DependencyInjection/Configuration.php Tests/Functional/Bundle/TestBundle/DependencyInjection/Config/CustomConfig.php Tests/Functional/Bundle/TestBundle/MimeType/CustomMimeTypeGuesser.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{PhpArray, Value, php_array};
use symfony_config::definition::ConfigurationInterface;
use symfony_config::definition::builder::TreeBuilder;
use symfony_dependency_injection::compiler::{CheckTypeDeclarationsPass, Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

/// The namespace of the test bundle.
const NAMESPACE: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\";

/// `TestBundle::class`.
pub const TEST_BUNDLE: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\TestBundle";

/// `CustomMimeTypeGuesser::class`.
pub const CUSTOM_MIME_TYPE_GUESSER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\MimeType\\CustomMimeTypeGuesser";

/// `CustomMimeTypeGuesser::FAKE_MIME_TYPE`.
pub const FAKE_MIME_TYPE: &str = "application/x-test-custom-guesser";

/// Upstream's `Tests/Functional/Bundle/TestBundle/TestBundle.php`, the
/// file the bundle's path comes from.
const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../upstream/symfony/framework-bundle/Tests/Functional/Bundle/TestBundle/TestBundle.php"
);

/// `new CustomMimeTypeGuesser()`: `isGuesserSupported()` is true and
/// `guessMimeType($path)` always gives `FAKE_MIME_TYPE`.
pub fn custom_mime_type_guesser() -> Value {
    ServiceObject::new(CUSTOM_MIME_TYPE_GUESSER)
        .implements(CUSTOM_MIME_TYPE_GUESSER)
        .implements("Symfony\\Component\\Mime\\MimeTypeGuesserInterface")
        .method("isGuesserSupported", |_, _| Ok(Value::Bool(true)))
        .method("guessMimeType", |_, _| Ok(Value::from(FAKE_MIME_TYPE)))
        .into_value()
}

/// `CustomConfig`: `addConfiguration($rootNode)` adds the scalar `custom`
/// and the array `array` with the scalars `child1` and `child2`.
#[derive(Debug, Clone, Copy)]
struct CustomConfig;

/// `Configuration`: the tree `test`, to which the custom config, when
/// there is one, adds its nodes.
struct Configuration {
    custom_config: Option<CustomConfig>,
}

impl ConfigurationInterface for Configuration {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        let tree_builder = TreeBuilder::new("test")?;
        if self.custom_config.is_some() {
            // `$this->customConfig?->addConfiguration($treeBuilder->getRootNode())`
            tree_builder
                .get_root_node()
                .children()
                .scalar_node("custom")?
                .end()
                .array_node("array", None)?
                .children()
                .scalar_node("child1")?
                .end()
                .scalar_node("child2")?
                .end()
                .end()
                .end()
                .end();
        }
        Ok(tree_builder)
    }
}

/// `class TestExtension extends Extension implements
/// PrependExtensionInterface`.
struct TestExtension {
    base: Extension,
    /// `$customConfig`, set by `setCustomConfig()`.
    custom_config: Mutex<Option<CustomConfig>>,
}

impl TestExtension {
    fn new() -> Self {
        Self {
            base: Extension::new(format!("{NAMESPACE}DependencyInjection\\TestExtension")),
            custom_config: Mutex::new(None),
        }
    }

    /// `setCustomConfig($customConfig)`.
    fn set_custom_config(&self, custom_config: CustomConfig) {
        *self
            .custom_config
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(custom_config);
    }

    /// `getConfiguration($config, $container)`: `new
    /// Configuration($this->customConfig)`.
    fn configuration(&self) -> Configuration {
        Configuration {
            custom_config: *self
                .custom_config
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        }
    }
}

impl ExtensionInterface for TestExtension {
    fn class(&self) -> &str {
        self.base.class()
    }

    /// `load($configs, $container)`: processes the configs, keeping
    /// nothing.
    fn load(&self, configs: &[PhpArray], _container: &mut ContainerBuilder) -> Result<()> {
        self.base
            .process_configuration(&self.configuration(), configs)?;
        Ok(())
    }

    fn get_alias(&self) -> String {
        "test".to_owned()
    }

    /// `prepend($container)`: `prependExtensionConfig('test', ['custom' =>
    /// 'foo'])`.
    fn prepend(&self, container: &mut ContainerBuilder) -> Option<Result<()>> {
        container.prepend_extension_config("test", php_array!["custom" => "foo"]);
        Some(Ok(()))
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_processed_configs(&self) -> Option<Vec<PhpArray>> {
        Some(self.base.get_processed_configs())
    }

    fn get_configuration_class(
        &self,
        _config: &[PhpArray],
        _container: &mut ContainerBuilder,
    ) -> Option<String> {
        Some(format!("{NAMESPACE}DependencyInjection\\Configuration"))
    }

    fn get_configuration(
        &self,
        _config: &[PhpArray],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(self.configuration()))
    }
}

/// `class TestBundle extends Bundle`; its extension is the
/// `TestExtension` it holds (`createContainerExtension()` finds that
/// class by name in PHP).
pub struct TestBundle {
    extension: Arc<TestExtension>,
}

impl TestBundle {
    /// `new TestBundle()`.
    pub fn bundle() -> Bundle<Self> {
        Bundle::new(
            TEST_BUNDLE,
            Self {
                extension: Arc::new(TestExtension::new()),
            },
        )
    }
}

impl BundleSubclass for TestBundle {
    fn file_name(&self) -> String {
        FILE.to_owned()
    }

    fn build(bundle: &Bundle<Self>, container: &mut ContainerBuilder) -> Result<()> {
        // `$container->getExtension('test')`: the extension
        // `createContainerExtension()` gave, which the kernel registered.
        container.get_extension("test")?;

        if !container.get_parameter_bag().is_frozen() {
            container.set_parameter("container.build_hash", "test_bundle")?;
            container.set_parameter("container.build_time", php_value::clock::time())?;
            container.set_parameter("container.build_id", "test_bundle")?;
        }

        bundle.subject().extension.set_custom_config(CustomConfig);

        container.add_compiler_pass(
            Pass::new(CheckTypeDeclarationsPass::new(true, Vec::new())),
            PassType::AfterRemoving,
            -100,
        )?;
        Ok(())
    }

    fn create_container_extension(
        bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(bundle.subject().extension.clone()))
    }
}
