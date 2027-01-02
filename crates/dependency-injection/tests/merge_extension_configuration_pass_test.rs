//! Tests/Compiler/MergeExtensionConfigurationPassTest.php at
//! symfony/dependency-injection v8.2.3. Names and assertions are
//! PHPUnit's. The fixture extensions are Rust extensions
//! ([`TestExtension`]) standing for `Extension` subclasses: their
//! `processConfiguration()` runs symfony-config's `Processor` and keeps
//! the processed configs; `FooConfiguration` and `TestCccConfiguration`
//! are config trees. PHPUnit's mocks are counters and closures.
//!
//! Ported with a change: testUnserializableExtensionDefinitionReplacedByUserDefinition
//! puts a `stdClass` object where upstream puts a closure (the port does
//! not serialize the definition, so no value is unserializable).
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/MergeExtensionConfigurationPassTest.php
#![allow(
    non_snake_case,
    clippy::unwrap_used,
    clippy::too_many_lines,
    clippy::disallowed_names,
    clippy::type_complexity,
    clippy::needless_pass_by_value,
    clippy::unnecessary_literal_bound
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use php2rs_rustfony_dependency_injection::compiler::{
    CompilerPassInterface, MergeExtensionConfigurationPass,
};
use php2rs_rustfony_dependency_injection::container_builder::EnvFormat;
use php2rs_rustfony_dependency_injection::expression_language::Provider;
use php2rs_rustfony_dependency_injection::extension::ExtensionInterface;
use php2rs_rustfony_dependency_injection::loader::configurator::ContainerConfigurator;
use php2rs_rustfony_dependency_injection::loader::{
    PhpFileLoader, UndefinedExtensionHandler, YamlFileLoader, shared,
};
use php2rs_rustfony_dependency_injection::{
    ContainerBuilder, Error, ErrorKind, ParameterBag, Result,
};
use symfony_config::FileLocator;
use symfony_config::definition::builder::{ExprType, TreeBuilder};
use symfony_config::definition::{ConfigurationInterface, Processor};
use symfony_config::loader::LoaderInterface;
use symfony_config::resource::FileResource;
use symfony_expression_language::{ExpressionFunction, ExpressionFunctionProvider};

use crate::loader_support;

const NS: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\";

type LoadFn = fn(&TestExtension, &[Value], &mut ContainerBuilder) -> Result<()>;

/// An `Extension` subclass of the test file.
struct TestExtension {
    class: String,
    alias: &'static str,
    /// `getConfiguration()`: the tree of the configuration class it returns.
    configuration: Option<(&'static str, fn() -> TreeBuilder)>,
    load: LoadFn,
    is_extension: bool,
    processed: Mutex<Vec<PhpArray>>,
    get_configuration_calls: AtomicUsize,
    load_calls: AtomicUsize,
}

impl TestExtension {
    fn new(short: &str, alias: &'static str, load: LoadFn) -> Self {
        Self {
            class: format!("{NS}{short}"),
            alias,
            configuration: None,
            load,
            is_extension: true,
            processed: Mutex::new(Vec::new()),
            get_configuration_calls: AtomicUsize::new(0),
            load_calls: AtomicUsize::new(0),
        }
    }

    fn with_configuration(mut self, class: &'static str, tree: fn() -> TreeBuilder) -> Self {
        self.configuration = Some((class, tree));
        self
    }

    /// `processConfiguration($this->getConfiguration(...), $configs)`.
    fn process_configuration(
        &self,
        configs: &[Value],
        container: &mut ContainerBuilder,
    ) -> Result<PhpArray> {
        self.get_configuration_class(configs, container);
        let (_, tree) = self.configuration.unwrap();
        let tree = tree().build_tree().map_err(config_error)?;
        let configs = PhpArray::list(configs.iter().cloned());
        let processed = Processor::new()
            .process(&tree, &configs)
            .map_err(config_error)?;
        self.processed.lock().unwrap().push(processed.clone());
        Ok(processed)
    }
}

fn config_error(e: symfony_config::definition::Error) -> Error {
    Error::new(
        ErrorKind::Other(format!("{:?}", e.class())),
        String::from_utf8_lossy(e.get_message()).into_owned(),
    )
}

impl ExtensionInterface for TestExtension {
    fn class(&self) -> &str {
        &self.class
    }

    fn load(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        self.load_calls.fetch_add(1, Ordering::SeqCst);
        (self.load)(self, configs, container)
    }

    fn get_alias(&self) -> String {
        self.alias.to_string()
    }

    fn is_extension(&self) -> bool {
        self.is_extension
    }

    fn get_processed_configs(&self) -> Option<Vec<PhpArray>> {
        self.is_extension
            .then(|| std::mem::take(&mut *self.processed.lock().unwrap()))
    }

