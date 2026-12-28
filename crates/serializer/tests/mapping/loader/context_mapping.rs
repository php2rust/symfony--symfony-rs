//! ContextMappingTestTrait.php: the contexts a loader reads for
//! `ContextDummy`.
//!
//! Upstream: symfony/serializer Tests/Mapping/Loader/Features/ContextMappingTestTrait.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::mapping::ClassMetadata;
use php2rs_rustfony_serializer::mapping::loader::LoaderInterface;

use crate::mapping::test_class_metadata_factory::ATTRIBUTES;

/// `assertLoadedContexts()` with `ContextDummy` and `ContextDummyParent`.
pub fn assert_loaded_contexts(loader: &dyn LoaderInterface) {
    assert_loaded_contexts_of(
        loader,
        &format!("{ATTRIBUTES}ContextDummy"),
        &format!("{ATTRIBUTES}ContextDummyParent"),
    );
}

/// `assertLoadedContexts($dummyClass, $parentClass)`.
pub fn assert_loaded_contexts_of(
    loader: &dyn LoaderInterface,
    dummy_class: &str,
    parent_class: &str,
) {
    let mut class_metadata = ClassMetadata::new(dummy_class, None);
    let mut parent_class_metadata = ClassMetadata::new(parent_class, None);

    loader
        .load_class_metadata(&mut parent_class_metadata)
        .unwrap();
    class_metadata.merge(&parent_class_metadata);

    loader.load_class_metadata(&mut class_metadata).unwrap();

    let attribute = |name: &str| {
        class_metadata
            .attribute(name)
            .expect("an attribute")
            .clone()
    };

    assert_eq!(
        &php_array!["*" => php_array!["prop" => "dummy_parent_value"]],
        attribute("parentProperty").get_normalization_contexts()
    );
    assert_eq!(
        &php_array!["*" => php_array!["prop" => "dummy_value"]],
        attribute("overriddenParentProperty").get_normalization_contexts()
    );

    let foo_attribute = attribute("foo");
    assert_eq!(
        &php_array![
            "*" => php_array![
                "foo" => "value",
                "bar" => "value",
                "nested" => php_array!["nested_key" => "nested_value"],
                "array" => php_array!["first", "second"],
            ],
            "a" => php_array!["bar" => "value_for_group_a"],
        ],
        foo_attribute.get_normalization_contexts()
    );
    assert_eq!(
        foo_attribute.get_normalization_contexts(),
        foo_attribute.get_denormalization_contexts()
    );

    let bar = attribute("bar");
    let c = Value::Array(php_array!["format" => "d/m/Y"]);
    let mut expected = PhpArray::new();
    expected.insert("a", c.clone());
    expected.insert("b", c);
    assert_eq!(&expected, bar.get_normalization_contexts());
    let c = Value::Array(php_array!["format" => "m-d-Y H:i"]);
    let mut expected = PhpArray::new();
    expected.insert("a", c.clone());
    expected.insert("b", c);
    assert_eq!(&expected, bar.get_denormalization_contexts());

    let method = attribute("methodWithContext");
    assert_eq!(
        &php_array!["*" => php_array!["method" => "method_with_context"]],
        method.get_normalization_contexts()
    );
    assert_eq!(
        method.get_normalization_contexts(),
        method.get_denormalization_contexts()
    );
}

fn groups(group: Option<&str>) -> Vec<String> {
    group.into_iter().map(str::to_owned).collect()
}

/// `assertEquals($expected,
/// $attributesMetadata[$attribute]->getSerializedName([$group]))`.
#[track_caller]
pub fn assert_name(
    expected: &str,
    class_metadata: &ClassMetadata,
    attribute: &str,
    group: Option<&str>,
) {
    let attribute = class_metadata.attribute(attribute).unwrap();
    assert_eq!(
        Some(expected),
        attribute.get_serialized_name_for_groups(&groups(group))
    );
}

/// `assertEquals(new PropertyPath($expected),
/// $attributesMetadata[$attribute]->getSerializedPath([$group]))`.
#[track_caller]
pub fn assert_path(
    expected: &str,
    class_metadata: &ClassMetadata,
    attribute: &str,
    group: Option<&str>,
) {
    let attribute = class_metadata.attribute(attribute).unwrap();
    assert_eq!(
        Some(expected.to_owned()),
        attribute
            .get_serialized_path_for_groups(&groups(group))
            .map(ToString::to_string)
    );
}
