//! `SchemaDocument`.
//!
//! Upstream: symfony/json-schema Tests/SchemaDocumentTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_json_schema::definition_processor::DefinitionProcessorInterface;
use php2rs_rustfony_json_schema::{
    Configuration, DefinitionParent, GeneratorOptions, Options, Result, SchemaDocument,
    SchemaGeneratorInterface,
};
use rstest::rstest;
use symfony_type_info::Type;

use crate::extensions::{
    ConstantNameDefinitionPolicy, FailingPropertySchemaProvider, FallbackClassSchemaResolver,
};
use crate::fixtures::fixture;
use crate::support::{
    assert_contains, assert_error, assert_same, classes, create, create_with, keys, strings, ty,
    type_of, types,
};

/// Records the definition types that the document has at the last call.
#[derive(Default)]
struct RecordTypes(Mutex<Vec<(String, Type)>>);

impl DefinitionProcessorInterface for RecordTypes {
    fn process(
        &self,
        definition: PhpArray,
        _: &Type,
        _: &Configuration,
        document: &SchemaDocument,
        _: Option<&Arc<DefinitionParent>>,
    ) -> Result<PhpArray> {
        *self.0.lock().unwrap() = document.get_definition_types();
        Ok(definition)
    }
}

#[test]
fn testNewDocumentHasNoDefinitionTypes() {
    assert_eq!(types(&[]), SchemaDocument::new().get_definition_types());
}