    fn get_configuration_class(
        &self,
        _config: &[Value],
        _container: &mut ContainerBuilder,
    ) -> Option<String> {
        self.get_configuration_calls.fetch_add(1, Ordering::SeqCst);
        self.configuration.map(|(class, _)| format!("{NS}{class}"))
    }

    fn get_configuration(
        &self,
        _config: &[Value],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        self.get_configuration_calls.fetch_add(1, Ordering::SeqCst);
        self.configuration
            .map(|(_, tree)| -> Box<dyn ConfigurationInterface> { Box::new(Configuration(tree)) })
    }
}

/// A configuration class, by its `getConfigTreeBuilder()`.
struct Configuration(fn() -> TreeBuilder);

impl ConfigurationInterface for Configuration {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        Ok((self.0)())
    }
}

/// `FooConfiguration`.
fn foo_configuration() -> TreeBuilder {
    let tree_builder = TreeBuilder::new("foo").unwrap();
    tree_builder
        .get_root_node()
        .children()
        .scalar_node("bar")
        .unwrap()
        .end()
        .scalar_node("baz")
        .unwrap()
        .end()
        .boolean_node("bool_node")
        .unwrap()
        .end()
        .end();
    tree_builder
}

/// `TestCccConfiguration`.
fn test_ccc_configuration() -> TreeBuilder {
    let tree_builder = TreeBuilder::new("test_ccc").unwrap();
    tree_builder
        .get_root_node()
        .children()
        .boolean_node("bool_node")
        .unwrap()
        .end()
        .end();
    tree_builder
}

/// `FooExtension::load()`.
fn foo_load(
    extension: &TestExtension,
    configs: &[Value],
    container: &mut ContainerBuilder,
) -> Result<()> {
    let config = extension.process_configuration(configs, container)?;

    if let Some(baz) = config.get(&Key::from("baz"))
        && !baz.is_null()
    {
        container.get_parameter_bag().get("env(BOZ)")?;
        container.resolve_env_placeholders(baz.clone(), &EnvFormat::Placeholder, None)?;
    }

    if let Some(bar) = config.get(&Key::from("bar"))
        && !bar.is_null()
    {
        container
            .register("foo.bar", Some("stdClass"))?
            .set_arguments(PhpArray::list([bar.clone()]));
    }

    container.set_parameter("foo.param", "ccc")
}

fn foo_extension() -> TestExtension {
    TestExtension::new("FooExtension", "foo", foo_load)
        .with_configuration("FooConfiguration", foo_configuration)
}

/// `TestCccExtension`.
fn test_ccc_extension() -> TestExtension {
    TestExtension::new(
        "TestCccExtension",
        "test_ccc",
        |extension, configs, container| {
            extension.process_configuration(configs, container)?;
            Ok(())
        },
    )
    .with_configuration("TestCccConfiguration", test_ccc_configuration)
}

/// `RawConfigExtension`.
fn raw_config_extension() -> TestExtension {
    TestExtension::new(
        "RawConfigExtension",
        "raw_config",
        |_, configs, container| {
            let value = configs[0]
                .as_array()
                .and_then(|config| config.get(&Key::from("bool_node")))
                .cloned()
                .unwrap_or_default();
            container.set_parameter("raw_config.bool_node", value)
        },
    )
}

fn register(container: &mut ContainerBuilder, extension: TestExtension) -> Arc<TestExtension> {
    let extension = Arc::new(extension);
    container.register_extension(extension.clone());
    extension
}

fn env_placeholder_names(container: &ContainerBuilder) -> Vec<String> {
    container
        .get_parameter_bag()
        .get_env_placeholders()
        .keys()
        .map(String::from)
        .collect()
}

#[test]
fn testExtensionLoadGetAMergeExtensionConfigurationContainerBuilderInstance() {
    let mut extension = foo_extension();
    extension.load = |_, _, container| {
        // isInstanceOf(MergeExtensionConfigurationContainerBuilder::class)
        assert_eq!(
            Some(format!("{NS}FooExtension").as_str()),
            container.merge_extension_class()
        );
        Ok(())
    };

    let mut container = ContainerBuilder::with_parameter_bag(ParameterBag::default());
    let extension = register(&mut container, extension);
    container.prepend_extension_config("foo", PhpArray::new());

    let mut pass = MergeExtensionConfigurationPass::new();
    pass.process(&mut container).unwrap();
    assert_eq!(1, extension.load_calls.load(Ordering::SeqCst));
}

