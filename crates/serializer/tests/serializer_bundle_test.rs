//! Port of `Tests/SerializerBundleTest.php`.
//!
//! Upstream: symfony/serializer Tests/SerializerBundleTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::bundle::SerializerBundle;
use php2rs_rustfony_serializer::dependency_injection::service_objects::{
    BACKED_ENUM_NORMALIZER, CONSTRAINT_VIOLATION_LIST_NORMALIZER, ComponentObject,
    DATA_URI_NORMALIZER, DATE_INTERVAL_NORMALIZER, DATE_TIME_NORMALIZER, FORM_ERROR_NORMALIZER,
    JSON_SERIALIZABLE_NORMALIZER, OBJECT_NORMALIZER, SHARED_CLASS_METADATA_FACTORY,
    TRANSLATABLE_NORMALIZER,
};
use php2rs_rustfony_serializer::dependency_injection::{
    RemoveMissingDependenciesPass, SerializerPass, register_classes,
};
use php2rs_rustfony_serializer::encoder::JsonDecode;
use rstest::rstest;
use symfony_bundle_test::{
    TestKernel, VarDir, container, get, process, public_aliases, reference_id,
    registry as bundle_registry,
};
use symfony_config::resource::FileResource;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::bundle_support::config;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface as _, DecoratorServicePass, MergeExtensionConfigurationPass, Pass,
    PassType, RemoveMissingDependenciesPass as ContainerRemoveMissingDependenciesPass,
    ResolveBindingsPass,
};
use symfony_dependency_injection::kernel::{BundleInterface as _, KernelInterface as _};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, Parameter, Reference,
};

use crate::declared::upstream_tests;

const COLLECTION_DENORMALIZER: &str =
    "Symfony\\Bridge\\Doctrine\\Serializer\\Normalizer\\CollectionDenormalizer";
const ARRAY_COLLECTION: &str = "Doctrine\\Common\\Collections\\ArrayCollection";
const FIXTURES: &str = "Symfony\\Component\\Serializer\\Tests\\Fixtures\\Attributes\\";

/// The arguments of `load()`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the parameters of the PHP method"
)]
struct Load {
    debug: bool,
    translator: bool,
    merge: bool,
    cache: bool,
    profiler: bool,
    project_dir: String,
    classes: Vec<&'static str>,
}

impl Default for Load {
    fn default() -> Self {
        Self {
            debug: false,
            translator: true,
            merge: true,
            cache: true,
            profiler: false,
            project_dir: "/app".to_owned(),
            classes: vec!["Seld\\JsonLint\\JsonParser"],
        }
    }
}

impl Load {
    fn debug() -> Self {
        Self {
            debug: true,
            ..Self::default()
        }
    }

    /// `load($config, ...)`.
    fn container(self, config: PhpArray) -> ContainerBuilder {
        self.try_container(config)
            .unwrap_or_else(|e| panic!("{}", e.message()))
    }