#[test]
fn testDefinitionTypesForOrdinaryClasses() {
    let document = SchemaDocument::new();
    create()
        .generate(
            &ty::object(&fixture("BookWithAuthors")),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    assert_eq!(
        types(&[
            ("BookWithAuthors", &ty::object(&fixture("BookWithAuthors"))),
            ("Author", &ty::object(&fixture("Author")))
        ]),
        document.get_definition_types()
    );
    assert_eq!(
        classes(&[
            ("BookWithAuthors", &fixture("BookWithAuthors")),
            ("Author", &fixture("Author"))
        ]),
        document.get_definition_classes()
    );
}

#[test]
fn testDefinitionTypesKeepGenericArguments() {
    let generator = create();
    let document = SchemaDocument::new();
    let raw = ty::object(&fixture("Generic\\Envelope"));
    let string = ty::generic(&raw, &[&Type::string()]);
    let integer = ty::generic(&raw, &[&Type::int()]);
    let customer = ty::generic(&raw, &[&ty::object(&fixture("Generic\\Customer"))]);
    for subject in [
        raw.clone(),
        string.clone(),
        integer.clone(),
        customer.clone(),
    ] {
        generator
            .generate(&subject, &Configuration::default(), Some(&document))
            .unwrap();
    }
    assert_eq!(
        types(&[
            ("Envelope", &raw),
            ("Envelope-of.string", &string),
            ("Envelope-of.int", &integer),
            ("Envelope-of.Customer", &customer),
            ("Customer", &ty::object(&fixture("Generic\\Customer")))
        ]),
        document.get_definition_types()
    );
    assert_eq!(
        classes(&[
            ("Envelope", &fixture("Generic\\Envelope")),
            ("Envelope-of.string", &fixture("Generic\\Envelope")),
            ("Envelope-of.int", &fixture("Generic\\Envelope")),
            ("Envelope-of.Customer", &fixture("Generic\\Envelope")),
            ("Customer", &fixture("Generic\\Customer"))
        ]),
        document.get_definition_classes()
    );
}

#[test]
fn testDefinitionTypesDoNotDependOnDefinitionNames() {
    let argument = ty::array_shape(&[(
        "payload",
        &ty::nullable(&ty::list(&ty::object(&fixture("Generic\\Customer")))),
        false,
    )]);
    let subject = ty::generic(&ty::object(&fixture("Generic\\Phantom")), &[&argument]);
    let document = SchemaDocument::new();
    create_with(GeneratorOptions {
        definition_policy: Some(Arc::new(ConstantNameDefinitionPolicy::new("Custom"))),
        ..GeneratorOptions::default()
    })
    .generate(&subject, &Configuration::default(), Some(&document))
    .unwrap();
    assert_eq!(
        types(&[("Custom", &subject)]),
        document.get_definition_types()
    );
    let Type::Generic(described) = type_of(&document, "Custom") else {
        panic!("no generic type");
    };
    assert_eq!(argument, described.get_variable_types()[0]);
    assert_eq!(
        classes(&[("Custom", &fixture("Generic\\Phantom"))]),
        document.get_definition_classes()
    );
}

#[test]
fn testDefinitionTypesContainTheNormalizedObjectTypes() {
    let generator = create();
    let document = SchemaDocument::new();
    let raw = ty::object(&fixture("Generic\\Envelope"));
    generator
        .generate(
            &ty::generic(&raw, &[]),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    generator
        .generate(
            &ty::generic(&raw, &[&ty::template("T", Some(&Type::string()))]),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    assert_eq!(
        types(&[("Envelope", &raw)]),
        document.get_definition_types()
    );
}

#[test]
fn testDefinitionTypesForDifferentConfigurations() {
    let generator = create();
    let document = SchemaDocument::new();
    let subject = ty::generic(
        &ty::object(&fixture("Generic\\Envelope")),
        &[&Type::string()],
    );
    generator
        .generate(&subject, &Configuration::default(), Some(&document))
        .unwrap();
    generator
        .generate(
            &subject,
            &Configuration::new(Options {
                groups: strings(&["read"]),
                ..Options::default()
            }),
            Some(&document),
        )
        .unwrap();
    let before = document.get_definition_types();
    generator
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\Envelope")),
                &[&Type::string()],
            ),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    assert_eq!(
        types(&[
            ("Envelope-of.string", &subject),
            ("Envelope-of.string-read", &subject)
        ]),
        document.get_definition_types()
    );
    assert_eq!(before, document.get_definition_types());
}

#[rstest]
#[case::object_first(ty::object(&fixture("Generic\\Enum\\Status")), ty::enum_of(&fixture("Generic\\Enum\\Status")))]
#[case::enum_first(ty::enum_of(&fixture("Generic\\Enum\\Status")), ty::object(&fixture("Generic\\Enum\\Status")))]
fn testDefinitionTypesKeepTheFirstEquivalentType(#[case] first: Type, #[case] second: Type) {
    let generator = create();
    let document = SchemaDocument::new();
    let schema = generator
        .generate(
            &ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&first]),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    let before = document.get_definition_types();
    let Type::Generic(described) = &before[0].1 else {
        panic!("no generic type");
    };
    assert_eq!("Envelope-of.Status", before[0].0);
    assert_eq!(
        first.php_class(),
        described.get_variable_types()[0].php_class()
    );
    let reused = generator
        .generate(
            &ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&second]),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap();
    assert_same(schema.get_root(), reused.get_root());
    assert_same(schema.get_definitions(), reused.get_definitions());
    assert_eq!(before, document.get_definition_types());
    assert_same(
        php_array!["Envelope-of.Status"],
        keys(document.get_definitions()),
    );
}

#[test]
fn testDefinitionTypesAreAvailableWhileBuildingRecursiveDefinitions() {
    let processor = Arc::new(RecordTypes::default());
    let subject = ty::generic(&ty::object(&fixture("Generic\\Node")), &[&Type::string()]);
    let document = SchemaDocument::new();
    let generator = create_with(GeneratorOptions {
        definition_processors: vec![Arc::clone(&processor) as _],
        ..GeneratorOptions::default()
    });
    generator
        .generate(&subject, &Configuration::default(), Some(&document))
        .unwrap();
    let recorded = processor.0.lock().unwrap().clone();
    assert_eq!(types(&[("Node-of.string", &subject)]), recorded);
    assert_eq!(recorded, document.get_definition_types());
}

