//! Tests/Compiler/ValidateEnvPlaceholdersPassTest.php at
//! symfony/dependency-injection v8.2.3. Names and assertions are
//! PHPUnit's. `EnvExtension` is a Rust extension standing for the
//! `Extension` subclass; `EnvConfiguration` and
//! `ConfigurationWithArrayNodeRequiringOneElement` are config trees.
//! An exception class is checked by its class name.
//!
//! testDiscardedEnvInConfig's `compile()` is `support::compile()`
//! (nothing is autowired), with `support::EnvProcessor` reading env vars.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/ValidateEnvPlaceholdersPassTest.php
#![allow(non_snake_case, clippy::unwrap_used, clippy::too_many_lines)]

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::compiler::{
    CompilerPassInterface, MergeExtensionConfigurationPass, RegisterEnvVarProcessorsPass,
    ValidateEnvPlaceholdersPass,
};
use php2rs_rustfony_dependency_injection::container_builder::EnvFormat;
use php2rs_rustfony_dependency_injection::extension::ExtensionInterface;
use php2rs_rustfony_dependency_injection::loader::from_config_error;
use php2rs_rustfony_dependency_injection::{ContainerBuilder, Error, ErrorKind, Result};
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::definition::{ConfigurationInterface, Processor};

use crate::support;

const INVALID_CONFIGURATION: &str =
    "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException";
const INVALID_TYPE: &str =
    "Symfony\\Component\\Config\\Definition\\Exception\\InvalidTypeException";

/// `EnvConfiguration`.
struct EnvConfiguration;

impl ConfigurationInterface for EnvConfiguration {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        let tree_builder = TreeBuilder::new("env_extension")?;
        tree_builder
            .get_root_node()
            .children()
            .scalar_node("scalar_node")?
            .end()
            .scalar_node("scalar_node_not_empty")?
            .cannot_be_empty()?
            .end()
            .scalar_node("scalar_node_not_empty_validated")?
            .cannot_be_empty()?
            .validate()
            .always_then(Ok)
            .end()?
            .end()
            .integer_node("int_node")?
            .end()
            .float_node("float_node")?
            .end()
            .boolean_node("bool_node")?
            .end()
            .array_node("array_node", None)?
            .before_normalization()
            .if_true_with(|value| !matches!(value, Value::Array(_)))
            .then(|value| Ok(Value::Array(php_array!["child_node" => value])))
            .end()?
            .before_normalization()
            .if_array()
            .then(|v| {
                let Value::Array(mut v) = v else {
                    return Ok(v);
                };
                let key = php2rs_compatibility_tools::value::array::Key::from("bool_force_cast");
                if let Some(cast) = v.get(&key).filter(|c| !c.is_null()) {
                    let cast = Value::Bool(cast.is_truthy());
                    v.insert(key, cast);
                }
                Ok(Value::Array(v))
            })
            .end()?
            .children()
            .scalar_node("child_node")?
            .end()
            .boolean_node("bool_force_cast")?
            .end()
            .integer_node("int_unset_at_zero")?
            .validate()
            .if_true_with(|value| matches!(value, Value::Int(0)))
            .then_unset()
            .end()?
            .end()
            .end()
            .end()
            .array_node("simple_array_node", None)?
            .end()
            .enum_node("enum_node")?
            .values(vec![Value::from("a"), Value::from("b")])?
            .end()
            .variable_node("variable_node")?
            .end()
            .scalar_node("string_node")?
            .validate()
            .if_true_with(|value| {
                !matches!(value, Value::String(_))
                    || matches!(value, Value::String(s) if s.as_bytes() == b"fail")
            })
            .then_invalid("%s is not a valid string")
            .end()?
            .end()
            .end();

        Ok(tree_builder)
    }
}

/// `ConfigurationWithArrayNodeRequiringOneElement`.
struct ConfigurationWithArrayNodeRequiringOneElement;

impl ConfigurationInterface for ConfigurationWithArrayNodeRequiringOneElement {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        let tree_builder = TreeBuilder::new("env_extension")?;
        tree_builder
            .get_root_node()
            .children()
            .array_node("nodes", None)?
            .is_required()?
            .requires_at_least_one_element()
            .scalar_prototype()?
            .end()
            .end()
            .end();

