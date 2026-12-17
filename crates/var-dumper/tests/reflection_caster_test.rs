//! Port of Symfony\Component\VarDumper\Tests\Caster\ReflectionCasterTest.php
//! (the closure tests).
//!
//! A PHP closure is a [`ClosureObject`]: its parameters, return type,
//! declaring place and called class, as the test file declares them.
//!
//! Upstream: symfony/var-dumper Tests/Caster/ReflectionCasterTest.php

use php_value::Value;
use php_value::reflection::{MethodInfo, ParameterInfo};
use php_value::value::new_object;
use symfony_var_dumper::caster::caster::Caster;
use symfony_var_dumper::reflection::{ClosureObject, FunctionInfo};
use symfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;

const TEST_CLASS: &str = "Symfony\\Component\\VarDumper\\Tests\\Caster\\ReflectionCasterTest";
const TEST_FILE: &[u8] = b"/upstream/Tests/Caster/ReflectionCasterTest.php";

/// `static function (...) {...}` declared in the test class at `line`.
fn closure(info: MethodInfo, line: i64) -> Value {
    let function = FunctionInfo::new(info).declared_at(TEST_FILE, line);
    Value::Object(new_object(ClosureObject::new(
        function,
        line,
        Some(TEST_CLASS.to_owned()),
    )))
}

fn assert_dump_matches_format(expected: &str, data: &Value) {
    VarDumperTestTrait::new().assert_dump_matches_format(&Value::from(expected), data, 0, "");
}

#[test]
fn testClosureCasterExcludingVerbosity() {
    let var = closure(
        MethodInfo::new("{closure}")
            .by_reference()
            .parameter(ParameterInfo::new("a").optional(Value::Int(5))),
        133,
    );

    VarDumperTestTrait::new().assert_dump_equals(
        &Value::from("Closure&($a = 5) { …4}"),
        &var,
        Caster::EXCLUDE_VERBOSE,
        "",
    );
}

/// The dump of `static function (): <ty> {}`.
fn assert_return_type(ty: &str) {
    let f = closure(MethodInfo::new("{closure}").returns(ty), 374);

    let expected = format!(
        "Closure(): {ty} {{\n  returnType: \"{ty}\"\n  class: \"{TEST_CLASS}\"\n  file: \"%s\"\n  line: \"%s\"\n}}"
    );
    assert_dump_matches_format(&expected, &f);
}

#[test]
fn testReturnType() {
    assert_return_type("int");
}

#[test]
fn testMixedReturnType() {
    assert_return_type("mixed");
}

#[test]
fn testUnionReturnType() {
    assert_return_type("int|float");
}

#[test]
fn testNullableUnionReturnType() {
    assert_return_type("int|float|null");
}

#[test]
fn testNewInInitializer() {
    let default = Value::Object(new_object(php_value::object::StdClass::default()));
    let f = closure(
        MethodInfo::new("{closure}").parameter(ParameterInfo::new("a").optional(default)),
        515,
    );

    let expected = format!(
        "Closure($a = new stdClass) {{\n  class: \"{TEST_CLASS}\"\n  file: \"%s\"\n  line: \"%s\"\n}}"
    );
    assert_dump_matches_format(&expected, &f);
}