#[test]
fn testExtensionConfigurationIsTrackedByDefault() {
    // `file!()` uses `\\` on Windows: take the file name portably.
    let name = std::path::Path::new(file!()).file_name().unwrap();
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(name)
        .to_string_lossy()
        .into_owned();
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class(&format!("{NS}FooExtension")).with_file(&file));
    registry.add_class(ClassMetadata::class(&format!("{NS}FooConfiguration")).with_file(&file));

    let mut container = ContainerBuilder::with_parameter_bag(ParameterBag::default());
    container.set_class_registry(Arc::new(registry));
    let extension = register(&mut container, foo_extension());
    container.prepend_extension_config("foo", php_array!["bar" => true]);

    let mut pass = MergeExtensionConfigurationPass::new();
    pass.process(&mut container).unwrap();

    assert_eq!(3, extension.get_configuration_calls.load(Ordering::SeqCst));
    // `new FileResource(__FILE__)`: the same real path as PHP's realpath().
    let expected = FileResource::new(file.as_bytes()).unwrap();
    assert!(
        container
            .get_resources()
            .iter()
            .any(|r| r.to_string() == expected.get_resource()),
        "assertContainsEquals(new FileResource(__FILE__))"
    );
}

#[test]
fn testOverriddenEnvsAreMerged() {
    let mut container = ContainerBuilder::new();
    register(&mut container, foo_extension());
    container.prepend_extension_config("foo", php_array!["bar" => "%env(FOO)%"]);
    container.prepend_extension_config(
        "foo",
        php_array!["bar" => "%env(BAR)%", "baz" => "%env(BAZ)%"],
    );

    let mut pass = MergeExtensionConfigurationPass::new();
    pass.process(&mut container).unwrap();

    assert_eq!(vec!["BAZ", "FOO"], env_placeholder_names(&container));
    let counters: Vec<(String, i64)> = container
        .get_env_counters()
        .iter()
        .map(|(k, v)| (k.to_string(), *v))
        .collect();
    assert_eq!(
        vec![("BAZ".to_string(), 1), ("FOO".to_string(), 0)],
        counters
    );
}

#[test]
fn testEnvOfExtensionDefinitionReplacedByUserDefinitionIsCounted() {
    let mut container = ContainerBuilder::new();
    register(&mut container, foo_extension());
    container.prepend_extension_config("foo", php_array!["bar" => "%env(FOO)%"]);
    container.register("foo.bar", Some("ArrayObject")).unwrap();

    MergeExtensionConfigurationPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        Some("ArrayObject".to_string()),
        container.get_definition("foo.bar").unwrap().class()
    );
    let counters: Vec<(String, i64)> = container
        .get_env_counters()
        .iter()
        .map(|(k, v)| (k.to_string(), *v))
        .collect();
    assert_eq!(vec![("FOO".to_string(), 1)], counters);
}

#[test]
fn testEnvOfExtensionDefinitionReplacedByUserAliasIsCounted() {
    let mut container = ContainerBuilder::new();
    register(&mut container, foo_extension());
    container.prepend_extension_config("foo", php_array!["bar" => "%env(FOO)%"]);
    container.register("mock", Some("ArrayObject")).unwrap();
    container.set_alias("foo.bar", "mock").unwrap();

    MergeExtensionConfigurationPass::new()
        .process(&mut container)
        .unwrap();

    assert!(!container.has_definition("foo.bar"));
    let counters: Vec<(String, i64)> = container
        .get_env_counters()
        .iter()
        .map(|(k, v)| (k.to_string(), *v))
        .collect();
    assert_eq!(vec![("FOO".to_string(), 1)], counters);
}

#[test]
fn testUnserializableExtensionDefinitionReplacedByUserDefinition() {
    let mut extension = TestExtension::new(
        "ClosureArgumentExtension",
        "closure_argument",
        |_, _, container| {
            container
                .register("closure_argument", Some("stdClass"))?
                .set_arguments(PhpArray::list([StdClass::object(PhpArray::new())]));
            Ok(())
        },
    );
    extension.is_extension = false;

    let mut container = ContainerBuilder::new();
    register(&mut container, extension);
    container.prepend_extension_config("closure_argument", PhpArray::new());
    container
        .register("closure_argument", Some("ArrayObject"))
        .unwrap();

    MergeExtensionConfigurationPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        Some("ArrayObject".to_string()),
        container
            .get_definition("closure_argument")
            .unwrap()
            .class()
    );
}

#[test]
fn testEnvOverriddenInPreviousExtensionIsTrackedWhenReused() {
    let mut container = ContainerBuilder::new();
    register(&mut container, foo_extension());
    register(&mut container, test_ccc_extension());
    container.prepend_extension_config("foo", php_array!["bool_node" => false]);
    container.prepend_extension_config("foo", php_array!["bool_node" => "%env(bool:FOO)%"]);
    container.prepend_extension_config("test_ccc", php_array!["bool_node" => "%env(bool:FOO)%"]);

    MergeExtensionConfigurationPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(vec!["bool:FOO"], env_placeholder_names(&container));
}

