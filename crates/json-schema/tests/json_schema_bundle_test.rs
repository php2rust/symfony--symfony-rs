//! Port of Tests/JsonSchemaBundleTest.php, with its kernel and its
//! application bundle.
//!
//! Upstream: symfony/json-schema Tests/JsonSchemaBundleTest.php Tests/Fixtures/JsonSchemaBundleTestAppBundle.php Tests/Fixtures/JsonSchemaBundleTestKernel.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_json_schema::bundle::JsonSchemaBundle;
use php2rs_rustfony_json_schema::bundle::services::{
    CLASS_SCHEMA_RESOLVER_INTERFACE, DEFINITION_PROCESSOR_INTERFACE,
    PROPERTY_SCHEMA_ENRICHER_INTERFACE, PROPERTY_SCHEMA_PROVIDER_INTERFACE,
    SCHEMA_GENERATOR_INTERFACE, class_schema_resolver_value, definition_processor_value,
    generator_of, property_schema_enricher_value, property_schema_provider_value, register_classes,
};
use php2rs_rustfony_json_schema::property_schema_enricher::{
    PropertySchema, PropertySchemaEnricherInterface,
};
use php2rs_rustfony_json_schema::{Configuration, Result, SchemaDocument};
use symfony_bundle_test::{TestKernel, VarDir, get, registry as bundle_registry};
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::bundle_support::service::{add_class, argument, string_argument};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, BundleInterface,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{SharedContainer, lock};
use symfony_dependency_injection::{ContainerBuilder, Result as DiResult};
use symfony_property_info::bundle::PropertyInfoBundle;
use symfony_serializer::bundle::SerializerBundle;
use symfony_type_info::bundle::TypeInfoBundle;
use symfony_validator::bundle::ValidationBundle;

use crate::extensions::{
    FixedPropertySchemaProvider, IdentifierDefinitionProcessor, IriReferenceClassSchemaResolver,
    MarkingPropertySchemaEnricher,
};
use crate::fixtures::fixture;
use crate::support::ty;

const NS: &str = "Symfony\\Component\\JsonSchema\\Tests\\";
const DESCRIBING_ENRICHER: &str =
    "Symfony\\Component\\JsonSchema\\Tests\\JsonSchemaBundleTestDescribingEnricher";
const MAX_LENGTH_ENRICHER: &str =
    "Symfony\\Component\\JsonSchema\\Tests\\JsonSchemaBundleTestMaxLengthEnricher";
const IRI_RESOLVER: &str =
    "Symfony\\Component\\JsonSchema\\Tests\\Fixtures\\IriReferenceClassSchemaResolver";
const FIXED_PROVIDER: &str =
    "Symfony\\Component\\JsonSchema\\Tests\\Fixtures\\FixedPropertySchemaProvider";
const MARKING_ENRICHER: &str =
    "Symfony\\Component\\JsonSchema\\Tests\\Fixtures\\MarkingPropertySchemaEnricher";
const IDENTIFIER_PROCESSOR: &str =
    "Symfony\\Component\\JsonSchema\\Tests\\Fixtures\\IdentifierDefinitionProcessor";
const PHP_STAN_EXTRACTOR: &str = "Symfony\\Component\\PropertyInfo\\Extractor\\PhpStanExtractor";

/// `[...$property->schema, 'description' => $description]`.
fn described(property: PropertySchema, description: String) -> PropertySchema {
    let mut schema = property.schema.clone();
    schema.insert("description", Value::from(description));
    property.with_schema(schema)
}

/// `JsonSchemaBundleTestDescribingEnricher`.
struct DescribingEnricher;

impl PropertySchemaEnricherInterface for DescribingEnricher {
    fn enrich(
        &self,
        property: PropertySchema,
        _: &Configuration,
        _: &SchemaDocument,
    ) -> Result<PropertySchema> {
        Ok(described(property, "From the app.".to_owned()))
    }
}

/// `JsonSchemaBundleTestMaxLengthEnricher`.
struct MaxLengthEnricher;

impl PropertySchemaEnricherInterface for MaxLengthEnricher {
    fn enrich(
        &self,
        property: PropertySchema,
        _: &Configuration,
        _: &SchemaDocument,
    ) -> Result<PropertySchema> {
        let max_length = match property.schema.get(&Key::from("maxLength")) {
            Some(Value::Int(max_length)) => *max_length,
            _ => return Ok(property),
        };
        Ok(described(
            property,
            format!("At most {max_length} characters."),
        ))
    }
}

