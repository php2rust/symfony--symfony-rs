//! `ShortNameDefinitionPolicy`.
//!
//! Upstream: symfony/json-schema Tests/DefinitionPolicy/ShortNameDefinitionPolicyTest.php

use php2rs_compatibility_tools::value::php_array;
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_rustfony_json_schema::definition_policy::{
    DefinitionPolicyInterface, ShortNameDefinitionPolicy,
};
use php2rs_rustfony_json_schema::{
    Configuration, DefinitionParent, Direction, Options, SchemaDocument, ValidationGroup,
};
use rstest::rstest;
use sha2::{Digest, Sha256};
use symfony_type_info::{Type, TypeIdentifier};
use symfony_validator::constraints::group_sequence::GroupSequence;

use crate::fixtures::fixture;
use crate::support::{strings, ty};

/// `substr(hash('sha256', $data), 0, 16)`.
fn digest(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .take(8)
        .fold(String::new(), |hex, byte| hex + &format!("{byte:02x}"))
}

#[rstest]
#[case::short_name(Configuration::default(), "Author")]
#[case::groups(Configuration::new(Options { groups: strings(&["author:read", "author:list"]), ..Options::default() }), "Author-author.list_author.read")]
#[case::attributes(Configuration::new(Options { attributes: Some(php_array![0 => "name", "books" => php_array!["title", "isbn"]]), ..Options::default() }), "Author-name_books.title_books.isbn")]
#[case::validation_groups(Configuration::new(Options { validation_groups: Some(vec!["create".into(), ValidationGroup::Nested(vec!["strict".into()])]), ..Options::default() }), "Author-validation.create_strict")]
#[case::group_sequence(Configuration::new(Options { validation_groups: Some(vec![ValidationGroup::from(&GroupSequence::new(["create", "strict"]))]), ..Options::default() }), "Author-validation.create_strict")]
#[case::empty_validation_groups(Configuration::new(Options { validation_groups: Some(vec![]), ..Options::default() }), "Author-validation.none")]
#[case::ignored_attributes(Configuration::new(Options { ignored_attributes: strings(&["id", "books"]), ..Options::default() }), "Author-ignored.books_id")]
#[case::no_extra_attributes(Configuration::new(Options { allow_extra_attributes: false, ..Options::default() }), "Author-closed")]
#[case::format(Configuration::new(Options { format: Some("json".to_owned()), ..Options::default() }), "Author-format.json")]
#[case::direction(Configuration::new(Options { direction: Some(Direction::Output), ..Options::default() }), "Author-output")]
#[case::every_option(Configuration::new(Options { groups: strings(&["write"]), attributes: Some(php_array!["name"]), ignored_attributes: strings(&["id"]), allow_extra_attributes: false, validation_groups: Some(vec!["create".into()]), format: Some("json".to_owned()), ..Options::default() }), "Author-write_name_ignored.id_closed_validation.create_format.json")]
#[case::groups_and_validation_groups(Configuration::new(Options { groups: strings(&["write"]), validation_groups: Some(vec!["create".into()]), ..Options::default() }), "Author-write_validation.create")]
#[case::definition_name(Configuration::new(Options { groups: strings(&["write"]), definition_name: Some("Custom".to_owned()), ..Options::default() }), "Author-Custom")]
#[case::empty_definition_name(Configuration::new(Options { groups: strings(&["write"]), definition_name: Some(String::new()), ..Options::default() }), "Author")]
#[case::prefix(Configuration::new(Options { groups: strings(&["read"]), definition_prefix: Some("Writer".to_owned()), ..Options::default() }), "Writer-read")]
fn testNameFor(#[case] config: Configuration, #[case] expected: &str) {
    assert_eq!(
        expected,
        ShortNameDefinitionPolicy::new()
            .name_for(
                &ty::object(&fixture("Author")),
                &config,
                &SchemaDocument::new(),
                None
            )
            .unwrap()
    );
}

#[test]
fn testNamesDoNotDependOnTheOrderOfTheCalls() {
    let policy = ShortNameDefinitionPolicy::new();
    let document = SchemaDocument::new();
    policy
        .name_for(
            &ty::object(&fixture("Author")),
            &Configuration::new(Options {
                ignored_attributes: strings(&["id"]),
                ..Options::default()
            }),
            &document,
            None,
        )
        .unwrap();
    assert_eq!(
        "Author",
        policy
            .name_for(
                &ty::object(&fixture("Author")),
                &Configuration::default(),
                &document,
                None
            )
            .unwrap()
    );
    assert_eq!(
        "Author-ignored.id",
        policy
            .name_for(
                &ty::object(&fixture("Author")),
                &Configuration::new(Options {
                    ignored_attributes: strings(&["id"]),
                    ..Options::default()
                }),
                &document,
                None
            )
            .unwrap()
    );
}

