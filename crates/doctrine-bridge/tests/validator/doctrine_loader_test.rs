//! Port of `DoctrineLoaderTest`. The validator attributes of the fixtures
//! are the recorded ones (`validator_attributes` in
//! `tests/data/fixtures.json`).
//!
//! Upstream: symfony/doctrine-bridge Tests/Validator/DoctrineLoaderTest.php

use std::path::PathBuf;
use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo as Reflection, MethodInfo, PropertyInfo, Visibility,
};
use php2rs_compatibility_tools::value::{Key, Value, vectors};
use php2rs_rustfony_doctrine_bridge::validator::DoctrineLoader;
use php2rs_rustfony_doctrine_bridge::validator::constraints::UniqueEntity;
use php2rust_doctrine_orm::configuration::Configuration;
use php2rust_doctrine_orm::mapping::driver::XmlDriver;
use php2rust_doctrine_persistence::mapping::driver::{
    FileLocator, MappingDriverChain, SymfonyFileLocator,
};
use rstest::rstest;
use serde_json::Value as Json;
use symfony_type_info::class_table::{self, ClassKind};
use symfony_validator::ConstraintRef;
use symfony_validator::constraints::length::Length;
use symfony_validator::mapping::class_metadata::{ClassMetadata, SharedClassMetadata};
use symfony_validator::mapping::factory::MetadataFactoryInterface;
use symfony_validator::mapping::generic_metadata::AutoMappingStrategy;
use symfony_validator::mapping::loader::LoaderInterface;
use symfony_validator::mapping::member_metadata::MemberMetadata;
use symfony_validator::mapping::{
    CascadingStrategy, MetadataInterface, MetadataRef, TraversalStrategy,
};
use symfony_validator::php::attribute::{self, Argument, Attribute, ClassAttributes};
use symfony_validator::validation::create_validator_builder;

use crate::doctrine_test_helper::{
    FIXTURES, create_test_configuration, create_test_entity_manager, declare_fixtures, fixture,
};

/// The loader's class pattern of most tests.
const DOCTRINE_LOADER_REGEXP: &str =
    "{^Symfony\\\\Bridge\\\\Doctrine\\\\Tests\\\\Fixtures\\\\DoctrineLoader}";

/// `Symfony\Bridge\Doctrine\Tests\Fixtures\$short`.
fn class(short: &str) -> String {
    format!("{FIXTURES}{short}")
}

/// A recorded attribute argument (`oracle/recorders/lib/attributes.php`).
fn argument(json: &Json) -> Argument {
    match json[0].as_str() {
        Some("new") => Argument::New(json[1].as_str().unwrap().to_owned(), arguments(&json[2])),
        Some("array") => Argument::Array(
            json[1]
                .as_array()
                .unwrap()
                .iter()
                .map(|pair| {
                    let key = match vectors::decode(&pair[0]).unwrap() {
                        Value::Int(i) => Key::Int(i),
                        other => Key::from(other.to_php_string().unwrap_or_default()),
                    };
                    (key, argument(&pair[1]))
                })
                .collect(),
        ),
        _ => Argument::Value(vectors::decode(json).unwrap()),
    }
}

/// Recorded arguments: an integer key is positional, a string key named.
fn arguments(json: &Json) -> Vec<(Option<String>, Argument)> {
    json.as_array()
        .unwrap()
        .iter()
        .map(|pair| {
            let name = match vectors::decode(&pair[0]).unwrap() {
                Value::String(name) => Some(name.to_string_lossy().into_owned()),
                _ => None,
            };
            (name, argument(&pair[1]))
        })
        .collect()
}

fn attribute_list(json: &Json) -> Vec<Attribute> {
    json.as_array()
        .unwrap()
        .iter()
        .map(|a| Attribute {
            name: a["name"].as_str().unwrap().to_owned(),
            arguments: arguments(&a["arguments"]),
        })
        .collect()
}

fn members(json: &Json) -> Vec<(String, Vec<Attribute>)> {
    json.as_array()
        .unwrap()
        .iter()
        .map(|m| (m[0].as_str().unwrap().to_owned(), attribute_list(&m[1])))
        .collect()
}

fn visibility(json: &Json) -> Visibility {
    match json.as_str() {
        Some("private") => Visibility::Private,
        Some("protected") => Visibility::Protected,
        _ => Visibility::Public,
    }
}

