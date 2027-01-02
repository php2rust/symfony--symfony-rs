//! XmlReferenceDumperTest.php at symfony/config v8.2.3. Names and
//! assertions are PHPUnit's; `PHP_EOL` is `"\n"`, so upstream's
//! `str_replace("\n", PHP_EOL, ...)` leaves the strings as they are.
//!
//! Upstream: symfony/config Tests/Definition/Dumper/XmlReferenceDumperTest.php

use common::configuration::ExampleConfiguration;
use common::{TestResult, case, enums, fixture};
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_config::definition::builder::TreeBuilder;
use php2rs_rustfony_config::definition::dumper::XmlReferenceDumper;

use crate::common;

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn testDumper() -> TestResult {
    let configuration = ExampleConfiguration::new();

    let mut dumper = XmlReferenceDumper::new();
    assert_eq!(
        get_configuration_as_string(),
        text(&dumper.dump(&configuration, None)?)
    );
    Ok(())
}

#[test]
fn testNamespaceDumper() -> TestResult {
    let configuration = ExampleConfiguration::new();

    let mut dumper = XmlReferenceDumper::new();
    assert_eq!(
        get_configuration_as_string().replace(
            "http://example.org/schema/dic/acme_root",
            "http://symfony.com/schema/dic/symfony"
        ),
        text(&dumper.dump(
            &configuration,
            Some(b"http://symfony.com/schema/dic/symfony")
        )?)
    );
    Ok(())
}

#[track_caller]
fn assert_string_contains_string(needle: &str, haystack: &str) {
    assert!(
        haystack.contains(needle),
        "{haystack:?} does not contain {needle:?}"
    );
}

fn proxies(names: [&str; 2]) -> Value {
    Value::Array(PhpArray::list(names.map(Value::from)))
}

#[test]
fn testDumpDefaultValues() -> TestResult {
    let enums = enums();
    let unit_cases: Vec<Value> = enums
        .cases(&fixture("TestEnum"))
        .ok_or("no TestEnum")?
        .iter()
        .cloned()
        .map(Value::Object)
        .collect();
    let tree_builder = TreeBuilder::new("acme_root")?;
    tree_builder
        .get_root_node()
        .children()
        .enum_node("backed_enum")?
        .enum_fqcn(&fixture("StringBackedTestEnum"), &enums)?
        .default_value(case(&enums, "StringBackedTestEnum::Foo"))?
        .end()
        .enum_node("unit_enum")?
        .values(unit_cases)?
        .default_value(case(&enums, "TestEnum::Bar"))?
        .end()
        .variable_node("options")?
        .default_value(Value::Array(
            php_array!["debug" => true, "proxies" => proxies(["a", "b"])],
        ))?
        .example(Value::Array(php_array!["proxies" => proxies(["c", "d"])]))?
        .end()
        .array_node("features", None)?
        .use_attribute_as_key("name", true)
        .boolean_prototype()?
        .default_true()?
        .end()
        .end()
        .end();

    let reference = text(&XmlReferenceDumper::new().dump_node(&tree_builder.build_tree()?, None)?);

    assert_string_contains_string(" backed-enum=\"foo\"", &reference);
    assert_string_contains_string(
        " unit-enum=\"Symfony\\Component\\Config\\Tests\\Fixtures\\TestEnum::Bar\"",
        &reference,
    );
    assert_string_contains_string(" options=\"true,a,b\"", &reference);
    assert_string_contains_string("<!-- options: Example: c,d -->", &reference);
    assert_string_contains_string(
        "<features name=\"features name\">true</features>",
        &reference,
    );
    Ok(())
}

#[test]
fn testDumpExamplesThatAreFalsy() -> TestResult {
    let tree_builder = TreeBuilder::new("acme_root")?;
    tree_builder
        .get_root_node()
        .children()
        .scalar_node("zero")?
        .example("0")?
        .end()
        .scalar_node("empty")?
        .example("")?
        .end()
        .end();

    let reference = text(&XmlReferenceDumper::new().dump_node(&tree_builder.build_tree()?, None)?);

    assert_string_contains_string("<!-- zero: Example: 0 -->", &reference);
    assert_string_contains_string("<!-- empty: Example:  -->", &reference);
    Ok(())
}

#[test]
fn testDumpPrototypedArrayOfArraysWithoutKeyAttribute() -> TestResult {
    let tree_builder = TreeBuilder::new("acme_root")?;
    tree_builder
        .get_root_node()
        .children()
        .array_node("codes", None)?
        .array_prototype()?
        .scalar_prototype()?
        .end()
        .end()
        .end()
        .end();

    let mut dumper = XmlReferenceDumper::new();
    assert_eq!(
        "<!-- Namespace: http://example.org/schema/dic/acme_root -->
<config>

    <!-- prototype -->
    <codes>

        <!-- prototype -->
        <>scalar value</>

    </codes>

</config>
",
        text(&dumper.dump_node(&tree_builder.build_tree()?, None)?)
    );
    Ok(())
}

fn get_configuration_as_string() -> &'static str {
    r#"<!-- Namespace: http://example.org/schema/dic/acme_root -->
<!-- scalar-required: Required -->
<!-- scalar-deprecated: Deprecated (Since vendor/package 1.1: The child node "scalar_deprecated" at path "acme_root" is deprecated.) -->
<!-- scalar-deprecated-with-message: Deprecated (Since vendor/package 1.1: Deprecation custom message for "scalar_deprecated_with_message" at "acme_root") -->
<!-- enum-with-default: One of "this"; "that" -->
<!-- enum: One of "this"; "that"; Symfony\Component\Config\Tests\Fixtures\TestEnum::Ccc -->
<!-- enum-with-class: One of "foo"; "bar baz" -->
<!-- unit-enum-with-class: One of Symfony\Component\Config\Tests\Fixtures\TestEnum::Foo; Symfony\Component\Config\Tests\Fixtures\TestEnum::Bar; Symfony\Component\Config\Tests\Fixtures\TestEnum::Ccc -->
<!-- variable: Example: foo, bar -->
<config
    boolean="true"
    scalar-empty=""
    scalar-null="null"
    scalar-true="true"
    scalar-false="false"
    scalar-default="default"
    scalar-array-empty=""
    scalar-array-defaults="elem1,elem2"
    scalar-required=""
    scalar-deprecated=""
    scalar-deprecated-with-message=""
    node-with-a-looong-name=""
    enum-with-default="this"
    enum=""
    enum-with-class=""
    unit-enum-with-class=""
    variable=""
    custom-node="true"
>

    <!-- some info -->
    <!--
        child3: this is a long
                multi-line info text
                which should be indented;
                Example: example setting
    -->
    <array
        child1=""
        child2=""
        child3=""
    />

    <!-- prototype -->
    <scalar-prototyped>scalar value</scalar-prototyped>

    <!-- prototype -->
    <string-list-default-null>value</string-list-default-null>

    <!-- prototype: Parameter name -->
    <parameter name="parameter name">scalar value</parameter>

    <!-- prototype -->
    <connection
        user=""
        pass=""
    />

    <!-- prototype -->
    <cms-page page="cms page page">

        <!-- prototype -->
        <!-- title: Required -->
        <!-- path: Required -->
        <page
            locale="page locale"
            title=""
            path=""
        />

    </cms-page>

    <!-- prototype -->
    <pipou name="pipou name">

        <!-- prototype -->
        <name didou="" />

    </pipou>

    <array-with-array-example-and-no-default-value />

</config>
"#
}
