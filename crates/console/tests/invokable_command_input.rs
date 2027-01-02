//! `InvokableCommandTest`'s tests of int-backed enums, of numbers and of
//! `#[MapInput]` objects. The rows with uids are in the uid crate.
//!
//! Upstream: symfony/console Tests/Command/InvokableCommandTest.php Tests/Fixtures/ReadonlyInputDto.php Tests/Fixtures/PromotedInputDto.php

#![expect(clippy::expect_used, reason = "a failed setup step is a test failure")]

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyKind};
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::attribute::ask::Ask;
use php2rs_rustfony_console::attribute::interact::ClassMethod;
use php2rs_rustfony_console::attribute::map_input::{
    InputClassDocs, MapInput, register_documented_input_class,
};
use php2rs_rustfony_console::attribute::reflection::reflection_member::{
    MemberAttribute, Parameter,
};
use php2rs_rustfony_console::command::command::{Command, SUCCESS};
use php2rs_rustfony_console::command::invokable_command::{
    Function, INPUT_INTERFACE, Invocation, OUTPUT_INTERFACE,
};
use php2rs_rustfony_console::input::file::input_file::{INPUT_FILE_CLASS, InputFile};
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::output::null_output::NullOutput;
use php2rs_rustfony_console::output::output::BufferedOutput;
use php2rs_rustfony_console::php::{enum_cases, register_enum};
use php2rs_rustfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use rstest::rstest;

use super::invokable_command::{
    Received, STRING_ENUM, argument, case_name, command, declare_string_enum, option, receiving,
    returns_zero, run, string_enum, test_file,
};
use super::invokable_fixtures::{declare, property, set_property, text, typed};

type R = Result<(), ConsoleError>;

const NAMESPACE: &str = "Symfony\\Component\\Console\\Tests\\Command\\";
const INVALID_ARGUMENT: &str = "Symfony\\Component\\Console\\Exception\\InvalidArgumentException";
const INVALID_OPTION: &str = "Symfony\\Component\\Console\\Exception\\InvalidOptionException";
const RUNTIME: &str = "Symfony\\Component\\Console\\Exception\\RuntimeException";

/// `enum IntEnum: int { case One = 1; case Two = 2; }`.
const INT_ENUM: &str = "Symfony\\Component\\Console\\Tests\\Command\\IntEnum";

fn int_enum(name: &str) -> Value {
    register_enum(
        INT_ENUM,
        &[("One", Some(Value::Int(1))), ("Two", Some(Value::Int(2)))],
    );
    enum_cases(INT_ENUM)
        .and_then(|cases| cases.into_iter().find(|c| c.name() == name))
        .map(|case| Value::Object(case.object()))
        .expect("a case")
}

/// The names of the received enum cases.
fn received_cases(received: &Received) -> Vec<Option<String>> {
    let received = received.lock().expect("lock");
    received.iter().map(case_name).collect()
}

fn cases<const N: usize>(names: [Option<&str>; N]) -> Vec<Option<String>> {
    names.map(|name| name.map(str::to_owned)).to_vec()
}

/// `expectException($class)` and `expectExceptionMessage($message)`.
#[track_caller]
fn assert_throws<T: std::fmt::Debug>(result: Result<T, ConsoleError>, class: &str, message: &str) {
    let error = result.expect_err(message);
    assert_eq!(class, error.class(), "{}", error.message());
    assert!(error.message().contains(message), "{}", error.message());
}

fn not_int(value: &str, name: &str) -> String {
    format!("The value \"{value}\" is not valid for the {name}. Expected a value of type \"int\".")
}

fn not_a_case(value: &str, name: &str) -> String {
    format!("The value \"{value}\" is not valid for the {name}. Supported values are \"1\", \"2\".")
}

/// `static fn (#[Argument] $type $name): int => Command::SUCCESS`.
fn parameter(name: &str, ty: &str, attribute: impl Into<MemberAttribute>) -> Parameter {
    Parameter::new(name).typed(ty).with(attribute)
}