        Ok(tree_builder)
    }
}

/// `EnableableConfiguration`.
struct EnableableConfiguration;

impl ConfigurationInterface for EnableableConfiguration {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        let tree_builder = TreeBuilder::new("env_extension")?;
        tree_builder
            .get_root_node()
            .children()
            .array_node("section", None)?
            .can_be_enabled(None)?
            .end()
            .end();

        Ok(tree_builder)
    }
}

/// `ConfigurationWithInlinedEnvVars`.
struct ConfigurationWithInlinedEnvVars;

impl ConfigurationInterface for ConfigurationWithInlinedEnvVars {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        let is_local = |v: &Value| matches!(v, Value::String(s) if s.as_bytes().starts_with(b"http://localhost/"));
        let tree_builder = TreeBuilder::new("env_extension")?;
        tree_builder
            .get_root_node()
            .children()
            .scalar_node("level")?
            .attribute("resolves_at_compile_time", true)
            .end()
            .enum_node("mode")?
            .attribute("resolves_at_compile_time", true)
            .values(vec![Value::from("fast"), Value::from("safe")])?
            .validate()
            .if_true_with(|v| matches!(v, Value::String(s) if s.as_bytes() == b"fast"))
            .then_invalid("Not that fast.")
            .end()?
            .end()
            .scalar_node("url")?
            .attribute("resolves_at_compile_time", true)
            .validate()
            .if_true_with(move |v| !is_local(v))
            .then_invalid("Not a local URL.")
            .end()?
            .end()
            .scalar_node("dynamic")?
            .end()
            .array_node("locales", None)?
            .attribute("resolves_at_compile_time", true)
            .scalar_prototype()?
            .end()
            .end()
            .end();

        Ok(tree_builder)
    }
}

/// `EnvExtension`.
struct EnvExtension {
    configuration: fn() -> Box<dyn ConfigurationInterface>,
    config: Mutex<Option<PhpArray>>,
    processed: Mutex<Vec<PhpArray>>,
}

impl EnvExtension {
    fn new() -> Self {
        Self {
            configuration: || Box::new(EnvConfiguration),
            config: Mutex::new(None),
            processed: Mutex::new(Vec::new()),
        }
    }

    fn with_configuration(configuration: fn() -> Box<dyn ConfigurationInterface>) -> Self {
        Self {
            configuration,
            ..Self::new()
        }
    }

    fn get_config(&self) -> Value {
        Value::Array(self.config.lock().unwrap().clone().unwrap())
    }
}

impl ExtensionInterface for EnvExtension {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\EnvExtension"
    }

    fn load(&self, configs: &[Value], _container: &mut ContainerBuilder) -> Result<()> {
        if configs.iter().all(|config| !config.is_truthy()) {
            return Ok(());
        }

        let configs = PhpArray::list(configs.iter().cloned());
        let processed = Processor::new()
            .process_configuration((self.configuration)().as_ref(), &configs)
            .map_err(|e| from_config_error(&e))?;
        self.processed.lock().unwrap().push(processed.clone());
        *self.config.lock().unwrap() = Some(processed);
        Ok(())
    }

    fn get_alias(&self) -> String {
        "env_extension".to_string()
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_processed_configs(&self) -> Option<Vec<PhpArray>> {
        Some(std::mem::take(&mut *self.processed.lock().unwrap()))
    }

    fn get_configuration(
        &self,
        _config: &[Value],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some((self.configuration)())
    }
}

fn do_process(container: &mut ContainerBuilder) -> Result<()> {
    MergeExtensionConfigurationPass::new().process(container)?;
    RegisterEnvVarProcessorsPass.process(container)?;
    ValidateEnvPlaceholdersPass::new().process(container)
}

fn register(container: &mut ContainerBuilder) -> Arc<EnvExtension> {
    let ext = Arc::new(EnvExtension::new());
    container.register_extension(ext.clone());
    ext
}

