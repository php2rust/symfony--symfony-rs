//! Port of `Tests/ValidationBundleTest.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Tests/ValidationBundleTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::bundle::ValidationBundle;
use php2rs_rustfony_validator::constraints::abstract_comparison::ComparisonOptions;
use php2rs_rustfony_validator::constraints::comparisons::{GreaterThan, LessThan};
use php2rs_rustfony_validator::constraints::range::{Range, RangeOptions};
use php2rs_rustfony_validator::dependency_injection::validator_services::ValidatorObject;
use php2rs_rustfony_validator::dependency_injection::{
    RemoveMissingDependenciesPass, register_classes,
};
use php2rs_rustfony_validator::validator::Constraints;
use rstest::rstest;
use symfony_bundle_test::{VarDir, container, reference_id, registry as bundle_registry};
use symfony_clock::MockClock;
use symfony_clock::object::ClockObject;
use symfony_config::definition::dumper::JsonSchemaDumper;
use symfony_config::definition::{Configuration, ConfigurationInterface as _};
use symfony_config::resource::FileResource;
use symfony_dependency_injection::argument::{IteratorArgument, ServiceLocatorArgument};
use symfony_dependency_injection::bundle_support::config;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface as _, MergeExtensionConfigurationPass,
    RemoveMissingDependenciesPass as ContainerRemoveMissingDependenciesPass,
};
use symfony_dependency_injection::container_builder::GlobalsEnvVarResolver;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_dependency_injection::{
    ContainerBuilder, ContainerInterface, Definition, InvalidBehavior, Parameter, Reference, Result,
};
use symfony_yaml::schema::{SchemaValidator, SchemaValidatorInterface as _};

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");
const MOCK_CLOCK: &str = "Symfony\\Component\\Clock\\MockClock";

/// The `framework` extension of the test, which does nothing.
#[derive(Debug)]
struct FrameworkExtension;

impl ExtensionInterface for FrameworkExtension {
    fn load(&self, _configs: &[Value], _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn get_alias(&self) -> String {
        "framework".to_owned()
    }

    fn class(&self) -> &'static str {
        "FrameworkExtension"
    }
}

const ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter";
const PROPERTY_INFO_EXTRACTOR: &str = "Symfony\\Component\\PropertyInfo\\PropertyInfoExtractor";

/// The arguments of `load()`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the parameters of the PHP method"
)]
struct Load {
    debug: bool,
    merge: bool,
    cache: bool,
    profiler: bool,
    project_dir: String,
    framework: Option<PhpArray>,
    env: Vec<(&'static str, &'static str)>,
}

impl Default for Load {
    fn default() -> Self {
        Self {
            debug: false,
            merge: true,
            cache: true,
            profiler: false,
            project_dir: DATA.to_owned(),
            framework: None,
            env: Vec::new(),
        }
    }
}

impl Load {
    /// `load($config, ...)`.
    fn container(self, config: PhpArray) -> ContainerBuilder {
        self.try_container(config)
            .unwrap_or_else(|e| panic!("{}", e.message()))
    }

    fn try_container(self, config: PhpArray) -> Result<ContainerBuilder> {
        let registry = bundle_registry(|registry: &mut ClassRegistry| {
            register_classes(registry);
            symfony_cache::dependency_injection::register_classes(registry);
            symfony_property_info::dependency_injection::register_classes(registry);
            registry.add_class(
                ClassMetadata::class(MOCK_CLOCK).with_constructor(|arguments| {
                    let now = config::string(arguments.get(&0.into()).unwrap_or(&Value::Null));
                    let clock = MockClock::new(now.as_str(), None).expect("a clock");
                    Ok(ClockObject::value(MOCK_CLOCK, Arc::new(clock)))
                }),
            );
        });
        let mut container = container(
            &registry,
            &php_array![
                "kernel.debug" => self.debug,
                "kernel.build_dir" => std::env::temp_dir().to_string_lossy().into_owned(),
                "kernel.project_dir" => self.project_dir.replace('%', "%%"),
                "kernel.charset" => "UTF-8",
                "kernel.enabled_locales" => PhpArray::new(),
                "kernel.bundles_metadata" => PhpArray::new(),
                "kernel.container_class" => "TestContainer",
                "container.build_id" => "abc123",
            ],
        )?;
        let mut globals = symfony_dotenv::Globals::default();
        for (name, value) in self.env {
            globals.env.insert(name, Value::from(value));
        }
        container.set_env_var_resolver(Arc::new(GlobalsEnvVarResolver(Arc::new(Mutex::new(
            globals,
        )))));

        // what the neighbouring bundles would have registered
        let mut neighbours = vec![("property_info", PROPERTY_INFO_EXTRACTOR)];
        neighbours.extend(self.cache.then_some(("cache.system", ARRAY_ADAPTER)));
        neighbours.extend(self.profiler.then_some(("profiler", "stdClass")));
        for (id, class) in neighbours {
            container.register(id, Some(class))?;
        }
        let bundle = ValidationBundle::bundle();
        bundle.build(&mut container)?;
        container.register_extension(bundle.get_container_extension()?.expect("an extension"));
        container.load_from_extension("validation", Some(config))?;
        if let Some(framework) = self.framework {
            container.register_extension(Arc::new(FrameworkExtension));
            container.load_from_extension("framework", Some(framework))?;
        }

        if !self.merge {
            // the caller compiles, which runs the passes build() registered
            container
                .get_compiler_pass_config()
                .set_removing_passes(Vec::new());
            return Ok(container);
        }

        MergeExtensionConfigurationPass::new().process(&mut container)?;
        ContainerRemoveMissingDependenciesPass.process(&mut container)?;
        RemoveMissingDependenciesPass::new().process(&mut container)?;
        Ok(container)
    }
}

