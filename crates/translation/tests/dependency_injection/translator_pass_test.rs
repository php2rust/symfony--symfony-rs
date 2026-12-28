//! Port of Symfony\Component\Translation\Tests\DependencyInjection\TranslatorPassTest.php.
//!
//! `assertEquals()` on a definition compares what the test sets on it:
//! its method calls and tags (`==`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Tests/DependencyInjection/TranslatorPassTest.php

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_translation::dependency_injection::TranslatorPass;
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

const CONSTRAINT_VISITOR: &str =
    "Symfony\\Component\\Translation\\Extractor\\Visitor\\ConstraintVisitor";
const CONSTRAINTS: &str = "Symfony\\Component\\Validator\\Constraints\\";

fn nulls(count: usize) -> PhpArray {
    PhpArray::list(std::iter::repeat_n(Value::Null, count))
}

fn reference(id: &str) -> Value {
    Value::from(Reference::new(id))
}

#[test]
fn testValidCollector() {
    let loader = Definition::default();
    loader.add_tag(
        "translation.loader",
        php_array!["alias" => "xliff", "legacy-alias" => "xlf"],
    );

    let reader = Definition::default();

    let translator = Definition::default();
    translator.set_arguments(nulls(4));

    let mut container = ContainerBuilder::new();
    container
        .set_definition("translator.default", translator.clone())
        .unwrap();
    container
        .set_definition("translation.reader", reader.clone())
        .unwrap();
    container
        .set_definition("translation.xliff_loader", loader.clone())
        .unwrap();

    let mut pass = TranslatorPass;
    pass.process(&mut container).unwrap();

    let expected_reader = Definition::default();
    expected_reader
        .add_method_call(
            "addLoader",
            PhpArray::list([Value::from("xliff"), reference("translation.xliff_loader")]),
            false,
        )
        .unwrap()
        .add_method_call(
            "addLoader",
            PhpArray::list([Value::from("xlf"), reference("translation.xliff_loader")]),
            false,
        )
        .unwrap();
    assert!(loose_equals(
        &Value::Array(expected_reader.method_calls()),
        &Value::Array(reader.method_calls())
    ));
    assert!(loose_equals(
        &Value::Array(expected_reader.tags()),
        &Value::Array(reader.tags())
    ));

    let expected_loader = Definition::default();
    expected_loader.add_tag(
        "translation.loader",
        php_array!["alias" => "xliff", "legacy-alias" => "xlf"],
    );
    assert!(loose_equals(
        &Value::Array(expected_loader.tags()),
        &Value::Array(loader.tags())
    ));
    assert!(loose_equals(
        &Value::Array(expected_loader.method_calls()),
        &Value::Array(loader.method_calls())
    ));

    assert_eq!(
        Value::Array(php_array!["translation.xliff_loader" => php_array!["xliff", "xlf"]]),
        translator.argument(3_i64).unwrap()
    );

    let expected = Value::Array(php_array![
        "translation.xliff_loader" => ServiceClosureArgument::new(reference("translation.xliff_loader")).to_value(),
    ]);
    let argument = translator.argument(0_i64).unwrap();
    let locator = Reference::from_value(&argument).unwrap();
    assert!(loose_equals(
        &expected,
        &container
            .get_definition(locator.id())
            .unwrap()
            .argument(0_i64)
            .unwrap()
    ));
}

#[test]
fn testValidCommandsViewPathsArgument() {
    let mut container = ContainerBuilder::new();
    container
        .register("translator.default", None)
        .unwrap()
        .set_arguments(nulls(4));
    let debug_command = container
        .register("console.command.translation_debug", None)
        .unwrap();
    debug_command.set_arguments(php_array![
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Null,
        PhpArray::new(),
        PhpArray::new()
    ]);
    let update_command = container
        .register("console.command.translation_extract", None)
        .unwrap();
    update_command.set_arguments(php_array![
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Null,
        PhpArray::new(),
        PhpArray::new()
    ]);
    container
        .register("twig.template_iterator", None)
        .unwrap()
        .set_arguments(php_array![
            Value::Null,
            php_array!["other/templates" => Value::Null, "tpl" => "App"]
        ]);
    container
        .set_parameter("twig.default_path", "templates")
        .unwrap();

    let mut pass = TranslatorPass;
    pass.process(&mut container).unwrap();

    let expected_view_paths = Value::Array(php_array!["other/templates", "tpl"]);

    assert_eq!(
        Value::from("templates"),
        debug_command.argument(5_i64).unwrap()
    );
    assert_eq!(
        Value::from("templates"),
        update_command.argument(6_i64).unwrap()
    );
    assert_eq!(expected_view_paths, debug_command.argument(7_i64).unwrap());
    assert_eq!(expected_view_paths, update_command.argument(8_i64).unwrap());
}

#[test]
fn testCommandsViewPathsArgumentsAreIgnoredWithOldServiceDefinitions() {
    let mut container = ContainerBuilder::new();
    container
        .register("translator.default", None)
        .unwrap()
        .set_arguments(nulls(4));
    let debug_command = container
        .register("console.command.translation_debug", None)
        .unwrap();
    debug_command.set_arguments(php_array![
        reference("kernel"),
        reference("translator"),
        reference("translation.reader"),
        reference("translation.extractor"),
        "%translator.default_path%",
        Value::Null
    ]);
    let update_command = container
        .register("console.command.translation_extract", None)
        .unwrap();
    update_command.set_arguments(php_array![
        reference("kernel"),
        reference("translation.writer"),
        reference("translation.reader"),
        reference("translation.extractor"),
        "%kernel.default_locale%",
        "%translator.default_path%",
        Value::Null
    ]);
    container
        .register("twig.template_iterator", None)
        .unwrap()
        .set_arguments(php_array![
            Value::Null,
            php_array!["other/templates" => Value::Null, "tpl" => "App"]
        ]);
    container
        .set_parameter("twig.default_path", "templates")
        .unwrap();

    let mut pass = TranslatorPass;
    pass.process(&mut container).unwrap();

    assert_eq!(
        Value::from("templates"),
        debug_command.argument(5_i64).unwrap()
    );
    assert_eq!(
        Value::from("templates"),
        update_command.argument(6_i64).unwrap()
    );
}

#[test]
fn testValidPhpAstExtractorConstraintVisitorArguments() {
    let mut container = ContainerBuilder::new();
    container
        .register("translator.default", None)
        .unwrap()
        .set_arguments(nulls(4));
    container.register("validator", None).unwrap();
    let constraint_visitor = container
        .register(
            "translation.extractor.visitor.constraint",
            Some(CONSTRAINT_VISITOR),
        )
        .unwrap();
    for (id, class) in [
        (
            "validator.not_blank",
            format!("{CONSTRAINTS}NotBlankValidator"),
        ),
        ("validator.isbn", format!("{CONSTRAINTS}IsbnValidator")),
        ("validator.length", format!("{CONSTRAINTS}LengthValidator")),
        ("validator.time", "%foo.time.validator.class%".to_owned()),
    ] {
        container
            .register(id, Some(&class))
            .unwrap()
            .add_tag("validator.constraint_validator", PhpArray::new());
    }
    container
        .set_parameter(
            "foo.time.validator.class",
            format!("{CONSTRAINTS}TimeValidator"),
        )
        .unwrap();

    let mut pass = TranslatorPass;
    pass.process(&mut container).unwrap();

    assert_eq!(
        Value::Array(php_array!["NotBlank", "Isbn", "Length", "Time"]),
        constraint_visitor.argument(0_i64).unwrap()
    );
}
