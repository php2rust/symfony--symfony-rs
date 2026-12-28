//! Port of Symfony\Component\VarDumper\Tests\Dumper\CliDumperTest.php.
//!
//! Upstream: symfony/var-dumper Tests/Dumper/CliDumperTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, PropertyInfo, PropertyKind, Visibility,
};
use php2rs_compatibility_tools::value::serialize::{Classes, unserialize};
use php2rs_compatibility_tools::value::stream::{fclose, fopen, stream_get_contents, temp_stream};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_var_dumper::caster::class_dump_stub;
use php2rs_rustfony_var_dumper::cloner::abstract_cloner::ClonerInterface;
use php2rs_rustfony_var_dumper::exception_object::ExceptionObject;
use php2rs_rustfony_var_dumper::reflection::{self, FunctionInfo};
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::{
    VarDumperTestTrait, string_matches_format,
};
use php2rs_rustfony_var_dumper::{
    CliDumper, Data, DataDumperInterface, Kind, Output, Stub, StubObject, VarCloner,
};

use crate::common::Fixture;

fn s(text: &str) -> Value {
    Value::from(text)
}

fn dump_equals(expected: &str, data: &Value) {
    VarDumperTestTrait::new().assert_dump_equals(&s(expected), data, 0, "");
}

fn dump_matches_format(expected: &str, data: &Value) {
    VarDumperTestTrait::new().assert_dump_matches_format(&s(expected), data, 0, "");
}