fn load(config: PhpArray) -> ContainerBuilder {
    Load::default().container(config)
}

/// `load($config, framework: ['test' => $test])`.
fn load_with_framework_test(config: PhpArray, test: Value) -> ContainerBuilder {
    Load {
        framework: Some(php_array!["test" => test]),
        ..Load::default()
    }
    .container(config)
}

#[track_caller]
fn definition(container: &ContainerBuilder, id: &str) -> Definition {
    container.get_definition(id).expect("a definition")
}

#[track_caller]
fn argument(container: &ContainerBuilder, id: &str, index: i64) -> Value {
    definition(container, id)
        .argument(index)
        .expect("an argument")
}

/// The method calls of `validator.builder`.
fn calls(container: &ContainerBuilder) -> Vec<(String, PhpArray)> {
    definition(container, "validator.builder")
        .method_calls()
        .values()
        .map(|call| {
            let call = call.as_array().expect("a call");
            let arguments = call
                .get(&Key::Int(1))
                .expect("an item")
                .as_array()
                .expect("arguments");
            (
                config::string(call.get(&Key::Int(0)).expect("an item")),
                arguments.clone(),
            )
        })
        .collect()
}

/// The arguments of the calls of `$method`.
fn calls_of(container: &ContainerBuilder, method: &str) -> Vec<PhpArray> {
    calls(container)
        .into_iter()
        .filter(|(name, _)| name == method)
        .map(|(_, arguments)| arguments)
        .collect()
}

fn names(container: &ContainerBuilder) -> Vec<String> {
    calls(container).into_iter().map(|(name, _)| name).collect()
}

/// `methodCalls($config, $debug)`.
fn method_calls(config: PhpArray, debug: bool) -> Vec<String> {
    let load = Load {
        debug,
        ..Load::default()
    };
    names(&load.container(config))
}

#[track_caller]
fn assert_called(method: &str, methods: &[String]) {
    assert!(methods.iter().any(|m| m == method), "{method}: {methods:?}");
}

#[track_caller]
fn assert_not_called(method: &str, methods: &[String]) {
    assert!(methods.iter().all(|m| m != method), "{method}: {methods:?}");
}

/// Whether the not compromised password validator is enabled.
#[track_caller]
fn assert_password_check(enabled: bool, container: &ContainerBuilder) {
    assert_eq!(
        Value::Bool(enabled),
        argument(container, "validator.not_compromised_password", 2)
    );
}

#[test]
fn testValidationEnabledByDefault() {
    // the bundle is registered on its own now, so the validator is on unless it is turned off
    assert!(load(PhpArray::new()).has("validator"));
}

#[test]
fn testValidationDisabled() {
    let container = load(php_array!["enabled" => false]);

    assert!(!container.has("validator"));
    assert!(!container.has("cache.validator"));
}