#[test]
fn testShortNameCollisionUsesMoreNamespaceParts() {
    let policy = ShortNameDefinitionPolicy::new();
    let document = SchemaDocument::new();
    assert_eq!(
        "Product",
        policy
            .name_for(
                &ty::object(&fixture("Catalog\\Product")),
                &Configuration::default(),
                &document,
                None
            )
            .unwrap()
    );
    assert_eq!(
        "Inventory.Product",
        policy
            .name_for(
                &ty::object(&fixture("Inventory\\Product")),
                &Configuration::default(),
                &document,
                None
            )
            .unwrap()
    );
    assert_eq!(
        "Product",
        policy
            .name_for(
                &ty::object(&fixture("Catalog\\Product")),
                &Configuration::default(),
                &document,
                None
            )
            .unwrap()
    );
}

#[test]
fn testShortNamesAreClaimedPerDocument() {
    let policy = ShortNameDefinitionPolicy::new();
    assert_eq!(
        "Product",
        policy
            .name_for(
                &ty::object(&fixture("Catalog\\Product")),
                &Configuration::default(),
                &SchemaDocument::new(),
                None
            )
            .unwrap()
    );
    assert_eq!(
        "Product",
        policy
            .name_for(
                &ty::object(&fixture("Inventory\\Product")),
                &Configuration::default(),
                &SchemaDocument::new(),
                None
            )
            .unwrap()
    );
}

#[test]
fn testPrefixCollisionFallsBackToTheClassName() {
    let policy = ShortNameDefinitionPolicy::new();
    let document = SchemaDocument::new();
    assert_eq!(
        "Product",
        policy
            .name_for(
                &ty::object(&fixture("Catalog\\Product")),
                &Configuration::new(Options {
                    definition_prefix: Some("Product".to_owned()),
                    ..Options::default()
                }),
                &document,
                None
            )
            .unwrap()
    );
    assert_eq!(
        "Inventory.Product",
        policy
            .name_for(
                &ty::object(&fixture("Inventory\\Product")),
                &Configuration::new(Options {
                    definition_prefix: Some("Product".to_owned()),
                    ..Options::default()
                }),
                &document,
                None
            )
            .unwrap()
    );
}

#[test]
fn testDefinitionPrefixOnlyNamesTheRoot() {
    let policy = ShortNameDefinitionPolicy::new();
    let config = Configuration::new(Options {
        definition_prefix: Some("Writer".to_owned()),
        ..Options::default()
    });
    assert_eq!(
        "Writer",
        policy
            .name_for(
                &ty::object(&fixture("Author")),
                &config,
                &SchemaDocument::new(),
                None
            )
            .unwrap()
    );
    assert_eq!(
        "Author",
        policy
            .name_for(
                &ty::object(&fixture("Author")),
                &config,
                &SchemaDocument::new(),
                Some(&DefinitionParent::new(
                    &fixture("Catalog\\Product"),
                    "author",
                    config.clone(),
                    None
                ))
            )
            .unwrap()
    );
}