#[test]
fn testIntEnumArgument() -> R {
    let received = Received::default();
    let mut command = command(Function::closure(
        vec![
            parameter("enum", INT_ENUM, argument()),
            parameter("enumWithDefault", INT_ENUM, argument()).optional(int_enum("Two")),
            parameter("nullableEnum", &format!("?{INT_ENUM}"), argument()).optional(Value::Null),
        ],
        receiving(&received),
    ));

    run(&mut command, php_array!["enum" => "1"])?;
    assert_eq!(
        cases([Some("One"), Some("Two"), None]),
        received_cases(&received)
    );

    run(
        &mut command,
        php_array!["enum" => "01", "enum-with-default" => "1.0"],
    )?;
    assert_eq!(
        cases([Some("One"), Some("One"), None]),
        received_cases(&received)
    );
    Ok(())
}

#[rstest]
#[case::non_numeric("abc")]
#[case::empty("")]
#[case::fractional_float("1.5")]
#[case::negative_fractional_float("-1.5")]
#[case::fractional_scientific_notation("1e-1")]
#[case::unbacked_scientific_notation("1e1")]
#[case::float_max_overflow("9223372036854775807.0")]
#[case::overflow("9223372036854775808")]
#[case::negative_overflow("-9223372036854775809")]
#[case::scientific_notation_overflow("1e20")]
#[case::unknown_int("99")]
fn testIntEnumArgumentRejectsInvalidValue(#[case] value: &str) {
    int_enum("One");
    let mut command = command(Function::closure(
        vec![parameter("enum", INT_ENUM, argument())],
        returns_zero,
    ));

    assert_throws(
        run(&mut command, php_array!["enum" => value]),
        INVALID_ARGUMENT,
        &not_a_case(value, "\"enum\" argument"),
    );
}

#[test]
fn testIntEnumOption() -> R {
    let received = Received::default();
    let mut command = command(Function::closure(
        vec![
            parameter("enum", INT_ENUM, option()).optional(int_enum("Two")),
            parameter("nullableEnum", &format!("?{INT_ENUM}"), option()).optional(Value::Null),
        ],
        receiving(&received),
    ));

    run(&mut command, PhpArray::new())?;
    assert_eq!(cases([Some("Two"), None]), received_cases(&received));

    run(
        &mut command,
        php_array!["--enum" => "1.0", "--nullable-enum" => "02"],
    )?;
    assert_eq!(cases([Some("One"), Some("Two")]), received_cases(&received));
    Ok(())
}

#[rstest]
#[case::non_numeric("abc")]
#[case::empty("")]
#[case::fractional_float("1.5")]
#[case::negative_fractional_float("-1.5")]
#[case::fractional_scientific_notation("1e-1")]
#[case::unbacked_scientific_notation("1e1")]
#[case::float_max_overflow("9223372036854775807.0")]
#[case::overflow("9223372036854775808")]
#[case::negative_overflow("-9223372036854775809")]
#[case::scientific_notation_overflow("1e20")]
#[case::unknown_int("99")]
fn testIntEnumOptionRejectsInvalidValue(#[case] value: &str) {
    int_enum("One");
    let mut command = command(Function::closure(
        vec![parameter("enum", &format!("?{INT_ENUM}"), option()).optional(Value::Null)],
        returns_zero,
    ));

    assert_throws(
        run(&mut command, php_array!["--enum" => value]),
        INVALID_OPTION,
        &not_a_case(value, "\"enum\" option"),
    );
}

/// `$tester->setInputs($inputs)`, `$tester->execute($input, ['interactive'
/// => true])`; the display, its white space as single spaces.
fn execute(command: Command, input: PhpArray, inputs: &[&str]) -> Result<String, ConsoleError> {
    let mut tester = CommandTester::new(command);
    tester.set_inputs(inputs.iter().copied());
    let status = tester.execute(
        input,
        ExecuteOptions {
            interactive: Some(true),
            ..ExecuteOptions::default()
        },
    )?;
    assert_eq!(SUCCESS, status);
    let display = tester.get_display(false)?;
    Ok(display.split_whitespace().collect::<Vec<_>>().join(" "))
}

#[test]
fn testAskIntEnumArgument() -> R {
    int_enum("One");
    let received = Received::default();
    let asking = || {
        command(Function::method(
            "class@anonymous",
            "__invoke",
            vec![parameter("enum", INT_ENUM, argument()).with(Ask::new("Pick a value"))],
            receiving(&received),
        ))
    };

    execute(asking(), PhpArray::new(), &["1.0"])?;
    assert_eq!(cases([Some("One")]), received_cases(&received));

    for invalid in ["abc", "1.5", "1e1", "9223372036854775808"] {
        assert_throws(
            execute(asking(), PhpArray::new(), &[invalid]),
            INVALID_ARGUMENT,
            &not_a_case(invalid, "\"enum\" argument"),
        );
    }

    assert_throws(
        execute(asking(), PhpArray::new(), &[""]),
        RUNTIME,
        "Not enough arguments (missing: \"enum\").",
    );
    Ok(())
}

