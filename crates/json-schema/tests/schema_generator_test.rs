//! `SchemaGenerator`.
//!
//! Upstream: symfony/json-schema Tests/SchemaGeneratorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::{
    JSON_PRESERVE_ZERO_FRACTION, JSON_PRETTY_PRINT, JSON_UNESCAPED_SLASHES,
};
use php2rs_compatibility_tools::value::reflection::{MethodInfo, ParameterInfo};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_json_schema::class_schema_resolver::NativeClassSchemaResolver;
use php2rs_rustfony_json_schema::definition_policy::ShortNameDefinitionPolicy;
use php2rs_rustfony_json_schema::property_schema_enricher::AttributePropertySchemaEnricher;
use php2rs_rustfony_json_schema::{
    Configuration, DefinitionParent, Dialect, Direction, GeneratorOptions, NullSyntax, Options,
    Parameter, SchemaDocument, SchemaGenerator, SchemaGeneratorInterface, ValidationGroup,
};
use rstest::rstest;
use symfony_property_info::PropertyInfoExtractor;
use symfony_property_info::extractor::{PhpDocExtractor, ReflectionExtractor};
use symfony_serializer::name_converter::CamelCaseToSnakeCaseNameConverter;
use symfony_type_info::reflection::Function;
use symfony_type_info::{Type, TypeIdentifier};
use symfony_validator::constraints::group_sequence::GroupSequence;

use crate::extensions::{
    Call, ConstantNameDefinitionPolicy, FailingPropertySchemaProvider, FallbackClassSchemaResolver,
    FixedPropertySchemaProvider, FixedSchemaPropertySchemaEnricher, IdentifierDefinitionProcessor,
    IriReferenceClassSchemaResolver, ListOfClassSchemaResolver, MarkingPropertySchemaEnricher,
    RecordingClassSchemaResolver, RecordingDefinitionPolicy, RecordingDefinitionProcessor,
    RecordingNameConverter, RecordingPropertyListExtractor,
};
use crate::fixtures::fixture;
use crate::support::{
    assert_error, assert_same, assert_same_schema, assert_same_values, at, classes, create,
    create_php_doc_property_info, create_reflection_property_info, create_with, definition,
    generate, generate_for_method, generate_in, generate_with, has_key, json, json_with, keys,
    object, root, strings, ty, types,
};

#[test]
fn testGenericSpecializationDependsOnTypeInfoMappingSupport() {
    let generator = create();
    let raw = ty::object(&fixture("Generic\\Envelope"));
    let subject = ty::generic(&raw, &[&Type::string()]);
    let document = SchemaDocument::new();
    let schema = generate_in(&generator, &subject, &document);
    assert_same(
        php_array!["$ref" => "#/$defs/Envelope-of.string"],
        schema.get_root(),
    );
    assert_same_schema(
        php_array!["type" => "string"],
        definition(&schema, &["Envelope-of.string", "properties", "data"]),
    );
    assert_eq!(
        types(&[("Envelope-of.string", &subject)]),
        document.get_definition_types()
    );
    let schema = generate(&generator, &ty::object(&fixture("Generic\\Inbox")));
    let properties = definition(&schema, &["Inbox", "properties"]);
    assert_same(
        php_array!["$ref" => "#/$defs/Envelope-of.string"],
        at(&properties, &["message"]),
    );
    assert_same(
        php_array!["$ref" => "#/$defs/Envelope-of.Customer"],
        at(properties, &["customer"]),
    );
}

#[rstest]
#[case("AccountWithAccessors")]
#[case("Author")]
#[case("AuthorSpotlight")]
#[case("AuthorWithBiography")]
#[case("BookWithAuthors")]
#[case("CamelCaseProperties")]
#[case("Catalog\\Product")]
#[case("ConstrainedOrder")]
#[case("ConstructorInitializedShipment")]
#[case("ContactWithFormatConstraints")]
#[case("DocumentedArticle")]
#[case("Drawing")]
#[case("EnumCollectionDefaults")]
#[case("GroupedProduct")]
#[case("Inventory\\Product")]
#[case("Library")]
#[case("NativeObjectProperties")]
#[case("NestedAttributesBook")]
#[case("NonSerializableProperties")]
#[case("NullableConstraints")]
#[case("NullableUnionChoice")]
#[case("PrivatelyConstructedSnapshot")]
#[case("ProductPair")]
#[case("PublishedArticle")]
#[case("RepeatedConstraints")]
#[case("ScalarProperties")]
#[case("SelfReferencingCategory")]
#[case("SequencedSignup")]
#[case("SerializerMappedAccount")]
#[case("Shelf")]
#[case("StrictInput")]
#[case("UnionProperties")]
#[case("ValidatedRegistration")]
fn testGeneratesTheExpectedSchema(#[case] class: &str) {
    let schema = generate(&create(), &ty::object(&fixture(class)));
    let file = format!(
        "{}/tests/schemas/{}.schema.json",
        env!("CARGO_MANIFEST_DIR"),
        class.replace('\\', "/")
    );
    let flags = JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION;
    let json = json_with(schema.json_serialize(), flags);
    assert_eq!(std::fs::read_to_string(file).unwrap(), format!("{json}\n"));
}

#[test]
fn testGmpIsAString() {
    assert_same(
        php_array!["type" => "string"],
        create()
            .generate(&ty::object("GMP"), &Configuration::default(), None)
            .unwrap()
            .get_root(),
    );
}

#[test]
fn testBcMathNumberIsAString() {
    assert_same(
        php_array!["type" => "string"],
        create()
            .generate(
                &ty::object("BcMath\\Number"),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_root(),
    );
}

#[test]
fn testDifferentShapesNamedAlikeThrow() {
    let error = SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            definition_policy: Some(Arc::new(ConstantNameDefinitionPolicy::new("Shape"))),
            ..GeneratorOptions::default()
        },
    )
    .generate(
        &ty::object(&fixture("BookWithAuthors")),
        &Configuration::default(),
        None,
    )
    .unwrap_err();
    assert_error(
        &error,
        "LogicException",
        &format!(
            "Definition \"Shape\" already describes class \"{}\" with a different type or configuration, it cannot also describe class \"{}\", \"{}\" must return distinct names for distinct shapes.",
            fixture("BookWithAuthors"),
            fixture("Author"),
            "Symfony\\Component\\JsonSchema\\Tests\\Fixtures\\ConstantNameDefinitionPolicy"
        ),
    );
}