type RegisterServices = fn(&mut ContainerBuilder) -> DiResult<()>;

/// `JsonSchemaBundleTestAppBundle`.
#[derive(Debug, Clone, Copy)]
struct AppBundle(RegisterServices);

impl AbstractBundleSubclass for AppBundle {}

impl ConfigurableInterface for AppBundle {
    fn configure(
        &self,
        _: &DefinitionConfigurator,
    ) -> std::result::Result<(), symfony_config::Error> {
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        symfony_finder::embedded::embed("symfony/json-schema-test/AppBundle.php", b"").into_bytes()
    }
}

impl ConfigurableExtensionInterface for AppBundle {
    fn prepend_extension(&self, _: &ContainerConfigurator, _: &SharedContainer) -> DiResult<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        _: &PhpArray,
        _: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> DiResult<()> {
        (self.0)(&mut lock(container))
    }
}

/// The classes of the test's extensions.
fn add_extension_classes(registry: &mut ClassRegistry) {
    add_class(
        registry,
        IRI_RESOLVER,
        &[CLASS_SCHEMA_RESOLVER_INTERFACE],
        |arguments| {
            let class = string_argument(arguments, 0, "class").unwrap();
            Ok(class_schema_resolver_value(
                IRI_RESOLVER,
                Arc::new(IriReferenceClassSchemaResolver::new(&class)),
            ))
        },
    );
    add_class(
        registry,
        FIXED_PROVIDER,
        &[PROPERTY_SCHEMA_PROVIDER_INTERFACE],
        |arguments| {
            let provider = FixedPropertySchemaProvider::new(
                &string_argument(arguments, 0, "class").unwrap(),
                &string_argument(arguments, 1, "property").unwrap(),
                argument(arguments, 2, "schema").as_array().unwrap().clone(),
            );
            Ok(property_schema_provider_value(
                FIXED_PROVIDER,
                Arc::new(provider),
            ))
        },
    );
    add_class(
        registry,
        MARKING_ENRICHER,
        &[PROPERTY_SCHEMA_ENRICHER_INTERFACE],
        |_| {
            Ok(property_schema_enricher_value(
                MARKING_ENRICHER,
                Arc::new(MarkingPropertySchemaEnricher),
            ))
        },
    );
    add_class(
        registry,
        DESCRIBING_ENRICHER,
        &[PROPERTY_SCHEMA_ENRICHER_INTERFACE],
        |_| {
            Ok(property_schema_enricher_value(
                DESCRIBING_ENRICHER,
                Arc::new(DescribingEnricher),
            ))
        },
    );
    add_class(
        registry,
        MAX_LENGTH_ENRICHER,
        &[PROPERTY_SCHEMA_ENRICHER_INTERFACE],
        |_| {
            Ok(property_schema_enricher_value(
                MAX_LENGTH_ENRICHER,
                Arc::new(MaxLengthEnricher),
            ))
        },
    );
    add_class(
        registry,
        IDENTIFIER_PROCESSOR,
        &[DEFINITION_PROCESSOR_INTERFACE],
        |_| {
            Ok(definition_processor_value(
                IDENTIFIER_PROCESSOR,
                Arc::new(IdentifierDefinitionProcessor),
            ))
        },
    );
}

/// The classes of the kernels.
fn registry() -> Arc<ClassRegistry> {
    bundle_registry(|registry| {
        symfony_type_info::services::register_classes(registry);
        symfony_property_info::dependency_injection::register_classes(registry);
        symfony_serializer::dependency_injection::register_classes(registry);
        symfony_validator::dependency_injection::register_classes(registry);
        register_classes(registry);
        add_extension_classes(registry);
    })
}

type Bundles = fn() -> Vec<Arc<dyn BundleInterface>>;

/// `bootKernel($environment, $bundles, $extensionConfigs, $build)` and
/// `$container->get('test.json_schema.generator')->generate(
/// Type::object($class))->getDefinitions()[$definition]['properties']` for
/// each class.
#[track_caller]
fn properties<const N: usize>(
    bundles: Bundles,
    serializer: Option<PhpArray>,
    build: RegisterServices,
    classes: [(&str, &str); N],
) -> [PhpArray; N] {
    let definitions = definitions(bundles, serializer, build, classes.map(|(class, _)| class));
    let mut index = 0;
    classes.map(|(_, name)| {
        let definition = at(&definitions[index], name);
        index += 1;
        at(&definition, "properties")
    })
}

