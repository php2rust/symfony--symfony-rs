//! Port of Symfony\Component\VarDumper\Tests\Caster\StubCasterTest.php.
//!
//! The `ArgsStub` tests wait for `ArgsStub`; the `LinkStub` and
//! `ClassStub` tests dump with the `HtmlDumper`.
//!
//! Upstream: symfony/var-dumper Tests/Caster/StubCasterTest.php

use php_value::reflection::{PropertyInfo, PropertyKind, Visibility};
use php_value::{PhpArray, Value};
use symfony_var_dumper::caster::{scalar_stub, virtual_stub};
use symfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;

fn dump_matches_format(expected: &str, args: Vec<Value>) {
    VarDumperTestTrait::new().assert_dump_matches_format(
        &Value::from(expected),
        &Value::Array(PhpArray::list(args)),
        0,
        "",
    );
}

#[test]
fn testEmptyStub() {
    let args = vec![scalar_stub::new(Value::from("🐛")).to_value()];

    dump_matches_format(concat!("array:1 [\n", "  0 => 🐛\n", "]"), args);
}

/// `VirtualProperty::$fullName`: `public string $fullName { get; }`.
#[test]
fn testVirtualPropertyStub() {
    let property = PropertyInfo::new("fullName")
        .typed("string")
        .kind(PropertyKind::Virtual);
    let args = vec![virtual_stub::new(&property).to_value()];

    dump_matches_format(concat!("array:1 [\n", "  0 => ~ string\n", "]"), args);
}

/// `VirtualProperty::$noType`: `private $noType { get; }`.
#[test]
fn testVirtualPropertyWithoutTypeStub() {
    let property = PropertyInfo::new("noType")
        .visibility(Visibility::Private)
        .kind(PropertyKind::Virtual);
    let args = vec![virtual_stub::new(&property).to_value()];

    dump_matches_format(concat!("array:1 [\n", "  0 => ~\n", "]"), args);
}
