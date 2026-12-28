//! AttributeMetadataTest.php at symfony/serializer.
//!
//! `testInterface` (no `AttributeMetadataInterface` trait: the metadata is
//! one struct) stays pending.
//!
//! Upstream: symfony/serializer Tests/Mapping/AttributeMetadataTest.php

use php2rs_rustfony_serializer::mapping::serialization::{
    serialize_attribute_metadata, unserialize_attribute_metadata,
};
use php2rs_rustfony_serializer::mapping::{AttributeMetadata, AttributeMetadataInterface};
use symfony_property_access::PropertyPath;

use super::{contexts, groups, strings};
use crate::normalizer::support::expect_error;

#[test]
fn testInterface() {
    let attribute_metadata = AttributeMetadata::new("name");
    let _: &dyn AttributeMetadataInterface = &attribute_metadata;
}

#[test]
fn testGetName() {
    let attribute_metadata = AttributeMetadata::new("name");
    assert_eq!(attribute_metadata.get_name(), "name");
}

#[test]
fn testGroups() {
    let mut attribute_metadata = AttributeMetadata::new("group");
    attribute_metadata.add_group("a");
    attribute_metadata.add_group("a");
    attribute_metadata.add_group("b");

    assert_eq!(attribute_metadata.get_groups(), groups(&["a", "b"]));
}

#[test]
fn testMaxDepth() {
    let mut attribute_metadata = AttributeMetadata::new("name");
    attribute_metadata.set_max_depth(Some(69));

    assert_eq!(attribute_metadata.get_max_depth(), Some(69));
}

#[test]
fn testSerializedName() {
    let mut attribute_metadata = AttributeMetadata::new("name");
    attribute_metadata.set_serialized_name(Some("serialized_name".to_owned()));

    assert_eq!(
        attribute_metadata.get_serialized_name(),
        Some("serialized_name")
    );
}

#[test]
fn testSerializedPath() {
    let mut attribute_metadata = AttributeMetadata::new("path");
    let serialized_path = PropertyPath::new("[serialized][path]").unwrap();
    attribute_metadata.set_serialized_path(Some(serialized_path.clone()));

    assert_eq!(
        attribute_metadata.get_serialized_path(),
        Some(&serialized_path)
    );
}

#[test]
fn testIgnore() {
    let mut attribute_metadata = AttributeMetadata::new("ignored");
    assert!(!attribute_metadata.is_ignored());
    attribute_metadata.set_ignore(true);
    assert!(attribute_metadata.is_ignored());
}

/// The three context calls of `testSetContexts` and
/// `testGetContextsForGroups`, for normalization or denormalization.
fn set_contexts(metadata: &mut AttributeMetadata, normalization: bool) {
    let calls = [
        (
            strings(&[("foo", "default"), ("bar", "default")]),
            groups(&[]),
        ),
        (strings(&[("foo", "overridden")]), groups(&["a", "b"])),
        (strings(&[("bar", "overridden")]), groups(&["c"])),
    ];
    for (context, groups) in calls {
        if normalization {
            metadata.set_normalization_context_for_groups(&context, &groups);
        } else {
            metadata.set_denormalization_context_for_groups(&context, &groups);
        }
    }
}

#[test]
fn testSetContexts() {
    let mut metadata = AttributeMetadata::new("a1");
    let expected = contexts(&[
        ("*", strings(&[("foo", "default"), ("bar", "default")])),
        ("a", strings(&[("foo", "overridden")])),
        ("b", strings(&[("foo", "overridden")])),
        ("c", strings(&[("bar", "overridden")])),
    ]);

    set_contexts(&mut metadata, true);
    assert_eq!(*metadata.get_normalization_contexts(), expected);

    set_contexts(&mut metadata, false);
    assert_eq!(*metadata.get_denormalization_contexts(), expected);
}

#[test]
fn testGetContextsForGroups() {
    let mut metadata = AttributeMetadata::new("a1");
    let cases = [
        (
            groups(&[]),
            strings(&[("foo", "default"), ("bar", "default")]),
        ),
        (
            groups(&["a"]),
            strings(&[("foo", "overridden"), ("bar", "default")]),
        ),
        (
            groups(&["b"]),
            strings(&[("foo", "overridden"), ("bar", "default")]),
        ),
        (
            groups(&["c"]),
            strings(&[("foo", "default"), ("bar", "overridden")]),
        ),
        (
            groups(&["b", "c"]),
            strings(&[("foo", "overridden"), ("bar", "overridden")]),
        ),
    ];

    set_contexts(&mut metadata, true);
    for (groups, expected) in &cases {
        assert_eq!(
            metadata.get_normalization_context_for_groups(groups),
            *expected
        );
    }

    set_contexts(&mut metadata, false);
    for (groups, expected) in &cases {
        assert_eq!(
            metadata.get_denormalization_context_for_groups(groups),
            *expected
        );
    }
}

#[test]
fn testSerializedNameResolutionIgnoresTheOrderOfTheContextGroups() {
    let mut attribute_metadata = AttributeMetadata::new("name");
    attribute_metadata.set_serialized_name_for_groups(Some("inB".to_owned()), &groups(&["b"]));
    attribute_metadata.set_serialized_name_for_groups(Some("inA".to_owned()), &groups(&["a"]));

    let name = |of: &[&str]| attribute_metadata.get_serialized_name_for_groups(&groups(of));
    assert_eq!(Some("inB"), name(&["a", "b"]));
    assert_eq!(Some("inB"), name(&["b", "a"]));
    assert_eq!(Some("inA"), name(&["a"]));
}