fn resolved(container: &mut ContainerBuilder, ext: &EnvExtension) -> Value {
    container
        .resolve_env_placeholders(ext.get_config(), &EnvFormat::Placeholder, None)
        .unwrap()
}

#[track_caller]
fn assert_same(expected: &Value, actual: &Value) {
    assert!(
        expected.identical(actual),
        "expected {expected:?}, got {actual:?}"
    );
}

#[track_caller]
fn assert_error(e: &Error, class: &str, message: &str) {
    // expectException() is `instanceof`: InvalidTypeException extends
    // InvalidConfigurationException.
    let actual = e.class();
    assert!(
        actual == class || class == INVALID_CONFIGURATION && actual == INVALID_TYPE,
        "{actual}"
    );
    assert_eq!(message, e.message());
}

#[test]
fn testEnvsAreValidatedInConfig() {
    let mut container = ContainerBuilder::new();
    container.set_parameter("env(NULLED)", Value::Null).unwrap();
    container.set_parameter("env(FLOATISH)", "3.2").unwrap();
    let ext = register(&mut container);
    let expected = php_array![
        "scalar_node" => "%env(NULLED)%",
        "scalar_node_not_empty" => "%env(FLOATISH)%",
        "int_node" => "%env(int:FOO)%",
        "float_node" => "%env(float:BAR)%",
        "string_node" => "%env(UNDEFINED)%",
    ];
    container.prepend_extension_config("env_extension", expected.clone());

    do_process(&mut container).unwrap();

    assert_same(&Value::Array(expected), &resolved(&mut container, &ext));
}

#[test]
fn testDefaultEnvIsValidatedInConfig() {
    let mut container = ContainerBuilder::new();
    container.set_parameter("env(STRING)", "fail").unwrap();
    register(&mut container);
    container.prepend_extension_config(
        "env_extension",
        php_array!["string_node" => "%env(STRING)%"],
    );

    let e = do_process(&mut container).unwrap_err();
    assert_error(
        &e,
        INVALID_CONFIGURATION,
        "Invalid configuration for path \"env_extension.string_node\": \"fail\" is not a valid string",
    );
}

#[test]
fn testDefaultEnvWithoutPrefixIsValidatedInConfig() {
    let mut container = ContainerBuilder::new();
    container.set_parameter("env(FLOATISH)", 3.2).unwrap();
    register(&mut container);
    container.prepend_extension_config(
        "env_extension",
        php_array!["float_node" => "%env(FLOATISH)%"],
    );

    let e = do_process(&mut container).unwrap_err();
    assert!(e.is(&ErrorKind::Runtime));
    assert_eq!(
        "The default value of an env() parameter must be a string or null, but \"float\" given to \"env(FLOATISH)\".",
        e.message()
    );
}

#[test]
fn testDefaultProcessorWithScalarNode() {
    let mut container = ContainerBuilder::new();
    container.set_parameter("parameter_int", 12134).unwrap();
    container.set_parameter("env(FLOATISH)", 4.2).unwrap();
    let ext = register(&mut container);
    let expected = php_array!["scalar_node" => "%env(default:parameter_int:FLOATISH)%"];
    container.prepend_extension_config("env_extension", expected.clone());

    do_process(&mut container).unwrap();
    assert_same(&Value::Array(expected), &resolved(&mut container, &ext));
}

#[test]
fn testDefaultProcessorAndAnotherProcessorWithScalarNode() {
    let mut container = ContainerBuilder::new();
    container.set_parameter("parameter_int", 12134).unwrap();
    container
        .set_parameter("env(JSON)", "{ \"foo\": \"bar\" }")
        .unwrap();
    register(&mut container);
    container.prepend_extension_config(
        "env_extension",
        php_array!["scalar_node" => "%env(default:parameter_int:json:JSON)%"],
    );

    let e = do_process(&mut container).unwrap_err();
    assert_error(
        &e,
        INVALID_TYPE,
        "Invalid type for path \"env_extension.scalar_node\". Expected one of \"bool\", \"int\", \"float\", \"string\", but got one of \"int\", \"array\".",
    );
}

