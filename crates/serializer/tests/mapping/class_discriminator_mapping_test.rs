//! Upstream: symfony/serializer Tests/Mapping/ClassDiscriminatorMappingTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Object, Value, php_array};
use php2rs_rustfony_serializer::mapping::ClassDiscriminatorMapping;
use php2rs_rustfony_serializer::{ClassOrObject, php};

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

/// `Tests\Mapping\$name::class`, a class the test file declares.
fn local(name: &str) -> String {
    declared::declare();
    declared::class(&format!("Mapping\\{name}"))
}

/// `new ClassDiscriminatorMapping('type', $types)`.
fn mapping(types: &[(&str, &str)]) -> ClassDiscriminatorMapping {
    let types = types
        .iter()
        .map(|(ty, class)| ((*ty).to_owned(), local(class)))
        .collect();
    ClassDiscriminatorMapping::new("type", types, None)
}

/// `$object = new $class(); $object->type = $type;`.
fn document(class: &str, ty: impl Into<Value>) -> Object {
    let object = declared::new(&local(class), &[]);
    let store = object.property_store().unwrap();
    store.set("type", ty.into());
    object
}

/// `$class::$case`.
fn enum_case(class: &str, case: &str) -> Value {
    php::enum_cases(&local(class))
        .unwrap()
        .into_iter()
        .find(|c| {
            php2rs_compatibility_tools::value::reflection::engine::read_property(c, "name").ok()
                == Some(case.into())
        })
        .map(Value::Object)
        .unwrap()
}

#[track_caller]
fn assert_mapped_type(expected: &str, mapping: &ClassDiscriminatorMapping, object: &Object) {
    assert_eq!(
        Some(expected),
        mapping.get_mapped_object_type(ClassOrObject::Object(object))
    );
}

#[test]
fn testMappedObjectTypeReadsDiscriminatorPropertyWhenSeveralTypesShareTheSameClass() {
    let class = "DiscriminatorAmbiguousDocument";
    let mapping = mapping(&[("rf_actual", class), ("rf_previous", class)]);

    let actual = document(class, "rf_actual");
    let previous = document(class, "rf_previous");

    assert_mapped_type("rf_actual", &mapping, &actual);
    assert_mapped_type("rf_previous", &mapping, &previous);
}

#[test]
fn testMappedObjectTypeUnwrapsBackedEnumDiscriminatorProperty() {
    let class = "DiscriminatorEnumDocument";
    let mapping = mapping(&[("rf_actual", class), ("rf_previous", class)]);

    let previous = document(
        class,
        enum_case("DiscriminatorEnumDocumentType", "RF_PREVIOUS"),
    );

    assert_mapped_type("rf_previous", &mapping, &previous);
}

#[test]
fn testMappedObjectTypeFallsBackToFirstMatchWhenPropertyValueIsInvalid() {
    let class = "DiscriminatorAmbiguousDocument";
    let mapping = mapping(&[("rf_actual", class), ("rf_previous", class)]);

    assert_mapped_type("rf_actual", &mapping, &document(class, "unknown"));
}

#[test]
fn testMappedObjectTypeIgnoresDiscriminatorPropertyWhenObjectClassIsNotAmbiguous() {
    let mapping = mapping(&[
        ("base", "DiscriminatorBaseDocument"),
        ("child", "DiscriminatorChildDocument"),
    ]);

    assert_mapped_type(
        "child",
        &mapping,
        &document("DiscriminatorChildDocument", "base"),
    );
}

#[test]
fn testMappedObjectTypeKeepsTheMostSpecificTypeWhenTheParentClassIsMappedTwice() {
    let mapping = mapping(&[
        ("base_a", "DiscriminatorBaseDocument"),
        ("base_b", "DiscriminatorBaseDocument"),
        ("child", "DiscriminatorChildDocument"),
    ]);

    assert_mapped_type(
        "child",
        &mapping,
        &document("DiscriminatorChildDocument", "base_a"),
    );
    assert_mapped_type(
        "base_b",
        &mapping,
        &document("DiscriminatorBaseDocument", "base_b"),
    );
}

#[test]
fn testMappedObjectTypeSupportsIntBackedEnums() {
    let class = "DiscriminatorIntEnumDocument";
    let mapping = mapping(&[("1", class), ("2", class)]);

    let document = document(class, enum_case("DiscriminatorIntDocumentType", "SECOND"));

    assert_mapped_type("2", &mapping, &document);
}

#[test]
fn testMappedObjectTypeReadsAPrivateDiscriminatorPropertyOfAParentClass() {
    let class = "DiscriminatorPrivateChildDocument";
    let mapping = mapping(&[("rf_actual", class), ("rf_previous", class)]);

    for ty in ["rf_actual", "rf_previous"] {
        let document = declared::new(&local(class), &[Value::from(ty)]);
        assert_mapped_type(ty, &mapping, &document);
    }
}

#[test]
fn testMappedObjectTypeReadsADynamicDiscriminatorProperty() {
    let types = ["rf_actual", "rf_previous"];
    let mapping = ClassDiscriminatorMapping::new(
        "type",
        types
            .iter()
            .map(|ty| ((*ty).to_owned(), "stdClass".to_owned()))
            .collect(),
        None,
    );

    let object = StdClass::object(php_array!["type" => "rf_previous"]);

    assert_mapped_type("rf_previous", &mapping, object.as_object().unwrap());
}
