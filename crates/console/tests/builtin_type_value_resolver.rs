//! Port of Symfony\Component\Console\Tests\ArgumentResolver\ValueResolver\BuiltinTypeValueResolverTest.php.
//!
//! Upstream: symfony/console Tests/ArgumentResolver/ValueResolver/BuiltinTypeValueResolverTest.php

#![expect(
    clippy::expect_used,
    reason = "a helper's failed step is a test failure"
)]

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_console::argument_resolver::value_resolver::builtin_type_value_resolver::BuiltinTypeValueResolver;
use php2rs_rustfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use php2rs_rustfony_console::attribute::argument::Argument;
use php2rs_rustfony_console::attribute::option::Option as OptionAttribute;
use php2rs_rustfony_console::attribute::reflection::reflection_member::{
    FunctionSource, Parameter, ReflectionMember,
};
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::input::input_argument::InputArgument;
use php2rs_rustfony_console::input::input_definition::Item;
use php2rs_rustfony_console::input::input_option::{
    InputOption, VALUE_IS_ARRAY, VALUE_OPTIONAL, VALUE_REQUIRED,
};

use super::resolver_support::{closure, input, invoke};

/// `DummyBackedEnum::class`.
const DUMMY_BACKED_ENUM: &str =
    "Symfony\\Component\\Console\\Tests\\ArgumentResolver\\ValueResolver\\DummyBackedEnum";

/// `$resolver->resolve($name, $input, new ReflectionMember($parameter))`.
fn resolve(
    name: &str,
    input: &Input,
    parameter: &Parameter,
    function: &FunctionSource,
) -> Vec<Value> {
    BuiltinTypeValueResolver
        .resolve(name, input, &ReflectionMember::new(parameter, function))
        .expect("resolve")
}

/// `new InputArgument($name)`.
fn argument_item(name: &str) -> Item {
    InputArgument::simple(name, None, "")
        .expect("argument")
        .into()
}

/// `new InputOption($name, mode: $mode)`.
fn option_item(name: &str, mode: Option<i64>) -> Item {
    InputOption::simple(name, None, mode, "")
        .expect("option")
        .into()
}

#[test]
fn testResolveStringArgument() {
    let input = input(
        php_array!["username" => "john"],
        vec![argument_item("username")],
    );
    let parameter = Parameter::new("username")
        .typed("string")
        .with(Argument::default());

    assert_eq!(
        vec![Value::from("john")],
        resolve("username", &input, &parameter, &invoke())
    );
}

#[test]
fn testResolveStringOption() {
    let input = input(
        php_array!["--name" => "john"],
        vec![option_item("name", None)],
    );
    let parameter = Parameter::new("name")
        .typed("string")
        .optional("")
        .with(OptionAttribute::default());

    assert_eq!(
        vec![Value::from("john")],
        resolve("name", &input, &parameter, &invoke())
    );
}

#[test]
fn testDelegatesToBackedEnumValueResolverForEnumArgument() {
    let input = input(
        php_array!["status" => "pending"],
        vec![argument_item("status")],
    );
    let parameter = Parameter::new("status")
        .typed(DUMMY_BACKED_ENUM)
        .with(Argument::default());

    // BuiltinTypeValueResolver returns empty for enums - BackedEnumValueResolver handles them
    assert_eq!(
        Vec::<Value>::new(),
        resolve("status", &input, &parameter, &invoke())
    );
}

#[test]
fn testDelegatesToBackedEnumValueResolverForEnumOption() {
    let input = input(
        php_array!["--status" => "completed"],
        vec![option_item("status", None)],
    );
    let pending = EnumCase::new(DUMMY_BACKED_ENUM, "Pending", Some(Value::from("pending")));
    let parameter = Parameter::new("status")
        .typed(DUMMY_BACKED_ENUM)
        .optional(Value::Object(pending.object()))
        .with(OptionAttribute::default());

    // BuiltinTypeValueResolver returns empty for enums - BackedEnumValueResolver handles them
    assert_eq!(
        Vec::<Value>::new(),
        resolve("status", &input, &parameter, &invoke())
    );
}