#[test]
fn testEnvsAreValidatedInConfigWithInvalidPlaceholder() {
    let mut container = ContainerBuilder::new();
    register(&mut container);
    container.prepend_extension_config(
        "env_extension",
        php_array!["bool_node" => "%env(const:BAZ)%"],
    );

    let e = do_process(&mut container).unwrap_err();
    assert_error(
        &e,
        INVALID_TYPE,
        "Invalid type for path \"env_extension.bool_node\". Expected \"bool\", but got one of \"bool\", \"int\", \"float\", \"string\", \"array\".",
    );
}

#[test]
fn testInvalidEnvInConfig() {
    let mut container = ContainerBuilder::new();
    register(&mut container);
    container
        .prepend_extension_config("env_extension", php_array!["int_node" => "%env(json:FOO)%"]);

    let e = do_process(&mut container).unwrap_err();
    assert_error(
        &e,
        INVALID_TYPE,
        "Invalid type for path \"env_extension.int_node\". Expected \"int\", but got \"array\".",
    );
}

#[test]
fn testNulledEnvInConfig() {
    let mut container = ContainerBuilder::new();
    container.set_parameter("env(NULLED)", Value::Null).unwrap();
    register(&mut container);
    container.prepend_extension_config("env_extension", php_array!["int_node" => "%env(NULLED)%"]);

    let e = do_process(&mut container).unwrap_err();
    assert_eq!(INVALID_TYPE, e.class());
    // expectExceptionMessageMatches('/^Invalid type for path "env_extension\.int_node"\. Expected "?int"?, but got (NULL|"null")\.$/')
    let message = e.message();
    assert!(
        [
            "Invalid type for path \"env_extension.int_node\". Expected \"int\", but got \"null\".",
            "Invalid type for path \"env_extension.int_node\". Expected int, but got NULL.",
            "Invalid type for path \"env_extension.int_node\". Expected \"int\", but got NULL.",
            "Invalid type for path \"env_extension.int_node\". Expected int, but got \"null\".",
        ]
        .contains(&message.as_str()),
        "{message}"
    );
}

#[test]
fn testValidateEnvOnMerge() {
    let mut container = ContainerBuilder::new();
    let ext = register(&mut container);
    container.prepend_extension_config(
        "env_extension",
        php_array!["int_node" => "%env(int:const:FOO)%", "bool_node" => true],
    );
    container.prepend_extension_config(
        "env_extension",
        php_array![
            "int_node" => "%env(int:BAR)%",
            "bool_node" => "%env(bool:int:BAZ)%",
            "scalar_node" => "%env(BAZ)%",
        ],
    );

    do_process(&mut container).unwrap();

    let expected = php_array![
        "int_node" => "%env(int:const:FOO)%",
        "bool_node" => true,
        "scalar_node" => "%env(BAZ)%",
    ];

    assert_same(&Value::Array(expected), &resolved(&mut container, &ext));
}

#[test]
fn testConcatenatedEnvInConfig() {
    let mut container = ContainerBuilder::new();
    let ext = register(&mut container);
    let expected = "foo %env(BAR)% baz";
    container.prepend_extension_config("env_extension", php_array!["scalar_node" => expected]);

    do_process(&mut container).unwrap();

    assert_same(
        &Value::Array(php_array!["scalar_node" => expected]),
        &resolved(&mut container, &ext),
    );
}

#[test]
fn testSurroundedEnvInConfig() {
    let mut container = ContainerBuilder::new();
    let ext = register(&mut container);
    let expected = "foo%env(BAR)%baz";
    container.prepend_extension_config("env_extension", php_array!["scalar_node" => expected]);

    do_process(&mut container).unwrap();

    assert_same(
        &Value::Array(php_array!["scalar_node" => expected]),
        &resolved(&mut container, &ext),
    );
}

#[test]
fn testEnvIsIncompatibleWithArrayNode() {
    let mut container = ContainerBuilder::new();
    register(&mut container);
    container.prepend_extension_config(
        "env_extension",
        php_array!["simple_array_node" => "%env(json:FOO)%"],
    );

    let e = do_process(&mut container).unwrap_err();
    assert_error(
        &e,
        INVALID_CONFIGURATION,
        "A dynamic value is not compatible with a \"Symfony\\Component\\Config\\Definition\\ArrayNode\" node type at path \"env_extension.simple_array_node\".",
    );
}