#[test]
fn testValidatorBuilderCalls() {
    let calls = calls(&load(PhpArray::new()));
    let argument = |index: usize| calls[index].1.get(&0.into()).expect("an argument");
    let names: Vec<_> = calls.iter().map(|(name, _)| name.as_str()).collect();

    assert_eq!(
        vec![
            "setConstraintValidatorFactory",
            "setGroupProviderLocator",
            "setTranslator",
            "setTranslationDomain",
            "enableAttributeMapping",
            "addMethodMapping",
            "setMappingCache",
            "setSharedMetadataKey",
        ],
        names
    );
    assert_eq!("validator.validator_factory", reference_id(argument(0)));
    assert!(ServiceLocatorArgument::from_value(argument(1)).is_some());
    let translator = Reference::from_value(argument(2)).expect("a reference");
    assert_eq!("translator", translator.id());
    assert_eq!(InvalidBehavior::Ignore, translator.invalid_behavior());
    assert_eq!(&Value::from("%validator.translation_domain%"), argument(3));
    assert_eq!(&Value::from("loadValidatorMetadata"), argument(5));
    assert_eq!("validator.mapping.cache.adapter", reference_id(argument(6)));
    let build_id = Parameter::from_value(argument(7)).expect("a parameter");
    assert_eq!("container.build_id", build_id.to_string());
}

#[test]
fn testAttributeMappingCanBeDisabled() {
    let methods = method_calls(php_array!["enable_attributes" => false], false);

    assert_not_called("enableAttributeMapping", &methods);
}

#[test]
fn testMultipleStaticMethods() {
    let container = load(php_array!["static_method" => php_array!["loadFoo", "loadBar"]]);

    assert_eq!(
        vec![php_array!["loadFoo"], php_array!["loadBar"]],
        calls_of(&container, "addMethodMapping")
    );
}

#[test]
fn testNoStaticMethod() {
    assert_not_called(
        "addMethodMapping",
        &method_calls(php_array!["static_method" => false], false),
    );
}

#[test]
fn testTheMappingCacheIsOnlyUsedOutsideDebugMode() {
    assert_called("setMappingCache", &method_calls(PhpArray::new(), false));
    assert_not_called("setMappingCache", &method_calls(PhpArray::new(), true));
}

#[test]
fn testValidatorCacheWarmerCollectsClassProviders() {
    let container = load(PhpArray::new());
    let providers = argument(&container, "validator.mapping.cache_warmer", 2);
    let providers = IteratorArgument::from_value(&providers).expect("a TaggedIteratorArgument");

    assert!(providers.is_tagged());
    assert_eq!(
        Some("validator.warmup_class_provider"),
        providers.tag().as_deref()
    );
    assert_eq!(
        php_array![php_array!["priority" => 25]],
        definition(&container, "validator.mapping.cache_warmer").tag("kernel.cache_warmer")
    );
}

#[test]
fn testTheMetadataIsOnlySharedOutsideDebugMode() {
    assert_called(
        "setSharedMetadataKey",
        &method_calls(PhpArray::new(), false),
    );
    assert_not_called("setSharedMetadataKey", &method_calls(PhpArray::new(), true));
}

#[test]
fn testTranslationCanBeDisabled() {
    assert_not_called("disableTranslation", &method_calls(PhpArray::new(), false));
    assert_called(
        "disableTranslation",
        &method_calls(php_array!["disable_translation" => true], false),
    );
}

#[test]
fn testPropertyMetadataExistenceCheck() {
    let method = "enablePropertyMetadataExistenceCheck";
    assert_not_called(method, &method_calls(PhpArray::new(), false));
    assert_called(
        method,
        &method_calls(
            php_array!["property_metadata_existence_check" => true],
            false,
        ),
    );
}

#[rstest]
#[case("html5")]
#[case("html5-allow-no-tld")]
#[case("strict")]
fn testEmailValidationModeIsPassedToEmailValidator(#[case] mode: &str) {
    let container = load(php_array!["email_validation_mode" => mode]);

    assert_eq!(
        Value::from(mode),
        argument(&container, "validator.email", 0)
    );
}

#[test]
fn testTranslationDomain() {
    let container = load(php_array!["translation_domain" => "messages"]);

    assert_eq!(
        Value::from("messages"),
        container
            .get_parameter("validator.translation_domain")
            .expect("a parameter")
    );
}

#[test]
fn testNotCompromisedPassword() {
    let container = load(php_array![
        "not_compromised_password" => php_array!["enabled" => false, "endpoint" => "https://example.com"],
    ]);

    assert_password_check(false, &container);
    assert_eq!(
        Value::from("https://example.com"),
        argument(&container, "validator.not_compromised_password", 3)
    );
}