/// The class `name` with these properties, and an empty `#[Interact]`
/// method when it is `interactive`.
fn dto(
    name: &str,
    properties: Vec<(&str, &str, Option<Value>, Vec<MemberAttribute>)>,
    methods: Vec<ClassMethod>,
) -> String {
    let class = format!("{NAMESPACE}{name}");
    let properties = properties
        .into_iter()
        .map(|(name, ty, default, attributes)| {
            let mut property = typed(&class, ty, name);
            if let Some(default) = default {
                property = property.default_value(default);
            }
            (property, attributes)
        })
        .collect();
    declare(&class, properties, methods);
    class
}

/// `#[Interact] public function interact(): void`.
fn interact(class: &str, code: fn(&Value)) -> Vec<ClassMethod> {
    vec![ClassMethod::interact(Function::method(
        class,
        "interact",
        Vec::new(),
        move |invocation| {
            code(invocation.this.as_ref().expect("$this"));
            Ok(Value::Null)
        },
    ))]
}

/// `new Command('foo')` with the code `static function (#[MapInput]
/// $class $input): int`.
fn mapping(
    class: &str,
    code: impl Fn(&mut Invocation<'_>) -> Result<Value, ConsoleError> + Send + Sync + 'static,
) -> Command {
    command(Function::closure(
        vec![parameter("input", class, MapInput::default())],
        code,
    ))
}

/// The same with code that checks `$input`.
fn checking(class: &str, check: fn(&Value)) -> Command {
    mapping(class, move |invocation| {
        check(&invocation.value(0));
        Ok(Value::Int(SUCCESS))
    })
}

fn int_enum_ask_input() -> String {
    int_enum("One");
    dto(
        "IntEnumAskInputDto",
        vec![(
            "enum",
            INT_ENUM,
            None,
            vec![argument().into(), Ask::new("Pick a value").into()],
        )],
        Vec::new(),
    )
}

#[test]
fn testAskIntEnumOnMapInputRepromptsOnInvalidInput() -> R {
    let received = Received::default();
    let command = mapping(&int_enum_ask_input(), receiving(&received));
    let display = execute(command, PhpArray::new(), &["abc", "1.5", "1e1", "2"])?;

    let input = received.lock().expect("lock")[0].clone();
    assert_eq!(Some("Two".to_owned()), case_name(&property(&input, "enum")));
    for invalid in ["abc", "1.5", "1e1"] {
        let message = not_a_case(invalid, "\"enum\" argument");
        assert!(display.contains(&message), "{display}");
    }
    Ok(())
}

#[test]
fn testAskIntOnMapInputRepromptsOnInvalidInput() -> R {
    let class = dto(
        "IntAskInputDto",
        vec![(
            "count",
            "int",
            None,
            vec![argument().into(), Ask::new("Enter a count").into()],
        )],
        Vec::new(),
    );
    let max_float = "9223372036854775807.0";
    let received = Received::default();
    let command = mapping(&class, receiving(&received));
    let display = execute(command, PhpArray::new(), &["1.5", max_float, "42"])?;

    let input = received.lock().expect("lock")[0].clone();
    assert_eq!(Value::Int(42), property(&input, "count"));
    for invalid in ["1.5", max_float] {
        let message = not_int(invalid, "\"count\" argument");
        assert!(display.contains(&message), "{display}");
    }
    Ok(())
}

#[rstest]
#[case::zero("0", 0)]
#[case::positive("42", 42)]
#[case::negative("-42", -42)]
#[case::explicit_plus("+42", 42)]
#[case::leading_zeros("007", 7)]
#[case::exact_float("1.0", 1)]
#[case::exact_scientific_notation("1e3", 1000)]
#[case::leading_whitespace(" 1", 1)]
#[case::trailing_newline("1\n", 1)]
#[case::php_int_max("9223372036854775807", i64::MAX)]
#[case::php_int_min("-9223372036854775808", i64::MIN)]
fn testIntInputsAcceptLosslessNumericStrings(#[case] value: &str, #[case] expected: i64) -> R {
    let received = Received::default();
    let mut command = command(Function::closure(
        vec![
            parameter("count", "int", argument()),
            parameter("limit", "int", option()).optional(0),
            parameter("union", "bool|int", option()).optional(false),
        ],
        receiving(&received),
    ));

    run(
        &mut command,
        php_array!["count" => value, "--limit" => value, "--union" => value],
    )?;

    assert_eq!(
        vec![Value::Int(expected); 3],
        *received.lock().expect("lock")
    );
    Ok(())
}

#[rstest]
#[case::non_numeric("abc")]
#[case::empty("")]
#[case::fractional_float("1.5")]
#[case::negative_fractional_float("-1.5")]
#[case::fractional_scientific_notation("1e-1")]
#[case::float_max_overflow("9223372036854775807.0")]
#[case::overflow_scientific_notation("1e20")]
#[case::infinite_scientific_notation("1e309")]
#[case::php_int_max_plus_1("9223372036854775808")]
#[case::php_int_min_minus_1("-9223372036854775809")]
#[case::large_positive_overflow("999999999999999999999999999999")]
#[case::large_negative_overflow("-999999999999999999999999999999")]
fn testIntArgumentRejectsInvalidValue(#[case] value: &str) {
    let mut command = command(Function::closure(
        vec![parameter("count", "int", argument())],
        returns_zero,
    ));

    assert_throws(
        run(&mut command, php_array!["count" => value]),
        INVALID_ARGUMENT,
        &not_int(value, "\"count\" argument"),
    );
}

#[rstest]
#[case::non_numeric("abc")]
#[case::empty("")]
#[case::fractional_float("1.5")]
#[case::negative_fractional_float("-1.5")]
#[case::fractional_scientific_notation("1e-1")]
#[case::float_max_overflow("9223372036854775807.0")]
#[case::overflow_scientific_notation("1e20")]
#[case::infinite_scientific_notation("1e309")]
#[case::php_int_max_plus_1("9223372036854775808")]
#[case::php_int_min_minus_1("-9223372036854775809")]
#[case::large_positive_overflow("999999999999999999999999999999")]
#[case::large_negative_overflow("-999999999999999999999999999999")]
fn testIntOptionRejectsInvalidValue(#[case] value: &str) {
    let mut command = command(Function::closure(
        vec![parameter("limit", "int", option()).optional(0)],
        returns_zero,
    ));

    assert_throws(
        run(&mut command, php_array!["--limit" => value]),
        INVALID_OPTION,
        &not_int(value, "\"limit\" option"),
    );
}

#[rstest]
#[case::non_numeric("abc")]
#[case::empty("")]
#[case::fractional_float("1.5")]
#[case::negative_fractional_float("-1.5")]
#[case::fractional_scientific_notation("1e-1")]
#[case::float_max_overflow("9223372036854775807.0")]
#[case::overflow_scientific_notation("1e20")]
#[case::infinite_scientific_notation("1e309")]
#[case::php_int_max_plus_1("9223372036854775808")]
#[case::php_int_min_minus_1("-9223372036854775809")]
#[case::large_positive_overflow("999999999999999999999999999999")]
#[case::large_negative_overflow("-999999999999999999999999999999")]
fn testBoolIntOptionRejectsInvalidValue(#[case] value: &str) {
    let mut command = command(Function::closure(
        vec![parameter("limit", "bool|int", option()).optional(false)],
        returns_zero,
    ));

    assert_throws(
        run(&mut command, php_array!["--limit" => value]),
        INVALID_OPTION,
        &not_int(value, "\"limit\" option"),
    );
}

#[rstest]
#[case::argument(
    php_array!["enum" => "nope"],
    INVALID_ARGUMENT,
    "The value \"nope\" is not valid for the \"enum\" argument. Supported values are \"image\", \"video\"."
)]
#[case::option(
    php_array!["enum" => "image", "--level" => "3"],
    INVALID_OPTION,
    "The value \"3\" is not valid for the \"level\" option. Supported values are \"1\", \"2\"."
)]
#[case::non_numeric_int_backed_option(
    php_array!["enum" => "image", "--level" => "abc"],
    INVALID_OPTION,
    "The value \"abc\" is not valid for the \"level\" option. Supported values are \"1\", \"2\"."
)]
#[case::empty_option(
    php_array!["enum" => "image", "--level" => ""],
    INVALID_OPTION,
    "The value \"\" is not valid for the \"level\" option. Supported values are \"1\", \"2\"."
)]
#[case::nullable_option(
    php_array!["enum" => "image", "--kind" => "nope"],
    INVALID_OPTION,
    "The value \"nope\" is not valid for the \"kind\" option. Supported values are \"image\", \"video\"."
)]
fn testInvalidEnumOnMapInputWithInteractMethod(
    #[case] input: PhpArray,
    #[case] class: &str,
    #[case] message: &str,
) {
    declare_string_enum();
    let dto = dto(
        "EnumInteractInputDto",
        vec![
            ("enum", STRING_ENUM, None, vec![argument().into()]),
            (
                "level",
                INT_ENUM,
                Some(int_enum("One")),
                vec![option().into()],
            ),
            (
                "kind",
                &format!("?{STRING_ENUM}"),
                Some(Value::Null),
                vec![option().into()],
            ),
        ],
        interact("EnumInteractInputDto", |this| {
            if property(this, "kind").is_null() {
                set_property(this, "kind", string_enum("Video"));
            }
        }),
    );

    assert_throws(
        execute(mapping(&dto, returns_zero), input, &[]),
        class,
        message,
    );
}