#[test]
fn testDelegatesToDateTimeValueResolverForDateTimeArgument() {
    let input = input(
        php_array!["date" => "2026-01-15"],
        vec![argument_item("date")],
    );
    let parameter = Parameter::new("date")
        .typed("DateTimeImmutable")
        .with(Argument::default());

    // BuiltinTypeValueResolver returns empty for \DateTimeInterface types - DateTimeValueResolver handles them
    assert_eq!(
        Vec::<Value>::new(),
        resolve("date", &input, &parameter, &invoke())
    );
}

#[test]
fn testDelegatesToDateTimeValueResolverForDateTimeOption() {
    let input = input(
        php_array!["--date" => "2026-01-15"],
        vec![option_item("date", Some(VALUE_REQUIRED))],
    );
    let parameter = Parameter::new("date")
        .typed("?DateTimeImmutable")
        .optional(Value::Null)
        .with(OptionAttribute::default());

    // BuiltinTypeValueResolver returns empty for \DateTimeInterface types - DateTimeValueResolver handles them
    assert_eq!(
        Vec::<Value>::new(),
        resolve("date", &input, &parameter, &invoke())
    );
}

#[test]
fn testResolveBoolOption() {
    let input = input(
        php_array!["--force" => true],
        vec![option_item("force", None)],
    );
    let parameter = Parameter::new("force")
        .typed("bool")
        .optional(false)
        .with(OptionAttribute::default());

    assert_eq!(
        vec![Value::Bool(true)],
        resolve("force", &input, &parameter, &invoke())
    );
}

#[test]
fn testResolveNullableBoolOptionWithNullValue() {
    let input = input(PhpArray::new(), vec![option_item("force", None)]);
    let parameter = Parameter::new("force")
        .typed("?bool")
        .optional(Value::Null)
        .with(OptionAttribute::default());

    assert_eq!(
        vec![Value::Bool(false)],
        resolve("force", &input, &parameter, &invoke())
    );
}

#[test]
fn testResolveArrayOption() {
    let input = input(
        php_array!["--tags" => php_array!["foo", "bar"]],
        vec![option_item("tags", Some(VALUE_IS_ARRAY | VALUE_REQUIRED))],
    );
    let parameter = Parameter::new("tags")
        .typed("array")
        .optional(Value::Array(PhpArray::new()))
        .with(OptionAttribute::default());

    assert_eq!(
        vec![Value::Array(php_array!["foo", "bar"])],
        resolve("tags", &input, &parameter, &invoke())
    );
}

#[test]
fn testResolveNullableArrayOptionWithEmptyValue() {
    let input = input(
        PhpArray::new(),
        vec![option_item("tags", Some(VALUE_IS_ARRAY | VALUE_OPTIONAL))],
    );
    let parameter = Parameter::new("tags")
        .typed("?array")
        .optional(Value::Null)
        .with(OptionAttribute::default());

    assert_eq!(
        vec![Value::Null],
        resolve("tags", &input, &parameter, &invoke())
    );
}

#[test]
fn testDoesNotResolveWithoutAttribute() {
    let input = input(
        php_array!["username" => "john"],
        vec![argument_item("username")],
    );
    let parameter = Parameter::new("username").typed("string");

    assert_eq!(
        Vec::<Value>::new(),
        resolve("username", &input, &parameter, &closure())
    );
}

#[test]
fn testResolveIntegerArgument() {
    let input = input(php_array!["count" => 42], vec![argument_item("count")]);
    let parameter = Parameter::new("count")
        .typed("int")
        .with(Argument::default());

    assert_eq!(
        vec![Value::Int(42)],
        resolve("count", &input, &parameter, &invoke())
    );
}
