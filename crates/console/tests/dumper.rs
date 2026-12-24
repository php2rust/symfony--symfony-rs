//! `DumperTest` and `DumperNativeFallbackTest`: `Dumper` with
//! symfony/var-dumper's `CliDumper` (the `var-dumper` feature), and its
//! native fallback.
//!
//! Upstream: symfony/console Tests/Helper/DumperTest.php Tests/Helper/DumperNativeFallbackTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::helper::dumper::Dumper;
use php2rs_rustfony_console::output::null_output::NullOutput;

/// `provideVariables()`.
fn variables() -> Vec<Value> {
    vec![
        Value::Null,
        Value::Bool(true),
        Value::Bool(false),
        Value::Int(1),
        Value::Float(-1.5),
        Value::from("string"),
        Value::Array(PhpArray::list([Value::Int(1), Value::from("2")])),
        StdClass::object(PhpArray::new()),
    ]
}

#[cfg(feature = "var-dumper")]
#[test]
fn testInvoke() {
    use symfony_var_dumper::dumper::cli_dumper::CliDumper;
    use symfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;

    // setUpBeforeClass(): DUMP_LIGHT_ARRAY=1, DUMP_COMMA_SEPARATOR=1
    let mut test = VarDumperTestTrait::new();
    test.set_up_var_dumper(
        Vec::new(),
        Some(CliDumper::DUMP_LIGHT_ARRAY | CliDumper::DUMP_COMMA_SEPARATOR),
    );

    for variable in variables() {
        let mut dumper = Dumper::new(&NullOutput::new());
        let output = dumper.dump(&variable);
        test.assert_dump_matches_format(&Value::from(output.as_str()), &variable, 0, "");
    }
}

#[test]
fn native_fallback_testInvoke() {
    let expected = [
        "null",
        "true",
        "false",
        "1",
        "-1.5",
        "\"string\"",
        "Array\n(\n    [0] => 1\n    [1] => 2\n)",
        "stdClass Object\n(\n)",
    ];
    for (variable, primitive_string) in variables().iter().zip(expected) {
        let mut dumper = Dumper::native(&NullOutput::new());
        assert_eq!(primitive_string, dumper.dump(variable));
    }
}
