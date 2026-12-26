//! Port of Symfony\Component\VarDumper\Tests\Cloner\StubTest.php.
//!
//! `MyStub` (a `Stub` subclass with an uninitialized typed `$myProp`) is a
//! test object here: Rust has no subclasses, so it holds a `Stub` and
//! serializes through the same `serialize_properties()`.
//!
//! Upstream: symfony/var-dumper Tests/Cloner/StubTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, serialize, unserialize};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Value};
use php2rs_rustfony_var_dumper::cloner::stub::{
    Kind, PropertyDefault, Stub, StubObject, allow_unserialize, serialize_properties,
};

const MY_STUB: &str = "Symfony\\Component\\VarDumper\\Tests\\Cloner\\MyStub";

/// `final class MyStub extends Stub { public mixed $myProp; }`.
#[derive(Debug, Default)]
struct MyStub {
    stub: Mutex<Stub>,
    /// `None` while uninitialized.
    my_prop: Mutex<Option<Value>>,
}

impl MyStub {
    fn my_prop(&self) -> Option<Value> {
        self.my_prop
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl PhpObject for MyStub {
    fn class(&self) -> &'static str {
        MY_STUB
    }

    fn properties(&self) -> PhpArray {
        let mut a = self.stub.lock().unwrap().to_array();
        if let Some(v) = self.my_prop() {
            a.insert("myProp", v);
        }
        a
    }

    fn magic_serialize(&self) -> Option<PhpArray> {
        let mut properties = self.stub.lock().unwrap().declared_properties();
        properties.push(("myProp", self.my_prop(), PropertyDefault::None));
        Some(serialize_properties(&properties))
    }
}

/// `unserialize(serialize($stub))`.
fn round_trip(stub: &Value) -> Value {
    let mut classes = Classes::new();
    allow_unserialize(&mut classes);
    classes.allow_with(
        MY_STUB,
        Arc::new(|properties: PhpArray| {
            let object: Object = Arc::new(MyStub {
                stub: Mutex::new(Stub::from_serialized(&properties)),
                my_prop: Mutex::new(properties.get(&Key::from("myProp")).cloned()),
            });
            object
        }),
    );
    unserialize(serialize(stub).as_bytes(), &classes, &Registry::default()).unwrap()
}

#[test]
fn testUnserializeNullValue() {
    let mut s = Stub::new();
    s.value = Value::Null;
    let stub = Value::Object(StubObject::new(Kind::Stub, s));

    let stub = round_trip(&stub);

    let stub = stub.as_object().unwrap();
    assert_eq!(stub.class(), Kind::Stub.class());
    let stub = stub.downcast_ref::<StubObject>().unwrap();
    assert_eq!(stub.get().value, Value::Null);
}

#[test]
fn testUnserializeNullInTypedProperty() {
    let stub = MyStub::default();
    *stub.my_prop.lock().unwrap() = Some(Value::Null);
    let stub = Value::Object(Arc::new(stub));

    let stub = round_trip(&stub);

    let stub = stub.as_object().unwrap().downcast_ref::<MyStub>().unwrap();
    assert_eq!(stub.my_prop(), Some(Value::Null));
}

#[test]
fn testUnserializeValuesLooselyEqualToTheirDefault() {
    let mut s = Stub::new();
    s.class = Value::Null;
    s.value = Value::Bool(false);
    let stub = Value::Object(StubObject::new(Kind::Stub, s));

    let stub = round_trip(&stub);

    let stub = stub.as_object().unwrap();
    let stub = stub.downcast_ref::<StubObject>().unwrap().get();
    assert_eq!(stub.class, Value::Null);
    assert_eq!(stub.value, Value::Bool(false));
}

#[test]
fn testUninitializedStubPropertiesAreLeftUninitialized() {
    let stub = Value::Object(Arc::new(MyStub::default()));

    let stub = round_trip(&stub);

    let stub = stub.as_object().unwrap().downcast_ref::<MyStub>().unwrap();
    assert_eq!(stub.my_prop(), None);
}

/// What PHP 8.4.27 writes for these stubs (probed with upstream's
/// `Stub`): only the properties that differ from their defaults.
#[test]
fn serialized_form() {
    let mut s = Stub::new();
    s.value = Value::Null;
    assert_eq!(
        serialize(&Value::Object(StubObject::new(Kind::Stub, s))).as_bytes(),
        br#"O:39:"Symfony\Component\VarDumper\Cloner\Stub":0:{}"#
    );
    let mut s = Stub::new();
    s.value = Value::from("x");
    s.cut = 3;
    s.attr.insert("a", Value::Int(1));
    assert_eq!(
        serialize(&Value::Object(StubObject::new(Kind::Stub, s))).as_bytes(),
        br#"O:39:"Symfony\Component\VarDumper\Cloner\Stub":3:{s:5:"value";s:1:"x";s:3:"cut";i:3;s:4:"attr";a:1:{s:1:"a";i:1;}}"#
    );
}
