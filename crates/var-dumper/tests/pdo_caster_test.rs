//! Port of Symfony\Component\VarDumper\Tests\Caster\PdoCasterTest.php
//! (feature `sqlite`: `pdo_sqlite`).
//!
//! Upstream: symfony/var-dumper Tests/Caster/PdoCasterTest.php

#![cfg(feature = "sqlite")]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_var_dumper::caster::pdo_caster::cast_pdo;
use php2rs_rustfony_var_dumper::ext::pdo::{ERRMODE_EXCEPTION, PdoObject, attr};
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;
use php2rs_rustfony_var_dumper::{Kind, Stub, StubObject};

/// The kind and properties of a `ConstStub` or `EnumStub` value.
fn stub_of(value: &Value) -> (Kind, Stub) {
    let stub = StubObject::from_value(value).unwrap();
    (stub.kind().clone(), stub.get())
}

#[test]
fn testCastPdo() {
    let pdo = Arc::new(PdoObject::new("sqlite::memory:").unwrap());
    let pdo_value = Value::Object(pdo.clone());
    let mut statement_class = PhpArray::new();
    statement_class.insert(0, Value::from("PDOStatement"));
    let mut args = PhpArray::new();
    args.insert(0, pdo_value.clone());
    statement_class.insert(1, Value::Array(args));
    pdo.set_attribute(attr::STATEMENT_CLASS, Value::Array(statement_class))
        .unwrap();
    pdo.set_attribute(attr::ERRMODE, Value::Int(ERRMODE_EXCEPTION))
        .unwrap();

    let mut cast = cast_pdo(&pdo_value, PhpArray::new(), &mut Stub::default(), false, 0).unwrap();

    let key = Key::from("\0~\0attributes");
    let (kind, attributes) = stub_of(cast.get(&key).unwrap());
    assert!(matches!(kind, Kind::EnumStub(_)));
    let Value::Array(attr) = attributes.value else {
        panic!("EnumStub value is not an array");
    };
    let (kind, case_stub) = stub_of(attr.get(&Key::from("CASE")).unwrap());
    assert!(matches!(kind, Kind::ConstStub));
    assert!(case_stub.class.identical(&Value::from("NATURAL")));
    let (_, fetch_mode) = stub_of(attr.get(&Key::from("DEFAULT_FETCH_MODE")).unwrap());
    assert!(fetch_mode.class.identical(&Value::from("BOTH")));
    cast.insert(key, Value::Array(attr));

    let x_dump = "array:2 [
  \"\\x00~\\x00inTransaction\" => false
  \"\\x00~\\x00attributes\" => array:10 [
    \"CASE\" => NATURAL
    \"ERRMODE\" => EXCEPTION
    \"PERSISTENT\" => false
    \"DRIVER_NAME\" => \"sqlite\"
    \"ORACLE_NULLS\" => NATURAL
    \"CLIENT_VERSION\" => \"%s\"
    \"SERVER_VERSION\" => \"%s\"
    \"STATEMENT_CLASS\" => array:%d [
      0 => \"PDOStatement\"%A
    ]
    \"STRINGIFY_FETCHES\" => false
    \"DEFAULT_FETCH_MODE\" => BOTH
  ]
]";
    VarDumperTestTrait::new().assert_dump_matches_format(
        &Value::from(x_dump),
        &Value::Array(cast),
        0,
        "",
    );
}
