//! DiscriminatorMapTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Attribute/DiscriminatorMapTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_serializer::attribute::DiscriminatorMap;
use php2rs_rustfony_serializer::exception::Class;

fn mapping(pairs: &[(&str, &str)]) -> PhpArray {
    let mut mapping = PhpArray::new();
    for (key, class) in pairs {
        mapping.insert(*key, Value::from(*class));
    }
    mapping
}

#[test]
fn testGetTypePropertyAndMapping() {
    let attribute = DiscriminatorMap::new(
        "type",
        &mapping(&[("foo", "FooClass"), ("bar", "BarClass")]),
        None,
    )
    .unwrap();
    assert_eq!(attribute.type_property, "type");
    assert_eq!(
        attribute.mapping,
        [
            ("foo".to_owned(), "FooClass".to_owned()),
            ("bar".to_owned(), "BarClass".to_owned())
        ]
    );
}

#[test]
fn testExceptionWithEmptyTypeProperty() {
    let error = DiscriminatorMap::new("", &mapping(&[("foo", "FooClass")]), None).unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
}

#[test]
fn testEmptyMappingCanBeExtendedByMappedClasses() {
    let attribute = DiscriminatorMap::new("type", &PhpArray::new(), None).unwrap();

    assert_eq!(0, attribute.mapping.len());
}

#[test]
fn testDefaultTypeCanReferenceAContributedType() {
    let attribute =
        DiscriminatorMap::new("type", &mapping(&[("foo", "FooClass")]), Some("bar")).unwrap();

    assert_eq!(Some("bar"), attribute.default_type.as_deref());
}