#[test]
fn testSameClassWithDifferentIgnoredAttributesDoesNotClash() {
    let generator = create();
    let narrowed = generator
        .generate(
            &ty::object(&fixture("Author")),
            &Configuration::new(Options {
                ignored_attributes: strings(&["name"]),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    let full = generator
        .generate(
            &ty::object(&fixture("Author")),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same(
        php_array!["Author-ignored.name"],
        keys(narrowed.get_definitions()),
    );
    assert_same(php_array!["Author"], keys(full.get_definitions()));
    let author = definition(&narrowed, &["Author-ignored.name"]);
    assert!(
        !has_key(author.clone(), "properties") || !has_key(at(author, &["properties"]), "name")
    );
    assert!(has_key(
        at(full.get_definitions(), &["Author", "properties"]),
        "name"
    ));
}

#[test]
fn testDocumentCollectsTheDefinitionsOfEveryCall() {
    let generator = create();
    let document = SchemaDocument::new();
    let book = generator
        .generate(
            &ty::object(&fixture("BookWithAuthors")),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    let category = generator
        .generate(
            &ty::object(&fixture("SelfReferencingCategory")),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    assert_same(
        php_array!["BookWithAuthors", "Author"],
        keys(book.get_definitions()),
    );
    assert_same(
        php_array!["SelfReferencingCategory"],
        keys(category.get_definitions()),
    );
    assert_same(
        php_array!["BookWithAuthors", "Author", "SelfReferencingCategory"],
        keys(document.get_definitions()),
    );
}

#[test]
fn testDocumentKnowsTheClassOfEveryDefinition() {
    let generator = create();
    let document = SchemaDocument::new();
    generator
        .generate(
            &ty::object(&fixture("BookWithAuthors")),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    generator
        .generate(
            &ty::object(&fixture("Catalog\\Product")),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    generator
        .generate(
            &ty::object(&fixture("Inventory\\Product")),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    assert_eq!(
        classes(&[
            ("BookWithAuthors", &fixture("BookWithAuthors")),
            ("Author", &fixture("Author")),
            ("Product", &fixture("Catalog\\Product")),
            ("Inventory.Product", &fixture("Inventory\\Product"))
        ]),
        document.get_definition_classes()
    );
}

#[test]
fn testGeneratorKeepsNoStateBetweenDocuments() {
    let generator = create();
    generator
        .generate(
            &ty::object(&fixture("Catalog\\Product")),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["$ref" => "#/$defs/Product"],
        generator
            .generate(
                &ty::object(&fixture("Inventory\\Product")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_root(),
    );
    let document = SchemaDocument::new();
    generator
        .generate(
            &ty::object(&fixture("Catalog\\Product")),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    assert_same_schema(
        php_array!["$ref" => "#/$defs/Inventory.Product"],
        generator
            .generate(
                &ty::object(&fixture("Inventory\\Product")),
                &Configuration::default(),
                Some(&document),
            )
            .unwrap()
            .get_root(),
    );
}

#[test]
fn testDifferentShapesNamedAlikeThrowAcrossTheCallsOfADocument() {
    let generator = create();
    let document = SchemaDocument::new();
    generator
        .generate(
            &ty::object(&fixture("Author")),
            &Configuration::new(Options {
                attributes: Some(php_array!["first_name"]),
                ..Options::default()
            }),
            Some(&document),
        )
        .unwrap();
    let error = generator
        .generate(
            &ty::object(&fixture("Author")),
            &Configuration::new(Options {
                attributes: Some(php_array!["first", "name"]),
                ..Options::default()
            }),
            Some(&document),
        )
        .unwrap_err();
    assert_error(
        &error,
        "LogicException",
        &format!(
            "Definition \"Author-first_name\" already describes class \"{}\" with a different type or configuration",
            fixture("Author")
        ),
    );
}

#[test]
fn testShapesNamedAlikeDoNotClashInSeparateDocuments() {
    let generator = create();
    generator
        .generate(
            &ty::object(&fixture("Author")),
            &Configuration::new(Options {
                attributes: Some(php_array!["first_name"]),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    let schema = generator
        .generate(
            &ty::object(&fixture("Author")),
            &Configuration::new(Options {
                attributes: Some(php_array!["first", "name"]),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_same(
        php_array!["Author-first_name"],
        keys(schema.get_definitions()),
    );
}

#[test]
fn testDocumentRejectsAnotherReferencePath() {
    let document = SchemaDocument::new();
    create()
        .generate(
            &ty::object(&fixture("Author")),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    let error = create()
        .generate(
            &ty::object(&fixture("Author")),
            &Configuration::new(Options {
                dialect: Dialect::open_api_31(),
                ..Options::default()
            }),
            Some(&document),
        )
        .unwrap_err();
    assert_error(
        &error,
        "LogicException",
        "The definitions of this document are referenced as \"#/$defs/\", they cannot also be referenced as \"#/components/schemas/\".",
    );
}

#[test]
fn testExtensionsDescribeOtherTypesInTheDocument() {
    let generator = SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            definition_policy: Some(Arc::new(ShortNameDefinitionPolicy::new())),
            class_schema_resolvers: vec![Arc::new(ListOfClassSchemaResolver::new(
                &fixture("Shelf"),
                &fixture("Author"),
            ))],
            ..GeneratorOptions::default()
        },
    );
    let schema = generator
        .generate(
            &ty::object(&fixture("Library")),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same(
        php_array!["Library", "Author"],
        keys(schema.get_definitions()),
    );
    assert_same_schema(
        php_array!["type" => "array", "items" => php_array!["$ref" => "#/$defs/Author"]],
        at(
            schema.get_definitions(),
            &["Library", "properties", "shelf"],
        ),
    );
}

#[test]
fn testDocumentDescribesTypesOnlyWhileASchemaIsGenerated() {
    let error = SchemaDocument::new()
        .describe(&Type::int(), &Configuration::default(), None)
        .unwrap_err();
    assert_error(
        &error,
        "LogicException",
        "Types can only be described while a schema is generated in this document.",
    );
}

#[test]
fn testFailedGenerationLeavesTheDocumentAsItWas() {
    let generator = create();
    let document = SchemaDocument::new();
    generator
        .generate(
            &ty::object(&fixture("SelfReferencingCategory")),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    let error = create_with(GeneratorOptions {
        property_schema_providers: vec![Arc::new(FailingPropertySchemaProvider::new(&fixture(
            "Author",
        )))],
        ..GeneratorOptions::default()
    })
    .generate(
        &ty::object(&fixture("BookWithAuthors")),
        &Configuration::default(),
        Some(&document),
    )
    .unwrap_err();
    assert_error(&error, "InvalidArgumentException", "");
    assert_eq!(
        classes(&[(
            "SelfReferencingCategory",
            &fixture("SelfReferencingCategory")
        )]),
        document.get_definition_classes()
    );
    assert_same(
        php_array!["SelfReferencingCategory"],
        keys(document.get_definitions()),
    );
    assert_same_schema(
        generator
            .generate(
                &ty::object(&fixture("BookWithAuthors")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .to_array(),
        generator
            .generate(
                &ty::object(&fixture("BookWithAuthors")),
                &Configuration::default(),
                Some(&document),
            )
            .unwrap()
            .to_array(),
    );
}

#[test]
fn testFailedGenerationDoesNotSetTheReferencePathOfTheDocument() {
    let document = SchemaDocument::new();
    let error = create_with(GeneratorOptions {
        property_schema_providers: vec![Arc::new(FailingPropertySchemaProvider::new(&fixture(
            "Author",
        )))],
        ..GeneratorOptions::default()
    })
    .generate(
        &ty::object(&fixture("Author")),
        &Configuration::new(Options {
            dialect: Dialect::open_api_31(),
            ..Options::default()
        }),
        Some(&document),
    )
    .unwrap_err();
    assert_error(&error, "InvalidArgumentException", "");
    assert_same_schema(
        php_array!["$ref" => "#/$defs/Author"],
        create()
            .generate(
                &ty::object(&fixture("Author")),
                &Configuration::default(),
                Some(&document),
            )
            .unwrap()
            .get_root(),
    );
}

#[test]
fn testFailedDescriptionLeavesNoDefinitionBehind() {
    let generator = SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            definition_policy: Some(Arc::new(ShortNameDefinitionPolicy::new())),
            class_schema_resolvers: vec![Arc::new(FallbackClassSchemaResolver::new(
                &fixture("Shelf"),
                &fixture("Author"),
            ))],
            property_schema_providers: vec![Arc::new(FailingPropertySchemaProvider::new(
                &fixture("Author"),
            ))],
            ..GeneratorOptions::default()
        },
    );
    let document = SchemaDocument::new();
    let schema = generator
        .generate(
            &ty::object(&fixture("Library")),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    assert_same_schema(
        php_array!["type" => "object"],
        at(
            schema.get_definitions(),
            &["Library", "properties", "shelf"],
        ),
    );
    assert_eq!(
        classes(&[("Library", &fixture("Library"))]),
        document.get_definition_classes()
    );
}

#[test]
fn testUnionWithAnUnconstrainedMemberLeavesNoDefinitionBehind() {
    let document = SchemaDocument::new();
    let schema = create()
        .generate(
            &ty::union(&[&ty::object(&fixture("Author")), &ty::template("T", None)]),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    assert_same(
        keys(document.get_definitions()),
        keys(schema.get_definitions()),
    );
}

#[test]
fn testCreateAddsTheGivenExtensions() {
    let generator = create_with(GeneratorOptions {
        definition_policy: Some(Arc::new(ConstantNameDefinitionPolicy::new("Shape"))),
        class_schema_resolvers: vec![Arc::new(IriReferenceClassSchemaResolver::new(&fixture(
            "Author",
        )))],
        property_schema_providers: vec![Arc::new(FixedPropertySchemaProvider::new(
            &fixture("BookWithAuthors"),
            "title",
            php_array!["type" => "string", "format" => "isbn"],
        ))],
        property_schema_enrichers: vec![Arc::new(MarkingPropertySchemaEnricher)],
        definition_processors: vec![Arc::new(RecordingDefinitionProcessor::new("custom"))],
        ..GeneratorOptions::default()
    });
    let schema = generator
        .generate(
            &ty::object(&fixture("BookWithAuthors")),
            &Configuration::default(),
            None,
        )
        .unwrap();
    let definition = at(schema.get_definitions(), &["Shape"]);
    assert_same_schema(php_array!["$ref" => "#/$defs/Shape"], schema.get_root());
    assert_same_schema(
        php_array!["type" => "string", "format" => "isbn", "x-enriched" => true],
        at(&definition, &["properties", "title"]),
    );
    assert_same_schema(
        php_array!["type" => "string", "format" => "iri-reference", "x-enriched" => true],
        at(&definition, &["properties", "author"]),
    );
    assert_same(php_array!["custom"], at(&definition, &["x-processors"]));
}

#[test]
fn testCreateRunsTheGivenEnrichersAfterTheBuiltInOnes() {
    let generator = create_with(GeneratorOptions {
        property_schema_enrichers: vec![Arc::new(FixedSchemaPropertySchemaEnricher::new(
            php_array!["type" => "string"],
        ))],
        ..GeneratorOptions::default()
    });
    let definition = at(
        generator
            .generate(
                &ty::object(&fixture("DocumentedArticle")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["DocumentedArticle"],
    );
    assert_same_schema(
        php_array!["type" => "string"],
        at(&definition, &["properties", "slug"]),
    );
}

#[test]
fn testCreateRunsTheGivenResolversBeforeTheBuiltInOnes() {
    let generator = create_with(GeneratorOptions {
        class_schema_resolvers: vec![Arc::new(IriReferenceClassSchemaResolver::new(
            "DateTimeImmutable",
        ))],
        ..GeneratorOptions::default()
    });
    let properties = at(
        generator
            .generate(
                &ty::object(&fixture("NativeObjectProperties")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["NativeObjectProperties", "properties"],
    );
    assert_same_schema(
        php_array!["type" => "string", "format" => "iri-reference"],
        at(&properties, &["createdAt"]),
    );
}

#[test]
fn testBothDirectionsAreDescribedByDefault() {
    let definition = at(
        create()
            .generate(
                &ty::object(&fixture("Ticket")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["Ticket"],
    );
    assert_same_values(
        &php_array!["id", "title", "note", "secret", "status"],
        &keys(at(&definition, &["properties"])),
    );
    assert_same(true, at(&definition, &["properties", "status", "readOnly"]));
    assert_same(
        true,
        at(&definition, &["properties", "secret", "writeOnly"]),
    );
    assert_same(php_array!["id"], at(&definition, &["required"]));
}

#[test]
fn testInputDirectionDescribesTheWritableProperties() {
    let schema = create()
        .generate(
            &ty::object(&fixture("Ticket")),
            &Configuration::new(Options {
                direction: Some(Direction::Input),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    let definition = at(schema.get_definitions(), &["Ticket-input"]);
    assert_same_values(
        &php_array!["id", "title", "note", "secret"],
        &keys(at(&definition, &["properties"])),
    );
    assert!(!has_key(
        at(&definition, &["properties", "secret"]),
        "writeOnly"
    ));
    assert_same(php_array!["id"], at(&definition, &["required"]));
}

#[test]
fn testOutputDirectionDescribesTheReadablePropertiesAndRequiresTheInitializedOnes() {
    let schema = create()
        .generate(
            &ty::object(&fixture("Ticket")),
            &Configuration::new(Options {
                direction: Some(Direction::Output),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    let definition = at(schema.get_definitions(), &["Ticket-output"]);
    assert_same_values(
        &php_array!["id", "title", "note", "status"],
        &keys(at(&definition, &["properties"])),
    );
    assert!(!has_key(
        at(&definition, &["properties", "status"]),
        "readOnly"
    ));
    assert_same_values(
        &php_array!["id", "title", "status"],
        at(&definition, &["required"]).as_array().unwrap(),
    );
}

#[test]
fn testOutputDirectionRequiresTheTypePropertyOfADiscriminatorMap() {
    let schema = create()
        .generate(
            &ty::object(&fixture("Vehicle")),
            &Configuration::new(Options {
                direction: Some(Direction::Output),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["$ref" => "#/$defs/Car-output", "required" => php_array!["type"]],
        at(schema.get_root(), &["anyOf", "0"]),
    );
    assert!(
        at(schema.get_definitions(), &["Car-output", "required"])
            .as_array()
            .unwrap()
            .values()
            .any(|name| name.identical(&"type".into()))
    );
}

#[test]
fn testSerializerContextOfAPropertySelectsTheDateFormat() {
    let generator = create();
    let properties = at(
        generator
            .generate(
                &ty::object(&fixture("DatedEvent")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["DatedEvent", "properties"],
    );
    assert_same_schema(
        php_array!["type" => "string", "format" => "date"],
        at(&properties, &["day"]),
    );
    assert_same_schema(
        php_array!["type" => "string", "format" => "date"],
        at(&properties, &["deadline"]),
    );
    assert_same_schema(
        php_array!["type" => "string", "format" => "date-time"],
        at(&properties, &["createdAt"]),
    );
    let properties = at(
        generator
            .generate(
                &ty::object(&fixture("DatedEvent")),
                &Configuration::new(Options {
                    direction: Some(Direction::Input),
                    ..Options::default()
                }),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["DatedEvent-input", "properties"],
    );
    assert_same_schema(
        php_array!["type" => "string"],
        at(&properties, &["deadline"]),
    );
}

#[test]
fn testParametersBecomeTheProperties() {
    let schema = generate_for_method(&create(), &fixture("SearchTool"), "__invoke");
    let expected = php_array!["type" => "object", "properties" => php_array!["query" => php_array!["type" => "string", "description" => "The text to search for"], "author" => php_array!["anyOf" => php_array![php_array!["$ref" => "#/$defs/Author"], php_array!["type" => "null"]]], "limit" => php_array!["type" => "integer", "default" => 10, "minimum" => 1, "maximum" => 100], "tags" => php_array!["type" => "array", "items" => php_array!["type" => "string"], "default" => PhpArray::new(), "description" => "Only the products with these tags"], "suit" => php_array!["type" => "string", "enum" => php_array!["hearts", "spades"], "default" => "hearts"], "extra" => php_array!["type" => "array", "items" => php_array!["type" => "string"]]], "required" => php_array!["query", "author"]];
    assert_same_schema(expected, schema.get_root());
    assert_same(php_array!["Author"], keys(schema.get_definitions()));
}

#[test]
fn testParametersCanBeClosed() {
    let schema = create()
        .generate_for_parameters(
            &[],
            &Configuration::new(Options {
                allow_extra_attributes: false,
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["type" => "object", "additionalProperties" => false],
        schema.get_root(),
    );
}

#[test]
fn testSameShapeReachedTwiceSharesOneDefinition() {
    let schema = create()
        .generate(
            &ty::object(&fixture("BookWithAuthors")),
            &Configuration::new(Options {
                attributes: Some(
                    php_array!["author" => php_array!["name"], "coAuthor" => php_array!["name"]],
                ),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_same(
        php_array!["BookWithAuthors-author.name_coAuthor.name", "Author-name"],
        keys(schema.get_definitions()),
    );
}

#[test]
fn testReferenceSiblingsAreWrappedInAllOfForOpenApi30() {
    let definition = at(
        create()
            .generate(
                &ty::object(&fixture("AuthorSpotlight")),
                &Configuration::new(Options {
                    dialect: Dialect::open_api_30(),
                    ..Options::default()
                }),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["AuthorSpotlight"],
    );
    assert_same_schema(
        php_array!["allOf" => php_array![php_array!["$ref" => "#/components/schemas/Author"]], "readOnly" => true, "description" => "The highlighted author."],
        at(&definition, &["properties", "author"]),
    );
}

#[test]
fn testReferenceSiblingsAreKeptForOpenApi31() {
    let definition = at(
        create()
            .generate(
                &ty::object(&fixture("AuthorSpotlight")),
                &Configuration::new(Options {
                    dialect: Dialect::open_api_31(),
                    ..Options::default()
                }),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["AuthorSpotlight"],
    );
    assert_same_schema(
        php_array!["$ref" => "#/components/schemas/Author", "readOnly" => true, "description" => "The highlighted author."],
        at(&definition, &["properties", "author"]),
    );
}

#[test]
fn testListRootTypeBecomesAnArrayOfReferences() {
    let schema = create()
        .generate(
            &ty::list(&ty::object(&fixture("Author"))),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["type" => "array", "items" => php_array!["$ref" => "#/$defs/Author"]],
        schema.get_root(),
    );
    assert_same(php_array!["Author"], keys(schema.get_definitions()));
}

#[test]
fn testBuiltinRootTypeHasNoDefinition() {
    let schema = create()
        .generate(&ty::nullable(&Type::int()), &Configuration::default(), None)
        .unwrap();
    assert_same_schema(
        php_array!["type" => php_array!["integer", "null"]],
        schema.get_root(),
    );
    assert_same(PhpArray::new(), schema.get_definitions());
}

#[test]
fn testArrayShapeBecomesAnInlineObject() {
    let schema = create()
        .generate(
            &ty::array_shape(&[
                ("name", &Type::string(), false),
                ("age", &Type::int(), true),
            ]),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["type" => "object", "properties" => php_array!["age" => php_array!["type" => "integer"], "name" => php_array!["type" => "string"]], "required" => php_array!["name"], "additionalProperties" => false],
        schema.get_root(),
    );
}

#[test]
fn testListShapedArrayShapeBecomesAnArray() {
    let schema = create()
        .generate(
            &ty::array_shape(&[("0", &Type::int(), false), ("1", &Type::string(), true)]),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["type" => "array", "items" => php_array!["anyOf" => php_array![php_array!["type" => "integer"], php_array!["type" => "string"]]], "minItems" => 1, "maxItems" => 2],
        schema.get_root(),
    );
}

#[test]
fn testUnsealedListShapedArrayShapeAcceptsExtraItems() {
    let schema = create()
        .generate(
            &ty::unsealed_shape(
                &[("0", &Type::int(), false)],
                Some(&Type::int()),
                Some(&Type::bool()),
            ),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["type" => "array", "items" => php_array!["anyOf" => php_array![php_array!["type" => "boolean"], php_array!["type" => "integer"]]], "minItems" => 1],
        schema.get_root(),
    );
}

#[rstest]
#[case::collection_and_object(ty::array_shape(&[("0", &Type::object(), false), ("1", &ty::collection(&ty::object("ArrayIterator"), Some(&Type::int())), false)]), php_array!["anyOf" => php_array![php_array!["type" => "array", "items" => php_array!["type" => "integer"]], php_array!["type" => "object"]]], 2, Some(2))]
#[case::optional_collection_and_object(ty::array_shape(&[("0", &ty::collection(&ty::object("ArrayIterator"), Some(&Type::int())), true), ("1", &Type::object(), false)]), php_array!["anyOf" => php_array![php_array!["type" => "array", "items" => php_array!["type" => "integer"]], php_array!["type" => "object"]]], 1, Some(2))]
#[case::extra_collection(ty::unsealed_shape(&[("0", &Type::object(), false)], Some(&Type::int()), Some(&ty::collection(&ty::object("ArrayIterator"), Some(&Type::int())))), php_array!["anyOf" => php_array![php_array!["type" => "array", "items" => php_array!["type" => "integer"]], php_array!["type" => "object"]]], 1, None)]
#[case::extra_object(ty::unsealed_shape(&[("0", &ty::collection(&ty::object("ArrayIterator"), Some(&Type::int())), false)], Some(&Type::int()), Some(&Type::object())), php_array!["anyOf" => php_array![php_array!["type" => "array", "items" => php_array!["type" => "integer"]], php_array!["type" => "object"]]], 1, None)]
#[case::date_and_object(ty::array_shape(&[("0", &Type::object(), false), ("1", &ty::object("DateTimeImmutable"), false)]), php_array!["anyOf" => php_array![php_array!["type" => "string", "format" => "date-time"], php_array!["type" => "object"]]], 2, Some(2))]
#[case::object_and_collection_with_the_same_string_representation(ty::array_shape(&[("0", &ty::object("ArrayIterator"), false), ("1", &ty::collection(&ty::object("ArrayIterator"), None), false)]), php_array!["anyOf" => php_array![php_array!["$ref" => "#/$defs/ArrayIterator"], php_array!["type" => "array", "items" => object()]]], 2, Some(2))]
#[case::only_extra_items(ty::unsealed_shape(&[], Some(&Type::int()), Some(&Type::string())), php_array!["type" => "string"], 0, None)]
fn testListShapedArrayShapePreservesSerializedItemTypes(
    #[case] subject: Type,
    #[case] items: PhpArray,
    #[case] min_items: i64,
    #[case] max_items: Option<i64>,
) {
    let schema = generate(&create(), &subject);
    let mut expected = php_array!["type" => "array", "items" => items];
    if min_items != 0 {
        expected.insert("minItems", min_items.into());
    }
    if let Some(max_items) = max_items {
        expected.insert("maxItems", max_items.into());
    }
    assert_same_schema(expected, schema.get_root());
}

#[rstest]
#[case::duplicate_types(vec![Type::int(), Type::int()], php_array!["type" => "integer"])]
#[case::classes_with_the_same_schema(vec![ty::object("DateTime"), ty::object("DateTimeImmutable")], php_array!["type" => "string", "format" => "date-time"])]
#[case::mixed(vec![Type::int(), Type::mixed()], PhpArray::new())]
#[case::mixed_and_unrepresentable_type(vec![Type::mixed(), Type::builtin(TypeIdentifier::Callable)], PhpArray::new())]
#[case::unrepresentable_type(vec![Type::int(), Type::builtin(TypeIdentifier::Callable)], php_array!["type" => "integer"])]
#[case::null_only(vec![Type::null()], php_array!["type" => "null"])]
#[case::nullable_scalar(vec![Type::int(), Type::null()], php_array!["type" => php_array!["integer", "null"]])]
fn testListShapedArrayShapeCombinesItemSchemas(#[case] types: Vec<Type>, #[case] items: PhpArray) {
    let count = i64::try_from(types.len()).unwrap();
    let keys: Vec<String> = (0..types.len()).map(|key| key.to_string()).collect();
    let shape: Vec<_> = keys
        .iter()
        .zip(&types)
        .map(|(key, ty)| (key.as_str(), ty, false))
        .collect();
    let schema = generate(&create(), &ty::array_shape(&shape));
    let items = if items.is_empty() {
        object()
    } else {
        items.into()
    };
    assert_same_schema(
        php_array!["type" => "array", "items" => items, "minItems" => count, "maxItems" => count],
        schema.get_root(),
    );
}

#[rstest]
#[case::json_schema(Dialect::json_schema_202012(),  php_array!["anyOf" => php_array![php_array!["type" => "array", "items" => php_array!["type" => "integer"]], php_array!["type" => "object"], php_array!["type" => "null"]]])]
#[case::openapi_3_0(Dialect::open_api_30(), php_array!["anyOf" => php_array![php_array!["type" => "array", "items" => php_array!["type" => "integer"]], php_array!["type" => "object"]], "nullable" => true])]
#[case::openapi_3_1(Dialect::open_api_31(),  php_array!["anyOf" => php_array![php_array!["type" => "array", "items" => php_array!["type" => "integer"]], php_array!["type" => "object"], php_array!["type" => "null"]]])]
fn testListShapedArrayShapePreservesNullableCollectionItems(
    #[case] dialect: Dialect,
    #[case] items: PhpArray,
) {
    let subject = ty::array_shape(&[
        ("0", &Type::object(), false),
        (
            "1",
            &ty::collection(&ty::object("ArrayIterator"), Some(&Type::int())),
            false,
        ),
        ("2", &Type::null(), false),
    ]);
    let schema = create()
        .generate(
            &subject,
            &Configuration::new(Options {
                dialect,
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_same_schema(items, at(schema.get_root(), &["items"]));
}

#[rstest]
#[case::callable(TypeIdentifier::Callable)]
#[case::resource(TypeIdentifier::Resource)]
fn testListShapedArrayShapePreservesNullableUnionItems(
    #[case] unsupported: TypeIdentifier,
    #[values(
        Dialect::json_schema_202012(),
        Dialect::open_api_30(),
        Dialect::open_api_31()
    )]
    dialect: Dialect,
) {
    let unsupported = Type::builtin(unsupported);
    let (int, nullable_int) = (Type::int(), ty::nullable(&Type::int()));
    let nullable = ty::nullable(&unsupported);
    let items = if dialect.null_syntax == NullSyntax::NullableFlag {
        php_array!["type" => "integer", "nullable" => true]
    } else {
        php_array!["type" => php_array!["integer", "null"]]
    };
    let config = Configuration::new(Options {
        dialect,
        ..Options::default()
    });
    for subject in [
        ty::array_shape(&[("0", &nullable, false), ("1", &int, false)]),
        ty::array_shape(&[("0", &nullable_int, false), ("1", &unsupported, false)]),
        ty::unsealed_shape(&[("0", &int, false)], Some(&int), Some(&nullable)),
        ty::unsealed_shape(
            &[("0", &nullable_int, false)],
            Some(&int),
            Some(&unsupported),
        ),
    ] {
        let schema = generate_with(&create(), &subject, &config);
        assert_same_schema(items.clone(), root(&schema, &["items"]));
    }
}

#[test]
fn testEmptyArrayShapeBecomesAnEmptyArray() {
    let schema = create()
        .generate(&ty::array_shape(&[]), &Configuration::default(), None)
        .unwrap();
    assert_same_schema(
        php_array!["type" => "array", "items" => object(), "maxItems" => 0],
        schema.get_root(),
    );
}

#[test]
fn testClassThatDoesNotExistIsAnObject() {
    let schema = create()
        .generate(
            &ty::object("Symfony\\Component\\JsonSchema\\Tests\\Fixtures\\NotInstalled"),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["NotInstalled" => php_array!["type" => "object"]],
        schema.get_definitions(),
    );
}

#[test]
fn testUnsupportedRootTypeThrows() {
    let error = create()
        .generate(
            &Type::builtin(TypeIdentifier::Callable),
            &Configuration::default(),
            None,
        )
        .unwrap_err();
    assert_error(&error, "InvalidArgumentException", "\"callable\"");
}

#[test]
fn testFlattenProducesNoReferencesWhenAcyclic() {
    let schema = create()
        .generate(
            &ty::object(&fixture("BookWithAuthors")),
            &Configuration::default(),
            None,
        )
        .unwrap()
        .flatten();
    let author = php_array!["type" => "object", "properties" => php_array!["name" => php_array!["type" => "string"]]];
    assert_same(PhpArray::new(), schema.get_definitions());
    assert!(!json(schema.json_serialize()).contains("$ref"));
    assert_same_schema(
        php_array!["type" => "object", "properties" => php_array!["title" => php_array!["type" => "string"], "author" => author.clone(), "coAuthor" => php_array!["anyOf" => php_array![author.clone(), php_array!["type" => "null"]]], "reviewers" => php_array!["type" => "array", "items" => author.clone(), "default" => PhpArray::new()], "authorsByRole" => php_array!["type" => "object", "additionalProperties" => author, "default" => object()], "tags" => php_array!["type" => "array", "items" => php_array!["type" => "string"], "default" => PhpArray::new()]]],
        schema.get_root(),
    );
}

#[test]
fn testFlattenKeepsTheCyclicDefinitions() {
    let schema = create()
        .generate(
            &ty::object(&fixture("SelfReferencingCategory")),
            &Configuration::default(),
            None,
        )
        .unwrap()
        .flatten();
    assert_same_schema(
        php_array!["type" => "object", "properties" => php_array!["name" => php_array!["type" => "string"], "parent" => php_array!["anyOf" => php_array![php_array!["$ref" => "#/$defs/SelfReferencingCategory"], php_array!["type" => "null"]]]]],
        schema.get_root(),
    );
    assert_same(
        php_array!["SelfReferencingCategory"],
        keys(schema.get_definitions()),
    );
}

#[test]
fn testFlattenKeepsThePropertiesOfAReferencedClassWhenASerializedPathAddsOneToIt() {
    let schema = create()
        .generate(
            &ty::object(&fixture("CreditedArticle")),
            &Configuration::default(),
            None,
        )
        .unwrap()
        .flatten();
    assert_same_schema(
        php_array!["type" => "object", "properties" => php_array!["name" => php_array!["type" => "string"], "role" => php_array!["type" => "string", "default" => ""]]],
        at(schema.get_root(), &["properties", "author"]),
    );
}

#[test]
fn testOpenApi30UsesNullableFlag() {
    let config = Configuration::new(Options {
        dialect: Dialect::open_api_30(),
        ..Options::default()
    });
    let scalars = at(
        create()
            .generate(&ty::object(&fixture("ScalarProperties")), &config, None)
            .unwrap()
            .get_definitions(),
        &["ScalarProperties", "properties"],
    );
    let book = at(
        create()
            .generate(&ty::object(&fixture("BookWithAuthors")), &config, None)
            .unwrap()
            .get_definitions(),
        &["BookWithAuthors", "properties"],
    );
    assert_same_schema(
        php_array!["type" => "string", "nullable" => true],
        at(&scalars, &["nickname"]),
    );
    assert_same_schema(
        php_array!["type" => "boolean", "enum" => php_array![true], "default" => true],
        at(&scalars, &["enabled"]),
    );
    assert_same_schema(
        php_array!["allOf" => php_array![php_array!["$ref" => "#/components/schemas/Author"]], "nullable" => true],
        at(&book, &["coAuthor"]),
    );
}

#[test]
fn testNotBlankBooleanRejectsFalseWithTheDialectSyntax() {
    let properties = at(
        create()
            .generate(
                &ty::object(&fixture("ConstrainedOrder")),
                &Configuration::new(Options {
                    dialect: Dialect::open_api_30(),
                    ..Options::default()
                }),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["ConstrainedOrder", "properties"],
    );
    assert_same_schema(
        php_array!["type" => "boolean", "not" => php_array!["enum" => php_array![false]]],
        at(&properties, &["termsAccepted"]),
    );
    assert_same_schema(
        php_array!["type" => "boolean", "nullable" => true, "not" => php_array!["enum" => php_array![false]]],
        at(&properties, &["giftWrapped"]),
    );
}

#[rstest]
#[case::json_schema_2020_12(Dialect::json_schema_202012(), php_array!["type" => php_array!["string", "null"]])]
#[case::openapi_3_1(Dialect::open_api_31(), php_array!["type" => php_array!["string", "null"]])]
#[case::openapi_3_0(Dialect::open_api_30(), php_array!["type" => "string", "nullable" => true])]
fn testNotBlankNormalizersDoNotRestrictTheRawStringLength(
    #[case] dialect: Dialect,
    #[case] nullable_string: PhpArray,
) {
    let not_false = dialect.const_(false.into());
    let empty = dialect.const_("".into());
    let definition = at(
        create()
            .generate(
                &ty::object(&fixture("NormalizedNotBlank")),
                &Configuration::new(Options {
                    dialect,
                    ..Options::default()
                }),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["NormalizedNotBlank"],
    );
    assert_same_schema(
        php_array!["label" => php_array!["type" => "string"], "requiredLabel" => php_array!["type" => "string"], "optionalLabel" => nullable_string, "confirmed" => php_array!["type" => "boolean", "not" => not_false], "tags" => php_array!["type" => "array", "items" => php_array!["type" => "string"], "minItems" => 1], "reference" => php_array!["type" => "string", "minLength" => 1], "code" => php_array!["type" => "string", "minLength" => 2], "contact" => php_array!["type" => "string", "anyOf" => php_array![php_array!["format" => "email"], empty]]],
        at(&definition, &["properties"]),
    );
    assert_same(
        php_array![
            "label",
            "requiredLabel",
            "confirmed",
            "tags",
            "reference",
            "code",
            "contact"
        ],
        at(&definition, &["required"]),
    );
}

#[test]
fn testRepeatedBoundsKeepTheTightestWithTheDialectSyntax() {
    let properties = at(
        create()
            .generate(
                &ty::object(&fixture("RepeatedConstraints")),
                &Configuration::new(Options {
                    dialect: Dialect::open_api_30(),
                    ..Options::default()
                }),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["RepeatedConstraints", "properties"],
    );
    assert_same_schema(
        php_array!["type" => "integer", "default" => 5, "minimum" => 5, "maximum" => 20],
        at(&properties, &["quantity"]),
    );
    assert_same_schema(
        php_array!["type" => "number", "default" => 50.0, "minimum" => 10, "exclusiveMinimum" => true, "maximum" => 100, "exclusiveMaximum" => true],
        at(&properties, &["price"]),
    );
    assert_same_schema(
        php_array!["type" => "integer", "default" => 1, "minimum" => 1, "maximum" => 5, "exclusiveMaximum" => true],
        at(&properties, &["stars"]),
    );
}

#[rstest]
#[case::json_schema_2020_12(Dialect::json_schema_202012())]
#[case::openapi_3_1(Dialect::open_api_31())]
#[case::openapi_3_0(Dialect::open_api_30())]
fn testUnconstrainedPropertiesKeepTheirNullConstraints(#[case] dialect: Dialect) {
    let definition = at(
        create()
            .generate(
                &ty::object(&fixture("UnconstrainedConstraints")),
                &Configuration::new(Options {
                    dialect,
                    ..Options::default()
                }),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["UnconstrainedConstraints"],
    );
    assert_same_schema(
        php_array!["required" => php_array!["not" => php_array!["enum" => php_array![Value::Null]]], "untypedRequired" => php_array!["not" => php_array!["enum" => php_array![Value::Null]]], "choice" => php_array!["enum" => php_array!["a", "b", Value::Null]], "untypedChoice" => php_array!["enum" => php_array!["a", "b", Value::Null]], "requiredWithDefault" => php_array!["default" => "a", "not" => php_array!["enum" => php_array![Value::Null]]], "choiceWithDefault" => php_array!["default" => "a", "enum" => php_array!["a", "b", Value::Null]], "requiredChoice" => php_array!["not" => php_array!["enum" => php_array![Value::Null]], "enum" => php_array!["a", "b"]]],
        at(&definition, &["properties"]),
    );
    assert_same(
        php_array![
            "required",
            "untypedRequired",
            "requiredWithDefault",
            "requiredChoice"
        ],
        at(&definition, &["required"]),
    );
}

#[test]
fn testProvidedSchemasWithKeywordsForOtherTypesKeepTheirNullConstraints() {
    let generator = create_with(GeneratorOptions {
        property_schema_providers: vec![
            Arc::new(FixedPropertySchemaProvider::new(
                &fixture("UnconstrainedConstraints"),
                "required",
                php_array!["format" => "uuid"],
            )),
            Arc::new(FixedPropertySchemaProvider::new(
                &fixture("UnconstrainedConstraints"),
                "choice",
                php_array!["x-kind" => "code"],
            )),
        ],
        ..GeneratorOptions::default()
    });
    let properties = at(
        generator
            .generate(
                &ty::object(&fixture("UnconstrainedConstraints")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["UnconstrainedConstraints", "properties"],
    );
    assert_same_schema(
        php_array!["format" => "uuid", "not" => php_array!["enum" => php_array![Value::Null]]],
        at(&properties, &["required"]),
    );
    assert_same_schema(
        php_array!["x-kind" => "code", "enum" => php_array!["a", "b", Value::Null]],
        at(&properties, &["choice"]),
    );
}

#[test]
fn testRepeatedConstraintsKeepThePatternsOfTheProvidedSchema() {
    let generator = create_with(GeneratorOptions {
        property_schema_providers: vec![Arc::new(FixedPropertySchemaProvider::new(
            &fixture("RepeatedConstraints"),
            "openingTime",
            php_array!["type" => "string", "pattern" => "^[0-2]", "allOf" => php_array![php_array!["maxLength" => 8]]],
        ))],
        ..GeneratorOptions::default()
    });
    let definition = at(
        generator
            .generate(
                &ty::object(&fixture("RepeatedConstraints")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["RepeatedConstraints"],
    );
    assert_same_schema(
        php_array!["type" => "string", "pattern" => "^[0-2]", "allOf" => php_array![php_array!["maxLength" => 8], php_array!["pattern" => "^(\\d{2}:\\d{2}:\\d{2})?$"], php_array!["pattern" => "^(0.*)?$"]], "default" => ""],
        at(&definition, &["properties", "openingTime"]),
    );
}

#[test]
fn testUnsupportedNullSyntaxDropsNullability() {
    let schema = create()
        .generate(
            &ty::object(&fixture("BookWithAuthors")),
            &Configuration::new(Options {
                dialect: Dialect {
                    supports_const: false,
                    supports_numeric_exclusive_bounds: false,
                    supports_examples: false,
                    supports_ref_siblings: false,
                    ..Dialect::new("#/definitions/", NullSyntax::Unsupported)
                },
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["$ref" => "#/definitions/Author"],
        at(
            schema.get_definitions(),
            &["BookWithAuthors", "properties", "coAuthor"],
        ),
    );
}

#[test]
fn testIntersectionTypesBecomeAllOfAndKeepMemberDefinitions() {
    let schema = create()
        .generate(
            &ty::intersection(&[
                &ty::object(&fixture("Author")),
                &ty::object(&fixture("SelfReferencingCategory")),
            ]),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["allOf" => php_array![php_array!["$ref" => "#/$defs/Author"], php_array!["$ref" => "#/$defs/SelfReferencingCategory"]]],
        schema.get_root(),
    );
    assert_same(
        php_array!["Author", "SelfReferencingCategory"],
        keys(schema.get_definitions()),
    );
}

#[test]
fn testGroupsFilterPropertiesAndSuffixTheDefinitionName() {
    let schema = create()
        .generate(
            &ty::object(&fixture("GroupedProduct")),
            &Configuration::new(Options {
                groups: strings(&["product:read"]),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["$ref" => "#/$defs/GroupedProduct-product.read"],
        schema.get_root(),
    );
    assert_same(
        php_array!["id", "name"],
        keys(at(
            schema.get_definitions(),
            &["GroupedProduct-product.read", "properties"],
        )),
    );
}

#[test]
fn testGroupsInAnotherOrderShareTheDefinition() {
    let generator = create();
    let first = generator
        .generate(
            &ty::object(&fixture("GroupedProduct")),
            &Configuration::new(Options {
                groups: strings(&["product:write", "product:read"]),
                ignored_attributes: strings(&["secret", "id"]),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    let second = generator
        .generate(
            &ty::object(&fixture("GroupedProduct")),
            &Configuration::new(Options {
                groups: strings(&["product:read", "product:write"]),
                ignored_attributes: strings(&["id", "secret"]),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_same(
        php_array!["GroupedProduct-product.read_product.write_ignored.id_secret"],
        keys(first.get_definitions()),
    );
    assert_same(
        php_array!["GroupedProduct-product.read_product.write_ignored.id_secret"],
        keys(second.get_definitions()),
    );
}

#[test]
fn testIgnoredAttributesAreRemoved() {
    let schema = create()
        .generate(
            &ty::object(&fixture("GroupedProduct")),
            &Configuration::new(Options {
                groups: strings(&["product:read"]),
                ignored_attributes: strings(&["name"]),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_same(
        php_array!["id"],
        keys(at(
            schema.get_definitions(),
            &["GroupedProduct-product.read_ignored.name", "properties"],
        )),
    );
}

#[test]
fn testAttributesAreNarrowedIntoNestedDefinitions() {
    let schema = create()
        .generate(
            &ty::object(&fixture("NestedAttributesBook")),
            &Configuration::new(Options {
                attributes: Some(php_array![0 => "title", "author" => php_array!["name"]]),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["$ref" => "#/$defs/NestedAttributesBook-title_author.name"],
        schema.get_root(),
    );
    assert_same(
        php_array!["title", "author"],
        keys(at(
            schema.get_definitions(),
            &["NestedAttributesBook-title_author.name", "properties"],
        )),
    );
    assert_same_schema(
        php_array!["$ref" => "#/$defs/AuthorWithBiography-name"],
        at(
            schema.get_definitions(),
            &[
                "NestedAttributesBook-title_author.name",
                "properties",
                "author",
            ],
        ),
    );
    assert_same(
        php_array!["name"],
        keys(at(
            schema.get_definitions(),
            &["AuthorWithBiography-name", "properties"],
        )),
    );
}

#[test]
fn testDefinitionPrefixAppliesToTheRootOnly() {
    let schema = create()
        .generate(
            &ty::object(&fixture("BookWithAuthors")),
            &Configuration::new(Options {
                definition_prefix: Some("Book".to_owned()),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_same_schema(php_array!["$ref" => "#/$defs/Book"], schema.get_root());
    assert_same(php_array!["Book", "Author"], keys(schema.get_definitions()));
}

#[test]
fn testDefinitionPrefixOnSelfReferencingClassKeepsTheNestedDefinitionSeparate() {
    let schema = create()
        .generate(
            &ty::object(&fixture("SelfReferencingCategory")),
            &Configuration::new(Options {
                definition_prefix: Some("Category".to_owned()),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_same_schema(php_array!["$ref" => "#/$defs/Category"], schema.get_root());
    assert_same(
        php_array!["Category", "SelfReferencingCategory"],
        keys(schema.get_definitions()),
    );
    assert_same_schema(
        php_array!["anyOf" => php_array![php_array!["$ref" => "#/$defs/SelfReferencingCategory"], php_array!["type" => "null"]]],
        at(
            schema.get_definitions(),
            &["Category", "properties", "parent"],
        ),
    );
}

#[test]
fn testDefinitionPolicyReceivesTheOwningPropertyOfNestedDefinitions() {
    let policy = Arc::new(RecordingDefinitionPolicy::default());
    SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            definition_policy: Some(Arc::clone(&policy) as _),
            ..GeneratorOptions::default()
        },
    )
    .generate(
        &ty::object(&fixture("BookWithAuthors")),
        &Configuration::default(),
        None,
    )
    .unwrap();
    assert_eq!(
        vec![
            (ty::object(&fixture("BookWithAuthors")), None),
            (
                ty::object(&fixture("Author")),
                Some(DefinitionParent::new(
                    &fixture("BookWithAuthors"),
                    "author",
                    Configuration::default(),
                    None
                ))
            ),
            (
                ty::object(&fixture("Author")),
                Some(DefinitionParent::new(
                    &fixture("BookWithAuthors"),
                    "coAuthor",
                    Configuration::default(),
                    None
                ))
            )
        ],
        policy.calls()
    );
}

#[test]
fn testDefinitionParentChainsUpToTheRoot() {
    let policy = Arc::new(RecordingDefinitionPolicy::default());
    SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            definition_policy: Some(Arc::clone(&policy) as _),
            ..GeneratorOptions::default()
        },
    )
    .generate(
        &ty::object(&fixture("Library")),
        &Configuration::default(),
        None,
    )
    .unwrap();
    let (author_class, author_parent) = policy.calls()[2].clone();
    let author_parent = author_parent.unwrap();
    let library = author_parent.parent.clone().unwrap();
    assert_eq!(ty::object(&fixture("Author")), author_class);
    assert_eq!(fixture("Shelf"), author_parent.class);
    assert_eq!("topAuthor", author_parent.property);
    assert_eq!(fixture("Library"), library.class);
    assert_eq!("shelf", library.property);
    assert_eq!(None, library.parent);
}

#[test]
fn testDefinitionProcessorsProcessRootAndNestedDefinitions() {
    let generator = SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            definition_processors: vec![Arc::new(IdentifierDefinitionProcessor)],
            ..GeneratorOptions::default()
        },
    );
    let schema = generator
        .generate(
            &ty::object(&fixture("Library")),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["Library" => php_array!["type" => "object", "properties" => php_array!["@id" => php_array!["type" => "string"], "shelf" => php_array!["$ref" => "#/$defs/Shelf"]]], "Shelf" => php_array!["type" => "object", "properties" => php_array!["@id" => php_array!["type" => "string"], "topAuthor" => php_array!["$ref" => "#/$defs/Author"]]], "Author" => php_array!["type" => "object", "properties" => php_array!["@id" => php_array!["type" => "string"], "name" => php_array!["type" => "string"]]]],
        schema.get_definitions(),
    );
}

#[test]
fn testDefinitionProcessorsReceiveTheDefinitionParent() {
    let processor = Arc::new(RecordingDefinitionProcessor::default());
    SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            definition_processors: vec![Arc::clone(&processor) as _],
            ..GeneratorOptions::default()
        },
    )
    .generate(
        &ty::object(&fixture("Library")),
        &Configuration::default(),
        None,
    )
    .unwrap();
    assert_eq!(
        vec![
            (
                ty::object(&fixture("Author")),
                Some(DefinitionParent::new(
                    &fixture("Shelf"),
                    "topAuthor",
                    Configuration::default(),
                    Some(DefinitionParent::new(
                        &fixture("Library"),
                        "shelf",
                        Configuration::default(),
                        None
                    ))
                ))
            ),
            (
                ty::object(&fixture("Shelf")),
                Some(DefinitionParent::new(
                    &fixture("Library"),
                    "shelf",
                    Configuration::default(),
                    None
                ))
            ),
            (ty::object(&fixture("Library")), None)
        ],
        processor.calls()
    );
}

#[test]
fn testDefinitionProcessorsRunBeforeFlatteningInlinesTheDefinitions() {
    let generator = SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            definition_processors: vec![Arc::new(IdentifierDefinitionProcessor)],
            ..GeneratorOptions::default()
        },
    );
    let schema = generator
        .generate(
            &ty::object(&fixture("Shelf")),
            &Configuration::default(),
            None,
        )
        .unwrap()
        .flatten();
    assert_same_schema(
        php_array!["type" => "object", "properties" => php_array!["@id" => php_array!["type" => "string"], "topAuthor" => php_array!["type" => "object", "properties" => php_array!["@id" => php_array!["type" => "string"], "name" => php_array!["type" => "string"]]]]],
        schema.get_root(),
    );
}

#[test]
fn testDefinitionProcessorsRunInRegistrationOrder() {
    let generator = SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            definition_processors: vec![
                Arc::new(RecordingDefinitionProcessor::new("first")),
                Arc::new(RecordingDefinitionProcessor::new("second")),
            ],
            ..GeneratorOptions::default()
        },
    );
    let definition = at(
        generator
            .generate(
                &ty::object(&fixture("Author")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["Author"],
    );
    assert_same(
        php_array!["first", "second"],
        at(&definition, &["x-processors"]),
    );
}

#[test]
fn testDefinitionProcessorsDoNotRunOnResolvedClasses() {
    let processor = Arc::new(RecordingDefinitionProcessor::default());
    SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            class_schema_resolvers: vec![Arc::new(NativeClassSchemaResolver::default())],
            definition_processors: vec![Arc::clone(&processor) as _],
            ..GeneratorOptions::default()
        },
    )
    .generate(
        &ty::object("DateTimeImmutable"),
        &Configuration::default(),
        None,
    )
    .unwrap();
    assert_eq!(Vec::<Call>::new(), processor.calls());
}

#[test]
fn testClassSchemaResolversReceiveTheDefinitionParent() {
    let resolver = Arc::new(RecordingClassSchemaResolver::default());
    SchemaGenerator::new(
        create_php_doc_property_info(),
        GeneratorOptions {
            class_schema_resolvers: vec![Arc::clone(&resolver) as _],
            ..GeneratorOptions::default()
        },
    )
    .generate(
        &ty::object(&fixture("BookWithAuthors")),
        &Configuration::default(),
        None,
    )
    .unwrap();
    assert_eq!(
        vec![
            (ty::object(&fixture("BookWithAuthors")), None),
            (
                ty::object(&fixture("Author")),
                Some(DefinitionParent::new(
                    &fixture("BookWithAuthors"),
                    "author",
                    Configuration::default(),
                    None
                ))
            ),
            (
                ty::object(&fixture("Author")),
                Some(DefinitionParent::new(
                    &fixture("BookWithAuthors"),
                    "coAuthor",
                    Configuration::default(),
                    None
                ))
            ),
            (
                ty::object(&fixture("Author")),
                Some(DefinitionParent::new(
                    &fixture("BookWithAuthors"),
                    "reviewers",
                    Configuration::default(),
                    None
                ))
            ),
            (
                ty::object(&fixture("Author")),
                Some(DefinitionParent::new(
                    &fixture("BookWithAuthors"),
                    "authorsByRole",
                    Configuration::default(),
                    None
                ))
            )
        ],
        resolver.calls()
    );
}

#[test]
fn testClassSchemaResolversReceiveTheOwnerConfigurationOnTheDefinitionParent() {
    let resolver = Arc::new(RecordingClassSchemaResolver::default());
    let config = Configuration::new(Options {
        attributes: Some(php_array![0 => "title", "author" => php_array!["name"]]),
        ..Options::default()
    });
    SchemaGenerator::new(
        create_php_doc_property_info(),
        GeneratorOptions {
            class_schema_resolvers: vec![Arc::clone(&resolver) as _],
            ..GeneratorOptions::default()
        },
    )
    .generate(&ty::object(&fixture("BookWithAuthors")), &config, None)
    .unwrap();
    let (author_class, author_parent) = resolver.calls()[1].clone();
    assert_eq!(ty::object(&fixture("Author")), author_class);
    assert_eq!(Some(php_array!["name"]), resolver.configs()[1].attributes);
    assert!(config.is_same(&author_parent.unwrap().config));
}

#[test]
fn testDefinitionParentChainCarriesTheRootConfiguration() {
    let resolver = Arc::new(RecordingClassSchemaResolver::default());
    let config = Configuration::new(Options {
        attributes: Some(php_array!["shelf" => php_array!["topAuthor" => php_array!["name"]]]),
        ..Options::default()
    });
    SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            class_schema_resolvers: vec![Arc::clone(&resolver) as _],
            ..GeneratorOptions::default()
        },
    )
    .generate(&ty::object(&fixture("Library")), &config, None)
    .unwrap();
    let (author_class, author_parent) = resolver.calls()[2].clone();
    let author_parent = author_parent.unwrap();
    assert_eq!(ty::object(&fixture("Author")), author_class);
    assert_eq!(Some(php_array!["name"]), resolver.configs()[2].attributes);
    assert_eq!(
        Some(php_array!["topAuthor" => php_array!["name"]]),
        author_parent.config.attributes
    );
    assert!(config.is_same(&author_parent.parent.as_ref().unwrap().config));
}

#[test]
fn testContextIsKeptInNestedConfigurations() {
    let resolver = Arc::new(RecordingClassSchemaResolver::default());
    let config = Configuration::new(Options {
        attributes: Some(php_array!["shelf" => php_array!["topAuthor"]]),
        context: php_array!["operation" => "get_library"],
        ..Options::default()
    });
    SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            definition_policy: Some(Arc::new(ShortNameDefinitionPolicy::new())),
            class_schema_resolvers: vec![Arc::clone(&resolver) as _],
            ..GeneratorOptions::default()
        },
    )
    .generate(&ty::object(&fixture("Library")), &config, None)
    .unwrap();
    assert_eq!(ty::object(&fixture("Author")), resolver.calls()[2].0);
    assert!(!config.is_same(&resolver.configs()[2]));
    assert_same(
        php_array!["operation" => "get_library"],
        resolver.configs()[2].context.clone(),
    );
}

#[test]
fn testContextIsPassedToThePropertyInfoExtractor() {
    let extractor = Arc::new(RecordingPropertyListExtractor::default());
    let reflection_extractor = Arc::new(ReflectionExtractor::default());
    let config = Configuration::new(Options {
        groups: strings(&["author:read"]),
        context: php_array!["operation" => "get_author", "serializer_groups" => php_array!["ignored"]],
        ..Options::default()
    });
    SchemaGenerator::new(
        PropertyInfoExtractor::new(
            vec![Arc::clone(&extractor) as _],
            vec![Arc::clone(&reflection_extractor) as _],
            vec![],
            vec![Arc::clone(&reflection_extractor) as _],
            vec![reflection_extractor],
        ),
        GeneratorOptions::default(),
    )
    .generate(&ty::object(&fixture("Author")), &config, None)
    .unwrap();
    assert_eq!(
        vec![
            php_array!["operation" => "get_author", "serializer_groups" => php_array!["author:read"]]
        ],
        extractor.contexts()
    );
}

#[test]
fn testClassSchemaResolverCanReplaceNestedRelationsByAnIriReferenceWithoutDefinition() {
    let generator = SchemaGenerator::new(
        create_php_doc_property_info(),
        GeneratorOptions {
            class_schema_resolvers: vec![Arc::new(IriReferenceClassSchemaResolver::new(&fixture(
                "Author",
            )))],
            ..GeneratorOptions::default()
        },
    );
    let schema = generator
        .generate(
            &ty::object(&fixture("BookWithAuthors")),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same(
        php_array!["BookWithAuthors"],
        keys(schema.get_definitions()),
    );
    assert_same_schema(
        php_array!["type" => php_array!["string", "null"], "format" => "iri-reference"],
        at(
            schema.get_definitions(),
            &["BookWithAuthors", "properties", "coAuthor"],
        ),
    );
    assert_same_schema(
        php_array!["type" => "array", "items" => php_array!["type" => "string", "format" => "iri-reference"], "default" => PhpArray::new()],
        at(
            schema.get_definitions(),
            &["BookWithAuthors", "properties", "reviewers"],
        ),
    );
}

#[test]
fn testPropertySchemaProviderReplacesTheGeneratedSchema() {
    let generator = SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            property_schema_providers: vec![Arc::new(FixedPropertySchemaProvider::new(
                &fixture("BookWithAuthors"),
                "coAuthor",
                php_array!["type" => "string", "format" => "iri-reference"],
            ))],
            ..GeneratorOptions::default()
        },
    );
    let definition = at(
        generator
            .generate(
                &ty::object(&fixture("BookWithAuthors")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["BookWithAuthors"],
    );
    assert_same_schema(
        php_array!["type" => "string", "format" => "iri-reference"],
        at(&definition, &["properties", "coAuthor"]),
    );
}

#[test]
fn testRelatedClassReferencedOnlyByAProvidedPropertyHasNoDefinition() {
    let resolver = Arc::new(RecordingClassSchemaResolver::default());
    let generator = SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            class_schema_resolvers: vec![Arc::clone(&resolver) as _],
            property_schema_providers: vec![Arc::new(FixedPropertySchemaProvider::new(
                &fixture("Library"),
                "shelf",
                php_array!["type" => "string"],
            ))],
            ..GeneratorOptions::default()
        },
    );
    let schema = generator
        .generate(
            &ty::object(&fixture("Library")),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same(php_array!["Library"], keys(schema.get_definitions()));
    assert_eq!(
        vec![(ty::object(&fixture("Library")), None)],
        resolver.calls()
    );
}

#[test]
fn testEnrichersRunOnTheProvidedPropertySchema() {
    let generator = SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            property_schema_providers: vec![Arc::new(FixedPropertySchemaProvider::new(
                &fixture("Library"),
                "shelf",
                php_array!["type" => "string"],
            ))],
            property_schema_enrichers: vec![Arc::new(MarkingPropertySchemaEnricher)],
            ..GeneratorOptions::default()
        },
    );
    let definition = at(
        generator
            .generate(
                &ty::object(&fixture("Library")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["Library"],
    );
    assert_same_schema(
        php_array!["type" => "string", "x-enriched" => true],
        at(&definition, &["properties", "shelf"]),
    );
}

#[test]
fn testFirstPropertySchemaProviderReturningASchemaWins() {
    let generator = SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            property_schema_providers: vec![
                Arc::new(FixedPropertySchemaProvider::new(
                    &fixture("Library"),
                    "unknown",
                    php_array!["type" => "boolean"],
                )),
                Arc::new(FixedPropertySchemaProvider::new(
                    &fixture("Library"),
                    "shelf",
                    php_array!["type" => "string"],
                )),
                Arc::new(FixedPropertySchemaProvider::new(
                    &fixture("Library"),
                    "shelf",
                    php_array!["type" => "integer"],
                )),
            ],
            ..GeneratorOptions::default()
        },
    );
    let definition = at(
        generator
            .generate(
                &ty::object(&fixture("Library")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["Library"],
    );
    assert_same_schema(
        php_array!["type" => "string"],
        at(&definition, &["properties", "shelf"]),
    );
}

#[rstest]
#[case::any_item(true, php_array!["enum" => php_array!["email", "sms", "push"]].into())]
#[case::no_item(false, false.into())]
fn testChoiceOfManyRestrictsBooleanItemsSchemas(
    #[case] items: bool,
    #[case] expected_items: Value,
) {
    let generator = create_with(GeneratorOptions {
        property_schema_providers: vec![Arc::new(FixedPropertySchemaProvider::new(
            &fixture("ContactWithFormatConstraints"),
            "channels",
            php_array!["type" => "array", "items" => items],
        ))],
        ..GeneratorOptions::default()
    });
    let definition = at(
        generator
            .generate(
                &ty::object(&fixture("ContactWithFormatConstraints")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["ContactWithFormatConstraints"],
    );
    assert_same(
        expected_items,
        at(&definition, &["properties", "channels", "items"]),
    );
}

#[test]
fn testDefinitionNameReplacesTheGroupsSuffix() {
    let schema = create()
        .generate(
            &ty::object(&fixture("GroupedProduct")),
            &Configuration::new(Options {
                groups: strings(&["product:read"]),
                definition_name: Some("Custom".to_owned()),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["$ref" => "#/$defs/GroupedProduct-Custom"],
        schema.get_root(),
    );
}

#[test]
fn testDisallowingExtraAttributesClosesTheObject() {
    let schema = create()
        .generate(
            &ty::object(&fixture("StrictInput")),
            &Configuration::new(Options {
                allow_extra_attributes: false,
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_same(
        false,
        at(
            schema.get_definitions(),
            &["StrictInput-closed", "additionalProperties"],
        ),
    );
}

#[test]
fn testListedPropertyWithoutAnyAccessIsKeptWithoutFlags() {
    let properties = at(
        create()
            .generate(
                &ty::object(&fixture("AccountWithAccessors")),
                &Configuration::new(Options {
                    groups: strings(&["account:internal"]),
                    ..Options::default()
                }),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["AccountWithAccessors-account.internal", "properties"],
    );
    assert_same_schema(
        php_array!["email" => php_array!["type" => "string"], "auditTrail" => php_array!["type" => "string"]],
        properties,
    );
}

#[test]
fn testValidationGroupsSelectConstraintsAndSuffixTheDefinitionName() {
    let schema = create()
        .generate(
            &ty::object(&fixture("ValidatedRegistration")),
            &Configuration::new(Options {
                validation_groups: Some(vec!["registration:create".into()]),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    let definition = at(
        schema.get_definitions(),
        &["ValidatedRegistration-validation.registration.create"],
    );
    assert_same_schema(
        php_array!["type" => "string", "minLength" => 1, "maxLength" => 10],
        at(&definition, &["properties", "invitationCode"]),
    );
    assert_same_schema(
        php_array!["type" => "string", "default" => ""],
        at(&definition, &["properties", "username"]),
    );
    assert_same(php_array!["invitationCode"], at(&definition, &["required"]));
}

#[test]
fn testGroupSequenceValidationGroupsAreFlattened() {
    let schema = create()
        .generate(
            &ty::object(&fixture("ValidatedRegistration")),
            &Configuration::new(Options {
                validation_groups: Some(vec![ValidationGroup::from(&GroupSequence::new([
                    "registration:create",
                ]))]),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_same(
        php_array!["invitationCode"],
        at(
            schema.get_definitions(),
            &[
                "ValidatedRegistration-validation.registration.create",
                "required",
            ],
        ),
    );
}

#[test]
fn testNestedCompoundConstraintsInsideSequentially() {
    let default_definition = at(
        create()
            .generate(
                &ty::object(&fixture("NestedCompoundItem")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["NestedCompoundItem"],
    );
    assert_same(php_array!["code"], at(&default_definition, &["required"]));
    assert_same_schema(
        php_array!["type" => "string", "default" => "", "minLength" => 3, "maxLength" => 12],
        at(&default_definition, &["properties", "code"]),
    );
    let strict_definition = at(
        create()
            .generate(
                &ty::object(&fixture("NestedCompoundItem")),
                &Configuration::new(Options {
                    validation_groups: Some(vec!["strict".into()]),
                    ..Options::default()
                }),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["NestedCompoundItem-validation.strict"],
    );
    assert!(!has_key(&strict_definition, "required"));
    assert_same_schema(
        php_array!["type" => "string", "default" => "", "pattern" => "^([a-z]+)?$"],
        at(&strict_definition, &["properties", "code"]),
    );
}

#[test]
fn testSequentiallyWithValidConstraint() {
    let subject = ty::object(&fixture("SequentiallyValidatedItem"));
    let schema = generate(&create(), &subject);
    assert_same(
        php_array!["author"],
        definition(&schema, &["SequentiallyValidatedItem", "required"]),
    );
    let strict = Configuration::new(Options {
        validation_groups: Some(vec!["strict".into()]),
        ..Options::default()
    });
    let schema = generate_with(&create(), &subject, &strict);
    assert_same(
        php_array!["reviewer"],
        definition(
            &schema,
            &["SequentiallyValidatedItem-validation.strict", "required"],
        ),
    );
}

#[test]
fn testJsonSchemaConstraintAttributeFollowsTheDialect() {
    let properties = at(
        create()
            .generate(
                &ty::object(&fixture("DocumentedArticle")),
                &Configuration::new(Options {
                    dialect: Dialect::open_api_30(),
                    ..Options::default()
                }),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["DocumentedArticle", "properties"],
    );
    assert_same_schema(
        php_array!["type" => "integer", "minimum" => 0, "exclusiveMinimum" => true],
        at(&properties, &["views"]),
    );
    assert_same_schema(
        php_array!["type" => "string", "enum" => php_array!["article"]],
        at(&properties, &["kind"]),
    );
    assert_same("hello-world", at(&properties, &["slug", "example"]));
    assert!(!has_key(at(&properties, &["slug"]), "examples"));
}

#[test]
fn testShortDescriptionIsEmittedWithoutAnyEnricher() {
    let reflection_extractor = Arc::new(ReflectionExtractor::default());
    let property_info = PropertyInfoExtractor::new(
        vec![Arc::clone(&reflection_extractor) as _],
        vec![Arc::clone(&reflection_extractor) as _],
        vec![Arc::new(PhpDocExtractor::default())],
        vec![Arc::clone(&reflection_extractor) as _],
        vec![reflection_extractor],
    );
    let properties = at(
        SchemaGenerator::new(property_info, GeneratorOptions::default())
            .generate(
                &ty::object(&fixture("DocumentedArticle")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["DocumentedArticle", "properties"],
    );
    assert_same(
        "The article headline.",
        at(&properties, &["headline", "description"]),
    );
    assert!(!has_key(at(&properties, &["slug"]), "description"));
}

#[test]
fn testNameConverterRenamesProperties() {
    let generator = SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            definition_policy: Some(Arc::new(ShortNameDefinitionPolicy::new())),
            property_schema_enrichers: vec![Arc::new(AttributePropertySchemaEnricher)],
            name_converter: Some(Arc::new(CamelCaseToSnakeCaseNameConverter::default())),
            ..GeneratorOptions::default()
        },
    );
    let definition = at(
        generator
            .generate(
                &ty::object(&fixture("CamelCaseProperties")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["CamelCaseProperties"],
    );
    assert_same_schema(
        php_array!["type" => "object", "properties" => php_array!["first_name" => php_array!["type" => "string"]], "required" => php_array!["first_name"]],
        definition,
    );
}

#[test]
fn testSerializerFormatIsForwardedToTheNameConverter() {
    let name_converter = Arc::new(RecordingNameConverter::default());
    SchemaGenerator::new(
        create_reflection_property_info(),
        GeneratorOptions {
            name_converter: Some(Arc::clone(&name_converter) as _),
            ..GeneratorOptions::default()
        },
    )
    .generate(
        &ty::object(&fixture("CamelCaseProperties")),
        &Configuration::new(Options {
            groups: strings(&["read"]),
            format: Some("jsonld".to_owned()),
            ..Options::default()
        }),
        None,
    )
    .unwrap();
    assert_eq!(
        vec![(
            "firstName".to_owned(),
            Some(fixture("CamelCaseProperties")),
            Some("jsonld".to_owned()),
            php_array!["groups" => php_array!["read"]]
        )],
        name_converter.calls()
    );
}

#[test]
fn testDiscriminatorMapBecomesOneOfTheMappedClasses() {
    let schema = create()
        .generate(
            &ty::object(&fixture("Shape")),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["anyOf" => php_array![php_array!["$ref" => "#/$defs/Circle", "required" => php_array!["kind"]], php_array!["$ref" => "#/$defs/Square", "required" => php_array!["kind"]]]],
        schema.get_root(),
    );
    assert_same_schema(
        php_array!["type" => "string", "const" => "circle"],
        at(schema.get_definitions(), &["Circle", "properties", "kind"]),
    );
    assert_same_schema(
        php_array!["type" => "string", "const" => "square"],
        at(schema.get_definitions(), &["Square", "properties", "kind"]),
    );
}

#[test]
fn testDefaultTypeOfADiscriminatorMapIsNotRequired() {
    let schema = create()
        .generate(
            &ty::object(&fixture("Vehicle")),
            &Configuration::default(),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["anyOf" => php_array![php_array!["$ref" => "#/$defs/Car"], php_array!["$ref" => "#/$defs/Truck", "required" => php_array!["type"]]]],
        schema.get_root(),
    );
}

#[test]
fn testTypePropertyDeclaredByAMappedClassKeepsItsSchema() {
    let properties = at(
        create()
            .generate(
                &ty::object(&fixture("Vehicle")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["Truck", "properties"],
    );
    assert_same(php_array!["axles", "type"], keys(&properties));
    assert_same_schema(
        php_array!["type" => "string", "default" => "truck", "description" => "The kind of vehicle.", "const" => "truck"],
        at(&properties, &["type"]),
    );
}

#[test]
fn testDiscriminatorBranchesWrapTheReferenceForOpenApi30() {
    let schema = create()
        .generate(
            &ty::object(&fixture("Shape")),
            &Configuration::new(Options {
                dialect: Dialect::open_api_30(),
                ..Options::default()
            }),
            None,
        )
        .unwrap();
    assert_same_schema(
        php_array!["allOf" => php_array![php_array!["$ref" => "#/components/schemas/Circle"]], "required" => php_array!["kind"]],
        at(schema.get_root(), &["anyOf", "0"]),
    );
    assert_same_schema(
        php_array!["type" => "string", "enum" => php_array!["circle"]],
        at(schema.get_definitions(), &["Circle", "properties", "kind"]),
    );
}

#[test]
fn testSerializedPathNestsThePropertyInObjects() {
    let definition = at(
        create()
            .generate(
                &ty::object(&fixture("PublishedArticle")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["PublishedArticle"],
    );
    assert_same(
        php_array!["body", "meta"],
        keys(at(&definition, &["properties"])),
    );
    assert_same(php_array!["meta"], at(&definition, &["required"]));
    assert_same_schema(
        php_array!["type" => "object", "properties" => php_array!["author" => php_array!["type" => "object", "properties" => php_array!["name" => php_array!["type" => "string", "default" => ""]]], "title" => php_array!["type" => "string"]], "required" => php_array!["title"]],
        at(&definition, &["properties", "meta"]),
    );
}

#[test]
fn testDisallowingExtraAttributesClosesTheObjectsOfASerializedPath() {
    let definition = at(
        create()
            .generate(
                &ty::object(&fixture("PublishedArticle")),
                &Configuration::new(Options {
                    allow_extra_attributes: false,
                    ..Options::default()
                }),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["PublishedArticle-closed"],
    );
    assert_same(false, at(&definition, &["additionalProperties"]));
    assert_same(
        false,
        at(&definition, &["properties", "meta", "additionalProperties"]),
    );
    assert_same(
        false,
        at(
            &definition,
            &[
                "properties",
                "meta",
                "properties",
                "author",
                "additionalProperties",
            ],
        ),
    );
}

#[test]
fn testSerializedPathLimitedToGroupsFollowsTheConfiguredGroups() {
    let generator = create();
    let read = at(
        generator
            .generate(
                &ty::object(&fixture("GroupedPathArticle")),
                &Configuration::new(Options {
                    groups: strings(&["article:read"]),
                    ..Options::default()
                }),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["GroupedPathArticle-article.read"],
    );
    let list = at(
        generator
            .generate(
                &ty::object(&fixture("GroupedPathArticle")),
                &Configuration::new(Options {
                    groups: strings(&["article:list"]),
                    ..Options::default()
                }),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["GroupedPathArticle-article.list"],
    );
    assert_same_schema(
        php_array!["type" => "object", "properties" => php_array!["title" => php_array!["type" => "string", "default" => ""]]],
        at(&read, &["properties", "meta"]),
    );
    assert_same(php_array!["title"], keys(at(&list, &["properties"])));
}

#[test]
fn testEmptyArrayDefaultsFollowTheType() {
    let properties = at(
        create()
            .generate(
                &ty::object(&fixture("BookWithAuthors")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["BookWithAuthors", "properties"],
    );
    assert_eq!("[]", json(at(&properties, &["reviewers", "default"])));
    assert_eq!("{}", json(at(&properties, &["authorsByRole", "default"])));
}

#[test]
fn testDefaultValuesThatCannotBeEncodedAreSkipped() {
    let generator = create();
    let class = fixture("UnboundedDistance");
    let parameters = root(
        &generate_for_method(&generator, &class, "search"),
        &["properties"],
    );
    let properties = definition(
        &generate(&generator, &ty::object(&class)),
        &["UnboundedDistance", "properties"],
    );
    let signature = ParameterInfo::new("signature")
        .typed("string")
        .optional(Value::String(PhpString::from(&b"\x89PNG"[..])));
    let function = MethodInfo::new("{closure}").parameter(signature);
    let function = Function::Function {
        function: &function,
        scope_class: None,
    };
    let binary = generator
        .generate_for_parameters(&Parameter::all(function), &Configuration::default(), None)
        .unwrap();

    assert_same_schema(
        php_array!["type" => "number"],
        at(parameters, &["maxDistance"]),
    );
    assert_same_schema(php_array!["type" => "number"], at(&properties, &["max"]));
    assert_same_schema(php_array!["type" => "number"], at(&properties, &["ratio"]));
    assert_same_schema(php_array!["type" => "number"], at(properties, &["min"]));
    assert_same_schema(
        php_array!["type" => "string"],
        root(&binary, &["properties", "signature"]),
    );
}

#[test]
fn testInfiniteBoundsOfConstraintsAreSkipped() {
    let properties = at(
        create()
            .generate(
                &ty::object(&fixture("UnboundedDistance")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["UnboundedDistance", "properties"],
    );
    assert_same_schema(
        php_array!["type" => "number", "default" => 1.0, "minimum" => 0],
        at(&properties, &["radius"]),
    );
    assert_same_schema(
        php_array!["type" => "number", "default" => 1.0],
        at(&properties, &["offset"]),
    );
}

#[test]
fn testObjectDefaultValuesOfConstructorArgumentsAreNotInstantiated() {
    let properties = at(
        create()
            .generate(
                &ty::object(&fixture("ServiceDefaults")),
                &Configuration::default(),
                None,
            )
            .unwrap()
            .get_definitions(),
        &["ServiceDefaults", "properties"],
    );
    assert!(!has_key(at(&properties, &["service"]), "default"));
    assert_same("hearts", at(&properties, &["suit", "default"]));
    assert_same("default", at(&properties, &["name", "default"]));
}