#[test]
fn testInvalidEnumOnMapInputWithAskProperty() {
    let command = mapping(&int_enum_ask_input(), returns_zero);

    assert_throws(
        execute(command, php_array!["enum" => "abc"], &[]),
        INVALID_ARGUMENT,
        &not_a_case("abc", "\"enum\" argument"),
    );
}

fn date_interact_input() -> String {
    let since = (
        "since",
        "?DateTimeImmutable",
        Some(Value::Null),
        vec![option().into()],
    );
    dto(
        "DateInteractInputDto",
        vec![since],
        interact("DateInteractInputDto", |_| {}),
    )
}

#[test]
fn testInvalidDateOnMapInputWithInteractMethod() {
    let command = mapping(&date_interact_input(), returns_zero);
    let error =
        execute(command, php_array!["--since" => "garbage"], &[]).expect_err("a RuntimeException");

    assert!(error.class().ends_with("RuntimeException"), "{error:?}");
    assert_eq!(
        "Invalid date given for property \"$since\".",
        error.message()
    );
}

#[test]
fn testTimestampOnMapInputWithInteractMethod() -> R {
    let command = checking(&date_interact_input(), |input| {
        let since = date_of(&property(input, "since")).expect("a date");
        assert_eq!("2001-05-11 00:42:00", since.format("Y-m-d H:i:s"));
    });

    execute(command, php_array!["--since" => "989541720"], &[]).map(drop)
}

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");

