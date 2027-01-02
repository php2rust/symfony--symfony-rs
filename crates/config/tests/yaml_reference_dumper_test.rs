//! YamlReferenceDumperTest.php at symfony/config v8.2.3. Names and
//! assertions are PHPUnit's; the data provider is a list of cases.
//!
//! Upstream: symfony/config Tests/Definition/Dumper/YamlReferenceDumperTest.php

use common::TestResult;
use common::configuration::ExampleConfiguration;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_config::definition::builder::TreeBuilder;
use php2rs_rustfony_config::definition::dumper::YamlReferenceDumper;

use crate::common;

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn testDumper() -> TestResult {
    let configuration = ExampleConfiguration::new();

    let mut dumper = YamlReferenceDumper::new();

    assert_eq!(
        get_configuration_as_string(),
        format!(
            "# $schema: ExampleConfiguration.schema.json\n{}",
            text(&dumper.dump(&configuration)?)
        )
    );
    Ok(())
}

fn provide_dump_at_path() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        ("Regular node", "scalar_true", "scalar_true:          true"),
        (
            "Array node",
            "array",
            "# some info
array:
    child1:               ~
    child2:               ~

    # this is a long
    # multi-line info text
    # which should be indented
    child3:               ~ # Example: 'example setting'",
        ),
        ("Regular nested", "array.child2", "child2:               ~"),
        (
            "Prototype",
            "cms_pages.page",
            "# Prototype
page:

    # Prototype
    locale:
        title:                ~ # Required
        path:                 ~ # Required",
        ),
        (
            "Nested prototype",
            "cms_pages.page.locale",
            "# Prototype
locale:
    title:                ~ # Required
    path:                 ~ # Required",
        ),
    ]
}

#[test]
fn testDumpAtPath() -> TestResult {
    for (name, path, expected) in provide_dump_at_path() {
        let configuration = ExampleConfiguration::new();

        let mut dumper = YamlReferenceDumper::new();

        assert_eq!(
            expected.trim(),
            text(&dumper.dump_at_path(&configuration, path.as_bytes())?).trim(),
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn testDumpQuotesDefaultValuesOfArrays() -> TestResult {
    let tree_builder = TreeBuilder::new("acme_root")?;
    tree_builder
        .get_root_node()
        .children()
        .array_node("hosts", None)?
        .prototype("scalar")?
        .end()
        .default_value(Value::Array(PhpArray::list([
            Value::from("%env(HOSTS)%"),
            Value::from("*.example.com"),
        ])))?
        .end()
        .array_node("options", None)?
        .prototype("variable")?
        .end()
        .default_value(Value::Array(
            php_array!["enabled" => true, "path" => Value::Null, "logger" => "@logger"],
        ))?
        .end()
        .end();

    let mut dumper = YamlReferenceDumper::new();
    let reference = dumper.dump_node(&tree_builder.build_tree()?)?;

    assert_eq!(
        "acme_root:
    hosts:

        # Defaults:
        - '%env(HOSTS)%'
        - '*.example.com'
    options:

        # Defaults:
        enabled:             true
        path:                null
        logger:              '@logger'
",
        text(&reference)
    );
    assert_eq!(
        Value::Array(php_array![
            "acme_root" => Value::Array(php_array![
                "hosts" => Value::Array(PhpArray::list([
                    Value::from("%env(HOSTS)%"),
                    Value::from("*.example.com"),
                ])),
                "options" => Value::Array(
                    php_array!["enabled" => true, "path" => Value::Null, "logger" => "@logger"],
                ),
            ]),
        ]),
        symfony_yaml::parse(&reference, symfony_yaml::Flags::NONE)?
    );
    Ok(())
}

#[test]
fn testDumpQuotesKeysAndEmptyArraysOfDefaultValues() -> TestResult {
    let defaults = || {
        php_array![
            "@logger" => true,
            "%kernel.debug%" => 1,
            "*.example.com" => Value::Array(PhpArray::new()),
            "a: b" => Value::Null,
        ]
    };
    let tree_builder = TreeBuilder::new("acme_root")?;
    tree_builder
        .get_root_node()
        .children()
        .array_node("options", None)?
        .prototype("variable")?
        .end()
        .default_value(Value::Array(defaults()))?
        .end()
        .end();

    let mut dumper = YamlReferenceDumper::new();
    let reference = dumper.dump_node(&tree_builder.build_tree()?)?;

    assert_eq!(
        "acme_root:
    options:

        # Defaults:
        '@logger':           true
        '%kernel.debug%':    1
        '*.example.com':     []
        'a: b':              null
",
        text(&reference)
    );
    assert_eq!(
        Value::Array(php_array![
            "acme_root" => Value::Array(php_array![
                "options" => Value::Array(defaults()),
            ]),
        ]),
        symfony_yaml::parse(&reference, symfony_yaml::Flags::NONE)?
    );
    Ok(())
}

#[test]
fn testDumpEmptyArrayDefaultValueWithArrayExample() -> TestResult {
    let tree_builder = TreeBuilder::new("acme_root")?;
    tree_builder
        .get_root_node()
        .children()
        .variable_node("options")?
        .default_value(Value::Array(PhpArray::new()))?
        .example(Value::Array(php_array![
            "timeout" => 10,
            "headers" => Value::Array(php_array!["X-Foo" => "bar"]),
        ]))?
        .end()
        .end();

    let reference = text(&YamlReferenceDumper::new().dump_node(&tree_builder.build_tree()?)?);

    assert_eq!(
        "acme_root:
    options:              []

        # Examples:
        # timeout:             10
        # headers:             { X-Foo: bar }
",
        reference
    );
    assert_eq!(
        Value::Array(php_array![
            "acme_root" => Value::Array(php_array![
                "options" => Value::Array(PhpArray::new()),
            ]),
        ]),
        symfony_yaml::parse(reference.as_bytes(), symfony_yaml::Flags::NONE)?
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

    let reference = text(&YamlReferenceDumper::new().dump_node(&tree_builder.build_tree()?)?);

    for expected in [
        "zero:                 ~ # Example: '0'\n",
        "empty:                ~ # Example: ''\n",
    ] {
        assert!(reference.contains(expected), "{reference}");
    }
    Ok(())
}
fn get_configuration_as_string() -> &'static str {
    include_str!("fixtures/Configuration/ExampleConfiguration.yaml")
}

#[test]
fn testDumpTellsWhichConfigurationANodeIsAnAliasOf() -> TestResult {
    let tree_builder = TreeBuilder::new("root")?;
    tree_builder
        .get_root_node()
        .children()
        .variable_node("cache")?
        .alias_of("cache")
        .end()
        .end();

    assert_eq!(
        "root:
    cache:                ~ # Alias of the \"cache\" configuration
",
        text(&YamlReferenceDumper::new().dump_node(&tree_builder.build_tree()?)?)
    );
    Ok(())
}

#[test]
fn testDumpTellsWhichNodesResolveTheirEnvVarsAtCompileTime() -> TestResult {
    let tree_builder = TreeBuilder::new("root")?;
    tree_builder
        .get_root_node()
        .children()
        .boolean_node("static")?
        .default_false()?
        .resolves_at_compile_time(true)
        .end()
        .boolean_node("dynamic")?
        .default_false()?
        .end()
        .end();

    assert_eq!(
        "root:
    static:               false # Resolved at compile time
    dynamic:              false
",
        text(&YamlReferenceDumper::new().dump_node(&tree_builder.build_tree()?)?)
    );
    Ok(())
}