/// A recorded fixture as the validator's reflection (type-info's class
/// table) sees it: its parents, interfaces, properties and methods.
fn declare_reflection(class: &Json) {
    let name = class["name"].as_str().unwrap();
    if class_table::get(name).is_some() {
        return;
    }
    let mut info = Reflection::new(name);
    for property in class["properties"].as_array().unwrap() {
        let mut p = PropertyInfo::new(property["name"].as_str().unwrap());
        name.clone_into(&mut p.class);
        p.visibility = visibility(&property["visibility"]);
        info.properties.push(p);
    }
    for method in class["methods"].as_array().unwrap() {
        let mut m = MethodInfo::new(method["name"].as_str().unwrap());
        name.clone_into(&mut m.class);
        m.visibility = visibility(&method["visibility"]);
        info.methods.push(m);
    }
    if let Some(parent) = class["parent"].as_str().and_then(class_table::get) {
        info = info.extends(&parent.info);
    }
    for interface in class["interfaces"].as_array().unwrap() {
        info.interfaces.push(interface.as_str().unwrap().to_owned());
    }
    class_table::declare(info, ClassKind::Class);
}

/// Declares the fixtures and their recorded validator attributes.
fn declare_validator_attributes() {
    static ONCE: Once = Once::new();
    declare_fixtures();
    ONCE.call_once(|| {
        UniqueEntity::register();
        let json: Json = serde_json::from_str(include_str!("../data/fixtures.json")).unwrap();
        for class in json["classes"].as_array().unwrap() {
            declare_reflection(class);
            let attributes = &class["validator_attributes"];
            attribute::declare(
                class["name"].as_str().unwrap(),
                ClassAttributes {
                    class: attribute_list(&attributes["class"]),
                    properties: members(&attributes["properties"]),
                    methods: members(&attributes["methods"]),
                },
            );
        }
    });
}

/// `Validation::createValidatorBuilder()->enableAttributeMapping()
/// ->addLoader(new DoctrineLoader(...))->getValidator()->getMetadataFor(new $short())`.
fn metadata_for(regexp: &str, short: &str) -> MetadataRef {
    declare_validator_attributes();
    let mut builder = create_validator_builder();
    builder
        .enable_attribute_mapping()
        .unwrap()
        .add_loader(Arc::new(DoctrineLoader::new(
            create_test_entity_manager(None),
            Some(regexp.to_owned()),
        )));
    builder
        .get_validator()
        .get_metadata_for(&Value::Object(fixture(short, &[])))
        .unwrap()
}

fn shared(metadata: &MetadataRef) -> &SharedClassMetadata {
    metadata.downcast_ref::<SharedClassMetadata>().unwrap()
}

/// A constraint as the assertions of the test see it.
fn describe_constraint(constraint: &ConstraintRef) -> String {
    let any = constraint.as_ref() as &dyn std::any::Any;
    if let Some(length) = any.downcast_ref::<Length>() {
        return format!("Length(min: {:?}, max: {:?})", length.min, length.max);
    }
    if let Some(unique) = any.downcast_ref::<UniqueEntity>() {
        return format!("UniqueEntity(fields: {:?})", unique.fields);
    }
    constraint.class().to_owned()
}

/// The metadata of a property: per member, its constraints and
/// strategies.
fn describe_property(metadata: &ClassMetadata, property: &str) -> Vec<String> {
    metadata
        .get_property_metadata(property)
        .into_iter()
        .map(describe_member)
        .collect()
}

fn describe_member(member: &MemberMetadata) -> String {
    let constraints: Vec<String> = member
        .get_constraints()
        .iter()
        .map(describe_constraint)
        .collect();
    format!(
        "{constraints:?} {:?} {:?} {:?}",
        member.get_auto_mapping_strategy(),
        member.get_cascading_strategy(),
        member.get_traversal_strategy(),
    )
}

/// `[$constraints] $autoMapping None TraversalStrategy(2)`: a member as
/// [`describe_member`] gives it, without cascading (`GenericMetadata`
/// starts with `TraversalStrategy::NONE`).
fn member(constraints: &[&str], auto_mapping: AutoMappingStrategy) -> String {
    let constraints: Vec<String> = constraints.iter().map(|c| (*c).to_owned()).collect();
    format!(
        "{constraints:?} {auto_mapping:?} {:?} {:?}",
        CascadingStrategy::None,
        TraversalStrategy::NONE,
    )
}

