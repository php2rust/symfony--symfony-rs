//! Port of Symfony\Component\Console\Tests\ArgumentResolver\ValueResolver\UidValueResolverTest.php.
//!
//! The anonymous commands' `__invoke()` parameters are declared
//! ([`Parameter`]).
//!
//! Upstream: symfony/console Tests/ArgumentResolver/ValueResolver/UidValueResolverTest.php

#![expect(clippy::expect_used, reason = "a failed setup step is a test failure")]

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_uid::uid_value_resolver::UidValueResolver;
use rstest::rstest;
use symfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use symfony_console::attribute::argument::Argument;
use symfony_console::attribute::option::Option as OptionAttribute;
use symfony_console::attribute::reflection::reflection_member::{
    FunctionSource, Parameter, ReflectionMember,
};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{IS_ARRAY, InputArgument, OPTIONAL};
use symfony_console::input::input_definition::{InputDefinition, Item};
use symfony_console::input::input_option::{InputOption, VALUE_IS_ARRAY, VALUE_REQUIRED};

const UUID: &str = "Symfony\\Component\\Uid\\Uuid";
const UUID_V4: &str = "Symfony\\Component\\Uid\\UuidV4";
const ULID: &str = "Symfony\\Component\\Uid\\Ulid";

/// `new ArrayInput($parameters, new InputDefinition([$item]))`.
fn input(parameters: PhpArray, item: Item) -> Input {
    Input::array(
        parameters,
        Some(InputDefinition::new(vec![item]).expect("InputDefinition")),
    )
    .expect("ArrayInput")
}

/// `new InputArgument('id', $mode)`.
fn argument_item(name: &str, mode: Option<i64>) -> Item {
    InputArgument::simple(name, mode, "")
        .expect("InputArgument")
        .into()
}

/// `new InputOption($name, null, $mode)`.
fn option_item(name: &str, mode: i64) -> Item {
    InputOption::simple(name, None, Some(mode), "")
        .expect("InputOption")
        .into()
}

/// `iterator_to_array($resolver->resolve($name, $input, $member))` of the
/// parameter of an anonymous class's `__invoke()` (or a closure's).
fn resolve(name: &str, input: &Input, parameter: &Parameter, closure: bool) -> Result<Vec<Value>> {
    let source = FunctionSource {
        name: if closure { "{closure}" } else { "__invoke" }.to_owned(),
        class: (!closure).then(|| "class@anonymous".to_owned()),
        ..FunctionSource::default()
    };
    UidValueResolver.resolve(name, input, &ReflectionMember::new(parameter, &source))
}