#[test]
fn testNormalizedEnvIsCompatibleWithArrayNode() {
    let mut container = ContainerBuilder::new();
    let ext = register(&mut container);
    let expected = "%env(CHILD)%";
    container.prepend_extension_config("env_extension", php_array!["array_node" => expected]);

    do_process(&mut container).unwrap();

    assert_same(
        &Value::Array(
            php_array!["array_node" => Value::Array(php_array!["child_node" => expected])],
        ),
        &resolved(&mut container, &ext),
    );
}

#[test]
fn testEnvIsNotUnset() {
    let mut container = ContainerBuilder::new();
    let ext = register(&mut container);
    let expected = php_array![
        "array_node" => Value::Array(php_array!["int_unset_at_zero" => "%env(int:CHILD)%"])
    ];
    container.prepend_extension_config("env_extension", expected.clone());

    do_process(&mut container).unwrap();

    assert_same(&Value::Array(expected), &resolved(&mut container, &ext));
}

#[test]
fn testEmptyEnvWhichCannotBeEmptyForScalarNode() {
    let mut container = ContainerBuilder::new();
    let ext = register(&mut container);
    let expected = php_array!["scalar_node_not_empty" => "%env(SOME)%"];
    container.prepend_extension_config("env_extension", expected.clone());

    do_process(&mut container).unwrap();

    assert_same(&Value::Array(expected), &resolved(&mut container, &ext));
}

#[test]
fn testEmptyEnvWhichCannotBeEmptyForScalarNodeWithValidation() {
    let mut container = ContainerBuilder::new();
    register(&mut container);
    container.prepend_extension_config(
        "env_extension",
        php_array!["scalar_node_not_empty_validated" => "%env(SOME)%"],
    );

    let e = do_process(&mut container).unwrap_err();
    assert_error(
        &e,
        INVALID_CONFIGURATION,
        "The path \"env_extension.scalar_node_not_empty_validated\" cannot contain an environment variable when empty values are not allowed by definition and are validated.",
    );
}

#[test]
fn testPartialEnvWhichCannotBeEmptyForScalarNode() {
    let mut container = ContainerBuilder::new();
    let ext = register(&mut container);
    let expected = php_array!["scalar_node_not_empty_validated" => "foo %env(SOME)% bar"];
    container.prepend_extension_config("env_extension", expected.clone());

    do_process(&mut container).unwrap();

    assert_same(&Value::Array(expected), &resolved(&mut container, &ext));
}

#[test]
fn testEnvWithVariableNode() {
    let mut container = ContainerBuilder::new();
    let ext = register(&mut container);
    let expected = php_array!["variable_node" => "%env(SOME)%"];
    container.prepend_extension_config("env_extension", expected.clone());

    do_process(&mut container).unwrap();

    assert_same(&Value::Array(expected), &resolved(&mut container, &ext));
}

#[test]
fn testEmptyConfigFromMoreThanOneSource() {
    let mut container = ContainerBuilder::new();
    let ext = Arc::new(EnvExtension {
        configuration: || Box::new(ConfigurationWithArrayNodeRequiringOneElement),
        ..EnvExtension::new()
    });
    container.register_extension(ext);
    container
        .load_from_extension("env_extension", Some(PhpArray::new()))
        .unwrap();

    do_process(&mut container).unwrap();
}

#[test]
fn testDiscardedEnvInConfig() {
    let mut container = ContainerBuilder::new();
    container.set_env_var_resolver(Arc::new(support::EnvProcessor::new()));
    container.set_parameter("env(BOOLISH)", "1").unwrap();
    container
        .set_parameter("boolish", "%env(BOOLISH)%")
        .unwrap();
    container.register_extension(Arc::new(EnvExtension::new()));
    container.prepend_extension_config(
        "env_extension",
        php_array!["array_node" => php_array!["bool_force_cast" => "%boolish%"]],
    );

    support::compile(&mut container, true).unwrap();

    assert_same(
        &Value::from("1"),
        &container.get_parameter("boolish").unwrap(),
    );
}

