//! Upstream: symfony/serializer Tests/Mapping/ClassDiscriminatorMappingTest.php

use symfony_serializer::ClassOrObject;
use symfony_serializer::mapping::ClassDiscriminatorMapping;

use crate::declared;

fn child(name: &str) -> String {
    declared::declare();
    declared::fixture(&format!("Attributes\\AbstractDummy{name}Child"))
}

#[test]
fn testGetClass() {
    let mapping =
        ClassDiscriminatorMapping::new("type", vec![("first".to_owned(), child("First"))], None);

    assert_eq!(
        Some(child("First").as_str()),
        mapping.get_class_for_type("first")
    );
    assert_eq!(None, mapping.get_class_for_type("second"));
}

#[test]
fn testMappedObjectType() {
    let mapping = ClassDiscriminatorMapping::new(
        "type",
        vec![
            ("first".to_owned(), child("First")),
            ("third".to_owned(), child("Third")),
        ],
        None,
    );

    let first = child("First");
    assert_eq!(
        Some("first"),
        mapping.get_mapped_object_type(ClassOrObject::Class(&first))
    );
    let first_object = declared::new(&first, &[]);
    assert_eq!(
        Some("first"),
        mapping.get_mapped_object_type(ClassOrObject::Object(&first_object))
    );
    let second_object = declared::new(&child("Second"), &[]);
    assert_eq!(
        None,
        mapping.get_mapped_object_type(ClassOrObject::Object(&second_object))
    );
    let third_object = declared::new(&child("Third"), &[]);
    assert_eq!(
        Some("third"),
        mapping.get_mapped_object_type(ClassOrObject::Object(&third_object))
    );
}
