//! Port of Symfony\Component\VarDumper\Tests\Caster\StubCasterTest.php.
//!
//! The test methods the `ArgsStub` tests reflect on are registered with
//! `reflection::register_function()`, as PHP declares them. The
//! `LinkStub` and `ClassStub` tests dump with the `HtmlDumper`.
//!
//! Upstream: symfony/var-dumper Tests/Caster/StubCasterTest.php

use php_value::reflection::{MethodInfo, ParameterInfo, PropertyInfo, PropertyKind, Visibility};
use php_value::{PhpArray, Value};
use symfony_var_dumper::caster::{args_stub, scalar_stub, virtual_stub};
use symfony_var_dumper::reflection::{self, FunctionInfo};
use symfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;

fn dump_matches_format(expected: &str, args: Vec<Value>) {
    VarDumperTestTrait::new().assert_dump_matches_format(
        &Value::from(expected),
        &Value::Array(PhpArray::list(args)),
        0,
        "",
    );
}

const STUB_CASTER_TEST: &str = "Symfony\\Component\\VarDumper\\Tests\\Caster\\StubCasterTest";

/// Declares the test method `name` of `StubCasterTest` with `parameters`.
fn declare_test_method(name: &str, parameters: Vec<ParameterInfo>) {
    let method = parameters
        .into_iter()
        .fold(MethodInfo::new(name), MethodInfo::parameter);
    reflection::register_function(Some(STUB_CASTER_TEST), name, FunctionInfo::new(method));
}

/// `testArgsStubWithDefaults($foo = 234, $bar = 456)`.
#[test]
fn testArgsStubWithDefaults() {
    declare_test_method(
        "testArgsStubWithDefaults",
        vec![
            ParameterInfo::new("foo").optional(Value::Int(234)),
            ParameterInfo::new("bar").optional(Value::Int(456)),
        ],
    );
    let args = vec![
        args_stub::new(
            &PhpArray::list([Value::Int(123)]),
            "testArgsStubWithDefaults",
            Some(STUB_CASTER_TEST),
        )
        .to_value(),
    ];

    dump_matches_format(
        concat!("array:1 [\n", "  0 => {\n", "    $foo: 123\n", "  }\n", "]"),
        args,
    );
}

/// `testArgsStubWithExtraArgs($foo = 234)`.
#[test]
fn testArgsStubWithExtraArgs() {
    declare_test_method(
        "testArgsStubWithExtraArgs",
        vec![ParameterInfo::new("foo").optional(Value::Int(234))],
    );
    let args = vec![
        args_stub::new(
            &PhpArray::list([Value::Int(123), Value::Int(456)]),
            "testArgsStubWithExtraArgs",
            Some(STUB_CASTER_TEST),
        )
        .to_value(),
    ];

    dump_matches_format(
        concat!(
            "array:1 [\n",
            "  0 => {\n",
            "    $foo: 123\n",
            "    ...: {\n",
            "      456\n",
            "    }\n",
            "  }\n",
            "]"
        ),
        args,
    );
}

#[test]
fn testArgsStubNoParamWithExtraArgs() {
    declare_test_method("testArgsStubNoParamWithExtraArgs", Vec::new());
    let args = vec![
        args_stub::new(
            &PhpArray::list([Value::Int(123)]),
            "testArgsStubNoParamWithExtraArgs",
            Some(STUB_CASTER_TEST),
        )
        .to_value(),
    ];

    dump_matches_format(
        concat!("array:1 [\n", "  0 => {\n", "    123\n", "  }\n", "]"),
        args,
    );
}

#[test]
fn testArgsStubWithClosure() {
    let args =
        vec![args_stub::new(&PhpArray::list([Value::Int(123)]), "{closure}", None).to_value()];

    dump_matches_format(
        concat!("array:1 [\n", "  0 => {\n", "    123\n", "  }\n", "]"),
        args,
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
