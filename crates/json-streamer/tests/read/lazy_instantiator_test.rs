//! Port of symfony/json-streamer Tests/Read/LazyInstantiatorTest.php.
//!
//! A closure that sets a property with `ReflectionProperty::setValue()`
//! writes the object's property store, as reflection does (visibility and
//! `readonly` scope do not apply).
//!
//! Upstream: symfony/json-streamer Tests/Read/LazyInstantiatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, PropertyInfo, Visibility,
};
use php2rs_compatibility_tools::value::{Object, Thrown, Value};
use php2rs_rustfony_json_streamer::read::LazyInstantiator;
use symfony_php_classes::{Body, UserClass, UserObject};

use crate::declared::{declare, get, model};

const RUNTIME: &str = "Symfony\\Component\\JsonStreamer\\Exception\\RuntimeException";

/// `(new \ReflectionProperty($object, $name))->setValue($object, $value)`.
fn reflection_set(object: &Object, name: &str, value: Value) {
    object
        .downcast_ref::<UserObject>()
        .expect("an object of a declared class")
        .raw_store()
        .set(name, value);
}

#[test]
fn testCreateLazyGhostUsingPhp() {
    declare();
    let ghost = LazyInstantiator::instantiate(&model("ClassicDummy"), |object| {
        php2rs_compatibility_tools::value::reflection::engine::write_property(
            object,
            "id",
            Value::Int(123),
        )
    })
    .unwrap();
    assert_eq!(Value::Int(123), get(&ghost, "id"));
}

#[test]
fn testInstantiateInternalClassEagerly() {
    declare();
    let object = LazyInstantiator::instantiate("DateTimeImmutable", |_| Ok(())).unwrap();
    assert_eq!("DateTimeImmutable", object.class());
}

/// `new class { private int $value = 0; public function getValue(): int
/// { return $this->value; } }`, declared at line 40.
fn class_with_private_property() -> String {
    declare();
    let name = "class@anonymous\0/work/upstream/symfony/json-streamer/Tests/Read/LazyInstantiatorTest.php:40$0";
    let mut info = ClassInfo::new(name);
    let mut property = PropertyInfo::new("value")
        .visibility(Visibility::Private)
        .typed("int")
        .default_value(Value::Int(0));
    name.clone_into(&mut property.class);
    info.properties.push(property);
    let mut method = MethodInfo::new("getValue").returns("int");
    name.clone_into(&mut method.class);
    info.methods.push(method);
    symfony_php_classes::declare(
        UserClass::new(info).body("getvalue", Body::rust(|this, _| this.get("value"))),
    );
    name.to_owned()
}

#[test]
fn testInstantiateClassWithPrivateProperties() {
    let class = class_with_private_property();
    let ghost = LazyInstantiator::instantiate(&class, |object| {
        reflection_set(object, "value", Value::Int(42));
        Ok(())
    })
    .unwrap();
    assert_eq!(
        Value::Int(42),
        php2rs_compatibility_tools::value::reflection::engine::call(&ghost, "getValue", &[])
            .unwrap()
    );
}

#[test]
fn testInstantiateClassWithReadonlyProperties() {
    declare();
    let ghost = LazyInstantiator::instantiate(
        "Symfony\\Component\\JsonStreamer\\Tests\\Read\\ReadonlyDummy",
        |object| {
            reflection_set(object, "id", Value::Int(7));
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(Value::Int(7), get(&ghost, "id"));
}

#[test]
fn testReusesCachedReflectionAcrossCalls() {
    declare();
    let class = model("ClassicDummy");
    let first = LazyInstantiator::instantiate(&class, |object| {
        php2rs_compatibility_tools::value::reflection::engine::write_property(
            object,
            "id",
            Value::Int(1),
        )
    })
    .unwrap();
    let second = LazyInstantiator::instantiate(&class, |object| {
        php2rs_compatibility_tools::value::reflection::engine::write_property(
            object,
            "id",
            Value::Int(2),
        )
    })
    .unwrap();
    assert_eq!(Value::Int(1), get(&first, "id"));
    assert_eq!(Value::Int(2), get(&second, "id"));
    assert!(!Arc::ptr_eq(&first, &second));
}

#[test]
fn testInitializerErrorPropagates() {
    declare();
    let ghost = LazyInstantiator::instantiate(&model("ClassicDummy"), |_| {
        Err(Thrown::new("DomainException", "initializer failed", 0))
    })
    .unwrap();
    let error = php2rs_compatibility_tools::value::reflection::engine::read_property(&ghost, "id")
        .unwrap_err();
    assert_eq!("DomainException", error.class);
    assert_eq!("initializer failed", error.message.to_string_lossy());
}

#[test]
fn testThrowsRuntimeExceptionWhenReflectionFails() {
    let error =
        LazyInstantiator::instantiate("Symfony\\NotAClass\\Missing", |_| Ok(())).unwrap_err();
    assert!(error.is_a(RUNTIME), "{error}");
}