#[rstest]
#[case::scalar(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&Type::string()]), Configuration::default(), "Envelope-of.string".to_owned())]
#[case::case_class(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&ty::object(&fixture("Author"))]), Configuration::default(), "Envelope-of.Author".to_owned())]
#[case::pair(ty::generic(&ty::object(&fixture("Generic\\Pair")), &[&Type::string(), &Type::int()]), Configuration::default(), "Pair-of.string.int".to_owned())]
#[case::nested_generic(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&ty::object(&fixture("Author"))])]), Configuration::default(), "Envelope-of.Envelope_Author".to_owned())]
#[case::nested_pair(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&ty::generic(&ty::object(&fixture("Generic\\Pair")), &[&Type::string(), &Type::int()])]), Configuration::default(), "Envelope-of.Pair_string_int".to_owned())]
#[case::case_list(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&ty::list(&ty::object(&fixture("Author")))]), Configuration::default(), "Envelope-of.list_Author".to_owned())]
#[case::nested_lists(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&ty::list(&ty::list(&Type::string()))]), Configuration::default(), "Envelope-of.list_list_string".to_owned())]
#[case::list_of_generics(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&ty::list(&ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&ty::object(&fixture("Author"))]))]), Configuration::default(), "Envelope-of.list_Envelope_Author".to_owned())]
#[case::generic_with_list_argument(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&ty::generic(&ty::object(&fixture("Generic\\Pair")), &[&ty::list(&Type::string()), &Type::int()])]), Configuration::default(), "Envelope-of.Pair_list_string_int".to_owned())]
#[case::empty_nested_generic(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&ty::generic(&ty::object(&fixture("Author")), &[])]), Configuration::default(), "Envelope-of.Author".to_owned())]
#[case::generic_array(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&ty::generic(&Type::builtin(TypeIdentifier::Array), &[&Type::string(), &Type::int()])]), Configuration::default(), "Envelope-of.array_string_int".to_owned())]
#[case::generic_iterable(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&ty::generic(&Type::builtin(TypeIdentifier::Iterable), &[&ty::object(&fixture("Author"))])]), Configuration::default(), "Envelope-of.iterable_Author".to_owned())]
#[case::nested_generic_with_prefix_and_groups(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&Type::string()])]), Configuration::new(Options { groups: strings(&["read"]), definition_prefix: Some("Result".to_owned()), ..Options::default() }), "Result-of.Envelope_string-read".to_owned())]
#[case::maximum_readable_label(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&ty::generic(&ty::object("Wrapper"), &[&ty::object(&"A".repeat(120))])]), Configuration::default(), format!("Envelope-of.Wrapper_{}", "A".repeat(120)))]
#[case::custom(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&Type::string()]), Configuration::new(Options { definition_name: Some("Custom".to_owned()), ..Options::default() }), "Envelope-of.string-Custom".to_owned())]
#[case::empty_custom(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&Type::string()]), Configuration::new(Options { definition_name: Some(String::new()), ..Options::default() }), "Envelope-of.string".to_owned())]
#[case::prefix(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&Type::string()]), Configuration::new(Options { definition_prefix: Some("Result".to_owned()), ..Options::default() }), "Result-of.string".to_owned())]
#[case::groups(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&Type::string()]), Configuration::new(Options { groups: strings(&["read"]), ..Options::default() }), "Envelope-of.string-read".to_owned())]
#[case::attributes(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&Type::string()]), Configuration::new(Options { attributes: Some(php_array!["name"]), ..Options::default() }), "Envelope-of.string-name".to_owned())]
#[case::direction(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&Type::string()]), Configuration::new(Options { direction: Some(Direction::Output), ..Options::default() }), "Envelope-of.string-output".to_owned())]
#[case::empty_arguments(ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[]), Configuration::default(), "Envelope".to_owned())]
fn testGenericNames(
    #[case] subject: Type,
    #[case] config: Configuration,
    #[case] expected: String,
) {
    assert_eq!(
        expected,
        ShortNameDefinitionPolicy::new()
            .name_for(&subject, &config, &SchemaDocument::new(), None)
            .unwrap()
    );
}

#[test]
fn testArgumentLabelsDoNotClaimNamesAndSelectedNamesStayStable() {
    let policy = ShortNameDefinitionPolicy::new();
    let document = SchemaDocument::new();
    let subject = ty::generic(
        &ty::object(&fixture("Generic\\Envelope")),
        &[&ty::object("App\\Enum\\Status")],
    );
    assert_eq!(
        "Envelope-of.Status",
        policy
            .name_for(&subject, &Configuration::default(), &document, None)
            .unwrap()
    );
    assert_eq!(
        "Status",
        policy
            .name_for(
                &ty::object("App\\Dto\\Status"),
                &Configuration::default(),
                &document,
                None
            )
            .unwrap()
    );
    assert_eq!(
        "Envelope-of.Status",
        policy
            .name_for(&subject, &Configuration::default(), &document, None)
            .unwrap()
    );
    assert_eq!(
        "Nested-of.Enum.Status",
        policy
            .name_for(
                &subject,
                &Configuration::new(Options {
                    definition_prefix: Some("Nested".to_owned()),
                    ..Options::default()
                }),
                &document,
                None
            )
            .unwrap()
    );
    let other_document = SchemaDocument::new();
    policy
        .name_for(
            &ty::object("App\\Dto\\Status"),
            &Configuration::default(),
            &other_document,
            None,
        )
        .unwrap();
    assert_eq!(
        "Envelope-of.Enum.Status",
        policy
            .name_for(&subject, &Configuration::default(), &other_document, None)
            .unwrap()
    );
}