#[test]
fn testInputFileOnMapInputWithInteractMethod() -> R {
    let class = dto(
        "InputFileInteractInputDto",
        vec![("file", INPUT_FILE_CLASS, None, vec![argument().into()])],
        interact("InputFileInteractInputDto", |_| {}),
    );
    let command = checking(&class, |input| {
        let file = property(input, "file");
        let file = InputFile::of(&file).expect("an InputFile");
        assert_eq!(FILE.as_bytes(), file.get_pathname());
    });

    execute(command, php_array!["file" => FILE], &[]).map(drop)
}

#[test]
fn testListsOnMapInputWithInteractMethod() -> R {
    const DTO: &str = "Symfony\\Component\\Console\\Tests\\Command\\ListInteractInputDto";
    declare_string_enum();
    let list = |name| typed(DTO, "array", name).default_value(Value::Array(PhpArray::new()));
    let interacted = Received::default();
    let seen = interacted.clone();
    let interact = Function::method(DTO, "interact", Vec::new(), move |invocation| {
        let this = invocation.this.clone().expect("$this");
        *seen.lock().expect("lock") = vec![property(&this, "kinds"), property(&this, "files")];
        Ok(Value::Null)
    });
    register_documented_input_class(
        ClassInfo::new(DTO)
            .property(list("kinds"))
            .property(list("files")),
        &[
            ("kinds".to_owned(), vec![option().into()]),
            ("files".to_owned(), vec![option().into()]),
        ],
        vec![ClassMethod::interact(interact)],
        &InputClassDocs {
            file: Some(test_file()),
            constructor: None,
            properties: vec![
                (
                    "kinds".to_owned(),
                    "/** @var list<StringEnum> */".to_owned(),
                ),
                ("files".to_owned(), "/** @var list<InputFile> */".to_owned()),
            ],
        },
    );

    execute(
        mapping(DTO, returns_zero),
        php_array![
            "--kinds" => php_array!["image", "video"],
            "--files" => php_array![FILE]
        ],
        &[],
    )?;

    let interacted = interacted.lock().expect("lock");
    let [Value::Array(kinds), Value::Array(files)] = interacted.as_slice() else {
        panic!("two lists: {interacted:?}");
    };
    assert_eq!(
        cases([Some("Image"), Some("Video")]),
        kinds.values().map(case_name).collect::<Vec<_>>()
    );
    assert_eq!(1, files.len());
    assert!(files.values().all(|file| InputFile::of(file).is_some()));
    Ok(())
}

