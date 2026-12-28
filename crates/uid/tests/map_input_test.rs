//! The tests of `#[MapInput]` with uids, of `MapInputValueResolverTest` and
//! `InvokableCommandTest`: the console crate has no uid classes.
//!
//! Upstream: symfony/console Tests/ArgumentResolver/ValueResolver/MapInputValueResolverTest.php Tests/Command/InvokableCommandTest.php

#![expect(clippy::expect_used, reason = "a failed setup step is a test failure")]

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo};
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_uid::uid_value_resolver::UidValueResolver;
use rstest::rstest;
use symfony_console::argument_resolver::value_resolver::backed_enum_value_resolver::BackedEnumValueResolver;
use symfony_console::argument_resolver::value_resolver::builtin_type_value_resolver::BuiltinTypeValueResolver;
use symfony_console::argument_resolver::value_resolver::date_time_value_resolver::DateTimeValueResolver;
use symfony_console::argument_resolver::value_resolver::map_input_value_resolver::MapInputValueResolver;
use symfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use symfony_console::attribute::argument::Argument;
use symfony_console::attribute::interact::ClassMethod;
use symfony_console::attribute::map_input::{MapInput, register_input_class_with_methods};
use symfony_console::attribute::option::Option as OptionAttribute;
use symfony_console::attribute::reflection::reflection_member::{
    FunctionSource, Parameter, ReflectionMember,
};
use symfony_console::command::command::{Code, Command, SUCCESS};
use symfony_console::command::invokable_command::Function;
use symfony_console::exception::ConsoleError;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::InputArgument;
use symfony_console::input::input_definition::InputDefinition;
use symfony_console::input::input_option::{InputOption, VALUE_REQUIRED};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

const UUID_V7: &str = "Symfony\\Component\\Uid\\UuidV7";
const ULID: &str = "Symfony\\Component\\Uid\\Ulid";
const ID: &str = "019a4bd4-a1e5-7c3f-9d2e-2f6a8b1c3d4e";
const REF: &str = "01JBJ1H0FCGQW2YDNKD9GAV9V5";

/// `#[Argument] public $type $id; #[Option] public ?Ulid $ref = null;`,
/// and an empty `#[Interact]` method when `interactive`.
fn declare(class: &str, id: PropertyInfo, interactive: bool) {
    let reference = PropertyInfo::new("ref")
        .typed(&format!("?{ULID}"))
        .default_value(Value::Null);
    let attributes = [
        (id.name.clone(), vec![Argument::default().into()]),
        ("ref".to_owned(), vec![OptionAttribute::default().into()]),
    ];
    let info = ClassInfo::new(class).property(id).property(reference);
    let interact = || {
        ClassMethod::interact(Function::method(class, "interact", Vec::new(), |_| {
            Ok(Value::Null)
        }))
    };
    let methods = interactive.then(interact).into_iter().collect();
    register_input_class_with_methods(info, &attributes, methods);
}

fn assert_uid(object: &Value, name: &str, class: &str, expected: &str) {
    let uid = object
        .as_object()
        .and_then(|object| object.property(name.as_bytes()))
        .expect("the property");
    let uid = uid.as_object().expect("a uid");
    assert!(uid.instance_of(class), "{}", uid.class());
    let string = uid.to_php_string().expect("__toString()");
    assert_eq!(expected, string.to_string_lossy());
}

#[test]
fn testResolvesUid() {
    let class =
        "Symfony\\Component\\Console\\Tests\\ArgumentResolver\\ValueResolver\\DummyInputWithUid";
    declare(class, PropertyInfo::new("id").typed(UUID_V7), false);
    let resolver = MapInputValueResolver::new(
        Arc::new(BuiltinTypeValueResolver),
        Arc::new(BackedEnumValueResolver),
        Arc::new(DateTimeValueResolver::default()),
        None,
    )
    .with_uid_resolver(Some(Arc::new(UidValueResolver)));
    let definition = InputDefinition::new(vec![
        InputArgument::simple("id", None, "")
            .expect("argument")
            .into(),
        InputOption::simple("ref", None, Some(VALUE_REQUIRED), "")
            .expect("option")
            .into(),
    ])
    .expect("InputDefinition");
    let input =
        Input::array(php_array!["id" => ID, "--ref" => REF], Some(definition)).expect("ArrayInput");
    let parameter = Parameter::new("input")
        .typed(class)
        .with(MapInput::default());
    let source = FunctionSource {
        name: "__invoke".to_owned(),
        class: Some("class@anonymous".to_owned()),
        ..FunctionSource::default()
    };

    let result = resolver
        .resolve("input", &input, &ReflectionMember::new(&parameter, &source))
        .expect("resolve");

    assert_eq!(1, result.len());
    assert_uid(&result[0], "id", UUID_V7, ID);
    assert_uid(&result[0], "ref", ULID, REF);
}

/// `(new CommandTester($command))->execute($input, ['interactive' =>
/// true])` of a command with the code `function (#[MapInput] $class
/// $input)`.
fn execute(class: &str, input: PhpArray, check: fn(&Value)) -> Result<i64, ConsoleError> {
    UidValueResolver::register();
    let mut command = Command::new(Some("foo"), None)?;
    let parameter = Parameter::new("input")
        .typed(class)
        .with(MapInput::default());
    command.set_code(Code::from(Function::closure(
        vec![parameter],
        move |invocation| {
            check(&invocation.value(0));
            Ok(Value::Int(SUCCESS))
        },
    )));
    let options = ExecuteOptions {
        interactive: Some(true),
        ..ExecuteOptions::default()
    };
    CommandTester::new(command).execute(input, options)
}

#[test]
fn testUidOnMapInputWithInteractMethod() {
    let class = "Symfony\\Component\\Console\\Tests\\Command\\UidInteractInputDto";
    declare(class, PropertyInfo::new("id").typed(UUID_V7), true);

    let status = execute(class, php_array!["id" => ID, "--ref" => REF], |input| {
        assert_uid(input, "id", UUID_V7, ID);
        assert_uid(input, "ref", ULID, REF);
    });

    assert_eq!(SUCCESS, status.expect("execute"));
}

/// The rows with uids; the others are in the console crate.
#[rstest]
#[case::uid_option("nope")]
#[case::empty_uid_option("")]
fn testInvalidValuesOnMapInputWithInteractMethod(#[case] value: &str) {
    let class = "Symfony\\Component\\Console\\Tests\\Command\\ValueInteractInputDto";
    let number = PropertyInfo::new("number")
        .typed("?int")
        .default_value(Value::Null);
    declare(class, number, true);

    let error = execute(class, php_array!["--ref" => value], |_| {}).expect_err("an exception");

    assert_eq!(
        "Symfony\\Component\\Console\\Exception\\InvalidOptionException",
        error.class()
    );
    assert_eq!(
        "The uid for the \"--ref\" option is invalid.",
        error.message()
    );
}