#[test]
fn testGenericRootAndNestedPrefixesHaveSeparateSelections() {
    let policy = ShortNameDefinitionPolicy::new();
    let document = SchemaDocument::new();
    let subject = ty::generic(
        &ty::object(&fixture("Generic\\Envelope")),
        &[&Type::string()],
    );
    let config = Configuration::new(Options {
        definition_prefix: Some("Result".to_owned()),
        ..Options::default()
    });
    assert_eq!(
        "Result-of.string",
        policy.name_for(&subject, &config, &document, None).unwrap()
    );
    assert_eq!(
        "Envelope-of.string",
        policy
            .name_for(
                &subject,
                &config,
                &document,
                Some(&DefinitionParent::new(
                    &fixture("Author"),
                    "result",
                    config.clone(),
                    None
                ))
            )
            .unwrap()
    );
}

#[test]
fn testNestedArgumentLabelsDoNotClaimNamesAndSelectedNamesStayStable() {
    let policy = ShortNameDefinitionPolicy::new();
    let document = SchemaDocument::new();
    let subject = ty::generic(
        &ty::object(&fixture("Generic\\Envelope")),
        &[&ty::generic(
            &ty::object("App\\Input\\Wrapper"),
            &[&ty::list(&ty::object("App\\Enum\\Status"))],
        )],
    );
    assert_eq!(
        "Envelope-of.Wrapper_list_Status",
        policy
            .name_for(&subject, &Configuration::default(), &document, None)
            .unwrap()
    );
    assert_eq!(
        "Wrapper",
        policy
            .name_for(
                &ty::object("App\\Dto\\Wrapper"),
                &Configuration::default(),
                &document,
                None
            )
            .unwrap()
    );
    assert_eq!(
        "Status",
        policy
            .name_for(
                &ty::object("App\\Dto\\Status"),
                &Configuration::default(),
                &document,
                None
            )
            .unwrap()
    );
    assert_eq!(
        "Envelope-of.Wrapper_list_Status",
        policy
            .name_for(&subject, &Configuration::default(), &document, None)
            .unwrap()
    );
    assert_eq!(
        "Result-of.Input.Wrapper_list_Enum.Status",
        policy
            .name_for(
                &subject,
                &Configuration::new(Options {
                    definition_prefix: Some("Result".to_owned()),
                    ..Options::default()
                }),
                &document,
                None
            )
            .unwrap()
    );
}

#[test]
fn testRecursiveLabelCollisionsHaveStableDigestSuffixes() {
    let generic = ty::generic(
        &ty::object(&fixture("Generic\\Envelope")),
        &[&ty::object(&fixture("Author"))],
    );
    let list = ty::list(&ty::object(&fixture("Author")));
    for (compound, class, label) in [
        (generic, ty::object("Envelope_Author"), "Envelope_Author"),
        (list, ty::object("list_Author"), "list_Author"),
    ] {
        for (first, second) in [(&compound, &class), (&class, &compound)] {
            let policy = ShortNameDefinitionPolicy::new();
            let document = SchemaDocument::new();
            let first = ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[first]);
            let second = ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[second]);
            let first_name = policy
                .name_for(&first, &Configuration::default(), &document, None)
                .unwrap();
            let second_name = policy
                .name_for(&second, &Configuration::default(), &document, None)
                .unwrap();
            assert_eq!(format!("Envelope-of.{label}"), first_name);
            assert_eq!(
                format!("{}.{}", first_name, digest(second.to_string().as_bytes())),
                second_name
            );
            assert_eq!(
                first_name,
                policy
                    .name_for(&first, &Configuration::default(), &document, None)
                    .unwrap()
            );
            assert_eq!(
                second_name,
                policy
                    .name_for(&second, &Configuration::default(), &document, None)
                    .unwrap()
            );
        }
    }
}

#[test]
fn testReadableNameCollisionsHaveStableDigestSuffixes() {
    let policy = ShortNameDefinitionPolicy::new();
    let document = SchemaDocument::new();
    policy
        .name_for(
            &ty::object("Foo"),
            &Configuration::default(),
            &document,
            None,
        )
        .unwrap();
    let one = ty::generic(
        &ty::object(&fixture("Generic\\Pair")),
        &[&ty::object("A\\Foo")],
    );
    let two = ty::generic(
        &ty::object(&fixture("Generic\\Pair")),
        &[&ty::object("A"), &ty::object("Foo")],
    );
    let first = policy
        .name_for(&one, &Configuration::default(), &document, None)
        .unwrap();
    let second = policy
        .name_for(&two, &Configuration::default(), &document, None)
        .unwrap();
    assert_eq!("Pair-of.A.Foo", first);
    let digest = second.strip_prefix("Pair-of.A.Foo.").unwrap();
    assert_eq!(16, digest.len());
    assert!(digest.chars().all(|c| matches!(c, 'a'..='f' | '0'..='9')));
    assert_eq!(
        first,
        policy
            .name_for(&one, &Configuration::default(), &document, None)
            .unwrap()
    );
    assert_eq!(
        second,
        policy
            .name_for(&two, &Configuration::default(), &document, None)
            .unwrap()
    );
}