#[test]
fn testFailedGenerationRestoresDefinitionTypes() {
    let generator = create_with(GeneratorOptions {
        property_schema_providers: vec![Arc::new(FailingPropertySchemaProvider::new(&fixture(
            "Generic\\Customer",
        )))],
        ..GeneratorOptions::default()
    });
    let document = SchemaDocument::new();
    let subject = ty::generic(
        &ty::object(&fixture("Generic\\Envelope")),
        &[&Type::string()],
    );
    generator
        .generate(&subject, &Configuration::default(), Some(&document))
        .unwrap();
    let before = document.get_definition_types();
    let error = generator
        .generate(
            &ty::generic(
                &ty::object(&fixture("Generic\\Envelope")),
                &[&ty::object(&fixture("Generic\\Customer"))],
            ),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap_err();
    assert_error(&error, "InvalidArgumentException", "");
    assert_eq!(before, document.get_definition_types());
    assert_eq!(types(&[("Envelope-of.string", &subject)]), before);
    let recovered = ty::generic(
        &ty::object(&fixture("Generic\\Envelope")),
        &[&ty::object(&fixture("Generic\\Customer"))],
    );
    create()
        .generate(&recovered, &Configuration::default(), Some(&document))
        .unwrap();
    assert_eq!(recovered, type_of(&document, "Envelope-of.Customer"));
    assert_eq!(
        ty::object(&fixture("Generic\\Customer")),
        type_of(&document, "Customer")
    );
}

#[test]
fn testNameCollisionsDoNotReplaceDefinitionTypes() {
    let generator = create_with(GeneratorOptions {
        definition_policy: Some(Arc::new(ConstantNameDefinitionPolicy::new("Custom"))),
        ..GeneratorOptions::default()
    });
    let document = SchemaDocument::new();
    let subject = ty::generic(
        &ty::object(&fixture("Generic\\Envelope")),
        &[&Type::string()],
    );
    generator
        .generate(&subject, &Configuration::default(), Some(&document))
        .unwrap();
    let error = generator
        .generate(
            &ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&Type::int()]),
            &Configuration::default(),
            Some(&document),
        )
        .unwrap_err();
    assert_error(&error, "LogicException", "");
    assert_contains(
        &format!(
            "already describes class \"{}\"",
            fixture("Generic\\Envelope")
        ),
        &error.message(),
    );
    assert_eq!(
        types(&[("Custom", &subject)]),
        document.get_definition_types()
    );
    assert_eq!(
        classes(&[("Custom", &fixture("Generic\\Envelope"))]),
        document.get_definition_classes()
    );
}

#[test]
fn testFailedNestedDescriptionsLeaveNoDefinitionTypeBehind() {
    let generator = create_with(GeneratorOptions {
        class_schema_resolvers: vec![Arc::new(FallbackClassSchemaResolver::new(
            &fixture("Shelf"),
            &fixture("Author"),
        ))],
        property_schema_providers: vec![Arc::new(FailingPropertySchemaProvider::new(&fixture(
            "Author",
        )))],
        ..GeneratorOptions::default()
    });
    let document = SchemaDocument::new();
    let subject = ty::object(&fixture("Library"));
    generator
        .generate(&subject, &Configuration::default(), Some(&document))
        .unwrap();
    assert_eq!(
        types(&[("Library", &subject)]),
        document.get_definition_types()
    );
}

#[test]
fn testInlineSchemasHaveNoDefinitionTypes() {
    let generator = create();
    let document = SchemaDocument::new();
    for subject in [
        ty::object("DateTimeImmutable"),
        ty::enum_of(&fixture("Generic\\Enum\\Status")),
        Type::int(),
        Type::object(),
    ] {
        generator
            .generate(&subject, &Configuration::default(), Some(&document))
            .unwrap();
    }
    assert_eq!(types(&[]), document.get_definition_types());
}

#[test]
fn testDefinitionTypesBelongToTheirDocument() {
    let generator = create();
    let first = SchemaDocument::new();
    let second = SchemaDocument::new();
    let string = ty::generic(
        &ty::object(&fixture("Generic\\Envelope")),
        &[&Type::string()],
    );
    let integer = ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&Type::int()]);
    generator
        .generate(&string, &Configuration::default(), Some(&first))
        .unwrap();
    generator
        .generate(&integer, &Configuration::default(), Some(&second))
        .unwrap();
    assert_eq!(
        types(&[("Envelope-of.string", &string)]),
        first.get_definition_types()
    );
    assert_eq!(
        types(&[("Envelope-of.int", &integer)]),
        second.get_definition_types()
    );
}