#[test]
fn testSerializedPathResolutionIgnoresTheOrderOfTheContextGroups() {
    let mut attribute_metadata = AttributeMetadata::new("path");
    let in_b = PropertyPath::new("[in][b]").unwrap();
    let in_a = PropertyPath::new("[in][a]").unwrap();
    attribute_metadata.set_serialized_path_for_groups(Some(in_b.clone()), &groups(&["b"]));
    attribute_metadata.set_serialized_path_for_groups(Some(in_a.clone()), &groups(&["a"]));

    let path = |of: &[&str]| attribute_metadata.get_serialized_path_for_groups(&groups(of));
    assert_eq!(Some(&in_b), path(&["a", "b"]));
    assert_eq!(Some(&in_b), path(&["b", "a"]));
    assert_eq!(Some(&in_a), path(&["a"]));
}

#[test]
fn testMerge() {
    let serialized_path = PropertyPath::new("[a4][a5]").unwrap();
    let mut attribute_metadata_1 = AttributeMetadata::new("a1");
    attribute_metadata_1.add_group("a");
    attribute_metadata_1.add_group("b");

    let mut attribute_metadata_2 = AttributeMetadata::new("a2");
    attribute_metadata_2.add_group("a");
    attribute_metadata_2.add_group("c");
    attribute_metadata_2.set_max_depth(Some(2));
    attribute_metadata_2.set_serialized_name(Some("a3".to_owned()));
    attribute_metadata_2.set_serialized_path(Some(serialized_path.clone()));
    attribute_metadata_2
        .set_normalization_context_for_groups(&strings(&[("foo", "bar")]), &groups(&["a"]));
    attribute_metadata_2
        .set_denormalization_context_for_groups(&strings(&[("baz", "qux")]), &groups(&["c"]));

    attribute_metadata_2.set_ignore(true);

    attribute_metadata_1.merge(&attribute_metadata_2);

    assert_eq!(attribute_metadata_1.get_groups(), groups(&["a", "b", "c"]));
    assert_eq!(attribute_metadata_1.get_max_depth(), Some(2));
    assert_eq!(attribute_metadata_1.get_serialized_name(), Some("a3"));
    assert_eq!(
        attribute_metadata_1.get_serialized_path(),
        Some(&serialized_path)
    );
    assert_eq!(
        *attribute_metadata_1.get_normalization_contexts(),
        contexts(&[("a", strings(&[("foo", "bar")]))])
    );
    assert_eq!(
        *attribute_metadata_1.get_denormalization_contexts(),
        contexts(&[("c", strings(&[("baz", "qux")]))])
    );
    assert!(attribute_metadata_1.is_ignored());
}

#[test]
fn testContextsNotMergedIfAlreadyDefined() {
    let mut attribute_metadata_1 = AttributeMetadata::new("a1");
    attribute_metadata_1.set_normalization_context_for_groups(
        &strings(&[("foo", "not overridden")]),
        &groups(&["a"]),
    );
    attribute_metadata_1.set_denormalization_context_for_groups(
        &strings(&[("baz", "not overridden")]),
        &groups(&["b"]),
    );

    let mut attribute_metadata_2 = AttributeMetadata::new("a2");
    attribute_metadata_2
        .set_normalization_context_for_groups(&strings(&[("foo", "override")]), &groups(&["a"]));
    attribute_metadata_2
        .set_denormalization_context_for_groups(&strings(&[("baz", "override")]), &groups(&["b"]));

    attribute_metadata_1.merge(&attribute_metadata_2);

    assert_eq!(
        *attribute_metadata_1.get_normalization_contexts(),
        contexts(&[("a", strings(&[("foo", "not overridden")]))])
    );
    assert_eq!(
        *attribute_metadata_1.get_denormalization_contexts(),
        contexts(&[("b", strings(&[("baz", "not overridden")]))])
    );
}

#[test]
fn testSerialize() {
    let mut attribute_metadata = AttributeMetadata::new("attribute");
    attribute_metadata.add_group("a");
    attribute_metadata.add_group("b");
    attribute_metadata.set_max_depth(Some(3));
    attribute_metadata.set_serialized_name(Some("serialized_name".to_owned()));
    let serialized_path = PropertyPath::new("[serialized][path]").unwrap();
    attribute_metadata.set_serialized_path(Some(serialized_path));

    let serialized = serialize_attribute_metadata(&attribute_metadata);
    assert_eq!(
        attribute_metadata,
        unserialize_attribute_metadata(serialized.as_bytes()).unwrap()
    );
}

/// The gadget's `__toString()` cannot run: `unserialize()` makes no object
/// of a class that is not a metadata class.
#[test]
fn testUnserializeRejectsAStringableName() {
    let payload = concat!(
        "O:54:\"Symfony\\Component\\Serializer\\Mapping\\AttributeMetadata\":2:{",
        "s:4:\"name\";O:78:\"Symfony\\Component\\Serializer\\Tests\\Mapping",
        "\\AttributeMetadataTestToStringGadget\":0:{}",
        "s:6:\"groups\";a:0:{}}",
    );

    expect_error(
        unserialize_attribute_metadata(payload.as_bytes()),
        "\\BadMethodCallException",
        None,
    );
}