#[test]
fn testNotCompromisedPasswordIsDisabledWhenFrameworkTestIsEnabled() {
    assert_password_check(true, &load(PhpArray::new()));

    for (test, enabled) in [
        (Value::Bool(false), true),
        (Value::Bool(true), false),
        (Value::Null, false),
        (Value::from("%env(bool:UNDEFINED_FRAMEWORK_TEST)%"), true),
    ] {
        assert_password_check(enabled, &load_with_framework_test(PhpArray::new(), test));
    }
    let config = php_array![
        "not_compromised_password" => php_array!["endpoint" => "https://example.com"],
    ];
    assert_password_check(false, &load_with_framework_test(config, Value::Bool(true)));
}

#[rstest]
#[case("true", false)]
#[case("false", true)]
fn testFrameworkTestSetByAnEnvVarDrivesNotCompromisedPassword(
    #[case] env: &'static str,
    #[case] enabled: bool,
) {
    let container = Load {
        framework: Some(php_array!["test" => "%env(bool:FRAMEWORK_TEST)%"]),
        env: vec![("FRAMEWORK_TEST", env)],
        ..Load::default()
    }
    .container(PhpArray::new());

    assert_password_check(enabled, &container);
}

#[rstest]
#[case::is_true(Value::Bool(true), true)]
#[case::is_null(Value::Null, true)]
#[case::enabled(php_array!["enabled" => true].into(), true)]
#[case::is_false(Value::Bool(false), false)]
#[case::disabled(php_array!["enabled" => false, "endpoint" => "https://example.com"].into(), false)]
fn testExplicitNotCompromisedPasswordConfigWinsOverFrameworkTest(
    #[case] config: Value,
    #[case] enabled: bool,
) {
    for test in [true, false] {
        let config = php_array!["not_compromised_password" => config.clone()];
        assert_password_check(
            enabled,
            &load_with_framework_test(config, Value::Bool(test)),
        );
    }
}

#[track_caller]
fn auto_mapping(container: &ContainerBuilder) -> Value {
    container
        .get_parameter("validator.auto_mapping")
        .expect("a parameter")
}

/// An array with values that have no key among entries that have one.
fn mixed(entries: impl IntoIterator<Item = (&'static str, Value)>, value: &str) -> PhpArray {
    let mut array: PhpArray = entries
        .into_iter()
        .map(|(key, value)| (Key::from(key), value))
        .collect();
    array.push(Value::from(value)).expect("a free key");
    array
}

#[test]
fn testAutoMapping() {
    let auto_mapping_config = mixed(
        [
            ("App\\", php_array!["foo", "bar"].into()),
            ("Symfony\\", php_array!["a", "b"].into()),
        ],
        "Foo\\",
    );
    let container = load(php_array!["auto_mapping" => auto_mapping_config]);

    assert_eq!(
        Value::Array(php_array![
            "App\\" => php_array!["services" => php_array!["foo", "bar"]],
            "Symfony\\" => php_array!["services" => php_array!["a", "b"]],
            "Foo\\" => php_array!["services" => PhpArray::new()],
        ]),
        auto_mapping(&container)
    );
    assert!(container.has_definition("validator.property_info_loader"));
}

#[test]
fn testAutoMappingAcceptsTheServicesKey() {
    let auto_mapping_config = mixed(
        [
            (
                "App\\Entity\\",
                php_array!["services" => PhpArray::new()].into(),
            ),
            (
                "App\\Model\\",
                php_array!["services" => php_array!["foo", "bar"]].into(),
            ),
            ("App\\Dto\\", php_array!["baz"].into()),
        ],
        "Foo\\",
    );
    let container = load(php_array!["auto_mapping" => auto_mapping_config]);

    assert_eq!(
        Value::Array(php_array![
            "App\\Entity\\" => php_array!["services" => PhpArray::new()],
            "App\\Model\\" => php_array!["services" => php_array!["foo", "bar"]],
            "App\\Dto\\" => php_array!["services" => php_array!["baz"]],
            "Foo\\" => php_array!["services" => PhpArray::new()],
        ]),
        auto_mapping(&container)
    );
}

#[test]
fn testAutoMappingAcceptsNullForANamespace() {
    let auto_mapping_config = mixed([("App\\Entity\\", Value::Null)], "Foo\\");
    let container = load(php_array!["auto_mapping" => auto_mapping_config]);

    assert_eq!(
        Value::Array(php_array![
            "App\\Entity\\" => php_array!["services" => PhpArray::new()],
            "Foo\\" => php_array!["services" => PhpArray::new()],
        ]),
        auto_mapping(&container)
    );
}

#[rstest]
#[case::documented_example(php_array![
    "App\\Entity\\" => PhpArray::new(),
    "App\\WithSpecificLoaders\\" => php_array!["validator.property_info_loader"],
].into(), true)]
#[case::services_key(php_array![
    "App\\Entity\\" => php_array!["services" => PhpArray::new()],
    "App\\Model\\" => php_array!["services" => php_array!["foo", "bar"]],
].into(), true)]
#[case::unknown_key_next_to_services(php_array![
    "App\\Entity\\" => php_array!["services" => php_array!["foo"], "unknown" => "bar"],
].into(), false)]
#[case::list_of_arrays(php_array![
    "App\\Entity\\" => php_array![php_array!["service" => "foo"]],
].into(), false)]
#[case::scalar_under_a_namespace(php_array!["App\\Entity\\" => "validator.property_info_loader"].into(), false)]
#[case::scalar(Value::from("App\\Entity\\"), false)]
fn testTheJsonSchemaDescribesTheShapesOfAutoMapping(
    #[case] auto_mapping: Value,
    #[case] valid: bool,
) {
    let tree = Configuration::new(Arc::new(ValidationBundle::default()), None, "validation")
        .get_config_tree_builder()
        .expect("a tree builder")
        .build_tree()
        .expect("a tree");
    let schema = JsonSchemaDumper::default()
        .dump(&tree, &PhpArray::new())
        .expect("a schema");
    let dir = VarDir::new();
    std::fs::create_dir_all(dir.path()).unwrap();
    let schema_file = format!("{}/schema.json", dir.path());
    let json = php2rs_compatibility_tools::value::json::encode(&Value::Array(schema), 0, 512)
        .expect("JSON");
    std::fs::write(&schema_file, json.json.expect("JSON")).unwrap();

    let data = Value::Array(php_array!["auto_mapping" => auto_mapping]);
    let errors = SchemaValidator::new()
        .validate(&data, &PhpString::from(schema_file.as_str()), None)
        .expect("a schema");

    assert_eq!(valid, errors.is_empty(), "{errors:?}");
}