/// `ValueInteractInputDto`, without its uid `$ref`.
fn value_interact_input() -> String {
    let file = format!("?{INPUT_FILE_CLASS}");
    let null = || Some(Value::Null);
    dto(
        "ValueInteractInputDto",
        vec![
            ("number", "?int", null(), vec![argument().into()]),
            (
                "label",
                "bool|string",
                Some(Value::Bool(false)),
                vec![option().into()],
            ),
            ("ratio", "?float", null(), vec![option().into()]),
            ("since", "?DateTimeImmutable", null(), vec![option().into()]),
            ("file", &file, null(), vec![option().into()]),
        ],
        interact("ValueInteractInputDto", |_| {}),
    )
}

#[test]
fn testValueLessUnionOptionOnMapInputWithInteractMethod() -> R {
    let command = checking(&value_interact_input(), |input| {
        assert_eq!(Value::Bool(true), property(input, "label"));
    });

    execute(command, php_array!["--label" => Value::Null], &[]).map(drop)
}

#[test]
fn testEmptyValuesOnMapInputWithInteractMethod() -> R {
    let command = checking(&value_interact_input(), |input| {
        assert_eq!(Value::Null, property(input, "since"));
        assert_eq!(Value::Null, property(input, "file"));
    });

    execute(command, php_array!["--since" => "", "--file" => ""], &[]).map(drop)
}

#[rstest]
#[case::int_argument(
    php_array!["number" => "abc"],
    INVALID_ARGUMENT,
    "The value \"abc\" is not valid for the \"number\" argument. Expected a value of type \"int\"."
)]
#[case::empty_int_argument(
    php_array!["number" => ""],
    INVALID_ARGUMENT,
    "The value \"\" is not valid for the \"number\" argument. Expected a value of type \"int\"."
)]
#[case::float_option(
    php_array!["--ratio" => "half"],
    INVALID_OPTION,
    "The value \"half\" is not valid for the \"ratio\" option. Expected a value of type \"float\"."
)]
fn testInvalidValuesOnMapInputWithInteractMethod(
    #[case] input: PhpArray,
    #[case] class: &str,
    #[case] message: &str,
) {
    let command = mapping(&value_interact_input(), returns_zero);

    assert_throws(execute(command, input, &[]), class, message);
}

const STATIC_ASK: &str =
    "Symfony\\Component\\Console\\Tests\\Command\\StaticAskWithInteractCommand";

/// `StaticAskWithInteractCommand::interact()`, which only an object can
/// call.
fn static_ask_methods() -> Vec<ClassMethod> {
    let interact = Function::method(
        STATIC_ASK,
        "interact",
        vec![Parameter::new("input").typed(INPUT_INTERFACE)],
        |invocation| {
            invocation.input.set_argument("name", Value::from("Bob"))?;
            Ok(Value::Null)
        },
    );
    vec![ClassMethod::interact(interact)]
}

#[test]
fn testAskWhenCodeHasNoObject() -> R {
    let parameters = || {
        vec![
            Parameter::new("output").typed(OUTPUT_INTERFACE),
            parameter("name", "string", argument()).with(Ask::new("What is your name?")),
        ]
    };
    let hello = |invocation: &mut Invocation<'_>| {
        let name = text(&invocation.value(1));
        invocation.output.write(&format!("Hello {name}"))?;
        Ok(Value::Int(SUCCESS))
    };
    let mut function = Function::closure(parameters(), hello);
    function.source.name = format!("{NAMESPACE}askName");

    for (name, code) in [
        ("static closure", Function::closure(parameters(), hello)),
        ("function", function),
        (
            "static method",
            Function::method(STATIC_ASK, "execute", parameters(), hello)
                .without_object()
                .with_methods(static_ask_methods()),
        ),
        (
            "static closure declared in a class",
            Function::method(STATIC_ASK, "{closure}", parameters(), hello)
                .without_object()
                .with_methods(static_ask_methods()),
        ),
    ] {
        let display = execute(command(code), PhpArray::new(), &["Alice"])?;
        assert!(display.ends_with("Hello Alice"), "{name}: {display}");
    }
    Ok(())
}