    fn try_container(
        self,
        config: PhpArray,
    ) -> symfony_dependency_injection::Result<ContainerBuilder> {
        let classes = self.classes;
        let registry = bundle_registry(|registry: &mut ClassRegistry| {
            register_classes(registry);
            for class in classes {
                if registry.class(class).is_none() {
                    registry.add_class(ClassMetadata::class(class));
                }
            }
        });
        let mut container = container(
            &registry,
            &php_array![
                "kernel.debug" => self.debug,
                "kernel.build_dir" => std::env::temp_dir().to_string_lossy().into_owned(),
                "kernel.project_dir" => self.project_dir.replace('%', "%%"),
                "kernel.bundles_metadata" => PhpArray::new(),
                "kernel.container_class" => "TestContainer",
            ],
        )?;
        // what the neighbouring bundles would have registered
        let mut neighbours = vec!["property_accessor"];
        neighbours.extend(self.cache.then_some("cache.system"));
        neighbours.extend(self.profiler.then_some("profiler"));
        neighbours.extend(self.translator.then_some("translator"));
        for id in neighbours {
            container.register(id, Some("stdClass"))?;
        }
        let extension = SerializerBundle::bundle().get_container_extension()?;
        container.register_extension(extension.expect("an extension"));
        container.load_from_extension("serializer", Some(config))?;

        if !self.merge {
            // the caller compiles, which runs MergeExtensionConfigurationPass itself
            let before = PassType::BeforeOptimization;
            container.add_compiler_pass(
                Pass::new(ContainerRemoveMissingDependenciesPass),
                before,
                0,
            )?;
            container.add_compiler_pass(
                Pass::new(RemoveMissingDependenciesPass::new()),
                before,
                0,
            )?;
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

fn enabled() -> PhpArray {
    php_array!["enabled" => true]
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

/// The definition's class and the priority of its first normalizer tag.
#[track_caller]
fn assert_normalizer(container: &ContainerBuilder, id: &str, class: &str, priority: i64) {
    let definition = definition(container, id);
    let tag = definition.tag("serializer.normalizer");
    assert_eq!(Some(class), definition.class().as_deref());
    assert_eq!(
        &Value::Int(priority),
        config::at(tag.values().next().expect("a tag"), "priority")
    );
}

fn full_config() -> PhpArray {
    php_array![
        "enable_attributes" => true,
        "name_converter" => "serializer.name_converter.camel_case_to_snake_case",
        "circular_reference_handler" => "my.circular.reference.handler",
        "max_depth_handler" => "my.max.depth.handler",
        "default_context" => php_array!["enable_max_depth" => true],
        "named_serializers" => named_serializers(),
    ]
}

fn named_serializers() -> PhpArray {
    php_array!["api" => php_array![
        "include_built_in_normalizers" => true,
        "include_built_in_encoders" => true,
        "default_context" => php_array!["enable_max_depth" => false],
    ]]
}

fn mapping_file() -> String {
    upstream_tests()
        .join("Fixtures/serialization.yml")
        .to_string_lossy()
        .into_owned()
}

fn mapping_config(enable_attributes: bool) -> PhpArray {
    php_array![
        "enable_attributes" => enable_attributes,
        "mapping" => php_array!["paths" => php_array![mapping_file()]],
    ]
}

/// `new Parameter('container.build_id')`, as a definition holds it.
#[track_caller]
fn assert_build_id(value: &Value) {
    let parameter = Parameter::from_value(value).expect("a parameter");
    assert_eq!("container.build_id", parameter.to_string());
}

#[test]
fn testSerializerDisabled() {
    let container = load(PhpArray::new());

    // the bundle is registered on its own now, so the serializer is on unless it is turned off
    assert!(container.has("serializer"));
}

#[test]
fn testNamedSerializerNamesWithDashesAreNotNormalized() {
    let config = process(
        SerializerBundle,
        "serializer",
        vec![Value::Array(php_array![
            "named_serializers" => php_array!["my-serializer" => PhpArray::new()],
        ])],
    )
    .expect("a configuration");

    let named_serializers = config::array(&config, "named_serializers");
    let names: Vec<_> = named_serializers.keys().map(config::key).collect();
    assert_eq!(vec!["my-serializer"], names);
}

#[test]
fn testSerializerEnabled() {
    let container = load(full_config());

    assert!(container.has("serializer"));

    let loaders = argument(&container, "serializer.mapping.chain_loader", 0);
    let loaders = loaders.as_array().expect("an array");

    // discovery of per-bundle mapping files is covered by FrameworkExtensionTestCase::testSerializerMapping,
    // where the bundle metadata and the files it scans for live
    assert_eq!(1, loaders.len());
    assert_eq!(
        "serializer.mapping.attribute_loader",
        reference_id(loaders.values().next().expect("a loader"))
    );
    assert_eq!(
        "serializer.name_converter.camel_case_to_snake_case",
        reference_id(&argument(
            &container,
            "serializer.name_converter.metadata_aware",
            1
        ))
    );
    assert_ignored_reference(
        "property_info",
        &argument(&container, "serializer.normalizer.object", 3),
    );
}

/// `new Reference($id, ContainerBuilder::IGNORE_ON_INVALID_REFERENCE)`.
#[track_caller]
fn assert_ignored_reference(id: &str, value: &Value) {
    let reference = Reference::from_value(value).expect("a reference");
    assert_eq!(id, reference.id());
    assert_eq!(InvalidBehavior::Ignore, reference.invalid_behavior());
}

#[test]
fn testMappingPathsContainingAPercentSign() {
    // two percent signs are required: "%2Fother%" is what the parameter bag reads as a reference
    let dir = VarDir::new();
    let project_dir = format!("{}/sf_serializer_my%2Fother%2Fbranch", dir.path());
    let config_dir = format!("{project_dir}/config/serializer");
    std::fs::create_dir_all(&config_dir).unwrap();
    let file = format!("{config_dir}/serialization.xml");
    std::fs::copy(upstream_tests().join("Fixtures/serialization.xml"), &file).unwrap();

    let container = Load {
        project_dir,
        ..Load::default()
    }
    .container(PhpArray::new());
    let loaders = argument(&container, "serializer.mapping.chain_loader", 0);

    let files: Vec<String> = loaders
        .as_array()
        .expect("an array")
        .values()
        .filter_map(Definition::from_value)
        .map(|loader| config::string(&loader.argument(0).expect("a file")).replace("%%", "%"))
        .collect();
    let real_path = php2rs_compatibility_tools::value::path::realpath(file.as_bytes()).unwrap();
    assert!(
        files.contains(&String::from_utf8(real_path).unwrap()),
        "{files:?}"
    );
}

#[test]
fn testSerializerWithoutTranslator() {
    let container = Load {
        translator: false,
        ..Load::default()
    }
    .container(enabled());
    assert!(!container.has_definition("serializer.normalizer.translatable"));
}

#[test]
fn testSerializerDefaultParameters() {
    let container = load(enabled());

    assert!(!container.has_parameter(".serializer.name_converter"));
    assert!(!container.has_parameter("serializer.default_context"));
    assert!(container.has_parameter(".serializer.named_serializers"));
    assert_eq!(
        Value::Array(PhpArray::new()),
        container
            .get_parameter(".serializer.named_serializers")
            .unwrap()
    );
}

#[test]
fn testSerializerParametersAreSet() {
    let container = load(full_config());

    assert!(container.has_parameter(".serializer.name_converter"));
    assert_eq!(
        Value::from("serializer.name_converter.camel_case_to_snake_case"),
        container
            .get_parameter(".serializer.name_converter")
            .unwrap()
    );
    assert!(container.has_parameter("serializer.default_context"));
    assert_eq!(
        Value::Array(php_array!["enable_max_depth" => true]),
        container
            .get_parameter("serializer.default_context")
            .unwrap()
    );
    assert!(container.has_parameter(".serializer.named_serializers"));
    assert_eq!(
        Value::Array(named_serializers()),
        container
            .get_parameter(".serializer.named_serializers")
            .unwrap()
    );
}

#[test]
fn testSerializerCacheActivated() {
    let container = load(enabled());

    assert!(container.has_definition("serializer.mapping.cache_class_metadata_factory"));

    let cache = argument(
        &container,
        "serializer.mapping.cache_class_metadata_factory",
        1,
    );
    assert_eq!("serializer.mapping.cache.symfony", reference_id(&cache));
}

#[test]
fn testSerializerCacheWarmerCollectsClassProviders() {
    let container = load(enabled());
    let warmer = definition(&container, "serializer.mapping.cache_warmer");

    let providers = warmer.argument(2).expect("an argument");
    let providers = IteratorArgument::from_value(&providers).expect("a TaggedIteratorArgument");
    assert!(providers.is_tagged());
    assert_eq!(
        Some("serializer.warmup_class_provider"),
        providers.tag().as_deref()
    );
    assert_ignored_reference(
        "cache.serializer",
        &warmer.argument(3).expect("an argument"),
    );
    assert_eq!(
        php_array![php_array!["priority" => 50]],
        warmer.tag("kernel.cache_warmer")
    );
}

#[test]
fn testSerializerCacheUsedWithoutAttributesAndMappingFiles() {
    let container = Load::debug().container(php_array!["enable_attributes" => true]);
    assert!(!container.has_definition("serializer.mapping.cache_class_metadata_factory"));
}

#[test]
fn testSerializerCacheUsedWithoutAttributesAndMappingFilesNoDebug() {
    let container = load(php_array!["enable_attributes" => true]);
    assert!(container.has_definition("serializer.mapping.cache_class_metadata_factory"));
}

#[test]
fn testSerializerCacheUsedWithMappingFilesOnly() {
    let container = Load::debug().container(mapping_config(false));
    assert!(container.has_definition("serializer.mapping.cache_class_metadata_factory"));
}

#[test]
fn testSerializerCacheUsesTheClearablePoolInDebug() {
    let container = Load::debug().container(mapping_config(false));

    let cache = argument(
        &container,
        "serializer.mapping.cache_class_metadata_factory",
        1,
    );
    assert_eq!("cache.serializer", reference_id(&cache));
}

#[test]
fn testTheMetadataIsSharedByTheContainersOfTheSameBuildOutsideDebugMode() {
    let mut container = load(enabled());
    DecoratorServicePass::default()
        .process(&mut container)
        .unwrap();
    let definition = container
        .find_definition("serializer.mapping.class_metadata_factory")
        .unwrap();

    assert_eq!(
        Some(SHARED_CLASS_METADATA_FACTORY),
        definition.class().as_deref()
    );
    assert_build_id(&definition.argument(1).expect("an argument"));

    let container = Load::debug().container(enabled());
    assert!(!container.has_definition("serializer.mapping.shared_class_metadata_factory"));
}

/// The argument `$sharedCacheKey`, by its name.
fn shared_cache_key(container: &ContainerBuilder, id: &str) -> Option<Value> {
    definition(container, id)
        .arguments()
        .get(&"$sharedCacheKey".into())
        .cloned()
}

#[test]
fn testTheSerializerSharesWhichNormalizersSupportWhichTypesOutsideDebugMode() {
    let key = shared_cache_key(&load(enabled()), "serializer");
    assert_build_id(&key.expect("an argument"));

    let container = Load::debug().container(enabled());
    assert_eq!(None, shared_cache_key(&container, "serializer"));
}

/// `trackedFiles($container)`.
fn tracked_files(container: &ContainerBuilder) -> Vec<String> {
    container
        .get_resources()
        .iter()
        .filter_map(|resource| resource.as_any()?.downcast_ref::<FileResource>())
        .map(|resource| String::from_utf8_lossy(resource.get_resource()).into_owned())
        .collect()
}

#[track_caller]
fn assert_mapping_files_are_tracked(enable_attributes: bool) {
    let container = Load::debug().container(mapping_config(enable_attributes));

    let files = tracked_files(&container);
    let file = std::fs::canonicalize(mapping_file()).unwrap();
    assert!(
        files
            .iter()
            .any(|tracked| std::fs::canonicalize(tracked).is_ok_and(|tracked| tracked == file)),
        "{files:?}"
    );
}

#[test]
fn testSerializerMappingFilesAreTrackedWhenCacheIsUsed() {
    assert_mapping_files_are_tracked(false);
}

#[test]
fn testSerializerMappingFilesAreTrackedWhenCacheIsNotUsed() {
    assert_mapping_files_are_tracked(true);
}

#[test]
fn testMappingFilesDeclareTheClassesTheyMap() {
    let container = load(mapping_config(true));

    let loaders = argument(&container, "serializer.mapping.chain_loader", 0);
    let mapped_classes = argument(&container, "serializer.mapping.chain_loader", 1);
    let loaders: Vec<&Value> = loaders.as_array().expect("an array").values().collect();
    let mapped_classes = mapped_classes.as_array().expect("an array");

    assert_eq!(
        "serializer.mapping.attribute_loader",
        reference_id(loaders[0])
    );
    assert!(
        !mapped_classes.contains_key(&0.into()),
        "the attribute loader is used for every class"
    );

    let loader = Definition::from_value(loaders[1]).expect("a definition");
    assert_eq!(
        Some("Symfony\\Component\\Serializer\\Mapping\\Loader\\YamlFileLoader"),
        loader.class().as_deref()
    );
    let mapped = mapped_classes
        .get(&1.into())
        .and_then(Value::as_array)
        .expect("the classes of the file");
    let has = |class: &str| mapped.contains_key(&class.into());
    assert!(has(&format!("{FIXTURES}GroupDummy")));
    assert!(has(&format!("{FIXTURES}ContextDummy")));
    assert!(!has("stdClass"));
}

#[test]
fn testSerializerCacheNotActivatedWithAttributes() {
    let container = Load::debug().container(php_array!["enable_attributes" => true]);
    assert!(!container.has_definition("serializer.mapping.cache_class_metadata_factory"));
}

#[test]
fn testSerializerServiceIsRegisteredWhenEnabled() {
    let container = load(enabled());

    assert!(container.has_definition("serializer"));
    assert_eq!(
        php_array![php_array![
            "method" => "shutdown",
            "on_invalid" => "ignore",
            "on_shutdown" => "only",
        ]],
        definition(&container, "serializer").tag("kernel.reset")
    );
}

#[test]
fn testObjectNormalizersAreResetWithTheKernel() {
    let container = load(enabled());

    for id in [
        "serializer.normalizer.object",
        "serializer.normalizer.property",
    ] {
        assert_eq!(
            php_array![php_array!["method" => "reset"]],
            definition(&container, id).tag("kernel.reset")
        );
    }
}

#[test]
fn testTheSerializersAreFreedWhenTheKernelShutsDown() {
    let registry = bundle_registry(register_classes);
    let kernel = TestKernel::new(
        "Symfony\\Component\\Serializer\\Tests\\TestShutdownSerializerKernel",
        &registry,
        || [Arc::new(SerializerBundle::bundle()) as _],
    )
    .with_configuration(|container| {
        container.extension(
            "serializer",
            php_array!["named_serializers" => php_array!["api" => php_array![
                "include_built_in_normalizers" => true,
                "include_built_in_encoders" => true,
            ]]],
            false,
        )?;
        public_aliases(
            container,
            &[
                ("test.serializer", "serializer"),
                ("test.serializer.api", "serializer.api"),
            ],
        )
    })
    .without_debug()
    .boot();
    let serializers = ["test.serializer", "test.serializer.api"].map(|id| {
        let serializer = ComponentObject::of(&get(&kernel, id)).expect("a serializer");
        Arc::downgrade(&serializer)
    });

    kernel.shutdown().unwrap();

    for serializer in serializers {
        assert!(serializer.upgrade().is_none());
    }
}

#[test]
fn testSerializerServiceIsNotRegisteredWhenDisabled() {
    let container = load(php_array!["enabled" => false]);

    assert!(!container.has_definition("serializer"));
}

#[test]
fn testDataUriNormalizerRegistered() {
    assert_normalizer(
        &load(enabled()),
        "serializer.normalizer.data_uri",
        DATA_URI_NORMALIZER,
        -920,
    );
}

#[test]
fn testDateIntervalNormalizerRegistered() {
    assert_normalizer(
        &load(enabled()),
        "serializer.normalizer.dateinterval",
        DATE_INTERVAL_NORMALIZER,
        -915,
    );
}

#[test]
fn testDateTimeNormalizerRegistered() {
    assert_normalizer(
        &load(enabled()),
        "serializer.normalizer.datetime",
        DATE_TIME_NORMALIZER,
        -910,
    );
}

#[test]
fn testFormErrorNormalizerRegistred() {
    assert_normalizer(
        &load(enabled()),
        "serializer.normalizer.form_error",
        FORM_ERROR_NORMALIZER,
        -915,
    );
}

#[test]
fn testJsonSerializableNormalizerRegistered() {
    assert_normalizer(
        &load(enabled()),
        "serializer.normalizer.json_serializable",
        JSON_SERIALIZABLE_NORMALIZER,
        -950,
    );
}

#[test]
fn testBackedEnumNormalizerRegistered() {
    assert_normalizer(
        &load(enabled()),
        "serializer.normalizer.backed_enum",
        BACKED_ENUM_NORMALIZER,
        -915,
    );
}

#[test]
fn testObjectNormalizerRegistered() {
    let mut container = Load {
        merge: false,
        ..Load::default()
    }
    .container(php_array![
        "default_context" => php_array!["enable_max_depth" => true],
        "circular_reference_handler" => "my.circular.reference.handler",
        "max_depth_handler" => "my.max.depth.handler",
    ]);
    let before = PassType::BeforeOptimization;
    container
        .add_compiler_pass(Pass::new(SerializerPass::new()), before, 0)
        .unwrap();
    container
        .add_compiler_pass(Pass::new(ResolveBindingsPass::default()), before, 0)
        .unwrap();
    container.compile(false).unwrap();

    let id = "serializer.normalizer.object";
    assert_normalizer(&container, id, OBJECT_NORMALIZER, -1000);
    let context = argument(&container, id, 6);
    let context = symfony_bundle_test::plain(context.as_array().expect("an array"));
    assert_eq!(3, context.len());
    for (key, value) in [
        ("enable_max_depth", Value::Bool(true)),
        (
            "circular_reference_handler",
            Value::from("@my.circular.reference.handler"),
        ),
        ("max_depth_handler", Value::from("@my.max.depth.handler")),
    ] {
        assert_eq!(&value, config::get(&context, key), "{key}");
    }
}

#[test]
fn testConstraintViolationListNormalizerRegistered() {
    let container = load(enabled());

    let id = "serializer.normalizer.constraint_violation_list";
    assert_normalizer(&container, id, CONSTRAINT_VIOLATION_LIST_NORMALIZER, -915);
    assert_eq!(
        "serializer.name_converter.metadata_aware",
        reference_id(&argument(&container, id, 1))
    );
}

#[test]
fn testTranslatableNormalizerRegistered() {
    let container = load(enabled());

    let id = "serializer.normalizer.translatable";
    assert_normalizer(&container, id, TRANSLATABLE_NORMALIZER, -920);
    let arguments = definition(&container, id).arguments();
    assert_eq!(
        "translator",
        reference_id(config::get(&arguments, "$translator"))
    );
}

#[test]
fn testCollectionDenormalizerFollowsTheDoctrineBridge() {
    let id = "serializer.denormalizer.doctrine_collection";
    assert!(!load(enabled()).has_definition(id));

    let container = Load {
        classes: vec![COLLECTION_DENORMALIZER, ARRAY_COLLECTION],
        ..Load::default()
    }
    .container(enabled());
    assert!(container.has_definition(id));
}

#[test]
fn testCollectionDenormalizerNeedsDoctrineCollections() {
    let container = Load {
        classes: vec![COLLECTION_DENORMALIZER],
        ..Load::default()
    }
    .container(enabled());
    assert!(!container.has_definition("serializer.denormalizer.doctrine_collection"));
}

#[test]
fn testCachePoolIsRegisteredAlongsideTheSerializer() {
    assert!(load(enabled()).has("cache.serializer"));

    let container = Load {
        cache: false,
        ..Load::default()
    }
    .container(enabled());
    assert!(!container.has("cache.serializer"));
}

#[rstest]
fn testDataCollectorFollowsTheProfiler(#[values(false, true)] debug: bool) {
    for profiler in [true, false] {
        let container = Load {
            debug,
            profiler,
            ..Load::default()
        }
        .container(enabled());

        assert_eq!(
            profiler,
            container.has_definition("serializer.data_collector")
        );
        assert_eq!(profiler, container.has_definition("debug.serializer"));
    }
}

fn default_context(container: &ContainerBuilder) -> Value {
    container
        .get_parameter("serializer.default_context")
        .unwrap()
}

#[test]
fn testJsonDetailedErrorMessagesEnabledInDebugMode() {
    let config = php_array!["default_context" => php_array!["foo" => "bar"]];
    let container = Load::debug().container(config);
    assert_eq!(
        Value::Array(php_array!["foo" => "bar", JsonDecode::DETAILED_ERROR_MESSAGES => true]),
        default_context(&container)
    );
}

#[test]
fn testJsonDetailedErrorMessagesCanBeDisabledInDebugMode() {
    let context = php_array!["foo" => "bar", JsonDecode::DETAILED_ERROR_MESSAGES => false];
    let container = Load::debug().container(php_array!["default_context" => context.clone()]);
    assert_eq!(Value::Array(context), default_context(&container));
}

#[test]
fn testJsonDetailedErrorMessagesNotEnabledOutsideDebugMode() {
    let context = php_array!["foo" => "bar"];
    let container = load(php_array!["default_context" => context.clone()]);
    assert_eq!(Value::Array(context), default_context(&container));
}

#[test]
fn testTheMetadataAwareNameConverterSharesTheNamesItResolvesOutsideDebugMode() {
    let id = "serializer.name_converter.metadata_aware";
    let key = shared_cache_key(&load(enabled()), id);
    assert_build_id(&key.expect("an argument"));

    let container = Load::debug().container(enabled());
    assert_eq!(None, shared_cache_key(&container, id));
}

#[test]
fn testNamedSerializersReservedName() {
    let error = Load::default()
        .try_container(php_array!["named_serializers" => php_array![
            "default" => php_array!["include_built_in_normalizers" => false],
        ]])
        .map(drop)
        .expect_err("an InvalidConfigurationException");
    assert_eq!(
        "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException",
        error.class()
    );
    assert!(error.message().contains(
        "Invalid configuration for path \"serializer.named_serializers\": \"default\" is a reserved name."
    ));
}