/// `...->generate(Type::object($class))->getDefinitions()` for each class.
#[track_caller]
fn definitions<const N: usize>(
    bundles: Bundles,
    serializer: Option<PhpArray>,
    build: RegisterServices,
    classes: [&str; N],
) -> [PhpArray; N] {
    fixture("");
    let var_dir = Arc::new(VarDir::new());
    let kernel = TestKernel::new(
        "Symfony\\Component\\JsonSchema\\Tests\\Fixtures\\JsonSchemaBundleTestKernel",
        &registry(),
        move || {
            let mut all: Vec<Arc<dyn BundleInterface>> = vec![
                Arc::new(TypeInfoBundle::bundle()),
                Arc::new(PropertyInfoBundle::bundle()),
                Arc::new(JsonSchemaBundle::bundle()),
            ];
            all.extend(bundles());
            all
        },
    )
    .in_dir(&var_dir)
    .with_build(move |container| {
        container
            .set_alias("test.json_schema.generator", "json_schema.generator")?
            .set_public(true);
        build(container)
    })
    .with_configuration(move |container| {
        if let Some(config) = &serializer {
            container.extension("serializer", config.clone(), false)?;
        }
        Ok(())
    })
    .boot();
    let generator = generator_of(&get(&kernel, "test.json_schema.generator")).unwrap();
    classes.map(|class| {
        generator
            .generate(&ty::object(class), &Configuration::default(), None)
            .unwrap()
            .get_definitions()
    })
}

/// The array `$array[$key]`.
#[track_caller]
fn at(array: &PhpArray, key: &str) -> PhpArray {
    match array.get(&Key::from(key)) {
        Some(Value::Array(value)) => value.clone(),
        other => panic!("{key}: {other:?} of {array:?}"),
    }
}

fn no_bundles() -> Vec<Arc<dyn BundleInterface>> {
    Vec::new()
}

/// `$container->register($id, $class)->setArguments($arguments)
/// ->setAutoconfigured(true)`.
fn extension(
    container: &mut ContainerBuilder,
    id: &str,
    class: &str,
    arguments: PhpArray,
) -> DiResult<()> {
    container
        .register(id, Some(class))?
        .set_arguments(arguments)
        .set_autoconfigured(true);
    Ok(())
}

#[test]
fn testGeneratorIsWiredToTheTaggedExtensions() {
    let mut container = ContainerBuilder::new();
    let bundle = JsonSchemaBundle::bundle();
    bundle.build(&mut container).unwrap();
    bundle
        .get_container_extension()
        .unwrap()
        .unwrap()
        .load(&[Value::Array(PhpArray::new())], &mut container)
        .unwrap();

    assert_eq!(
        "json_schema.generator",
        container
            .get_alias(SCHEMA_GENERATOR_INTERFACE)
            .unwrap()
            .to_string()
    );

    let definition = container.get_definition("json_schema.generator").unwrap();
    for (index, tag) in [
        (2_i64, "json_schema.class_schema_resolver"),
        (3, "json_schema.property_schema_provider"),
        (4, "json_schema.property_schema_enricher"),
        (5, "json_schema.definition_processor"),
    ] {
        let argument = definition.argument(index).unwrap();
        let argument = IteratorArgument::from_value(&argument).unwrap();
        assert_eq!(Some(tag), argument.tag().as_deref());
    }
}

#[test]
fn testGeneratorDescribesClasses() {
    let [definitions] = definitions(no_bundles, None, |_| Ok(()), [&fixture("Author")]);

    assert_eq!(
        php_array![
            "type" => "object",
            "properties" => php_array!["name" => php_array!["type" => "string"]],
        ],
        at(&definitions, "Author")
    );
}

#[test]
fn testGenericPropertiesAreExtracted() {
    // PropertyInfoBundle does not register this extractor when phpstan/phpdoc-parser is only a dev dependency of the root package
    let [definitions] = definitions(
        no_bundles,
        None,
        |container| {
            container
                .register("property_info.phpstan_extractor", Some(PHP_STAN_EXTRACTOR))?
                .add_tag(
                    "property_info.type_extractor",
                    php_array!["priority" => -1000],
                );
            Ok(())
        },
        [&fixture("Generic\\Inbox")],
    );
    let data = |envelope: &str| at(&at(&at(&definitions, envelope), "properties"), "data");

    assert_eq!(php_array!["type" => "string"], data("Envelope-of.string"));
    assert_eq!(
        php_array!["$ref" => "#/$defs/Customer"],
        data("Envelope-of.Customer")
    );
}