/// A member with only `Valid`: cascaded, implicit traversal.
fn cascaded() -> String {
    format!(
        "{:?} {:?} {:?} {:?}",
        Vec::<String>::new(),
        AutoMappingStrategy::None,
        CascadingStrategy::Cascade,
        TraversalStrategy::IMPLICIT,
    )
}

fn length(min: Option<i64>, max: i64) -> String {
    format!("Length(min: {min:?}, max: {:?})", Some(max))
}

#[rstest]
fn testLoadClassMetadata() {
    let entity = metadata_for(DOCTRINE_LOADER_REGEXP, "DoctrineLoaderEntity");
    let entity = shared(&entity).read();
    let parent = metadata_for(DOCTRINE_LOADER_REGEXP, "DoctrineLoaderParentEntity");
    let parent = shared(&parent).read();
    let embed = metadata_for(DOCTRINE_LOADER_REGEXP, "DoctrineLoaderEmbed");
    let embed = shared(&embed).read();
    let nested = metadata_for(DOCTRINE_LOADER_REGEXP, "DoctrineLoaderNestedEmbed");
    let nested = shared(&nested).read();

    let class_constraints: Vec<String> = entity
        .get_constraints()
        .iter()
        .map(describe_constraint)
        .collect();
    let unique_fields = |fields: Value| format!("UniqueEntity(fields: {fields:?})");
    let observed = vec![
        ("class", class_constraints),
        ("maxLength", describe_property(&entity, "maxLength")),
        (
            "mergedMaxLength",
            describe_property(&entity, "mergedMaxLength"),
        ),
        (
            "alreadyMappedMaxLength",
            describe_property(&entity, "alreadyMappedMaxLength"),
        ),
        (
            "publicParentMaxLength",
            describe_property(&entity, "publicParentMaxLength"),
        ),
        (
            "parentNoAutoMapping",
            describe_property(&entity, "parentNoAutoMapping"),
        ),
        ("embedded", describe_property(&entity, "embedded")),
        (
            "privateParentMaxLength",
            describe_property(&parent, "privateParentMaxLength"),
        ),
        (
            "embeddedMaxLength",
            describe_property(&embed, "embeddedMaxLength"),
        ),
        (
            "nestedEmbedded",
            describe_property(&embed, "nestedEmbedded"),
        ),
        (
            "nestedEmbeddedMaxLength",
            describe_property(&nested, "nestedEmbeddedMaxLength"),
        ),
        ("guidField", describe_property(&entity, "guidField")),
        (
            "simpleArrayField",
            describe_property(&entity, "simpleArrayField"),
        ),
        ("textField", describe_property(&entity, "textField")),
        ("noAutoMapping", describe_property(&entity, "noAutoMapping")),
    ];
    let none = AutoMappingStrategy::None;
    let expected = vec![
        (
            "class",
            vec![
                unique_fields(Value::Array(
                    php2rs_compatibility_tools::value::PhpArray::list([Value::from(
                        "alreadyMappedUnique",
                    )]),
                )),
                unique_fields(Value::from("unique")),
            ],
        ),
        ("maxLength", vec![member(&[&length(None, 20)], none)]),
        (
            "mergedMaxLength",
            vec![member(&[&length(Some(5), 20)], none)],
        ),
        (
            "alreadyMappedMaxLength",
            vec![member(&[&length(Some(1), 10)], none)],
        ),
        (
            "publicParentMaxLength",
            vec![member(&[&length(None, 35)], none)],
        ),
        (
            "parentNoAutoMapping",
            vec![member(&[], AutoMappingStrategy::Disabled)],
        ),
        ("embedded", vec![cascaded()]),
        (
            "privateParentMaxLength",
            vec![member(&[&length(None, 30)], none)],
        ),
        (
            "embeddedMaxLength",
            vec![member(&[&length(None, 25)], none)],
        ),
        ("nestedEmbedded", vec![cascaded()]),
        (
            "nestedEmbeddedMaxLength",
            vec![member(&[&length(None, 27)], none)],
        ),
        ("guidField", vec![]),
        ("simpleArrayField", vec![]),
        ("textField", vec![member(&[&length(None, 1000)], none)]),
        (
            "noAutoMapping",
            vec![member(&[], AutoMappingStrategy::Disabled)],
        ),
    ];
    assert_eq!(observed, expected);
}

