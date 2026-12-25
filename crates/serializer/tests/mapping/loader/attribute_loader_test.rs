//! AttributeLoaderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Mapping/Loader/AttributeLoaderTest.php

use php_value::php_array;
use symfony_property_access::PropertyPath;
use symfony_serializer::mapping::loader::{AttributeLoader, LoaderInterface};
use symfony_serializer::mapping::{AttributeMetadata, ClassDiscriminatorMapping, ClassMetadata};

use super::context_mapping::{assert_loaded_contexts, assert_loaded_contexts_of};
use crate::declared;
use crate::mapping::test_class_metadata_factory::{ATTRIBUTES, create_class_metadata};
use crate::normalizer::support::expect_error;

/// `Tests\Mapping\Loader\$name::class`, a class the test file declares.
fn local(name: &str) -> String {
    declared::class(&format!("Mapping\\Loader\\{name}"))
}

fn attributes(name: &str) -> String {
    format!("{ATTRIBUTES}{name}")
}

/// `setUp()`.
fn loader() -> AttributeLoader {
    declared::declare();
    AttributeLoader::default()
}

fn load(class: &str) -> ClassMetadata {
    let mut class_metadata = ClassMetadata::new(&attributes(class), None);
    loader().load_class_metadata(&mut class_metadata).unwrap();
    class_metadata
}

fn names(class_metadata: &ClassMetadata) -> Vec<&str> {
    class_metadata
        .get_attributes_metadata()
        .iter()
        .map(AttributeMetadata::get_name)
        .collect()
}

/// `assertEquals($expected, $classMetadata)`: PHPUnit compares the
/// attributes by name, in any order.
#[track_caller]
fn assert_metadata_equals(expected: &ClassMetadata, actual: &ClassMetadata) {
    assert_eq!(expected.get_name(), actual.get_name());
    assert_eq!(
        expected.get_class_discriminator_mapping(),
        actual.get_class_discriminator_mapping()
    );
    let mut expected_names = names(expected);
    let mut actual_names = names(actual);
    expected_names.sort_unstable();
    actual_names.sort_unstable();
    assert_eq!(expected_names, actual_names);
    for attribute in expected.get_attributes_metadata() {
        assert_eq!(Some(attribute), actual.attribute(attribute.get_name()));
    }
}

#[test]
fn testInterface() {
    let loader = loader();
    let _: &dyn LoaderInterface = &loader;
}

#[test]
fn testLoadClassMetadataReturnsTrueIfSuccessful() {
    let mut class_metadata = ClassMetadata::new(&attributes("GroupDummy"), None);
    assert!(loader().load_class_metadata(&mut class_metadata).unwrap());
}

#[test]
fn testLoadGroups() {
    let class_metadata = load("GroupDummy");
    assert_eq!(
        create_class_metadata(
            "Symfony\\Component\\Serializer\\Tests\\Fixtures\\Attributes",
            false,
            false
        ),
        class_metadata
    );
}

#[test]
fn testLoadDiscriminatorMap() {
    let class_metadata = load("AbstractDummy");

    let mut expected = ClassMetadata::new(
        &attributes("AbstractDummy"),
        Some(ClassDiscriminatorMapping::new(
            "type",
            vec![
                ("first".to_owned(), attributes("AbstractDummyFirstChild")),
                ("second".to_owned(), attributes("AbstractDummySecondChild")),
                ("third".to_owned(), attributes("AbstractDummyThirdChild")),
            ],
            Some("third".to_owned()),
        )),
    );
    expected.add_attribute_metadata(AttributeMetadata::new("foo"));

    assert_eq!(expected, class_metadata);
}

#[test]
fn testLoadMaxDepth() {
    let class_metadata = load("MaxDepthDummy");
    assert_eq!(
        Some(2),
        class_metadata.attribute("foo").unwrap().get_max_depth()
    );
    assert_eq!(
        Some(3),
        class_metadata.attribute("bar").unwrap().get_max_depth()
    );
}

#[test]
fn testLoadSerializedName() {
    let class_metadata = load("SerializedNameDummy");
    assert_eq!(
        Some("baz"),
        class_metadata
            .attribute("foo")
            .unwrap()
            .get_serialized_name()
    );
    assert_eq!(
        Some("qux"),
        class_metadata
            .attribute("bar")
            .unwrap()
            .get_serialized_name()
    );
}