#[test]
fn testEnvOverriddenInPreviousExtensionIsTrackedWhenReusedWithoutProcessConfiguration() {
    let mut container = ContainerBuilder::new();
    register(&mut container, foo_extension());
    register(&mut container, raw_config_extension());
    container.prepend_extension_config("foo", php_array!["bool_node" => false]);
    container.prepend_extension_config("foo", php_array!["bool_node" => "%env(bool:FOO)%"]);
    container.prepend_extension_config("raw_config", php_array!["bool_node" => "%env(bool:FOO)%"]);

    MergeExtensionConfigurationPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(vec!["bool:FOO"], env_placeholder_names(&container));
}

#[test]
fn testProcessedEnvsAreIncompatibleWithResolve() {
    let mut container = ContainerBuilder::new();
    register(
        &mut container,
        TestExtension::new("BarExtension", "bar", |_, _, container| {
            container.resolve_env_placeholders(
                Value::from("%env(int:FOO)%"),
                &EnvFormat::Resolve,
                None,
            )?;
            Ok(())
        }),
    );
    container.prepend_extension_config("bar", PhpArray::new());

    let e = MergeExtensionConfigurationPass::new()
        .process(&mut container)
        .unwrap_err();
    assert!(e.is(&ErrorKind::Runtime));
    assert_eq!(
        "Using a cast in \"env(int:FOO)\" is incompatible with resolution at compile time in \"Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\BarExtension\". The logic in the extension should be moved to a compiler pass, or an env parameter with no cast should be used instead.",
        e.message()
    );
}

#[test]
fn testThrowingExtensionsGetMergedBag() {
    let mut container = ContainerBuilder::new();
    register(
        &mut container,
        TestExtension::new("ThrowingExtension", "throwing", |_, _, _| {
            Err(Error::new(
                ErrorKind::Other("Exception".to_string()),
                "here",
            ))
        })
        .with_configuration("FooConfiguration", foo_configuration),
    );
    container.prepend_extension_config("throwing", php_array!["bar" => "%env(FOO)%"]);

    let mut pass = MergeExtensionConfigurationPass::new();
    match pass.process(&mut container) {
        Ok(()) => panic!("An exception should have been thrown."),
        Err(e) => assert_eq!("here", e.message()),
    }

    assert_eq!(vec!["FOO"], env_placeholder_names(&container));
}

#[test]
fn testMissingParameterIncludesExtension() {
    let mut container = ContainerBuilder::new();
    register(&mut container, foo_extension());
    container.prepend_extension_config("foo", php_array!["foo" => "%missing_parameter%"]);

    let mut pass = MergeExtensionConfigurationPass::new();
    match pass.process(&mut container) {
        Ok(()) => panic!("An exception should have been thrown."),
        Err(e) => {
            assert!(e.is(&ErrorKind::ParameterNotFound));
            assert_eq!(
                "You have requested a non-existent parameter \"missing_parameter\" while loading extension \"foo\".",
                e.message()
            );
        }
    }
}

#[test]
fn testReuseEnvPlaceholderGeneratedByPreviousExtension() {
    let mut container = ContainerBuilder::new();
    register(&mut container, foo_extension());
    register(&mut container, test_ccc_extension());
    container.prepend_extension_config("foo", php_array!["bool_node" => "%env(bool:MY_ENV_VAR)%"]);
    container.prepend_extension_config(
        "test_ccc",
        php_array!["bool_node" => "%env(bool:MY_ENV_VAR)%"],
    );

    MergeExtensionConfigurationPass::new()
        .process(&mut container)
        .unwrap();
}

/// `createStub(ExpressionFunctionProviderInterface::class)`.
struct ProviderStub;

impl ExpressionFunctionProvider for ProviderStub {
    fn functions(
        &self,
    ) -> std::result::Result<Vec<ExpressionFunction>, symfony_expression_language::Error> {
        Ok(Vec::new())
    }
}