#[test]
fn testExtensionsAreAutoconfigured() {
    let [properties] = properties(
        no_bundles,
        None,
        |container| {
            extension(
                container,
                "app.iri_resolver",
                IRI_RESOLVER,
                php_array![fixture("Author")],
            )?;
            extension(
                container,
                "app.isbn_provider",
                FIXED_PROVIDER,
                php_array![
                    fixture("BookWithAuthors"),
                    "title",
                    php_array!["type" => "string", "format" => "isbn"],
                ],
            )?;
            extension(
                container,
                "app.marking_enricher",
                MARKING_ENRICHER,
                PhpArray::new(),
            )?;
            extension(
                container,
                "app.identifier_processor",
                IDENTIFIER_PROCESSOR,
                PhpArray::new(),
            )
        },
        [(&fixture("BookWithAuthors"), "BookWithAuthors")],
    );

    assert_eq!(
        php_array!["type" => "string", "format" => "isbn", "x-enriched" => true],
        at(&properties, "title")
    );
    assert_eq!(
        php_array!["type" => "string", "format" => "iri-reference", "x-enriched" => true],
        at(&properties, "author")
    );
    assert_eq!(php_array!["type" => "string"], at(&properties, "@id"));
}

#[test]
fn testBuiltInExtensionsRunAroundTheOnesOfOtherBundles() {
    let [properties] = properties(
        || {
            let app = AppBundle(|container| {
                extension(
                    container,
                    "app.date_resolver",
                    IRI_RESOLVER,
                    php_array!["DateTimeImmutable"],
                )?;
                extension(
                    container,
                    "app.describing_enricher",
                    DESCRIBING_ENRICHER,
                    PhpArray::new(),
                )
            });
            vec![Arc::new(AbstractBundle::new(
                "Symfony\\Component\\JsonSchema\\Tests\\Fixtures\\JsonSchemaBundleTestAppBundle",
                app,
            ))]
        },
        None,
        |_| Ok(()),
        [(
            &format!("{NS}JsonSchemaBundleTestEvent"),
            "JsonSchemaBundleTestEvent",
        )],
    );

    assert_eq!(
        php_array![
            "type" => "string", "format" => "iri-reference", "description" => "From the app.",
        ],
        at(&properties, "startsAt")
    );
    assert_eq!(
        php_array!["type" => "string", "description" => "From the attribute."],
        at(&properties, "title")
    );
}

#[test]
fn testValidatorConstraintsAreIgnoredWithoutTheValidator() {
    let [properties] = properties(
        no_bundles,
        None,
        |_| Ok(()),
        [(
            &format!("{NS}JsonSchemaBundleTestCoupon"),
            "JsonSchemaBundleTestCoupon",
        )],
    );

    assert_eq!(php_array!["type" => "string"], at(&properties, "code"));
}

#[test]
fn testValidatorConstraintsAreDescribed() {
    let [properties] = properties(
        || vec![Arc::new(ValidationBundle::bundle())],
        None,
        |container| {
            // the validator bundle expects parameters that FrameworkBundle defines
            container.set_parameter("kernel.charset", "UTF-8")?;
            container.set_parameter("kernel.enabled_locales", PhpArray::new())?;
            extension(
                container,
                "app.max_length_enricher",
                MAX_LENGTH_ENRICHER,
                PhpArray::new(),
            )
        },
        [(
            &format!("{NS}JsonSchemaBundleTestCoupon"),
            "JsonSchemaBundleTestCoupon",
        )],
    );

    assert_eq!(
        php_array![
            "type" => "string", "maxLength" => 10, "description" => "At most 10 characters.",
        ],
        at(&properties, "code")
    );
}

#[test]
fn testSerializerMappingAndDefaultContextAreFollowed() {
    let [article, drawing] = properties(
        || vec![Arc::new(SerializerBundle::bundle())],
        Some(php_array!["default_context" => php_array!["datetime_format" => "Y-m-d"]]),
        |_| Ok(()),
        [
            (
                &format!("{NS}JsonSchemaBundleTestArticle"),
                "JsonSchemaBundleTestArticle",
            ),
            (&fixture("Drawing"), "Drawing"),
        ],
    );

    assert_eq!(
        php_array!["published_on" => php_array!["type" => "string", "format" => "date"]],
        article
    );
    assert!(at(&drawing, "main").get(&Key::from("anyOf")).is_some());
}