/// `(string) $value`.
fn string(value: &Value) -> String {
    let text = match value {
        Value::Object(object) => object.to_php_string(),
        other => other.to_php_string(),
    };
    text.map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `$value instanceof $class`.
fn is_instance(value: &Value, class: &str) -> bool {
    matches!(value, Value::Object(object) if object.instance_of(class))
}

/// `provideUuid()`.
fn bytes(value: &[u8]) -> Value {
    Value::String(PhpString::from(value.to_vec()))
}

#[rstest]
#[case::binary(b"\x55\x0E\x84\x00\xE2\x9B\x41\xD4\xA7\x16\x44\x66\x55\x44\x00\x00")]
#[case::base_32(b"2N1T201RMV87AAE5J4CSAM8000")]
#[case::base_58(b"BWBeN28Vb7cMEx7Ym8AUzs")]
#[case::rfc_4122_9562(b"550e8400-e29b-41d4-a716-446655440000")]
fn testResolveUuidArgument(#[case] uuid: &[u8]) {
    let input = input(php_array!["id" => bytes(uuid)], argument_item("id", None));
    let parameter = Parameter::new("id").typed(UUID).with(Argument::default());

    let result = resolve("id", &input, &parameter, false).expect("resolve");

    assert_eq!(1, result.len());
    assert!(is_instance(&result[0], UUID));
    assert_eq!("550e8400-e29b-41d4-a716-446655440000", string(&result[0]));
}

#[rstest]
#[case::binary(b"\x01\x56\x3E\x3A\xB5\xD3\xD6\x76\x4C\x61\xEF\xB9\x93\x02\xBD\x5B")]
#[case::base_58(b"1AaLyDYFxmKZxXbNo18znE")]
#[case::rfc_4122_9562(b"01563e3a-b5d3-d676-4c61-efb99302bd5b")]
#[case::base_32(b"01ARZ3NDEKTSV4RRFFQ69G5FAV")]
fn testResolveUlidArgument(#[case] ulid: &[u8]) {
    let input = input(php_array!["id" => bytes(ulid)], argument_item("id", None));
    let parameter = Parameter::new("id").typed(ULID).with(Argument::default());

    let result = resolve("id", &input, &parameter, false).expect("resolve");

    assert_eq!(1, result.len());
    assert!(is_instance(&result[0], ULID));
    assert_eq!("01ARZ3NDEKTSV4RRFFQ69G5FAV", string(&result[0]));
}

#[rstest]
#[case::binary(b"\x55\x0E\x84\x00\xE2\x9B\x41\xD4\xA7\x16\x44\x66\x55\x44\x00\x00")]
#[case::base_32(b"2N1T201RMV87AAE5J4CSAM8000")]
#[case::base_58(b"BWBeN28Vb7cMEx7Ym8AUzs")]
#[case::rfc_4122_9562(b"550e8400-e29b-41d4-a716-446655440000")]
fn testResolveUuidOption(#[case] uuid: &[u8]) {
    let input = input(
        php_array!["--id" => bytes(uuid)],
        option_item("id", VALUE_REQUIRED),
    );
    let parameter = Parameter::new("id")
        .typed(&format!("?{UUID}"))
        .optional(Value::Null)
        .with(OptionAttribute::default());

    let result = resolve("id", &input, &parameter, false).expect("resolve");

    assert_eq!(1, result.len());
    assert!(is_instance(&result[0], UUID));
    assert_eq!("550e8400-e29b-41d4-a716-446655440000", string(&result[0]));
}

#[rstest]
#[case::binary(b"\x01\x56\x3E\x3A\xB5\xD3\xD6\x76\x4C\x61\xEF\xB9\x93\x02\xBD\x5B")]
#[case::base_58(b"1AaLyDYFxmKZxXbNo18znE")]
#[case::rfc_4122_9562(b"01563e3a-b5d3-d676-4c61-efb99302bd5b")]
#[case::base_32(b"01ARZ3NDEKTSV4RRFFQ69G5FAV")]
fn testResolveUlidOption(#[case] ulid: &[u8]) {
    let input = input(
        php_array!["--id" => bytes(ulid)],
        option_item("id", VALUE_REQUIRED),
    );
    let parameter = Parameter::new("id")
        .typed(&format!("?{ULID}"))
        .optional(Value::Null)
        .with(OptionAttribute::default());

    let result = resolve("id", &input, &parameter, false).expect("resolve");

    assert_eq!(1, result.len());
    assert!(is_instance(&result[0], ULID));
    assert_eq!("01ARZ3NDEKTSV4RRFFQ69G5FAV", string(&result[0]));
}

const TWO_UUIDS: [&str; 2] = [
    "550e8400-e29b-41d4-a716-446655440000",
    "6ba7b810-9dad-11d1-80b4-00c04fd430c8",
];

#[test]
fn testResolveVariadicUidArgument() {
    let input = input(
        php_array!["ids" => Value::Array(PhpArray::list(TWO_UUIDS.map(Value::from)))],
        argument_item("ids", Some(IS_ARRAY)),
    );
    let parameter = Parameter::new("ids")
        .typed(UUID)
        .variadic()
        .with(Argument::default());

    let result = resolve("ids", &input, &parameter, false).expect("resolve");

    assert_eq!(
        TWO_UUIDS.to_vec(),
        result.iter().map(string).collect::<Vec<_>>()
    );
    assert!(result.iter().all(|v| is_instance(v, UUID)));
}

#[test]
fn testResolveVariadicUidOption() {
    let input = input(
        php_array!["--ids" => Value::Array(PhpArray::list(TWO_UUIDS.map(Value::from)))],
        option_item("ids", VALUE_REQUIRED | VALUE_IS_ARRAY),
    );
    let parameter = Parameter::new("ids")
        .typed(UUID)
        .variadic()
        .with(OptionAttribute::default());

    let result = resolve("ids", &input, &parameter, false).expect("resolve");

    assert_eq!(
        TWO_UUIDS.to_vec(),
        result.iter().map(string).collect::<Vec<_>>()
    );
    assert!(result.iter().all(|v| is_instance(v, UUID)));
}

#[test]
fn testArgumentThrowsOnInvalidUid() {
    let input = input(
        php_array!["id" => "not-a-valid-uuid"],
        argument_item("id", None),
    );
    let parameter = Parameter::new("id").typed(UUID).with(Argument::default());

    let error = resolve("id", &input, &parameter, false).expect_err("an exception");

    assert!(
        matches!(error, ConsoleError::InvalidArgument(_)),
        "{error:?}"
    );
    assert_eq!(
        "The uid for the \"id\" argument is invalid.",
        error.message()
    );
}

#[test]
fn testOptionThrowsOnInvalidUid() {
    let input = input(
        php_array!["--id" => "not-a-valid-uuid"],
        option_item("id", VALUE_REQUIRED),
    );
    let parameter = Parameter::new("id")
        .typed(&format!("?{UUID}"))
        .optional(Value::Null)
        .with(OptionAttribute::default());

    let error = resolve("id", &input, &parameter, false).expect_err("an exception");

    assert!(matches!(error, ConsoleError::InvalidOption(_)), "{error:?}");
    assert_eq!(
        "The uid for the \"--id\" option is invalid.",
        error.message()
    );
}

#[test]
fn testReturnsNullWhenArgumentIsNull() {
    let input = input(
        php_array!["id" => Value::Null],
        argument_item("id", Some(OPTIONAL)),
    );
    let parameter = Parameter::new("id")
        .typed(&format!("?{UUID}"))
        .optional(Value::Null)
        .with(Argument::default());

    let result = resolve("id", &input, &parameter, false).expect("resolve");

    assert_eq!(vec![Value::Null], result);
}

#[test]
fn testDoesNotResolveNonUidType() {
    let input = input(php_array!["id" => "123"], argument_item("id", None));
    let parameter = Parameter::new("id")
        .typed("string")
        .with(Argument::default());

    let result = resolve("id", &input, &parameter, false).expect("resolve");

    assert_eq!(Vec::<Value>::new(), result);
}

#[test]
fn testDoesNotResolveWithoutAttribute() {
    let input = input(
        php_array!["id" => "550e8400-e29b-41d4-a716-446655440000"],
        argument_item("id", None),
    );
    let parameter = Parameter::new("id").typed(UUID);

    let result = resolve("id", &input, &parameter, true).expect("resolve");

    assert_eq!(Vec::<Value>::new(), result);
}

#[test]
fn testResolveSpecificUuidVersion() {
    let input = input(
        php_array!["id" => "550e8400-e29b-41d4-a716-446655440000"],
        argument_item("id", None),
    );
    let parameter = Parameter::new("id")
        .typed(UUID_V4)
        .with(Argument::default());

    let result = resolve("id", &input, &parameter, false).expect("resolve");

    assert_eq!(1, result.len());
    assert!(is_instance(&result[0], UUID_V4));
}