thread_local! {
    /// `$tmpProviders`.
    static TMP_PROVIDERS: std::cell::RefCell<Vec<Provider>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[test]
fn testExpressionLanguageProviderForwarding() {
    // createMock(ExtensionInterface::class), alias "foo", load() once
    let mut extension = TestExtension::new("ExtensionInterfaceMock", "foo", |_, _, container| {
        TMP_PROVIDERS.with(|providers| {
            *providers.borrow_mut() = container.get_expression_language_providers().to_vec();
        });
        Ok(())
    });
    extension.is_extension = false;

    let provider: Provider = Arc::new(ProviderStub);
    let mut container = ContainerBuilder::with_parameter_bag(ParameterBag::default());
    let extension = register(&mut container, extension);
    let mut config = PhpArray::new();
    config.insert("bar", Value::Bool(true));
    container.prepend_extension_config("foo", config);
    container.add_expression_language_provider(Arc::clone(&provider));

    let mut pass = MergeExtensionConfigurationPass::new();
    pass.process(&mut container).unwrap();

    assert_eq!(1, extension.load_calls.load(Ordering::SeqCst));
    let tmp_providers = TMP_PROVIDERS.with(|providers| providers.borrow().clone());
    assert_eq!(1, tmp_providers.len());
    assert!(Arc::ptr_eq(&provider, &tmp_providers[0]));
}

/// `ShorthandConfiguration`.
fn shorthand_configuration() -> TreeBuilder {
    let tree_builder = TreeBuilder::new("shorthand").unwrap();
    tree_builder
        .get_root_node()
        .accept_and_wrap(&[ExprType::String], Some(b"value"))
        .unwrap()
        .children()
        .scalar_node("value")
        .unwrap()
        .end()
        .end();
    tree_builder
}

/// `ShorthandExtension`.
fn shorthand_extension() -> TestExtension {
    TestExtension::new(
        "ShorthandExtension",
        "shorthand",
        |extension, configs, container| {
            container.set_parameter("shorthand.configs", PhpArray::list(configs.to_vec()))?;
            let config = extension.process_configuration(configs, container)?;
            container.set_parameter("shorthand.config", config)
        },
    )
    .with_configuration("ShorthandConfiguration", shorthand_configuration)
}

/// `AliasingConfiguration`.
fn aliasing_configuration() -> TreeBuilder {
    let tree_builder = TreeBuilder::new("aliasing").unwrap();
    let children = tree_builder
        .get_root_node()
        .fix_xml_config("item", None)
        .children();
    children.scalar_node("own").unwrap().end();
    let alias = |name: &str, extension: &str| {
        children
            .variable_node(name)
            .unwrap()
            .attribute("alias_of", extension)
    };
    alias("target", "target").treat_false_like(php_array!["enabled" => false]);
    alias("items", "target");
    alias("under_scored", "target");
    alias("shorthand", "target")
        .before_normalization()
        .if_string()
        .then(|v| Ok(Value::Array(php_array!["value" => v])))
        .end()
        .unwrap();
    alias("legacy", "target").set_deprecated(
        "symfony/test",
        "1.0",
        "The \"%path%\" configuration is deprecated, use \"target\" instead.",
    );
    alias("notifier", "notifier");
    alias("foo", "foo");
    tree_builder
}

/// `AliasingExtension`.
fn aliasing_extension() -> TestExtension {
    TestExtension::new("AliasingExtension", "aliasing", |_, configs, container| {
        container.set_parameter("aliasing.configs", PhpArray::list(configs.to_vec()))
    })
    .with_configuration("AliasingConfiguration", aliasing_configuration)
}

/// `SelfConfiguringAliasingExtension`: the extension is its own
/// configuration.
fn self_configuring_aliasing_extension() -> TestExtension {
    TestExtension::new(
        "SelfConfiguringAliasingExtension",
        "self_configuring_aliasing",
        |_, _, _| Ok(()),
    )
    .with_configuration("SelfConfiguringAliasingExtension", || {
        let tree_builder = TreeBuilder::new("self_configuring_aliasing").unwrap();
        tree_builder
            .get_root_node()
            .children()
            .variable_node("target")
            .unwrap()
            .attribute("alias_of", "target")
            .end()
            .end();
        tree_builder
    })
}

/// `TargetExtension`.
fn target_extension() -> TestExtension {
    TestExtension::new("TargetExtension", "target", |_, configs, container| {
        container.set_parameter("target.configs", PhpArray::list(configs.to_vec()))
    })
}

/// A container with `AliasingExtension` and `TargetExtension`.
fn aliasing_and_target() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    register(&mut container, aliasing_extension());
    register(&mut container, target_extension());
    container
}

/// `$container->loadFromExtension($extension, $values)`.
fn load(container: &mut ContainerBuilder, extension: &str, values: PhpArray) {
    container
        .load_from_extension(extension, Some(values))
        .unwrap();
}

fn process(container: &mut ContainerBuilder) -> Result<()> {
    MergeExtensionConfigurationPass::new().process(container)
}

#[track_caller]
fn assert_parameter(container: &ContainerBuilder, name: &str, expected: PhpArray) {
    let actual = container.get_parameter(name).unwrap();
    assert!(Value::Array(expected).identical(&actual), "{actual:?}");
}

#[track_caller]
fn assert_unregistered(container: &mut ContainerBuilder, message: &str) {
    let e = process(container).unwrap_err();
    assert!(e.is(&ErrorKind::Logic), "{e:?}");
    assert_eq!(message, e.message());
}

/// `['value' => $value]`.
fn value(value: &str) -> PhpArray {
    php_array!["value" => value]
}