/// A container that reads `$_ENV` from `env`, with the extension of
/// `ConfigurationWithInlinedEnvVars` and its `config`.
fn inlining(env: &[(&str, &str)], config: PhpArray) -> (ContainerBuilder, Arc<EnvExtension>) {
    let resolver = support::EnvProcessor::new();
    for (name, value) in env {
        resolver.set_env(name, value);
    }
    let mut container = ContainerBuilder::new();
    container.set_env_var_resolver(Arc::new(resolver));
    let ext = Arc::new(EnvExtension::with_configuration(|| {
        Box::new(ConfigurationWithInlinedEnvVars)
    }));
    container.register_extension(ext.clone());
    container.prepend_extension_config("env_extension", config);
    (container, ext)
}

/// `$ext->getConfig()[$name]`.
fn option(config: &Value, name: &str) -> Value {
    config
        .as_array()
        .unwrap()
        .get(&php2rs_compatibility_tools::value::array::Key::from(name))
        .unwrap()
        .clone()
}

#[test]
fn testEnvVarsAreInlinedBeforeTheExtensionIsLoaded() {
    let (mut container, ext) = inlining(
        &[("STATIC_LEVEL", "notice")],
        php_array![
            "level" => "%env(STATIC_LEVEL)%",
            "dynamic" => "%env(STATIC_LEVEL)%",
        ],
    );

    MergeExtensionConfigurationPass::new()
        .process(&mut container)
        .unwrap();

    let config = ext.get_config();
    assert_same(&Value::from("notice"), &option(&config, "level"));
    let dynamic = option(&config, "dynamic").to_php_string().unwrap();
    assert!(dynamic.as_bytes().starts_with(b"env_"));
}

#[test]
fn testInlinedEnvVarsCanUseACast() {
    let (mut container, ext) = inlining(
        &[("STATIC_LOCALES", "en,fr")],
        php_array!["locales" => "%env(csv:STATIC_LOCALES)%"],
    );

    do_process(&mut container).unwrap();

    assert_same(
        &Value::Array(php_array!["en", "fr"]),
        &option(&ext.get_config(), "locales"),
    );
}

#[test]
fn testInliningAnUndefinedEnvVarReportsTheOption() {
    let (mut container, _) = inlining(&[], php_array!["level" => "%env(UNDEFINED_STATIC)%"]);

    let e = do_process(&mut container).unwrap_err();
    assert!(e.instance_of("RuntimeException"), "{e:?}");
    assert_eq!(
        "The value of the configuration option \"env_extension.level\" must be known when the container is compiled: Environment variable not found: \"UNDEFINED_STATIC\".",
        e.message()
    );
}

#[test]
fn testInlinedEnvVarsAreValidatedByTheirValue() {
    let (mut container, ext) = inlining(
        &[("INLINED_MODE", "safe")],
        php_array!["mode" => "%env(INLINED_MODE)%"],
    );

    do_process(&mut container).unwrap();

    assert_same(&Value::from("safe"), &option(&ext.get_config(), "mode"));
}

#[test]
fn testInlinedEnvVarsInsideAStringAreValidatedByTheirValue() {
    let (mut container, ext) = inlining(
        &[("INLINED_HOST", "localhost")],
        php_array!["url" => "http://%env(INLINED_HOST)%/api"],
    );

    do_process(&mut container).unwrap();

    assert_same(
        &Value::from("http://localhost/api"),
        &option(&ext.get_config(), "url"),
    );
}

#[test]
fn testInlinedEnvVarsAreRejectedByTheirValue() {
    let (mut container, _) = inlining(
        &[("INLINED_MODE", "fast")],
        php_array!["mode" => "%env(INLINED_MODE)%"],
    );

    let e = do_process(&mut container).unwrap_err();
    assert_eq!(INVALID_CONFIGURATION, e.class());
    assert!(e.message().contains("Not that fast."), "{}", e.message());
}