#[rstest]
#[case::enum_string("enumString")]
#[case::enum_int("enumInt")]
fn testExtractEnum(#[case] property: &str) {
    let metadata = metadata_for(DOCTRINE_LOADER_REGEXP, "DoctrineLoaderEnum");
    // the length constraint is not added to an enum
    assert_eq!(
        describe_property(&shared(&metadata).read(), property),
        Vec::<String>::new()
    );
}

/// `DoctrineTestHelper::createTestConfigurationWithXmlLoader()`.
fn create_test_configuration_with_xml_loader(resources: &str) -> Configuration {
    let config = create_test_configuration();
    let driver_chain = MappingDriverChain::new();
    driver_chain.add_driver(
        Arc::new(XmlDriver::create(
            Arc::new(
                SymfonyFileLocator::new(
                    vec![(
                        format!("{resources}/orm"),
                        "Symfony\\Bridge\\Doctrine\\Tests\\Fixtures".to_owned(),
                    )],
                    Some(".orm.xml"),
                    ".",
                )
                .unwrap(),
            ) as Arc<dyn FileLocator>,
            ".orm.xml",
            true,
        )),
        "Symfony\\Bridge\\Doctrine\\Tests\\Fixtures",
    );
    config.set_metadata_driver_impl(Arc::new(driver_chain));
    config
}

/// Upstream's `Tests/Resources`, or `None` when upstream is not fetched.
fn upstream_resources() -> Option<String> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/doctrine-bridge/Tests/Resources");
    if dir.is_dir() {
        Some(dir.to_string_lossy().into_owned())
    } else {
        eprintln!("skipped: upstream is not fetched (scripts/fetch-upstream.sh)");
        None
    }
}

#[rstest]
fn testFieldMappingsConfiguration() {
    let Some(resources) = upstream_resources() else {
        return;
    };
    declare_validator_attributes();
    let mut builder = create_validator_builder();
    builder
        .enable_attribute_mapping()
        .unwrap()
        .add_xml_mappings(vec![format!("{resources}/validator/BaseUser.xml")])
        .unwrap()
        .add_loader(Arc::new(DoctrineLoader::new(
            create_test_entity_manager(Some(create_test_configuration_with_xml_loader(&resources))),
            Some("{}".to_owned()),
        )));
    let user = fixture(
        "BaseUser",
        &[("id", Value::Int(1)), ("username", Value::from("DemoUser"))],
    );
    let metadata = builder
        .get_validator()
        .get_metadata_for(&Value::Object(user))
        .unwrap();
    assert_eq!(shared(&metadata).read().get_constraints().len(), 0);
}

#[rstest]
#[case::no_regexp(false, None)]
#[case::any_class(true, Some("{.*}".to_owned()))]
#[case::entity_or_attribute(
    true,
    Some(format!(
        "{{^{}$|^{}$}}",
        regex_quote(&class("DoctrineLoaderEntity")),
        regex_quote("Doctrine\\ORM\\Mapping\\Entity")
    ))
)]
#[case::attribute_only(
    false,
    Some(format!("{{^{}$}}", regex_quote("Doctrine\\ORM\\Mapping\\Entity")))
)]
fn testClassValidator(#[case] expected: bool, #[case] class_validator_regexp: Option<String>) {
    declare_validator_attributes();
    let doctrine_loader =
        DoctrineLoader::new(create_test_entity_manager(None), class_validator_regexp);

    let mut class_metadata = ClassMetadata::new(&class("DoctrineLoaderEntity"));
    assert_eq!(
        doctrine_loader
            .load_class_metadata(&mut class_metadata)
            .unwrap(),
        expected
    );
}

/// `preg_quote($text)` for the class names of the test (only `\` needs
/// quoting there).
fn regex_quote(text: &str) -> String {
    text.replace('\\', "\\\\")
}

#[rstest]
fn testClassNoAutoMapping() {
    let metadata = metadata_for("{.*}", "DoctrineLoaderNoAutoMappingEntity");
    let metadata = shared(&metadata).read();
    assert_eq!(
        (
            metadata.get_constraints().len(),
            metadata.get_auto_mapping_strategy(),
            describe_property(&metadata, "maxLength"),
            describe_property(&metadata, "autoMappingExplicitlyEnabled"),
        ),
        (
            0,
            AutoMappingStrategy::Disabled,
            Vec::<String>::new(),
            vec![member(&[&length(None, 20)], AutoMappingStrategy::Enabled)],
        )
    );
}
