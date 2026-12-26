//! Port of Symfony\Component\Console\Tests\ArgumentResolver\ValueResolver\BackedEnumValueResolverTest.php.
//!
//! The anonymous commands' `__invoke()` parameters are declared
//! ([`Parameter`]), and the test enums are declared with
//! `register_enum()`.
//!
//! Upstream: symfony/console Tests/ArgumentResolver/ValueResolver/BackedEnumValueResolverTest.php

#![expect(
    clippy::expect_used,
    reason = "a helper's failed step is a test failure"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_console::argument_resolver::value_resolver::backed_enum_value_resolver::BackedEnumValueResolver;
use php2rs_rustfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use php2rs_rustfony_console::attribute::argument::Argument;
use php2rs_rustfony_console::attribute::option::Option as OptionAttribute;
use php2rs_rustfony_console::attribute::reflection::doc_block_type_resolver::FileContext;
use php2rs_rustfony_console::attribute::reflection::reflection_member::{
    FunctionSource, Parameter, ReflectionMember,
};
use php2rs_rustfony_console::exception::{ConsoleError, Result};
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::input::input_argument::{IS_ARRAY, InputArgument};
use php2rs_rustfony_console::input::input_definition::{InputDefinition, Item};
use php2rs_rustfony_console::input::input_option::{InputOption, VALUE_IS_ARRAY, VALUE_REQUIRED};
use php2rs_rustfony_console::php::register_enum;

/// The namespace of the test file.
const NAMESPACE: &str = "Symfony\\Component\\Console\\Tests\\ArgumentResolver\\ValueResolver";
/// `BackedEnumTestStatus::class`.
const STATUS: &str =
    "Symfony\\Component\\Console\\Tests\\ArgumentResolver\\ValueResolver\\BackedEnumTestStatus";
/// `BackedEnumTestPriority::class`.
const PRIORITY: &str =
    "Symfony\\Component\\Console\\Tests\\ArgumentResolver\\ValueResolver\\BackedEnumTestPriority";

/// Declares the test enums.
fn declare_enums() {
    register_enum(
        STATUS,
        &[
            ("Pending", Some(Value::from("pending"))),
            ("Completed", Some(Value::from("completed"))),
            ("Failed", Some(Value::from("failed"))),
        ],
    );
    register_enum(
        PRIORITY,
        &[
            ("Low", Some(Value::Int(0))),
            ("High", Some(Value::Int(1))),
            ("Critical", Some(Value::Int(2))),
        ],
    );
}

/// `new ArrayInput($parameters, new InputDefinition($items))`.
fn input(parameters: PhpArray, items: Vec<Item>) -> Input {
    Input::array(
        parameters,
        Some(InputDefinition::new(items).expect("InputDefinition")),
    )
    .expect("ArrayInput")
}

/// The `__invoke()` of an anonymous class.
fn invoke() -> FunctionSource {
    FunctionSource {
        name: "__invoke".to_owned(),
        class: Some("class@anonymous".to_owned()),
        ..FunctionSource::default()
    }
}

/// A closure (`static fn (...) => null`).
fn closure() -> FunctionSource {
    FunctionSource {
        name: "{closure}".to_owned(),
        ..FunctionSource::default()
    }
}

/// `iterator_to_array($resolver->resolve($name, $input, new
/// ReflectionMember($parameter)))`.
fn resolve(
    name: &str,
    input: &Input,
    parameter: &Parameter,
    function: &FunctionSource,
) -> Result<Vec<Value>> {
    declare_enums();
    BackedEnumValueResolver.resolve(name, input, &ReflectionMember::new(parameter, function))
}

/// `Enum::Case` as `Class::Name`, for comparisons (cases are singletons).
fn cases(values: &[Value]) -> Vec<String> {
    values
        .iter()
        .map(|value| match value {
            Value::Object(object) => format!(
                "{}::{}",
                object.class(),
                object
                    .properties()
                    .get(&Key::from("name"))
                    .and_then(Value::to_php_string)
                    .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
            ),
            other => format!("{other:?}"),
        })
        .collect()
}

/// `Class::Name`.
fn case(class: &str, name: &str) -> String {
    format!("{class}::{name}")
}

