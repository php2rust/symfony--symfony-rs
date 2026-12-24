//! Port of Symfony\Component\Console\Tests\ArgumentResolver\ValueResolver\VariadicValueResolverTest.php.
//!
//! Upstream: symfony/console Tests/ArgumentResolver/ValueResolver/VariadicValueResolverTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use php2rs_rustfony_console::argument_resolver::value_resolver::variadic_value_resolver::VariadicValueResolver;
use php2rs_rustfony_console::attribute::argument::Argument;
use php2rs_rustfony_console::attribute::option::Option as OptionAttribute;
use php2rs_rustfony_console::attribute::reflection::reflection_member::{
    FunctionSource, Parameter, ReflectionMember,
};
use php2rs_rustfony_console::exception::Result;
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::input::input_argument::{IS_ARRAY, InputArgument, OPTIONAL};
use php2rs_rustfony_console::input::input_option::{InputOption, VALUE_IS_ARRAY, VALUE_REQUIRED};

use super::resolver_support::{closure, input, invoke};

/// `iterator_to_array($resolver->resolve($name, $input, new
/// ReflectionMember($parameter)))`.
fn resolve(
    name: &str,
    input: &Input,
    parameter: &Parameter,
    function: &FunctionSource,
) -> Result<Vec<Value>> {
    VariadicValueResolver.resolve(name, input, &ReflectionMember::new(parameter, function))
}

/// `...$name` with `#[Argument]`.
fn variadic_argument(name: &str) -> Parameter {
    Parameter::new(name)
        .typed("string")
        .variadic()
        .with(Argument::default())
}

/// `...$name` with `#[Option]`.
fn variadic_option(name: &str) -> Parameter {
    Parameter::new(name)
        .typed("string")
        .variadic()
        .with(OptionAttribute::default())
}

#[test]
fn testResolveVariadicArgument() {
    let input = input(
        php_array!["files" => php_array!["file1.txt", "file2.txt", "file3.txt"]],
        vec![
            InputArgument::simple("files", Some(IS_ARRAY), "")
                .expect("argument")
                .into(),
        ],
    );

    let result = resolve("files", &input, &variadic_argument("files"), &invoke()).expect("resolve");

    assert_eq!(
        vec![
            Value::from("file1.txt"),
            Value::from("file2.txt"),
            Value::from("file3.txt")
        ],
        result
    );
}

#[test]
fn testResolveVariadicOption() {
    let input = input(
        php_array!["--tags" => php_array!["foo", "bar", "baz"]],
        vec![
            InputOption::simple("tags", None, Some(VALUE_IS_ARRAY | VALUE_REQUIRED), "")
                .expect("option")
                .into(),
        ],
    );

    let result = resolve("tags", &input, &variadic_option("tags"), &invoke()).expect("resolve");

    assert_eq!(
        vec![Value::from("foo"), Value::from("bar"), Value::from("baz")],
        result
    );
}

#[test]
fn testResolveEmptyVariadicArgument() {
    let input = input(
        php_array!["files" => PhpArray::new()],
        vec![
            InputArgument::simple("files", Some(IS_ARRAY | OPTIONAL), "")
                .expect("argument")
                .into(),
        ],
    );

    let result = resolve("files", &input, &variadic_argument("files"), &invoke()).expect("resolve");

    assert_eq!(Vec::<Value>::new(), result);
}

#[test]
fn testDoesNotResolveNonVariadicParameter() {
    let input = input(
        php_array!["name" => "john"],
        vec![
            InputArgument::simple("name", None, "")
                .expect("argument")
                .into(),
        ],
    );
    let parameter = Parameter::new("name")
        .typed("string")
        .with(Argument::default());

    let result = resolve("name", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(Vec::<Value>::new(), result);
}

#[test]
fn testDoesNotResolveWithoutAttribute() {
    let input = input(
        php_array!["files" => php_array!["file1.txt", "file2.txt"]],
        vec![
            InputArgument::simple("files", Some(IS_ARRAY), "")
                .expect("argument")
                .into(),
        ],
    );
    let parameter = Parameter::new("files").typed("string").variadic();

    let result = resolve("files", &input, &parameter, &closure()).expect("resolve");

    assert_eq!(Vec::<Value>::new(), result);
}

#[test]
fn testThrowsWhenArgumentValueIsNotArray() {
    let input = input(
        php_array!["files" => "single-value"],
        vec![
            InputArgument::simple("files", None, "")
                .expect("argument")
                .into(),
        ],
    );

    let error =
        resolve("files", &input, &variadic_argument("files"), &invoke()).expect_err("an exception");

    assert_eq!("InvalidArgumentException", error.class());
    assert!(
        error
            .message()
            .contains("The action argument \"...$files\" is required to be an array"),
        "{error:?}"
    );
}

#[test]
fn testThrowsWhenOptionValueIsNotArray() {
    let input = input(
        php_array!["--tags" => "single-value"],
        vec![
            InputOption::simple("tags", None, Some(VALUE_REQUIRED), "")
                .expect("option")
                .into(),
        ],
    );

    let error =
        resolve("tags", &input, &variadic_option("tags"), &invoke()).expect_err("an exception");

    assert_eq!("InvalidArgumentException", error.class());
    assert!(
        error
            .message()
            .contains("The action argument \"...$tags\" is required to be an array"),
        "{error:?}"
    );
}