#[test]
fn testExtensionAliasesAreForwardedToTheAliasedExtension() {
    let mut container = aliasing_and_target();
    load(
        &mut container,
        "aliasing",
        php_array!["own" => "first", "target" => value("forwarded first")],
    );
    load(
        &mut container,
        "aliasing",
        php_array!["target" => value("forwarded second")],
    );
    load(&mut container, "target", value("explicit"));
    process(&mut container).unwrap();
    assert_parameter(
        &container,
        "aliasing.configs",
        php_array![php_array!["own" => "first"], PhpArray::new()],
    );
    assert_parameter(
        &container,
        "target.configs",
        php_array![
            value("forwarded first"),
            value("forwarded second"),
            value("explicit")
        ],
    );
    assert!(
        Value::Array(php_array![php_array!["own" => "first"], PhpArray::new()]).identical(
            &Value::Array(PhpArray::list(container.get_extension_config("aliasing")))
        )
    );
}

#[test]
fn testExtensionAliasesAreMergedInLoadOrder() {
    let mut container = aliasing_and_target();
    load(&mut container, "target", value("first"));
    load(
        &mut container,
        "aliasing",
        php_array!["target" => value("second"), "shorthand" => "third"],
    );
    load(&mut container, "target", value("fourth"));
    load(
        &mut container,
        "aliasing",
        php_array!["target" => value("fifth")],
    );
    process(&mut container).unwrap();
    assert_parameter(
        &container,
        "target.configs",
        php_array![
            value("first"),
            value("second"),
            value("third"),
            value("fourth"),
            value("fifth")
        ],
    );
}

#[test]
fn testExtensionAliasesKeepPrependedConfigsFirst() {
    let mut container = aliasing_and_target();
    load(&mut container, "target", value("loaded first"));
    load(
        &mut container,
        "aliasing",
        php_array!["target" => value("loaded second")],
    );
    container
        .prepend_extension_config("aliasing", php_array!["target" => value("prepended first")]);
    container.prepend_extension_config("target", value("prepended second"));
    process(&mut container).unwrap();
    assert_parameter(
        &container,
        "target.configs",
        php_array![
            value("prepended second"),
            value("prepended first"),
            value("loaded first"),
            value("loaded second")
        ],
    );
}

#[test]
fn testExtensionAliasesKeepPrependedValuesThatAreNotArraysFirst() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let mut container = aliasing_and_target();
    load(
        &mut container,
        "aliasing",
        php_array!["target" => value("loaded")],
    );

    let container = shared(container);
    let no_paths = || Arc::new(FileLocator::new(Vec::<String>::new()));
    let configurator = ContainerConfigurator::new(
        container.clone(),
        PhpFileLoader::new(container.clone(), no_paths(), None, false),
        file!(),
        file!(),
        None,
    );
    configurator
        .extension("target", "prepended with the DSL", true)
        .unwrap();

    let loader = YamlFileLoader::new(
        container.clone(),
        Arc::new(FileLocator::new([format!("{fixtures}/yaml")])),
        None,
        true,
    );
    loader
        .load(&Value::from("scalar_target_config.yml"), None)
        .unwrap();

    let mut container = container.lock().unwrap();
    process(&mut container).unwrap();

    assert_parameter(
        &container,
        "target.configs",
        php_array![
            "prepended from a file",
            "prepended with the DSL",
            value("loaded"),
        ],
    );
}

#[test]
fn testExtensionAliasesKeepTheLoadOrderOfMergedConfigs() {
    let mut container = aliasing_and_target();
    load(
        &mut container,
        "aliasing",
        php_array!["target" => value("first")],
    );
    let mut other = ContainerBuilder::new();
    other.prepend_extension_config("target", value("merged"));
    container.merge(&other).unwrap();
    load(
        &mut container,
        "aliasing",
        php_array!["target" => value("last")],
    );
    process(&mut container).unwrap();
    assert_parameter(
        &container,
        "target.configs",
        php_array![value("first"), value("merged"), value("last")],
    );
}

#[test]
fn testExtensionAliasesAreForwardedWhenTheExtensionIsItsOwnConfiguration() {
    let mut container = ContainerBuilder::new();
    register(&mut container, self_configuring_aliasing_extension());
    register(&mut container, target_extension());
    load(
        &mut container,
        "self_configuring_aliasing",
        php_array!["target" => value("forwarded")],
    );
    process(&mut container).unwrap();
    assert_parameter(&container, "target.configs", php_array![value("forwarded")]);
}

#[test]
fn testExtensionAliasesNormalizeTheirValueBeforeForwarding() {
    let mut container = aliasing_and_target();
    load(
        &mut container,
        "aliasing",
        php_array!["target" => Value::Null],
    );
    load(&mut container, "aliasing", php_array!["target" => false]);
    process(&mut container).unwrap();
    assert_parameter(
        &container,
        "target.configs",
        php_array![PhpArray::new(), php_array!["enabled" => false]],
    );
}