#[test]
fn testLoadSerializedPath() {
    let class_metadata = load("SerializedPathDummy");
    assert_eq!(
        Some(&PropertyPath::new("[one][two]").unwrap()),
        class_metadata
            .attribute("three")
            .unwrap()
            .get_serialized_path()
    );
    assert_eq!(
        Some(&PropertyPath::new("[three][four]").unwrap()),
        class_metadata
            .attribute("seven")
            .unwrap()
            .get_serialized_path()
    );
}

#[test]
fn testLoadSerializedPathInConstructor() {
    let class_metadata = load("SerializedPathInConstructorDummy");
    assert_eq!(
        Some(&PropertyPath::new("[one][two]").unwrap()),
        class_metadata
            .attribute("three")
            .unwrap()
            .get_serialized_path()
    );
}

#[test]
fn testLoadClassMetadataAndMerge() {
    let loader = loader();
    let mut class_metadata = ClassMetadata::new(&attributes("GroupDummy"), None);
    let mut parent_class_metadata = ClassMetadata::new(&attributes("GroupDummyParent"), None);

    loader
        .load_class_metadata(&mut parent_class_metadata)
        .unwrap();
    class_metadata.merge(&parent_class_metadata);

    loader.load_class_metadata(&mut class_metadata).unwrap();

    assert_metadata_equals(
        &create_class_metadata(
            "Symfony\\Component\\Serializer\\Tests\\Fixtures\\Attributes",
            true,
            false,
        ),
        &class_metadata,
    );
}

#[test]
fn testLoadIgnore() {
    let class_metadata = load("IgnoreDummy");
    assert!(class_metadata.attribute("ignored1").unwrap().is_ignored());
    assert!(class_metadata.attribute("ignored2").unwrap().is_ignored());
    assert!(class_metadata.attribute("beIgnored").unwrap().is_ignored());
}

#[test]
fn testLoadContexts() {
    assert_loaded_contexts(&loader());
}

#[test]
fn testLoadContextsPropertiesPromoted() {
    assert_loaded_contexts_of(
        &loader(),
        &attributes("ContextDummyPromotedProperties"),
        &attributes("ContextDummyParent"),
    );
}

#[test]
fn testThrowsOnContextOnInvalidMethod() {
    let mut class_metadata = ClassMetadata::new(&attributes("BadMethodContextDummy"), None);
    expect_error(
        loader().load_class_metadata(&mut class_metadata),
        "MappingException",
        Some(&format!(
            "Context on \"{}::badMethod()\" cannot be added",
            attributes("BadMethodContextDummy")
        )),
    );
}

#[test]
fn testCanHandleUnrelatedIgnoredMethods() {
    let class_metadata = load("Entity45016");
    assert_eq!(vec!["id"], names(&class_metadata));
}

#[test]
fn testIgnoreGetterWithRequiredParameterIfIgnoreAttributeIsUsed() {
    let class_metadata = load("IgnoreDummyAdditionalGetter");
    assert!(class_metadata.attribute("extraValue").is_none());
    assert!(class_metadata.attribute("extraValue2").is_some());
}

#[test]
fn testIgnoreGetterWithRequiredParameterIfIgnoreAttributeIsNotUsed() {
    let class_metadata = load("IgnoreDummyAdditionalGetterWithoutIgnoreAttributes");
    assert!(class_metadata.attribute("extraValue").is_none());
    assert!(class_metadata.attribute("extraValue2").is_some());
}

#[test]
fn testLoadGroupsOnClass() {
    let class_metadata = load("GroupClassDummy");

    assert_eq!(3, class_metadata.get_attributes_metadata().len());

    let groups = |name: &str| {
        class_metadata
            .attribute(name)
            .unwrap()
            .get_groups()
            .to_vec()
    };
    assert_eq!(vec!["a", "b"], groups("foo"));
    assert_eq!(vec!["a", "c", "d"], groups("bar"));
    assert_eq!(vec!["a"], groups("baz"));
}

#[test]
fn testLoadWithInvalidAttribute() {
    let mut class_metadata = ClassMetadata::new(&attributes("BadAttributeDummy"), None);
    expect_error(
        loader().load_class_metadata(&mut class_metadata),
        "MappingException",
        Some(
            "Could not instantiate attribute \"Symfony\\Component\\Serializer\\Attribute\\Groups\" on \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Attributes\\BadAttributeDummy::myMethod()\".",
        ),
    );
}

#[test]
fn testIgnoresAccessorishGetters() {
    let class_metadata = load("AccessorishGetters");

    assert_eq!(4, class_metadata.get_attributes_metadata().len());

    for name in ["field1", "field2", "field3", "field4"] {
        assert!(class_metadata.attribute(name).is_some(), "{name}");
    }
    assert!(class_metadata.attribute("h").is_none());
}