#[test]
fn testNumericUnionOptionIsConvertedOrRejected() -> R {
    let received = Received::default();
    let mut command = command(Function::closure(
        vec![
            parameter("limit", "bool|int", option()).optional(false),
            parameter("ratio", "bool|float", option()).optional(false),
            parameter("label", "bool|string", option()).optional(false),
        ],
        receiving(&received),
    ));
    let mut run = |argv: &[&str]| {
        let mut input = Input::argv(argv, None)?;
        command.run(&mut input, &mut NullOutput::new())
    };

    let expected: [(&[&str], [Value; 3]); 4] = [
        (&["foo"], [false, false, false].map(Value::Bool)),
        (
            &["foo", "--limit", "--ratio", "--label"],
            [true, true, true].map(Value::Bool),
        ),
        (
            &["foo", "--limit=007", "--ratio=1.5", "--label=abc"],
            [Value::Int(7), Value::Float(1.5), Value::from("abc")],
        ),
        (
            &["foo", "--limit=0", "--ratio=0.0"],
            [Value::Int(0), Value::Float(0.0), Value::Bool(false)],
        ),
    ];
    for (argv, expected) in expected {
        run(argv)?;
        assert_eq!(expected, **received.lock().expect("lock"), "{argv:?}");
    }

    for (option, message) in [
        ("--limit=abc", not_int("abc", "\"limit\" option")),
        ("--limit=", not_int("", "\"limit\" option")),
        (
            "--ratio=half",
            "The value \"half\" is not valid for the \"ratio\" option. Expected a value of type \"float\".".to_owned(),
        ),
    ] {
        assert_throws(run(&["foo", option]), INVALID_OPTION, &message);
    }
    Ok(())
}

#[test]
fn testIntUnionOptionRejectsOutOfRangeValue() -> R {
    let received = Received::default();
    let mut command = command(Function::closure(
        vec![parameter("limit", "bool|int", option()).optional(false)],
        receiving(&received),
    ));

    for (value, expected) in [("9223372036854775807", i64::MAX), ("1e3", 1000)] {
        run(&mut command, php_array!["--limit" => value])?;
        assert_eq!([Value::Int(expected)], **received.lock().expect("lock"));
    }

    assert_throws(
        run(&mut command, php_array!["--limit" => "9223372036854775808"]),
        INVALID_OPTION,
        &not_int("9223372036854775808", "\"limit\" option"),
    );
    Ok(())
}

/// `static function (OutputInterface $output, #[MapInput] $class $input)`
/// writing `$first $second`.
fn writing(class: &str, line: fn(&Value) -> String) -> Command {
    command(Function::closure(
        vec![
            Parameter::new("output").typed(OUTPUT_INTERFACE),
            parameter("input", class, MapInput::default()),
        ],
        move |invocation| {
            let line = line(&invocation.value(1));
            invocation.output.write(&line)?;
            Ok(Value::Int(0))
        },
    ))
}

#[test]
fn testMapInputWithReadonlyProperties() -> R {
    let label = (
        "label",
        "string",
        Some(Value::from("none")),
        vec![option().into()],
    );
    let nested = dto("ReadonlyNestedInputDto", vec![label], Vec::new());
    let class = format!("{NAMESPACE}ReadonlyInputDto");
    let readonly = |ty: &str, name: &str, attribute: MemberAttribute| {
        let mut property = typed(&class, ty, name);
        property.kind = PropertyKind::Readonly;
        (property, vec![attribute])
    };
    declare(
        &class,
        vec![
            readonly("string", "name", argument().into()),
            readonly(&nested, "nested", MapInput::default().into()),
        ],
        interact(&class, |this| {
            if property(this, "name").is_null() {
                set_property(this, "name", Value::from("Bob"));
            }
        }),
    );
    let mut command = writing(&class, |input| {
        let nested = property(input, "nested");
        let name = text(&property(input, "name"));
        format!("{name} {}", text(&property(&nested, "label")))
    });
    let mut output = BufferedOutput::new(None, false, None);

    let mut input = Input::array(php_array!["name" => "Alice", "--label" => "admin"], None)?;
    input.set_interactive(false);
    command.run(&mut input, &mut output)?;
    assert_eq!("Alice admin", output.fetch());

    let mut input = Input::array(php_array!["--label" => "admin"], None)?;
    command.run(&mut input, &mut output)?;
    assert_eq!("Bob admin", output.fetch());
    Ok(())
}

