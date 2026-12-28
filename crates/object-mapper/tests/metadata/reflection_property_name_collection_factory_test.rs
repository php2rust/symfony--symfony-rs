//! Upstream: symfony/object-mapper Tests/Metadata/ReflectionPropertyNameCollectionFactoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, PropertyInfo, PropertyKind, Visibility,
};
use php2rs_compatibility_tools::value::{Object, Value};
use php2rs_rustfony_object_mapper::exception::Result;
use php2rs_rustfony_object_mapper::metadata::{
    PropertyNameCollectionFactoryInterface, ReflectionPropertyNameCollectionFactory,
};
use php2rs_rustfony_object_mapper::php::UserClass;

use crate::declared::{anonymous_in, define, new, property_info, std_object};
use crate::object_mapper_test::{fx, s};

fn child_entity(id: i64, name: &str) -> Object {
    fx(
        "PrivateParentProperty\\ChildEntity",
        &[Value::Int(id), s(name)],
    )
}

#[test]
fn testCollectsOwnPropertiesThenPrivatePropertiesOfParentClasses() -> Result<()> {
    let names = ReflectionPropertyNameCollectionFactory::new().create(&child_entity(1, "foo"))?;

    assert_eq!(["name", "id"], **names);
    assert_eq!(2, names.len());
    Ok(())
}

#[test]
fn testExcludesStaticProperties() -> Result<()> {
    let class = anonymous_in(
        "Metadata/ReflectionPropertyNameCollectionFactoryTest",
        line!(),
    );
    let mut info = ClassInfo::new(&class);
    info.properties = vec![
        PropertyInfo {
            kind: PropertyKind::Static,
            ..property_info(
                &class,
                "counter",
                Visibility::Public,
                Some("int"),
                Some(Value::Int(0)),
            )
        },
        property_info(
            &class,
            "name",
            Visibility::Public,
            Some("string"),
            Some(s("foo")),
        ),
    ];
    define(UserClass::new(info));

    let names = ReflectionPropertyNameCollectionFactory::new().create(&new(&class, &[]))?;

    assert_eq!(["name"], **names);
    Ok(())
}

#[test]
fn testStdClassHasNoDeclaredProperties() -> Result<()> {
    let object = std_object(&[("dynamic", s("foo"))]);

    let names = ReflectionPropertyNameCollectionFactory::new().create(&object)?;

    assert_eq!(0, names.len());
    Ok(())
}

#[test]
fn testCollectionIsCachedPerClass() -> Result<()> {
    let factory = ReflectionPropertyNameCollectionFactory::new();

    let first = factory.create(&child_entity(1, "foo"))?;
    let second = factory.create(&child_entity(2, "bar"))?;

    assert!(Arc::ptr_eq(&first, &second));
    Ok(())
}
