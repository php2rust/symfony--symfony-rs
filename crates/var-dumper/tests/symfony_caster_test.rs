//! Port of Symfony\Component\VarDumper\Tests\Caster\SymfonyCasterTest.php
//! (the uid tests).
//!
//! Upstream: symfony/var-dumper Tests/Caster/SymfonyCasterTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{Ulid, Uuid, UuidClass};

fn assert_dump_equals(expected: &str, data: &Value) {
    VarDumperTestTrait::new().assert_dump_equals(&Value::from(expected), data, 0, "");
}

/// `new UuidV4($uuid)` (or another class).
fn uuid(class: UuidClass, uuid: &str) -> Value {
    UidValue::value(Uid::Uuid(Uuid::new_of(class, Some(uuid)).unwrap()))
}

#[test]
fn testCastUuid() {
    assert_dump_equals(
        r#"Symfony\Component\Uid\UuidV4 {
  #uid: "83a9db35-3c8c-4040-b3c1-02eccc00b419"
  toBase58: "HFzAAuYvev42cCjwqpnKqz"
  toBase32: "43N7DKAF4C810B7G82XK601D0S"
}"#,
        &uuid(UuidClass::V4, "83a9db35-3c8c-4040-b3c1-02eccc00b419"),
    );

    assert_dump_equals(
        r#"Symfony\Component\Uid\UuidV6 {
  #uid: "1ebc50e9-8a23-6704-ad6f-59afd5cda7e5"
  toBase58: "4o8c5m6v4L8h5teww36JDa"
  toBase32: "0YQH8EK2H3CW2ATVTSNZAWV9Z5"
  time: "2021-06-04 08:26:44.591386 UTC"
}"#,
        &uuid(UuidClass::V6, "1ebc50e9-8a23-6704-ad6f-59afd5cda7e5"),
    );
}

#[test]
fn testCastUlid() {
    let ulid = UidValue::value(Uid::Ulid(
        Ulid::new(Some(b"01F7B252SZQGTSQGYSGACASAW6")).unwrap(),
    ));

    assert_dump_equals(
        r#"Symfony\Component\Uid\Ulid {
  #uid: "01F7B252SZQGTSQGYSGACASAW6"
  toBase58: "1Ba6pJPFWDwghSKFVvfQ1B"
  toRfc4122: "0179d622-8b3f-bc35-9bc3-d98298acab86"
  time: "2021-06-04 08:27:38.687 UTC"
}"#,
        &ulid,
    );
}