/// `realpath($path)`.
fn real_path(path: &str) -> String {
    let path = php2rs_compatibility_tools::value::path::realpath(path.as_bytes());
    String::from_utf8(path.expect("a file")).expect("UTF-8")
}

fn mapping_paths(path: &str) -> PhpArray {
    php_array!["mapping" => php_array!["paths" => php_array![path]]]
}

#[test]
fn testMappingPaths() {
    let dir = real_path(&format!("{DATA}/validation_mapping"));
    let container = load(mapping_paths(&dir));

    let file = |name: &str| vec![php_array![php_array![format!("{dir}/{name}")]]];
    assert_eq!(
        file("validation.xml"),
        calls_of(&container, "addXmlMappings")
    );
    assert_eq!(
        file("validation.yml"),
        calls_of(&container, "addYamlMappings")
    );
}

#[test]
fn testMappingFilesDeclareTheClassesTheyMap() {
    let file = format!("{DATA}/mapping/loader/constraint-mapping.yml");
    let container = load(mapping_paths(&file));

    let calls = calls_of(&container, "addMappedClasses");
    let mapped_classes = calls[0].get(&Key::Int(0)).expect("an argument").clone();
    let mapped_classes = mapped_classes.as_array().expect("an array");
    let files: Vec<_> = mapped_classes.keys().map(config::key).collect();
    assert_eq!(vec![file.clone()], files);

    let classes = config::array(mapped_classes, &file);
    let has = |class: &str| classes.contains_key(&Key::from(class));
    assert!(has(
        "Symfony\\Component\\Validator\\Tests\\Fixtures\\NestedAttribute\\Entity"
    ));
    assert!(!has("stdClass"));
}

#[test]
fn testMappingFilesAreTracked() {
    let file = format!("{DATA}/mapping/loader/constraint-mapping.yml");
    let container = load(mapping_paths(&file));

    let tracked: Vec<String> = container
        .get_resources()
        .iter()
        .filter_map(|resource| resource.as_any()?.downcast_ref::<FileResource>())
        .map(|resource| String::from_utf8_lossy(resource.get_resource()).replace('\\', "/"))
        .collect();
    assert!(tracked.contains(&real_path(&file)), "{tracked:?}");
}

