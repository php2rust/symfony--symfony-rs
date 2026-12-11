//! DiscriminatorMapTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Attribute/DiscriminatorMapTest.php

use php_value::{PhpArray, Value};
use symfony_serializer::attribute::DiscriminatorMap;
use symfony_serializer::exception::Class;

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
fn testExceptionWithEmptyMappingProperty() {
    let error = DiscriminatorMap::new("type", &PhpArray::new(), None).unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
}

#[test]
fn testExceptionWithMissingDefaultTypeInMapping() {
    let error =
        DiscriminatorMap::new("type", &mapping(&[("foo", "FooClass")]), Some("bar")).unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
    assert_eq!(
        error.message,
        "Default type \"bar\" given to \"Symfony\\Component\\Serializer\\Attribute\\DiscriminatorMap\" must be present in \"mapping\" types."
    );
}