#[test]
fn testExtensionAliasesResolveParametersBeforeNormalizing() {
    let mut container = ContainerBuilder::new();
    container.set_parameter("some_bool", false).unwrap();
    container
        .set_parameter("some_config", value("from parameter"))
        .unwrap();
    register(&mut container, aliasing_extension());
    register(&mut container, target_extension());
    load(
        &mut container,
        "aliasing",
        php_array!["target" => "%some_bool%"],
    );
    load(
        &mut container,
        "aliasing",
        php_array!["target" => "%some_config%"],
    );
    process(&mut container).unwrap();
    assert_parameter(
        &container,
        "target.configs",
        php_array![php_array!["enabled" => false], value("from parameter")],
    );
}

#[test]
fn testExtensionAliasesDoNotTrackOverriddenEnvs() {
    let mut container = ContainerBuilder::new();
    register(&mut container, aliasing_extension());
    register(&mut container, foo_extension());
    load(
        &mut container,
        "aliasing",
        php_array!["foo" => php_array!["bar" => "%env(BAR)%", "baz" => "%env(BAZ)%"]],
    );
    load(
        &mut container,
        "aliasing",
        php_array!["foo" => php_array!["bar" => "%env(FOO)%"]],
    );
    process(&mut container).unwrap();
    assert_eq!(vec!["BAZ", "FOO"], env_placeholder_names(&container));
    let counters: Vec<(String, i64)> = container
        .get_env_counters()
        .iter()
        .map(|(k, v)| (k.to_string(), *v))
        .collect();
    assert_eq!(
        vec![("BAZ".to_string(), 1), ("FOO".to_string(), 0)],
        counters
    );
}

#[test]
fn testExtensionAliasesReportTheSourceOfAnUnknownParameter() {
    let mut container = aliasing_and_target();
    load(
        &mut container,
        "aliasing",
        php_array!["target" => "%not_a_parameter%"],
    );
    let e = process(&mut container).unwrap_err();
    assert!(e.is(&ErrorKind::ParameterNotFound), "{e:?}");
    assert!(e.message().contains("aliasing"), "{}", e.message());
}

#[test]
fn testExtensionAliasesCanWrapAScalarShorthand() {
    let mut container = aliasing_and_target();
    load(
        &mut container,
        "aliasing",
        php_array!["shorthand" => "redis://localhost"],
    );
    load(
        &mut container,
        "aliasing",
        php_array!["shorthand" => value("explicit")],
    );
    process(&mut container).unwrap();
    assert_parameter(
        &container,
        "target.configs",
        php_array![value("redis://localhost"), value("explicit")],
    );
}

#[test]
fn testExtensionAliasesAcceptTheHyphenatedSpellingOfTheirKey() {
    let mut container = aliasing_and_target();
    load(
        &mut container,
        "aliasing",
        php_array!["under-scored" => value("hyphenated")],
    );
    process(&mut container).unwrap();
    assert_parameter(
        &container,
        "target.configs",
        php_array![value("hyphenated")],
    );
    assert!(
        Value::Array(php_array![PhpArray::new()]).identical(&Value::Array(PhpArray::list(
            container.get_extension_config("aliasing")
        )))
    );
}

#[test]
fn testExtensionAliasesUseTheXmlRemappingOfTheirParent() {
    let mut container = aliasing_and_target();
    load(
        &mut container,
        "aliasing",
        php_array!["item" => value("single")],
    );
    load(
        &mut container,
        "aliasing",
        php_array!["item" => php_array![value("first"), value("second")]],
    );
    process(&mut container).unwrap();
    assert_parameter(
        &container,
        "target.configs",
        php_array![
            php_array![value("single")],
            php_array![value("first"), value("second")]
        ],
    );
}

#[test]
fn testExtensionAliasesRejectValuesThatAreNotArrays() {
    let mut container = aliasing_and_target();
    load(
        &mut container,
        "aliasing",
        php_array!["target" => "not an array"],
    );
    let e = process(&mut container).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument), "{e:?}");
    assert_eq!(
        "The \"aliasing.target\" configuration must be an array or null, \"string\" given.",
        e.message()
    );
}

#[test]
fn testExtensionAliasesRequireTheAliasedExtension() {
    let mut container = ContainerBuilder::new();
    register(&mut container, aliasing_extension());
    load(
        &mut container,
        "aliasing",
        php_array!["target" => PhpArray::new()],
    );
    assert_unregistered(
        &mut container,
        "The \"aliasing.target\" configuration is handled by the \"target\" extension, which is not registered.",
    );
}