#[test]
fn testGetMappedClasses() {
    let mapped_classes = vec![
        (
            "App\\Entity\\User".to_owned(),
            vec!["App\\Entity\\User".to_owned()],
        ),
        (
            "App\\Entity\\Product".to_owned(),
            vec!["App\\Entity\\Product".to_owned()],
        ),
    ];
    let loader = AttributeLoader::new(false, mapped_classes);

    assert_eq!(
        vec!["App\\Entity\\User", "App\\Entity\\Product"],
        loader.get_mapped_classes()
    );
}

#[test]
fn testLoadClassMetadataReturnsFalseForUnmappedClass() {
    let loader = AttributeLoader::new(
        false,
        vec![(
            "App\\Entity\\User".to_owned(),
            vec!["App\\Entity\\User".to_owned()],
        )],
    );
    let mut class_metadata = ClassMetadata::new("App\\Entity\\Product", None);

    assert!(!loader.load_class_metadata(&mut class_metadata).unwrap());
}

#[test]
fn testLoadClassMetadataForMappedClassWithAttributes() {
    declared::declare();
    let group_dummy = attributes("GroupDummy");
    let loader = AttributeLoader::new(
        false,
        vec![(group_dummy.clone(), vec![group_dummy.clone()])],
    );
    let mut class_metadata = ClassMetadata::new(&group_dummy, None);

    assert!(loader.load_class_metadata(&mut class_metadata).unwrap());
    assert_ne!(0, class_metadata.get_attributes_metadata().len());
}

/// `new AttributeLoader(false, [$targetClass => [$sourceClass]])` and
/// the metadata it loads for `$targetClass`.
fn load_mapped(target_class: &str, source_class: &str) -> ClassMetadata {
    declared::declare();
    let loader = AttributeLoader::new(
        false,
        vec![(target_class.to_owned(), vec![source_class.to_owned()])],
    );
    let mut class_metadata = ClassMetadata::new(target_class, None);

    assert!(loader.load_class_metadata(&mut class_metadata).unwrap());
    class_metadata
}

#[test]
fn testLoadClassMetadataFromExplicitAttributeMappings() {
    let class_metadata = load_mapped(&local("_AttrMap_Target"), &local("_AttrMap_Source"));
    assert!(
        class_metadata
            .attribute("name")
            .unwrap()
            .get_groups()
            .contains(&"default".to_owned())
    );
}

#[test]
fn testLoadClassMetadataWithClassLevelAttributes() {
    let class_metadata = load_mapped(
        &local("_AttrMap_Target"),
        &local("_AttrMap_ClassLevelSource"),
    );

    // Check that property attributes are added to the target
    assert!(
        class_metadata
            .attribute("name")
            .unwrap()
            .get_groups()
            .contains(&"default".to_owned())
    );
}

#[test]
fn testLoadClassMetadataMergesTargetOwnAttributes() {
    let class_metadata = load_mapped(
        &local("_AttrMap_TargetWithOwnAttributes"),
        &local("_AttrMap_ExtensionForTargetWithOwnAttributes"),
    );

    let attribute_metadata = class_metadata.attribute("value").unwrap();
    assert_eq!(
        ["own".to_owned()],
        attribute_metadata.get_groups(),
        "The target class' own attributes are dropped."
    );
    assert_eq!(
        Some("extended_value"),
        attribute_metadata.get_serialized_name(),
        "The extension class attributes are dropped."
    );
}

#[test]
fn testLoadContextsOnClass() {
    let class_metadata = load("ContextClassDummy");
    let attribute = |name: &str| class_metadata.attribute(name).unwrap();

    assert_eq!(
        &php_array![
            "*" => php_array!["foo" => "value"],
            "a" => php_array!["foo" => "value_for_group_a"],
            "b" => php_array!["bar" => "value_for_group_b"],
        ],
        attribute("foo").get_normalization_contexts()
    );
    assert_eq!(
        &php_array![
            "*" => php_array!["foo" => "value"],
            "a" => php_array!["foo" => "value_for_group_a"],
        ],
        attribute("foo").get_denormalization_contexts()
    );

    assert_eq!(
        &php_array![
            "*" => php_array!["foo" => "value"],
            "a" => php_array!["foo" => "property_value_for_group_a"],
            "b" => php_array!["bar" => "value_for_group_b"],
        ],
        attribute("bar").get_normalization_contexts()
    );
    assert_eq!(
        &php_array![
            "*" => php_array!["foo" => "value"],
            "a" => php_array!["foo" => "property_value_for_group_a"],
        ],
        attribute("bar").get_denormalization_contexts()
    );
}