#[test]
fn testResolveBackedEnumArgument() {
    let input = input(
        php_array!["status" => "pending"],
        vec![
            InputArgument::simple("status", None, "")
                .expect("argument")
                .into(),
        ],
    );
    let parameter = Parameter::new("status")
        .typed(STATUS)
        .with(Argument::default());

    let result = resolve("status", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(vec![case(STATUS, "Pending")], cases(&result));
}

#[test]
fn testResolveBackedEnumOption() {
    let input = input(
        php_array!["--status" => "completed"],
        vec![
            InputOption::simple("status", None, None, "")
                .expect("option")
                .into(),
        ],
    );
    let mut parameter = Parameter::new("status")
        .typed(STATUS)
        .with(OptionAttribute::default());
    parameter.info = parameter.info.optional(pending());

    let result = resolve("status", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(vec![case(STATUS, "Completed")], cases(&result));
}

/// `BackedEnumTestStatus::Pending`.
fn pending() -> Value {
    declare_enums();
    php2rs_rustfony_console::php::enum_cases(STATUS)
        .and_then(|cases| cases.into_iter().next())
        .map(|case| Value::Object(case.object()))
        .expect("Pending")
}

#[test]
fn testResolveVariadicBackedEnumArgument() {
    let input = input(
        php_array!["statuses" => php_array!["pending", "completed"]],
        vec![
            InputArgument::simple("statuses", Some(IS_ARRAY), "")
                .expect("argument")
                .into(),
        ],
    );
    let parameter = Parameter::new("statuses")
        .typed(STATUS)
        .variadic()
        .with(Argument::default());

    let result = resolve("statuses", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(
        vec![case(STATUS, "Pending"), case(STATUS, "Completed")],
        cases(&result)
    );
}

#[test]
fn testResolveVariadicBackedEnumOption() {
    let input = input(
        php_array!["--statuses" => php_array!["completed", "pending"]],
        vec![
            InputOption::simple("statuses", None, Some(VALUE_REQUIRED | VALUE_IS_ARRAY), "")
                .expect("option")
                .into(),
        ],
    );
    let parameter = Parameter::new("statuses")
        .typed(STATUS)
        .variadic()
        .with(OptionAttribute::default());

    let result = resolve("statuses", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(
        vec![case(STATUS, "Completed"), case(STATUS, "Pending")],
        cases(&result)
    );
}

#[test]
fn testVariadicBackedEnumOptionThrowsOnInvalidValue() {
    let input = input(
        php_array!["--statuses" => php_array!["pending", "invalid"]],
        vec![
            InputOption::simple("statuses", None, Some(VALUE_REQUIRED | VALUE_IS_ARRAY), "")
                .expect("option")
                .into(),
        ],
    );
    let parameter = Parameter::new("statuses")
        .typed(STATUS)
        .variadic()
        .with(OptionAttribute::default());

    let error = resolve("statuses", &input, &parameter, &invoke()).expect_err("an exception");

    assert!(matches!(error, ConsoleError::InvalidOption(_)), "{error:?}");
    assert!(
        error
            .message()
            .contains("The value \"invalid\" is not valid for the \"statuses\" option."),
        "{error:?}"
    );
}

#[test]
fn testBackedEnumArgumentThrowsOnInvalidValue() {
    let input = input(
        php_array!["status" => "invalid"],
        vec![
            InputArgument::simple("status", None, "")
                .expect("argument")
                .into(),
        ],
    );
    let parameter = Parameter::new("status")
        .typed(STATUS)
        .with(Argument::default());

    let error = resolve("status", &input, &parameter, &invoke()).expect_err("an exception");

    assert!(
        matches!(error, ConsoleError::InvalidArgument(_)),
        "{error:?}"
    );
}

#[test]
fn testBackedEnumOptionThrowsOnInvalidValue() {
    let input = input(
        php_array!["--status" => "invalid"],
        vec![
            InputOption::simple("status", None, None, "")
                .expect("option")
                .into(),
        ],
    );
    let mut parameter = Parameter::new("status")
        .typed(STATUS)
        .with(OptionAttribute::default());
    parameter.info = parameter.info.optional(pending());

    let error = resolve("status", &input, &parameter, &invoke()).expect_err("an exception");

    assert!(matches!(error, ConsoleError::InvalidOption(_)), "{error:?}");
}

/// The input option `statuses` with these values, or without one.
fn statuses_option(values: Option<PhpArray>) -> Input {
    input(
        values.map_or_else(PhpArray::new, |values| php_array!["--statuses" => values]),
        vec![
            InputOption::simple("statuses", None, Some(VALUE_REQUIRED | VALUE_IS_ARRAY), "")
                .expect("option")
                .into(),
        ],
    )
}

/// `/** @param list<BackedEnumTestStatus> $statuses */ array $statuses = []`.
fn statuses_parameter() -> Parameter {
    Parameter::new("statuses")
        .typed("array")
        .optional(Value::Array(PhpArray::new()))
        .documented("/** @param list<BackedEnumTestStatus> $statuses */")
        .in_file(&Arc::new(FileContext::new(NAMESPACE, &[])))
}

/// The cases of the only result, a list.
fn listed(result: &[Value]) -> Vec<String> {
    let [Value::Array(list)] = result else {
        panic!("one list: {result:?}");
    };
    cases(&list.values().cloned().collect::<Vec<_>>())
}

#[test]
fn testResolveBackedEnumListArgument() {
    let input = input(
        php_array!["statuses" => php_array!["pending", "completed"]],
        vec![
            InputArgument::simple("statuses", Some(IS_ARRAY), "")
                .expect("argument")
                .into(),
        ],
    );
    let parameter = statuses_parameter().with(Argument::default());

    let result = resolve("statuses", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(
        vec![case(STATUS, "Pending"), case(STATUS, "Completed")],
        listed(&result)
    );
}

#[test]
fn testResolveBackedEnumListOption() {
    let input = statuses_option(Some(php_array!["pending", "completed"]));
    let parameter = statuses_parameter().with(OptionAttribute::default());

    let result = resolve("statuses", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(
        vec![case(STATUS, "Pending"), case(STATUS, "Completed")],
        listed(&result)
    );
}

#[test]
fn testResolveNullableBackedEnumListOption() {
    let input = statuses_option(None);
    let parameter = Parameter::new("statuses")
        .typed("?array")
        .optional(Value::Null)
        .documented("/** @param list<BackedEnumTestStatus>|null $statuses */")
        .in_file(&Arc::new(FileContext::new(NAMESPACE, &[])))
        .with(OptionAttribute::default());

    let result = resolve("statuses", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(vec![Value::Null], result);
}

#[test]
fn testBackedEnumListOptionThrowsOnInvalidValue() {
    let input = statuses_option(Some(php_array!["pending", "invalid"]));
    let parameter = statuses_parameter().with(OptionAttribute::default());

    let error = resolve("statuses", &input, &parameter, &invoke()).expect_err("an exception");

    assert!(matches!(error, ConsoleError::InvalidOption(_)), "{error:?}");
    assert_eq!(
        "The value \"invalid\" is not valid for the \"statuses\" option. Supported values are \"pending\", \"completed\", \"failed\".",
        error.message()
    );
}

#[test]
fn testDoesNotResolveNonEnumArgument() {
    let input = input(
        php_array!["username" => "john"],
        vec![
            InputArgument::simple("username", None, "")
                .expect("argument")
                .into(),
        ],
    );
    let parameter = Parameter::new("username")
        .typed("string")
        .with(Argument::default());

    let result = resolve("username", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(Vec::<Value>::new(), result);
}

#[test]
fn testDoesNotResolveNonEnumOption() {
    let input = input(
        php_array!["--name" => "john"],
        vec![
            InputOption::simple("name", None, None, "")
                .expect("option")
                .into(),
        ],
    );
    let parameter = Parameter::new("name")
        .typed("string")
        .optional("")
        .with(OptionAttribute::default());

    let result = resolve("name", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(Vec::<Value>::new(), result);
}

#[test]
fn testDoesNotResolveWithoutAttribute() {
    let input = input(
        php_array!["status" => "pending"],
        vec![
            InputArgument::simple("status", None, "")
                .expect("argument")
                .into(),
        ],
    );
    let parameter = Parameter::new("status").typed(STATUS);

    let result = resolve("status", &input, &parameter, &closure()).expect("resolve");

    assert_eq!(Vec::<Value>::new(), result);
}

#[test]
fn testResolveIntBackedEnumArgument() {
    let input = input(
        php_array!["priority" => 1],
        vec![
            InputArgument::simple("priority", None, "")
                .expect("argument")
                .into(),
        ],
    );
    let parameter = Parameter::new("priority")
        .typed(PRIORITY)
        .with(Argument::default());

    let result = resolve("priority", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(vec![case(PRIORITY, "High")], cases(&result));
}
