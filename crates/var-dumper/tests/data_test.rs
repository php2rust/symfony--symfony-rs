//! Port of Symfony\Component\VarDumper\Tests\Cloner\DataTest.php.
//!
//! Upstream: symfony/var-dumper Tests/Cloner/DataTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, Visibility};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};
use php2rs_rustfony_var_dumper::Data;
use php2rs_rustfony_var_dumper::caster::caster::Caster;
use php2rs_rustfony_var_dumper::caster::class_stub;

use crate::common::{Fixture, assert_string_matches_format, clone_var};

fn data(value: &Value) -> Data {
    Data::from_value(value).expect("a Data").clone()
}

#[test]
fn testBasicData() {
    let mut values = PhpArray::new();
    values.insert(1, Value::Int(123));
    values.insert(2, Value::Float(4.5));
    values.insert(3, Value::from("abc"));
    values.insert(4, Value::Null);
    values.insert(5, Value::Bool(false));
    let d = clone_var(&Value::Array(values.clone()));
    let mut cloned_values = PhpArray::new();

    assert_eq!(d.count().unwrap(), 5);
    assert!(!d.isset(&Key::Int(0)));
    assert!(
        !PhpObject::offset_exists(&d, &Value::Int(0))
            .unwrap()
            .unwrap()
    );

    for (k, v) in d.get_iterator().unwrap() {
        let key = Key::from_value(&k).unwrap();
        let expected = values.get(&key).unwrap();
        assert!(d.isset(&key));
        assert!(PhpObject::offset_exists(&d, &k).unwrap().unwrap());
        let seek = d.seek(&key).unwrap();
        let gettype = match expected {
            Value::Int(_) => "integer",
            Value::Float(_) => "double",
            Value::String(_) => "string",
            Value::Null => "NULL",
            _ => "boolean",
        };
        assert_eq!(seek.get_type().as_deref(), Some(gettype));
        assert!(seek.get_value(false).identical(expected));
        assert!(d.get(&key).identical(expected));
        assert!(
            PhpObject::offset_get(&d, &k)
                .unwrap()
                .unwrap()
                .identical(expected)
        );
        assert_eq!(
            seek.to_php_string(),
            php_value::ops::to_string(expected).unwrap()
        );

        cloned_values.insert(key, data(&v).get_value(false));
    }

    assert!(Value::Array(cloned_values).identical(&Value::Array(values)));
}

fn exception(message: &str) -> Value {
    let mut p = PropertyInfo::new("message");
    p.visibility = Visibility::Protected;
    "Exception".clone_into(&mut p.class);
    let mut info = ClassInfo::new("Exception");
    info.internal = true;
    let info = Arc::new(info.implements("Throwable").property(p));
    Fixture::object(&info, &[("message", Value::from(message))])
}

#[test]
fn testObject() {
    let d = clone_var(&exception("foo"));

    assert_eq!(d.get_type().as_deref(), Some("Exception"));

    assert!(d.get(&Key::from("message")).identical(&Value::from("foo")));
    let protected = Key::from_bytes(format!("{}message", Caster::PREFIX_PROTECTED).as_bytes());
    assert!(d.get(&protected).identical(&Value::from("foo")));

    assert!(
        PhpObject::offset_get(&d, &Value::from("message"))
            .unwrap()
            .unwrap()
            .identical(&Value::from("foo"))
    );
    assert!(
        PhpObject::offset_get(&d, &protected.to_value())
            .unwrap()
            .unwrap()
            .identical(&Value::from("foo"))
    );

    assert_string_matches_format(b"Exception (count=%d)", d.to_php_string().as_bytes());
}

#[test]
fn testArray() {
    let values = Value::Array(PhpArray::list([
        Value::Array(PhpArray::new()),
        Value::Array(PhpArray::list([Value::Int(123)])),
    ]));
    let d = clone_var(&values);

    assert!(d.get_value(true).identical(&values));

    let Value::Array(children) = d.get_value(false) else {
        panic!("getValue() is an array");
    };

    let child0 = data(children.get(&Key::Int(0)).unwrap());
    let child1 = data(children.get(&Key::Int(1)).unwrap());

    assert_eq!(&child0, &data(&d.get(&Key::Int(0))));
    assert_eq!(&child1, &data(&d.get(&Key::Int(1))));

    assert!(
        child0
            .get_value(true)
            .identical(&Value::Array(PhpArray::new()))
    );
    assert!(
        child1
            .get_value(true)
            .identical(&Value::Array(PhpArray::list([Value::Int(123)])))
    );
}

#[test]
fn testStub() {
    let d = clone_var(&Value::Array(PhpArray::list([
        class_stub::new("stdClass").to_value()
    ])));
    let d = data(&d.get(&Key::Int(0)));

    assert_eq!(d.get_type().as_deref(), Some("string"));
    assert!(d.get_value(false).identical(&Value::from("stdClass")));
    assert_eq!(d.to_php_string().as_bytes(), b"stdClass");
}
