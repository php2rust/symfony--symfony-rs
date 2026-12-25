//! Port of Symfony\Component\VarDumper\Tests\Caster\StubCasterTest.php.
//!
//! The test methods the `ArgsStub` tests reflect on are registered with
//! `reflection::register_function()`, as PHP declares them. The
//! `LinkStub` and `ClassStub` tests dump with the `HtmlDumper`.
//!
//! Upstream: symfony/var-dumper Tests/Caster/StubCasterTest.php

use php2rs_compatibility_tools::value::reflection::{
    MethodInfo, ParameterInfo, PropertyInfo, PropertyKind, Visibility,
};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_var_dumper::HtmlDumper;
use php2rs_rustfony_var_dumper::caster::{
    args_stub, class_stub, link_stub, scalar_stub, virtual_stub,
};
use php2rs_rustfony_var_dumper::reflection::{self, FunctionInfo};
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;

use crate::common::{assert_string_matches_format, clone_var};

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

const FOO_INTERFACE: &str = "Symfony\\Component\\VarDumper\\Tests\\Fixtures\\FooInterface";
const FOO_INTERFACE_FILE: &[u8] = b"/upstream/Tests/Fixtures/FooInterface.php";

/// `interface FooInterface` (line 5) and its `foo(?\stdClass $a,
/// ?\stdClass $b = null)` (line 10).
fn declare_foo_interface() {
    reflection::register_class(FOO_INTERFACE, FOO_INTERFACE_FILE, 5);
    let method = MethodInfo::new("foo")
        .parameter(ParameterInfo::new("a").typed("?stdClass"))
        .parameter(
            ParameterInfo::new("b")
                .typed("?stdClass")
                .optional(Value::Null),
        );
    reflection::register_function(
        Some(FOO_INTERFACE),
        "foo",
        FunctionInfo::new(method).declared_at(FOO_INTERFACE_FILE, 10),
    );
}

/// `$dumper = new HtmlDumper()` with the test's header and boundaries,
/// the dump of `[$stub]` returned with `display_options`.
fn html_dump(stub: Value, display_options: &[(&str, &str)]) -> Vec<u8> {
    let mut options = PhpArray::new();
    for (key, value) in display_options {
        options.insert(*key, Value::from(*value));
    }
    let mut dumper = HtmlDumper::new(None, None, 0);
    dumper.set_dump_header(Some("<foo></foo>"));
    dumper.set_dump_boundaries("<bar>", "</bar>");
    let data = clone_var(&Value::Array(PhpArray::list(vec![stub])));
    dumper
        .dump_with_options(&data, true, options)
        .ok()
        .flatten()
        .map_or_else(Vec::new, |dump| dump.as_bytes().to_vec())
}

/// The dump of `[$stub]` as one `<a>` link around `span`.
fn assert_link(stub: Value, display_options: &[(&str, &str)], link: &str) {
    let expected = format!(
        "<foo></foo><bar><span class=sf-dump-note>array:1</span> [<samp data-depth=1 class=sf-dump-expanded>\n  <span class=sf-dump-index>0</span> => \"{link}\"\n</samp>]\n</bar>\n"
    );
    assert_string_matches_format(expected.as_bytes(), &html_dump(stub, display_options));
}

#[test]
fn testLinkStub() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/stub_caster_test.rs");
    let var = link_stub::new(STUB_CASTER_TEST.as_bytes(), 0, Some(file.as_bytes())).to_value();

    assert_link(
        var,
        &[("fileLinkFormat", "%f:%l")],
        "<a href=\"%sstub_caster_test.rs:0\" rel=\"noopener noreferrer\"><span class=sf-dump-str title=\"55 characters\">Symfony\\Component\\VarDumper\\Tests\\Caster\\StubCasterTest</span></a>",
    );
}

#[test]
fn testLinkStubWithNoFileLink() {
    let var = link_stub::new(b"example.com", 0, Some(b"http://example.com")).to_value();

    assert_link(
        var,
        &[("fileLinkFormat", "%f:%l")],
        "<a href=\"http://example.com\" target=\"_blank\" rel=\"noopener noreferrer\"><span class=sf-dump-str title=\"11 characters\">example.com</span></a>",
    );
}

#[test]
fn testLinkStubWithNonHttpUrl() {
    let var = link_stub::new(b"javascript:alert(1)//://", 0, None).to_value();

    assert_link(
        var,
        &[],
        "<span class=sf-dump-str title=\"24 characters\">javascript:alert(1)//://</span>",
    );
}

#[test]
fn testClassStub() {
    declare_foo_interface();
    let var = class_stub::with_method("hello", FOO_INTERFACE, "foo").to_value();

    assert_link(
        var,
        &[("fileLinkFormat", "%f:%l")],
        "<a href=\"%sFooInterface.php:10\" rel=\"noopener noreferrer\"><span class=sf-dump-str title=\"40 characters\">hello(?stdClass $a, ?stdClass $b = null)</span></a>",
    );
}

#[test]
fn testClassStubWithNotExistingClass() {
    let var =
        class_stub::new("Symfony\\Component\\VarDumper\\Tests\\Caster\\NotExisting").to_value();

    assert_link(
        var,
        &[],
        "<span class=\"sf-dump-str sf-dump-ellipsization\" title=\"Symfony\\Component\\VarDumper\\Tests\\Caster\\NotExisting\n52 characters\"><span class=\"sf-dump-ellipsis sf-dump-ellipsis-class\">Symfony\\Component\\VarDumper\\Tests\\Caster</span><span class=\"sf-dump-ellipsis sf-dump-ellipsis-class\">\\</span><span class=\"sf-dump-ellipsis-tail\">NotExisting</span></span>",
    );
}

#[test]
fn testClassStubWithNotExistingMethod() {
    declare_foo_interface();
    let var = class_stub::with_method("hello", FOO_INTERFACE, "missing").to_value();

    assert_link(
        var,
        &[("fileLinkFormat", "%f:%l")],
        "<a href=\"%sFooInterface.php:5\" rel=\"noopener noreferrer\"><span class=sf-dump-str title=\"5 characters\">hello</span></a>",
    );
}

#[test]
fn testClassStubWithAnonymousClass() {
    // `new class extends \Exception {}` at line 239: PHP names the class
    // after its parent, its file and line.
    let class = "Exception@anonymous\0/upstream/Tests/Caster/StubCasterTest.php:239$0";
    reflection::register_class(class, b"/upstream/Tests/Caster/StubCasterTest.php", 239);
    let var = class_stub::new(class).to_value();

    assert_link(
        var,
        &[("fileLinkFormat", "%f:%l")],
        "<a href=\"%sStubCasterTest.php:239\" rel=\"noopener noreferrer\"><span class=sf-dump-str title=\"19 characters\">Exception@anonymous</span></a>",
    );
}