#[test]
fn testMapInputWithPromotedProperties() -> R {
    let class = dto(
        "PromotedInputDto",
        vec![
            (
                "name",
                "string",
                Some(Value::from("Bob")),
                vec![argument().into()],
            ),
            ("count", "int", Some(Value::Int(42)), vec![option().into()]),
        ],
        Vec::new(),
    );
    let mut command = writing(&class, |input| {
        let name = text(&property(input, "name"));
        format!("{name} {}", text(&property(input, "count")))
    });

    let definition = command.try_get_definition()?;
    assert!(!definition.get_argument("name")?.is_required());

    let mut output = BufferedOutput::new(None, false, None);
    command.run(&mut Input::array(PhpArray::new(), None)?, &mut output)?;
    assert_eq!("Bob 42", output.fetch());

    let mut input = Input::array(php_array!["name" => "Alice", "--count" => "7"], None)?;
    command.run(&mut input, &mut output)?;
    assert_eq!("Alice 7", output.fetch());
    Ok(())
}

#[rstest]
#[case::text_true("true".into(), true)]
#[case::one("1".into(), true)]
#[case::yes("yes".into(), true)]
#[case::on("on".into(), true)]
#[case::uppercase_true("TRUE".into(), true)]
#[case::text_false("false".into(), false)]
#[case::zero("0".into(), false)]
#[case::no("no".into(), false)]
#[case::off("off".into(), false)]
#[case::uppercase_false("FALSE".into(), false)]
#[case::empty("".into(), false)]
#[case::boolean_true(true.into(), true)]
#[case::boolean_false(false.into(), false)]
fn testBoolArgumentAcceptsBooleanStrings(#[case] value: Value, #[case] expected: bool) -> R {
    let received = Received::default();
    let mut command = command(Function::closure(
        vec![
            parameter("enabled", "bool", argument()),
            parameter("nullable", "?bool", argument()).optional(Value::Null),
        ],
        receiving(&received),
    ));

    run(
        &mut command,
        php_array!["enabled" => value.clone(), "nullable" => value.clone()],
    )?;
    assert_eq!(
        vec![Value::Bool(expected), Value::Bool(expected)],
        *received.lock().expect("lock")
    );

    run(&mut command, php_array!["enabled" => value])?;
    assert_eq!(
        vec![Value::Bool(expected), Value::Null],
        *received.lock().expect("lock")
    );
    Ok(())
}

fn not_bool(value: &str) -> String {
    format!(
        "The value \"{value}\" is not valid for the \"enabled\" argument. Expected a value of type \"bool\"."
    )
}

#[rstest]
#[case::word("banana")]
#[case::number("2")]
#[case::null("null")]
fn testBoolArgumentRejectsInvalidValue(#[case] value: &str) {
    let mut command = command(Function::closure(
        vec![parameter("enabled", "bool", argument())],
        returns_zero,
    ));

    assert_throws(
        run(&mut command, php_array!["enabled" => value]),
        INVALID_ARGUMENT,
        &not_bool(value),
    );
}

#[test]
fn testBoolArgumentOnMapInput() -> R {
    let class = dto(
        "BoolInputDto",
        vec![("enabled", "bool", None, vec![argument().into()])],
        Vec::new(),
    );
    let received = Received::default();
    let mut command = mapping(&class, receiving(&received));

    run(&mut command, php_array!["enabled" => "false"])?;
    let input = received.lock().expect("lock")[0].clone();
    assert_eq!(Value::Bool(false), property(&input, "enabled"));

    assert_throws(
        run(&mut command, php_array!["enabled" => "banana"]),
        INVALID_ARGUMENT,
        &not_bool("banana"),
    );
    Ok(())
}