#[test]
fn testExtensionAliasesIgnoreDisabledSectionsOfAnUnregisteredExtension() {
    let mut container = ContainerBuilder::new();
    container.set_parameter("some_bool", false).unwrap();
    register(&mut container, aliasing_extension());
    load(
        &mut container,
        "aliasing",
        php_array!["own" => "first", "target" => false],
    );
    load(
        &mut container,
        "aliasing",
        php_array!["target" => php_array!["enabled" => false, "value" => "ignored"]],
    );
    load(
        &mut container,
        "aliasing",
        php_array!["target" => "%some_bool%"],
    );
    process(&mut container).unwrap();
    assert_parameter(
        &container,
        "aliasing.configs",
        php_array![
            php_array!["own" => "first"],
            PhpArray::new(),
            PhpArray::new()
        ],
    );
}

#[test]
fn testExtensionAliasesOfAnUnregisteredExtensionCanBeDisabledByALaterConfig() {
    let mut container = ContainerBuilder::new();
    register(&mut container, aliasing_extension());
    load(
        &mut container,
        "aliasing",
        php_array!["target" => value("first")],
    );
    load(&mut container, "aliasing", php_array!["target" => false]);
    process(&mut container).unwrap();
    assert_parameter(
        &container,
        "aliasing.configs",
        php_array![PhpArray::new(), PhpArray::new()],
    );
}

#[test]
fn testExtensionAliasesOfAnUnregisteredExtensionCanBeEnabledByALaterConfig() {
    let mut container = ContainerBuilder::new();
    register(&mut container, aliasing_extension());
    load(&mut container, "aliasing", php_array!["target" => false]);
    load(
        &mut container,
        "aliasing",
        php_array!["target" => value("last")],
    );
    assert_unregistered(
        &mut container,
        "The \"aliasing.target\" configuration is handled by the \"target\" extension, which is not registered.",
    );
}

#[test]
fn testAnUnregisteredExtensionOwnedByAComponentNamesThePackageToInstall() {
    let mut container = ContainerBuilder::new();
    UndefinedExtensionHandler::add_packages(&mut container, &[("notifier", "symfony/notifier")])
        .unwrap();
    register(&mut container, aliasing_extension());
    load(
        &mut container,
        "aliasing",
        php_array!["notifier" => PhpArray::new()],
    );
    assert_unregistered(
        &mut container,
        "The \"aliasing.notifier\" configuration is handled by the \"notifier\" extension, which is not registered. Try running \"composer require symfony/notifier\".",
    );
}

#[test]
fn testRootScalarConfigIsWrappedByTheConfigurationTree() {
    let mut container = ContainerBuilder::new();
    register(&mut container, shorthand_extension());
    container.set_extension_config(
        "shorthand",
        php_array!["redis://localhost", value("explicit")]
            .values()
            .cloned()
            .collect(),
    );
    process(&mut container).unwrap();
    assert_parameter(&container, "shorthand.config", value("explicit"));
    assert_parameter(
        &container,
        "shorthand.configs",
        php_array!["redis://localhost", value("explicit")],
    );
}

#[test]
fn testRootScalarConfigIsRejectedWhenTheConfigurationTreeExpectsAnArray() {
    let mut container = ContainerBuilder::new();
    register(&mut container, foo_extension());
    container.set_extension_config(
        "foo",
        php_array!["not an array"].values().cloned().collect(),
    );
    let e = process(&mut container).unwrap_err();
    assert!(e.is(&ErrorKind::Other("InvalidType".to_string())), "{e:?}");
    assert!(
        e.message()
            .contains("Invalid type for path \"foo\". Expected \"array\", but got \"string\""),
        "{}",
        e.message()
    );
}

#[test]
fn testExtensionAliasesLeaveRootValuesThatAreNotArraysAlone() {
    let mut container = aliasing_and_target();
    container.set_extension_config(
        "aliasing",
        php_array!["not an array", php_array!["target" => value("forwarded")]]
            .values()
            .cloned()
            .collect(),
    );
    process(&mut container).unwrap();
    assert_parameter(
        &container,
        "aliasing.configs",
        php_array!["not an array", PhpArray::new()],
    );
    assert_parameter(&container, "target.configs", php_array![value("forwarded")]);
}

#[test]
fn testDeprecatedExtensionAliasesTriggerTheirDeprecation() {
    let mut container = aliasing_and_target();
    load(
        &mut container,
        "aliasing",
        php_array!["legacy" => value("legacy")],
    );
    let (result, deprecations) = symfony_deprecation_contracts::collect(|| process(&mut container));
    result.unwrap();
    let messages: Vec<String> = deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(d.message.as_ref()).into_owned())
        .collect();
    assert_eq!(
        vec![
            "Since symfony/test 1.0: The \"aliasing.legacy\" configuration is deprecated, use \"target\" instead."
        ],
        messages
    );
    assert_parameter(&container, "target.configs", php_array![value("legacy")]);
}