#[test]
fn testOverriddenValuesOfInlinedEnvVarsAreNotResolved() {
    let (mut container, ext) = inlining(&[], php_array!["level" => "%env(UNDEFINED_STATIC)%"]);
    container
        .load_from_extension("env_extension", Some(php_array!["level" => "debug"]))
        .unwrap();

    do_process(&mut container).unwrap();

    assert_same(&Value::from("debug"), &option(&ext.get_config(), "level"));
}

#[test]
fn testInlinedEnvVarsAreReportedByTheirNameInTheProcessedConfig() {
    let (mut container, _) = inlining(
        &[
            ("REPORTED_LEVEL", "notice"),
            ("REPORTED_DYNAMIC", "whatever"),
        ],
        php_array![
            "level" => "%env(REPORTED_LEVEL)%",
            "dynamic" => "%env(REPORTED_DYNAMIC)%",
        ],
    );

    let mut pass = ValidateEnvPlaceholdersPass::new();
    MergeExtensionConfigurationPass::new()
        .process(&mut container)
        .unwrap();
    RegisterEnvVarProcessorsPass
        .process(&mut container)
        .unwrap();
    pass.process(&mut container).unwrap();

    let config = pass
        .get_extension_config()
        .get("env_extension")
        .unwrap()
        .clone();
    let config = container
        .resolve_env_placeholders(Value::Array(config), &EnvFormat::Placeholder, None)
        .unwrap();
    assert_same(
        &Value::from("%env(REPORTED_LEVEL)%"),
        &option(&config, "level"),
    );
    assert_same(
        &Value::from("%env(REPORTED_DYNAMIC)%"),
        &option(&config, "dynamic"),
    );
}

#[test]
fn testTheEnabledNodeOfAnEnableableSectionInlinesItsEnvVar() {
    let resolver = support::EnvProcessor::new();
    resolver.set_env("SECTION_ENABLED", "false");
    let mut container = ContainerBuilder::new();
    container.set_env_var_resolver(Arc::new(resolver));
    let ext = Arc::new(EnvExtension::with_configuration(|| {
        Box::new(EnableableConfiguration)
    }));
    container.register_extension(ext.clone());
    container.prepend_extension_config(
        "env_extension",
        php_array!["section" => php_array!["enabled" => "%env(bool:SECTION_ENABLED)%"]],
    );

    do_process(&mut container).unwrap();

    assert_same(
        &Value::Bool(false),
        &option(&option(&ext.get_config(), "section"), "enabled"),
    );
}

/// `ResolvingEnvExtension`.
struct ResolvingEnvExtension;

impl ExtensionInterface for ResolvingEnvExtension {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\ResolvingEnvExtension"
    }

    fn load(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        let level = container.resolve_env_placeholders(
            option(&configs[0], "level"),
            &EnvFormat::Resolve,
            None,
        )?;
        container.set_parameter("resolved_level", level)
    }

    fn get_alias(&self) -> String {
        "resolving_env_extension".to_string()
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_processed_configs(&self) -> Option<Vec<PhpArray>> {
        Some(Vec::new())
    }
}

#[test]
fn testEnvVarsResolvedAtCompileTimeAreLogged() {
    let (mut container, _) = inlining(
        &[("LOGGED_LEVEL", "notice")],
        php_array![
            "level" => "%env(LOGGED_LEVEL)%",
            "dynamic" => "%env(LOGGED_LEVEL)%",
        ],
    );
    container.register_extension(Arc::new(ResolvingEnvExtension));
    container.prepend_extension_config(
        "resolving_env_extension",
        php_array!["level" => "%env(LOGGED_LEVEL)%"],
    );

    MergeExtensionConfigurationPass::new()
        .process(&mut container)
        .unwrap();

    let pass = "Symfony\\Component\\DependencyInjection\\Compiler\\MergeExtensionConfigurationPass";
    assert_eq!(
        [
            format!(
                "{pass}: Inlined env var \"%env(LOGGED_LEVEL)%\" into option \"env_extension.level\"."
            ),
            format!(
                "{pass}: Inlined env var \"%env(LOGGED_LEVEL)%\" while loading extension \"resolving_env_extension\"."
            ),
        ]
        .as_slice(),
        container.get_compiler().get_log()
    );
}