#[test]
fn testMappingPathsContainingAPercentSign() {
    // two percent signs are required: "%2Fother%" is what the parameter bag reads as a reference
    let dir = VarDir::new();
    let project_dir = format!("{}/sf_validator_my%2Fother%2Fbranch", dir.path());
    let config_dir = format!("{project_dir}/config/validator");
    std::fs::create_dir_all(&config_dir).unwrap();
    let file = format!("{config_dir}/validation.xml");
    std::fs::copy(format!("{DATA}/validation_mapping/validation.xml"), &file).unwrap();

    let container = Load {
        project_dir,
        ..Load::default()
    }
    .container(PhpArray::new());

    let calls = calls_of(&container, "addXmlMappings");
    let files: Vec<String> = calls[0]
        .get(&Key::Int(0))
        .expect("an argument")
        .as_array()
        .expect("an array")
        .values()
        .map(|file| config::string(file).replace("%%", "%"))
        .collect();
    assert!(files.contains(&real_path(&file)), "{files:?}");
}

#[test]
fn testAnUnsupportedMappingPathIsRejected() {
    let Err(e) = Load::default().try_container(mapping_paths("/nowhere.yml")) else {
        panic!("no RuntimeException");
    };

    assert_eq!("RuntimeException", e.class());
    assert!(
        e.message()
            .contains("Could not open file or directory \"/nowhere.yml\"."),
        "{}",
        e.message()
    );
}

#[test]
fn testCachePoolsFollowTheCacheSystem() {
    let container = load(PhpArray::new());
    assert!(container.has("cache.validator"));
    assert!(container.has("validator.mapping.cache.adapter"));

    let container = Load {
        cache: false,
        ..Load::default()
    }
    .container(PhpArray::new());
    assert!(!container.has("cache.validator"));
    assert!(!container.has("validator.mapping.cache.adapter"));
    assert_not_called("setMappingCache", &names(&container));
}

#[rstest]
#[case(false)]
#[case(true)]
fn testDataCollectorFollowsTheProfiler(#[case] debug: bool) {
    for profiler in [true, false] {
        let container = Load {
            debug,
            profiler,
            ..Load::default()
        }
        .container(PhpArray::new());
        assert_eq!(
            profiler,
            container.has_definition("data_collector.validator")
        );
        assert_eq!(profiler, container.has_definition("debug.validator"));
    }
}

/// `load([], merge: false)`, with a public alias of the validator.
/// The builder is shared, so that its services can call it back.
fn compiled(clock: Option<&str>) -> Arc<dyn ContainerInterface> {
    let mut container = Load {
        merge: false,
        ..Load::default()
    }
    .container(PhpArray::new());
    if let Some(now) = clock {
        container
            .register("clock", Some(MOCK_CLOCK))
            .expect("a definition")
            .set_arguments(php_array![now]);
    }
    container
        .set_alias("validator.alias", "validator")
        .expect("an alias")
        .set_public(true);
    container
        .compile(false)
        .unwrap_or_else(|e| panic!("{}", e.message()));
    let shared = Arc::new(Mutex::new(container));
    shared
        .lock()
        .expect("the builder")
        .set_shared(Arc::downgrade(&shared));
    shared
}

#[test]
fn testValidatorService() {
    let container = compiled(None);

    let validator = container
        .get("validator.alias", InvalidBehavior::Exception)
        .expect("a service")
        .expect("a service");
    assert!(ValidatorObject::validator_of(&validator).is_some());
}

#[test]
fn testComparisonAndRangeValidatorsUseTheClock() {
    let container = compiled(Some("2020-01-01 12:00:00"));

    let validator = container
        .get("validator.alias", InvalidBehavior::Exception)
        .expect("a service")
        .expect("a service");
    let validator = ValidatorObject::validator_of(&validator).expect("a validator");
    let value = Value::new_object(DateTimeImmutable::new("2020-02-01", None).expect("a date"));
    let comparison = |value: &str| ComparisonOptions {
        value: Value::from(value),
        ..ComparisonOptions::default()
    };
    let constraints: [ConstraintRef; 3] = [
        Arc::new(
            Range::new(RangeOptions {
                min: Value::from("+48 hours"),
                max: Value::from("+1 year"),
                ..RangeOptions::default()
            })
            .expect("a constraint"),
        ),
        Arc::new(GreaterThan::new(comparison("+48 hours")).expect("a constraint")),
        Arc::new(LessThan::new(comparison("+1 year")).expect("a constraint")),
    ];
    for constraint in constraints {
        let violations = validator
            .validate(&value, Some(Constraints::One(constraint)), None)
            .expect("violations");
        assert_eq!(0, violations.count());
    }
}