#[test]
fn testSanitizedLabelsAndEqualShortNamesStayDistinct() {
    let policy = ShortNameDefinitionPolicy::new();
    let document = SchemaDocument::new();
    let one = ty::generic(
        &ty::object(&fixture("Generic\\Envelope")),
        &[&ty::object("App\\First\\Status")],
    );
    let two = ty::generic(
        &ty::object(&fixture("Generic\\Envelope")),
        &[&ty::object("App\\Second\\Status")],
    );
    assert_eq!(
        "Envelope-of.Status",
        policy
            .name_for(&one, &Configuration::default(), &document, None)
            .unwrap()
    );
    assert_ne!(
        "Envelope-of.Status",
        policy
            .name_for(&two, &Configuration::default(), &document, None)
            .unwrap()
    );
    assert_eq!(
        "Envelope-of.Status",
        policy
            .name_for(
                &two,
                &Configuration::default(),
                &SchemaDocument::new(),
                None
            )
            .unwrap()
    );
    let one = ty::generic(
        &ty::object(&fixture("Generic\\Envelope")),
        &[&ty::object("Name!")],
    );
    let two = ty::generic(
        &ty::object(&fixture("Generic\\Envelope")),
        &[&ty::object("Name?")],
    );
    assert_ne!(
        policy
            .name_for(&one, &Configuration::default(), &document, None)
            .unwrap(),
        policy
            .name_for(&two, &Configuration::default(), &document, None)
            .unwrap()
    );
}

#[rstest]
#[case::array_shape(ty::array_shape(&[("a'\\b", &Type::string(), false)]))]
#[case::list_shaped_array_shape(ty::array_shape(&[("0", &Type::string(), false)]))]
#[case::case_union(ty::union(&[&Type::int(), &Type::string()]))]
#[case::nullable(ty::nullable(&Type::string()))]
#[case::map(ty::array(&Type::string(), &Type::int()))]
#[case::list_of_shapes(ty::list(&ty::array_shape(&[("name", &Type::string(), false)])))]
#[case::generic_with_shape_argument(ty::generic(&ty::object(&fixture("Generic\\Pair")), &[&Type::string(), &ty::array_shape(&[("name", &Type::string(), false)])]))]
#[case::long_class_name(ty::object(&"A".repeat(129)))]
#[case::long_recursive_label(ty::generic(&ty::object("Wrapper"), &[&ty::object(&"A".repeat(121))]))]
fn testComplexArgumentsAndLongLabelsUseHashedNames(#[case] argument: Type) {
    let policy = ShortNameDefinitionPolicy::new();
    let subject = ty::generic(&ty::object(&fixture("Generic\\Envelope")), &[&argument]);
    let serialized = serialize(&php_array![argument.to_string()].into());
    let expected = format!("Envelope-of.generic.{}", digest(serialized.as_bytes()));
    assert_eq!(
        expected,
        policy
            .name_for(
                &subject,
                &Configuration::default(),
                &SchemaDocument::new(),
                None
            )
            .unwrap()
    );
}

#[test]
fn testEqualArgumentsGetTheSameName() {
    let policy = ShortNameDefinitionPolicy::new();
    let document = SchemaDocument::new();
    let shared = ty::object(&fixture("Author"));
    assert_eq!(
        policy
            .name_for(
                &ty::generic(&ty::object(&fixture("Generic\\Pair")), &[&shared, &shared]),
                &Configuration::default(),
                &document,
                None
            )
            .unwrap(),
        policy
            .name_for(
                &ty::generic(
                    &ty::object(&fixture("Generic\\Pair")),
                    &[
                        &ty::object(&fixture("Author")),
                        &ty::object(&fixture("Author"))
                    ]
                ),
                &Configuration::default(),
                &document,
                None
            )
            .unwrap()
    );
    assert_eq!(
        policy
            .name_for(
                &ty::generic(
                    &ty::object(&fixture("Generic\\Envelope")),
                    &[&ty::union(&[&Type::string(), &Type::int()])]
                ),
                &Configuration::default(),
                &document,
                None
            )
            .unwrap(),
        policy
            .name_for(
                &ty::generic(
                    &ty::object(&fixture("Generic\\Envelope")),
                    &[&ty::union(&[&Type::int(), &Type::string()])]
                ),
                &Configuration::default(),
                &document,
                None
            )
            .unwrap()
    );
}