#[test]
fn testC1ControlCharsAreEscaped() {
    dump_equals(r#""a\u{9B}b""#, &s("a\u{9B}b"));
    dump_equals(r#""\e\u{9B}\u{80}""#, &s("\x1b\u{9B}\u{80}"));
    dump_equals(r#""\u{A0}é""#, &s("\u{A0}\u{E9}"));
}

const COMMA_SEPARATOR: &str = concat!(
    "array:3 [\n",
    "  \"array\" => array:2 [\n",
    "    0 => \"a\",\n",
    "    1 => \"b\"\n",
    "  ],\n",
    "  \"string\" => \"hello\",\n",
    "  \"multiline string\" => \"\"\"\n",
    "    this\\n\n",
    "    is\\n\n",
    "    a\\multiline\\n\n",
    "    string\n",
    "    \"\"\"\n",
    "]\n",
);

const TRAILING_COMMA: &str = concat!(
    "array:3 [\n",
    "  \"array\" => array:2 [\n",
    "    0 => \"a\",\n",
    "    1 => \"b\",\n",
    "  ],\n",
    "  \"string\" => \"hello\",\n",
    "  \"multiline string\" => \"\"\"\n",
    "    this\\n\n",
    "    is\\n\n",
    "    a\\multiline\\n\n",
    "    string\n",
    "    \"\"\",\n",
    "]\n",
);

#[test]
fn testDumpWithCommaFlag() {
    // provideDumpWithCommaFlagTests
    for (expected, flags) in [
        (COMMA_SEPARATOR, CliDumper::DUMP_COMMA_SEPARATOR),
        (TRAILING_COMMA, CliDumper::DUMP_TRAILING_COMMA),
    ] {
        let mut dumper = CliDumper::new(None, None, flags);
        dumper.set_colors(false);
        let mut cloner = VarCloner::default();

        let mut var = PhpArray::new();
        var.insert("array", Value::Array(PhpArray::list([s("a"), s("b")])));
        var.insert("string", s("hello"));
        var.insert("multiline string", s("this\nis\na\\multiline\nstring"));

        let dump = dumper
            .dump(&cloner.clone_var(&Value::Array(var)), true)
            .unwrap()
            .unwrap();

        assert_eq!(
            expected,
            String::from_utf8_lossy(dump.as_bytes()),
            "flags {flags}"
        );
    }
}

#[test]
fn testObjectCast() {
    let mut properties = PhpArray::new();
    properties.insert(1, Value::Int(1));
    let var = StdClass::object(properties);
    if let Value::Object(o) = &var {
        o.property_store().unwrap().set("1", Value::Int(2));
    }

    dump_matches_format(concat!("{\n", "  +\"1\": 2\n", "}"), &var);
}

#[test]
fn testClosedResource() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cli_dumper_test.rs");
    let var = fopen(file.as_bytes(), b"r").unwrap().unwrap();
    fclose(&var).unwrap();

    // php://output, read back as ob_get_clean() would
    let output = temp_stream(b"");
    let mut dumper = CliDumper::new(Some(Output::Stream(output.clone())), None, 0);
    dumper.set_colors(false);
    let mut cloner = VarCloner::default();
    let data = cloner.clone_var(&Value::Resource(var.clone()));

    dumper.dump(&data, false).unwrap();
    let out = stream_get_contents(&output, None, 0).unwrap().unwrap();
    let res = var.id();

    assert!(string_matches_format(
        format!("Closed resource @{res}\n").as_bytes(),
        out.as_bytes()
    ));
}

#[test]
fn testVirtualProperties() {
    let class = "Symfony\\Component\\VarDumper\\Tests\\Fixtures\\VirtualProperty";
    let info = Arc::new(
        ClassInfo::new(class)
            .property(
                PropertyInfo::new("firstName")
                    .typed("string")
                    .default_value(s("John")),
            )
            .property(
                PropertyInfo::new("lastName")
                    .typed("string")
                    .default_value(s("Doe")),
            )
            .property(
                PropertyInfo::new("fullName")
                    .typed("string")
                    .kind(PropertyKind::Virtual),
            )
            .property(
                PropertyInfo::new("noType")
                    .visibility(Visibility::Private)
                    .kind(PropertyKind::Virtual),
            ),
    );

    dump_equals(
        concat!(
            "Symfony\\Component\\VarDumper\\Tests\\Fixtures\\VirtualProperty {\n",
            "  +firstName: \"John\"\n",
            "  +lastName: \"Doe\"\n",
            "  +fullName: ~ string\n",
            "  -noType: ~\n",
            "}",
        ),
        &Fixture::object(&info, &[]),
    );
}

#[test]
fn testBuiltInClassString() {
    for class_string in ["stdClass", "locale", "FFI\\CType"] {
        dump_matches_format(&format!("\"{class_string}\""), &s(class_string));
    }
}

/// `ClassStringFixture`: its static properties.
fn class_string_fixture() -> ClassInfo {
    ClassInfo::new("Symfony\\Component\\VarDumper\\Tests\\Fixtures\\ClassStringFixture")
        .property(
            PropertyInfo::new("publicStatic")
                .typed("string")
                .kind(PropertyKind::Static)
                .default_value(s("public value")),
        )
        .property(
            PropertyInfo::new("protectedStatic")
                .typed("int")
                .visibility(Visibility::Protected)
                .kind(PropertyKind::Static)
                .default_value(Value::Int(42)),
        )
        .property(
            PropertyInfo::new("privateStatic")
                .typed("bool")
                .visibility(Visibility::Private)
                .kind(PropertyKind::Static)
                .default_value(Value::Bool(true)),
        )
        .property(
            PropertyInfo::new("notInitialized")
                .typed("string")
                .kind(PropertyKind::Static),
        )
}

/// The output PHP 8.4 gives (the test's format, with `%A` as the
/// indentation).
#[test]
fn testClassDumpStubNested() {
    let mut data = PhpArray::new();
    data.insert(
        "foo",
        class_dump_stub::new(&class_string_fixture(), None, &[]).to_value(),
    );
    dump_equals(
        concat!(
            "array:1 [\n",
            "  \"foo\" => Symfony\\Component\\VarDumper\\Tests\\Fixtures\\ClassStringFixture {\n",
            "    +publicStatic (static): \"public value\"\n",
            "    #protectedStatic (static): 42\n",
            "    -privateStatic (static): true\n",
            "    +notInitialized (static): ? string\n",
            "  }\n",
            "]",
        ),
        &Value::Array(data),
    );
}

/// A static property's current value, given by the caller, is dumped in
/// place of its default (the output PHP 8.4 gives after setting them).
#[test]
fn class_dump_stub_nested_with_changed_value() {
    let mut data = PhpArray::new();
    data.insert(
        "foo",
        class_dump_stub::new(
            &class_string_fixture(),
            None,
            &[
                ("protectedStatic", Value::Int(7)),
                ("notInitialized", s("set")),
            ],
        )
        .to_value(),
    );
    dump_equals(
        concat!(
            "array:1 [\n",
            "  \"foo\" => Symfony\\Component\\VarDumper\\Tests\\Fixtures\\ClassStringFixture {\n",
            "    +publicStatic (static): \"public value\"\n",
            "    #protectedStatic (static): 7\n",
            "    -privateStatic (static): true\n",
            "    +notInitialized (static): \"set\"\n",
            "  }\n",
            "]",
        ),
        &Value::Array(data),
    );
}

#[test]
fn testIncompleteClass() {
    let var = unserialize(
        b"O:8:\"Foo\\Buzz\":0:{}",
        &Classes::new(),
        &Registry::default(),
    )
    .unwrap();

    dump_matches_format("__PHP_Incomplete_Class(Foo\\Buzz) {}", &var);
}

#[test]
fn testDumpArrayWithColor() {
    let foo_bar = || {
        let mut a = PhpArray::new();
        a.insert("foo", s("bar"));
        Value::Array(a)
    };
    // provideDumpArrayWithColor
    let cases = [
        (
            foo_bar(),
            0,
            concat!(
                "\x1b[0;38;5;208m\x1b[38;5;38marray:1\x1b[0;38;5;208m [\x1b[m\n",
                "  \x1b[0;38;5;208m\"\x1b[38;5;113mfoo\x1b[0;38;5;208m\" => \"\x1b[1;38;5;113mbar\x1b[0;38;5;208m\"\x1b[m\n",
                "\x1b[0;38;5;208m]\x1b[m\n",
            ),
        ),
        (
            Value::Array(PhpArray::new()),
            CliDumper::DUMP_LIGHT_ARRAY,
            "\x1b[0;38;5;208m[]\x1b[m\n",
        ),
        (
            foo_bar(),
            CliDumper::DUMP_LIGHT_ARRAY,
            concat!(
                "\x1b[0;38;5;208m[\x1b[m\n",
                "  \x1b[0;38;5;208m\"\x1b[38;5;113mfoo\x1b[0;38;5;208m\" => \"\x1b[1;38;5;113mbar\x1b[0;38;5;208m\"\x1b[m\n",
                "\x1b[0;38;5;208m]\x1b[m\n",
            ),
        ),
        (
            Value::Array(PhpArray::new()),
            0,
            "\x1b[0;38;5;208m[]\x1b[m\n",
        ),
    ];
    for (value, flags, expected_out) in cases {
        let out = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&out);
        let mut dumper = CliDumper::new(
            Some(Output::Callable(Box::new(move |line, depth, _pad| {
                if depth >= 0 {
                    let mut out = sink.lock().unwrap();
                    out.extend("  ".repeat(usize::try_from(depth).unwrap()).bytes());
                    out.extend_from_slice(line);
                    out.push(b'\n');
                }
            }))),
            None,
            flags,
        );
        dumper.set_colors(true);
        let mut cloner = VarCloner::default();
        dumper.dump(&cloner.clone_var(&value), false).unwrap();

        assert_eq!(
            expected_out,
            String::from_utf8_lossy(&out.lock().unwrap()),
            "flags {flags}"
        );
    }
}

#[test]
fn testCollapse() {
    let stub = StubObject::new(
        Kind::Stub,
        Stub {
            r#type: Stub::TYPE_OBJECT,
            class: s("stdClass"),
            position: 1,
            ..Stub::default()
        },
    );

    let mut row1 = PhpArray::new();
    row1.insert(Key::from_bytes(b"\0~collapse=1\0foo"), Value::Int(123));
    let mut bar = PhpArray::new();
    bar.insert(1, Value::Int(2));
    row1.insert(Key::from_bytes(b"\0+\0bar"), Value::Array(bar));
    let mut row2 = PhpArray::new();
    row2.insert("bar", Value::Int(123));
    let data = Data::new(vec![PhpArray::list([stub.to_value()]), row1, row2]);

    let mut dumper = CliDumper::default();
    let dump = dumper.dump(&data, true).unwrap().unwrap();

    assert_eq!(
        concat!(
            "{\n",
            "  foo: 123\n",
            "  +\"bar\": array:1 [\n",
            "    \"bar\" => 123\n",
            "  ]\n",
            "}\n",
        ),
        String::from_utf8_lossy(dump.as_bytes())
    );
}

const CLI_DUMPER_TEST: &str = "Symfony\\Component\\VarDumper\\Tests\\Dumper\\CliDumperTest";

#[test]
fn testDumpWithCommaFlagsAndExceptionCodeExcerpt() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/var-dumper/Tests/Dumper/CliDumperTest.php");
    let Some(file) = php2rs_compatibility_tools::value::path::realpath(
        &php2rs_compatibility_tools::value::path::from_path(&path),
    ) else {
        eprintln!(
            "upstream/ is not fetched: testDumpWithCommaFlagsAndExceptionCodeExcerpt skipped"
        );
        return;
    };
    let test = "testDumpWithCommaFlagsAndExceptionCodeExcerpt";
    reflection::register_function(
        Some(CLI_DUMPER_TEST),
        test,
        FunctionInfo::new(MethodInfo::new(test)),
    );
    let mut dumper = CliDumper::new(None, None, CliDumper::DUMP_TRAILING_COMMA);
    dumper.set_colors(false);
    let mut cloner = VarCloner::default();

    // `new \RuntimeException('foo')` at line 155, called by PHPUnit
    let mut caller = PhpArray::new();
    caller.insert(
        "file",
        Value::from("/vendor/phpunit/phpunit/src/Framework/TestCase.php"),
    );
    caller.insert("line", Value::Int(1));
    caller.insert("function", Value::from(test));
    caller.insert("class", Value::from(CLI_DUMPER_TEST));
    caller.insert("type", Value::from("->"));
    caller.insert("args", Value::Array(PhpArray::new()));
    let ex = Value::new_object(
        ExceptionObject::exception("foo")
            .of_class("RuntimeException")
            .created_at(&file, 155, vec![caller]),
    );

    let dump = dumper
        .dump(&cloner.clone_var(&ex).with_ref_handles(false), true)
        .unwrap()
        .unwrap();

    let expected = "RuntimeException {
  #message: \"foo\"
  #code: 0
  #file: \"%ACliDumperTest.php\"
  #line: %d
  trace: {
    %ACliDumperTest.php:%d {
      Symfony\\Component\\VarDumper\\Tests\\Dumper\\CliDumperTest->testDumpWithCommaFlagsAndExceptionCodeExcerpt()
      › 
      › $ex = new \\RuntimeException('foo');
      › 
    }
    %A
  }
}
";
    assert!(
        string_matches_format(expected.as_bytes(), dump.as_bytes()),
        "--- expected\n{expected}\n--- actual\n{}",
        String::from_utf8_lossy(dump.as_bytes())
    );
}
