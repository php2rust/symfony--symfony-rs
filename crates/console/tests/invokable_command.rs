//! The `InvokableCommandTest` tests of `#[Argument]`, `#[Option]` and `#[Ask]`
//! parameters, the helpers and the return type, with upstream's names
//! and assertions. A closure is a declared [`Function`]: its parameters
//! as PHP declares them, and Rust code that checks what it gets.
//!
//! Upstream: symfony/console Tests/Command/InvokableCommandTest.php

#![expect(
    clippy::expect_used,
    reason = "a helper's failed step is a test failure"
)]

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_console::application::Application;
use php2rs_rustfony_console::argument_resolver::argument_resolver::ArgumentResolver;
use php2rs_rustfony_console::argument_resolver::value_resolver::service_value_resolver::ServiceValueResolver;
use php2rs_rustfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use php2rs_rustfony_console::attribute::argument::Argument;
use php2rs_rustfony_console::attribute::as_command::AsCommand;
use php2rs_rustfony_console::attribute::ask::Ask;
use php2rs_rustfony_console::attribute::interact::ClassMethod;
use php2rs_rustfony_console::attribute::map_date_time::MapDateTime;
use php2rs_rustfony_console::attribute::option::Option as OptionAttribute;
use php2rs_rustfony_console::attribute::reflection::doc_block_type_resolver::FileContext;
use php2rs_rustfony_console::attribute::reflection::reflection_member::{
    Parameter, ReflectionMember,
};
use php2rs_rustfony_console::command::command::{
    BaseCommand, Code, Command, CommandHandler, SUCCESS,
};
use php2rs_rustfony_console::command::invokable_command::{
    APPLICATION, Arg, COMMAND, CURSOR, Function, INPUT_INTERFACE, Invocation, InvokableCommand,
    OUTPUT_INTERFACE, SYMFONY_STYLE,
};
use php2rs_rustfony_console::completion::completion_input::CompletionInput;
use php2rs_rustfony_console::completion::suggestion::{CompletionSuggestions, PathSuggestion};
use php2rs_rustfony_console::exception::ConsoleError;
use php2rs_rustfony_console::input::SuggestedValues;
use php2rs_rustfony_console::input::file::input_file::INPUT_FILE_CLASS;
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::input::input_argument::InputArgument;
use php2rs_rustfony_console::input::input_option::InputOption;
use php2rs_rustfony_console::output::null_output::NullOutput;
use php2rs_rustfony_console::output::output::OutputInterface;
use php2rs_rustfony_console::php::{enum_cases, register_enum};
use php2rs_rustfony_console::tester::application_tester::{
    ApplicationTester, RunOptions as AppRunOptions,
};
use php2rs_rustfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use super::invokable_fixtures;
use super::service_value_resolver::{Factory, ServiceLocator, StdClass, returns};

/// `InvokableCommandTest::class`.
const TEST_CLASS: &str = "Symfony\\Component\\Console\\Tests\\Command\\InvokableCommandTest";

/// The test case as the object a closure is bound to (`$this`): it has
/// `getSuggestedRoles()`.
#[derive(Debug)]
struct TestCase;

impl PhpObject for TestCase {
    fn class(&self) -> &str {
        TEST_CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["getSuggestedRoles".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("getSuggestedRoles")
            .then(|| Ok(Value::Array(php_array!["ROLE_ADMIN", "ROLE_USER"])))
    }
}

/// `$this` of a non-static closure.
fn this() -> Value {
    Value::Object(Arc::new(TestCase))
}

/// `#[Argument]`.
pub fn argument() -> Argument {
    Argument::default()
}

/// `#[Option]`.
pub fn option() -> OptionAttribute {
    OptionAttribute::default()
}

/// `[self::class, 'getSuggestedRoles']`.
fn suggested_roles() -> SuggestedValues {
    SuggestedValues::list([TEST_CLASS, "getSuggestedRoles"])
}

/// `new Command('foo')` with `setCode($function)`.
pub fn command(function: Function) -> Command {
    let mut command = Command::new(Some("foo"), None).expect("new Command");
    command.set_code(Code::from(function));
    command
}

/// `$command->run(new ArrayInput($parameters), new NullOutput())`.
pub fn run(command: &mut Command, parameters: PhpArray) -> Result<i64, ConsoleError> {
    let mut input = Input::array(parameters, None)?;
    command.run(&mut input, &mut NullOutput::new())
}

/// A closure returning `0`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a command code callback returns a Result"
)]
pub fn returns_zero(_: &mut Invocation<'_>) -> Result<Value, ConsoleError> {
    Ok(Value::Int(0))
}

/// The suggested values of `$suggestions`.
fn values(suggestions: &CompletionSuggestions) -> Vec<String> {
    suggestions
        .get_value_suggestions()
        .iter()
        .map(|s| s.get_value().to_owned())
        .collect()
}

/// What a closure received, for the assertions after `run()`.
pub type Received = Arc<Mutex<Vec<Value>>>;

/// A closure that keeps its arguments' values in `received`.
pub fn receiving(
    received: &Received,
) -> impl Fn(&mut Invocation<'_>) -> Result<Value, ConsoleError> + use<> {
    let received = received.clone();
    move |invocation| {
        *received.lock().expect("lock") = invocation.arguments.iter().map(Arg::value).collect();
        Ok(Value::Int(SUCCESS))
    }
}

#[test]
fn testCommandInputArgumentDefinition() {
    let command = command(
        Function::closure(
            vec![
                Parameter::new("name")
                    .typed("string")
                    .with(Argument::named("very-first-name")),
                Parameter::new("firstName")
                    .typed("?string")
                    .with(argument()),
                Parameter::new("lastName")
                    .typed("string")
                    .optional("")
                    .with(argument()),
                Parameter::new("bio")
                    .typed("string")
                    .optional("")
                    .with(Argument::described("Short argument description")),
                Parameter::new("roles")
                    .typed("array")
                    .optional(Value::Array(php_array!["ROLE_USER"]))
                    .with(Argument::new("", "", suggested_roles())),
            ],
            returns_zero,
        )
        .bound_to(this()),
    );
    let definition = command.try_get_definition().expect("getDefinition");

    let name_input_argument = definition
        .get_argument("very-first-name")
        .expect("argument");
    assert_eq!("very-first-name", name_input_argument.get_name());
    assert!(name_input_argument.is_required());

    let last_name_input_argument = definition.get_argument("first-name").expect("argument");
    assert_eq!("first-name", last_name_input_argument.get_name());
    assert!(!last_name_input_argument.is_required());
    assert_eq!(&Value::Null, last_name_input_argument.get_default());

    let last_name_input_argument = definition.get_argument("last-name").expect("argument");
    assert_eq!("last-name", last_name_input_argument.get_name());
    assert!(!last_name_input_argument.is_required());
    assert_eq!(&Value::from(""), last_name_input_argument.get_default());

    let bio_input_argument = definition.get_argument("bio").expect("argument");
    assert_eq!("bio", bio_input_argument.get_name());
    assert!(!bio_input_argument.is_required());
    assert_eq!(
        "Short argument description",
        bio_input_argument.get_description()
    );
    assert_eq!(&Value::from(""), bio_input_argument.get_default());

    let roles_input_argument = definition.get_argument("roles").expect("argument");
    assert_eq!("roles", roles_input_argument.get_name());
    assert!(!roles_input_argument.is_required());
    assert!(roles_input_argument.is_array());
    assert_eq!(
        &Value::Array(php_array!["ROLE_USER"]),
        roles_input_argument.get_default()
    );
    assert!(roles_input_argument.has_completion());
    let mut suggestions = CompletionSuggestions::default();
    roles_input_argument
        .complete(
            &CompletionInput::from_tokens(Vec::new(), 0),
            &mut suggestions,
        )
        .expect("complete");
    assert_eq!(vec!["ROLE_ADMIN", "ROLE_USER"], values(&suggestions));
}

/// The descriptions of `#[Argument] string $bio = ''` and `#[Option]
/// string $summary = ''`, both declared with this description.
fn descriptions(description: &str) -> [String; 2] {
    let command = command(Function::closure(
        vec![
            Parameter::new("bio")
                .typed("string")
                .optional("")
                .with(Argument::described(description)),
            Parameter::new("summary")
                .typed("string")
                .optional("")
                .with(OptionAttribute::described(description)),
        ],
        returns_zero,
    ));
    let definition = command.try_get_definition().expect("getDefinition");

    [
        definition
            .get_argument("bio")
            .expect("argument")
            .get_description()
            .to_owned(),
        definition
            .get_option("summary")
            .expect("option")
            .get_description()
            .to_owned(),
    ]
}

/// The attribute has the callable's result, which the converter writes.
#[test]
fn testCommandInputDescriptionFromCallable() {
    let generate_bio_description = || "Generated bio description";

    assert_eq!(
        ["Generated bio description"; 2],
        descriptions(generate_bio_description())
    );
}

#[test]
fn testCommandInputDescriptionIsNeverResolvedAsCallable() {
    // "define" is the name of a PHP function, it must still be taken as a plain description
    assert_eq!(["define"; 2], descriptions("define"));
}

#[test]
fn testCommandInputOptionDefinition() {
    let command = command(
        Function::closure(
            vec![
                Parameter::new("timeout")
                    .typed("?int")
                    .optional(Value::Null)
                    .with(OptionAttribute::named("idle")),
                Parameter::new("type")
                    .typed("string")
                    .optional("USER_TYPE")
                    .with(option()),
                Parameter::new("verbose")
                    .typed("bool")
                    .optional(false)
                    .with(OptionAttribute::with_shortcut("v")),
                Parameter::new("groups")
                    .typed("array")
                    .optional(Value::Array(PhpArray::new()))
                    .with(OptionAttribute::described("User groups")),
                Parameter::new("roles")
                    .typed("array")
                    .optional(Value::Array(php_array!["ROLE_USER"]))
                    .with(OptionAttribute::new("", "", &[], suggested_roles())),
                Parameter::new("opt")
                    .typed("string|bool")
                    .optional(false)
                    .with(option()),
                Parameter::new("old")
                    .typed("bool")
                    .optional(false)
                    .with(option().deprecated()),
                Parameter::new("secret")
                    .typed("?string")
                    .optional(Value::Null)
                    .with(option().hidden()),
            ],
            returns_zero,
        )
        .bound_to(this()),
    );
    let definition = command.try_get_definition().expect("getDefinition");

    let timeout_input_option = definition.get_option("idle").expect("option");
    assert_eq!("idle", timeout_input_option.get_name());
    assert_eq!(None, timeout_input_option.get_shortcut());
    assert!(timeout_input_option.is_value_required());
    assert!(!timeout_input_option.is_value_optional());
    assert!(!timeout_input_option.is_negatable());
    assert_eq!(&Value::Null, timeout_input_option.get_default());

    let type_input_option = definition.get_option("type").expect("option");
    assert_eq!("type", type_input_option.get_name());
    assert!(type_input_option.is_value_required());
    assert!(!type_input_option.is_negatable());
    assert_eq!(&Value::from("USER_TYPE"), type_input_option.get_default());

    let verbose_input_option = definition.get_option("verbose").expect("option");
    assert_eq!("verbose", verbose_input_option.get_name());
    assert_eq!(Some("v"), verbose_input_option.get_shortcut());
    assert!(!verbose_input_option.is_value_required());
    assert!(!verbose_input_option.is_value_optional());
    assert!(!verbose_input_option.is_negatable());
    assert_eq!(&Value::Bool(false), verbose_input_option.get_default());

    let groups_input_option = definition.get_option("groups").expect("option");
    assert_eq!("groups", groups_input_option.get_name());
    assert!(groups_input_option.is_array());
    assert_eq!("User groups", groups_input_option.get_description());
    assert!(!groups_input_option.is_negatable());
    assert_eq!(
        &Value::Array(PhpArray::new()),
        groups_input_option.get_default()
    );

    let roles_input_option = definition.get_option("roles").expect("option");
    assert_eq!("roles", roles_input_option.get_name());
    assert!(roles_input_option.is_value_required());
    assert!(!roles_input_option.is_negatable());
    assert!(roles_input_option.is_array());
    assert_eq!(
        &Value::Array(php_array!["ROLE_USER"]),
        roles_input_option.get_default()
    );
    assert!(roles_input_option.has_completion());
    let mut suggestions = CompletionSuggestions::default();
    roles_input_option
        .complete(
            &CompletionInput::from_tokens(Vec::new(), 0),
            &mut suggestions,
        )
        .expect("complete");
    assert_eq!(vec!["ROLE_ADMIN", "ROLE_USER"], values(&suggestions));

    let opt_input_option = definition.get_option("opt").expect("option");
    assert_eq!("opt", opt_input_option.get_name());
    assert_eq!(None, opt_input_option.get_shortcut());
    assert!(!opt_input_option.is_value_required());
    assert!(opt_input_option.is_value_optional());
    assert!(!opt_input_option.is_negatable());
    assert_eq!(&Value::Bool(false), opt_input_option.get_default());

    let old_input_option = definition.get_option("old").expect("option");
    assert!(old_input_option.is_deprecated());
    assert!(!old_input_option.is_hidden());

    let secret_input_option = definition.get_option("secret").expect("option");
    assert!(!secret_input_option.is_deprecated());
    assert!(secret_input_option.is_hidden());
}

/// The namespace of the test file and its import of `InputFile`.
pub fn test_file() -> Arc<FileContext> {
    Arc::new(FileContext::new(
        "Symfony\\Component\\Console\\Tests\\Command",
        &[INPUT_FILE_CLASS],
    ))
}

/// `$type $name` with this `@param`, and a default value or none.
fn documented(name: &str, ty: &str, default: Option<Value>, doc_type: &str) -> Parameter {
    let mut parameter = Parameter::new(name)
        .typed(ty)
        .documented(&format!("/** @param {doc_type} ${name} */"))
        .in_file(&test_file());
    if let Some(default) = default {
        parameter = parameter.optional(default);
    }
    parameter
}

fn empty_list() -> Value {
    Value::Array(PhpArray::new())
}

/// The names of the cases of a list.
fn case_names(list: &Value) -> Vec<Option<String>> {
    let Value::Array(list) = list else {
        panic!("a list: {list:?}");
    };
    list.values().map(case_name).collect()
}

/// `$input->complete(CompletionInput::fromTokens([], 0), $suggestions)`.
fn completed(input: &dyn Completable) -> CompletionSuggestions {
    let mut suggestions = CompletionSuggestions::default();
    input
        .complete_into(
            &CompletionInput::from_tokens(Vec::new(), 0),
            &mut suggestions,
        )
        .expect("complete");
    suggestions
}

/// `complete()` of an argument and of an option.
trait Completable {
    fn complete_into(
        &self,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<(), ConsoleError>;
}

impl Completable for InputArgument {
    fn complete_into(
        &self,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<(), ConsoleError> {
        self.complete(input, suggestions)
    }
}

impl Completable for InputOption {
    fn complete_into(
        &self,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<(), ConsoleError> {
        self.complete(input, suggestions)
    }
}

#[test]
fn testEnumListArgument() {
    declare_string_enum();
    let received = Received::default();
    let mut command = command(Function::closure(
        vec![documented("enums", "array", Some(empty_list()), "list<StringEnum>").with(argument())],
        receiving(&received),
    ));
    let definition = command.try_get_definition().expect("getDefinition").clone();

    let enums_input_argument = definition.get_argument("enums").expect("argument");
    assert!(!enums_input_argument.is_required());
    assert!(enums_input_argument.is_array());
    assert_eq!(&empty_list(), enums_input_argument.get_default());
    assert!(enums_input_argument.has_completion());
    assert_eq!(
        vec!["image", "video"],
        values(&completed(enums_input_argument))
    );

    run(
        &mut command,
        php_array!["enums" => php_array!["image", "video"]],
    )
    .expect("run");
    assert_eq!(
        vec![Some("Image".to_owned()), Some("Video".to_owned())],
        case_names(&received.lock().expect("lock")[0])
    );

    let error = run(&mut command, php_array!["enums" => php_array!["incorrect"]])
        .expect_err("an exception");
    assert!(
        matches!(error, ConsoleError::InvalidArgument(_)),
        "{error:?}"
    );
    assert_eq!(
        "The value \"incorrect\" is not valid for the \"enums\" argument. Supported values are \"image\", \"video\".",
        error.message()
    );
}

#[test]
fn testEnumListOption() {
    declare_string_enum();
    let received = Received::default();
    let nullable = Some(Value::Null);
    let mut command = command(Function::closure(
        vec![
            documented("enums", "array", Some(empty_list()), "list<StringEnum>").with(option()),
            documented("nullableEnums", "?array", nullable, "list<StringEnum>|null").with(option()),
        ],
        receiving(&received),
    ));
    let definition = command.try_get_definition().expect("getDefinition").clone();

    let enums_input_option = definition.get_option("enums").expect("option");
    assert!(enums_input_option.is_value_required());
    assert!(enums_input_option.is_array());
    assert_eq!(&empty_list(), enums_input_option.get_default());
    assert!(enums_input_option.has_completion());

    let nullable_enums_input_option = definition.get_option("nullable-enums").expect("option");
    assert!(nullable_enums_input_option.is_array());
    assert_eq!(&empty_list(), nullable_enums_input_option.get_default());

    assert_eq!(
        vec!["image", "video"],
        values(&completed(enums_input_option))
    );

    run(
        &mut command,
        php_array!["--enums" => php_array!["image", "video"]],
    )
    .expect("run");
    {
        let received = received.lock().expect("lock");
        assert_eq!(
            vec![Some("Image".to_owned()), Some("Video".to_owned())],
            case_names(&received[0])
        );
        assert_eq!(Value::Null, received[1]);
    }

    let error = run(
        &mut command,
        php_array!["--enums" => php_array!["incorrect"]],
    )
    .expect_err("an exception");
    assert!(matches!(error, ConsoleError::InvalidOption(_)), "{error:?}");
    assert_eq!(
        "The value \"incorrect\" is not valid for the \"enums\" option. Supported values are \"image\", \"video\".",
        error.message()
    );
}

#[test]
fn testEnumInputsListTheirCasesInTheirDescription() {
    declare_string_enum();
    let nullable = format!("?{STRING_ENUM}");
    let command = command(Function::closure(
        vec![
            Parameter::new("enum")
                .typed(STRING_ENUM)
                .with(Argument::described("The type")),
            documented("enumList", "array", Some(empty_list()), "list<StringEnum>")
                .with(argument()),
            Parameter::new("otherEnum")
                .typed(STRING_ENUM)
                .optional(string_enum("Image"))
                .with(OptionAttribute::described("The other type")),
            Parameter::new("suggestedEnum")
                .typed(&nullable)
                .optional(Value::Null)
                .with(OptionAttribute::new(
                    "",
                    "",
                    &[],
                    SuggestedValues::list(["video"]),
                )),
            Parameter::new("enums")
                .typed(STRING_ENUM)
                .variadic()
                .with(option()),
        ],
        returns_zero,
    ));

    let definition = command.try_get_definition().expect("getDefinition");
    for (name, description) in [
        ("enum", "The type [possible values: image, video]"),
        ("enum-list", "[possible values: image, video]"),
    ] {
        let input_argument = definition.get_argument(name).expect("argument");
        assert_eq!(description, input_argument.get_description());
    }
    for (name, description) in [
        (
            "other-enum",
            "The other type [possible values: image, video]",
        ),
        ("suggested-enum", "[possible values: image, video]"),
        ("enums", "[possible values: image, video]"),
    ] {
        let input_option = definition.get_option(name).expect("option");
        assert_eq!(description, input_option.get_description());
    }

    let suggested = definition.get_option("suggested-enum").expect("option");
    assert_eq!(vec!["video"], values(&completed(suggested)));
}

#[test]
fn testInputFileInputsCompletePaths() {
    let nullable = format!("?{INPUT_FILE_CLASS}");
    let command = command(Function::closure(
        vec![
            Parameter::new("file")
                .typed(INPUT_FILE_CLASS)
                .with(argument()),
            documented("files", "array", Some(empty_list()), "list<InputFile>").with(argument()),
            Parameter::new("config")
                .typed(&nullable)
                .optional(Value::Null)
                .with(option()),
            Parameter::new("source")
                .typed(&nullable)
                .optional(Value::Null)
                .with(OptionAttribute::new(
                    "",
                    "",
                    &[],
                    SuggestedValues::list(["-"]),
                )),
            Parameter::new("includes")
                .typed(INPUT_FILE_CLASS)
                .variadic()
                .with(option()),
        ],
        returns_zero,
    ));

    let definition = command.try_get_definition().expect("getDefinition");
    let argument = |name| -> &dyn Completable { definition.get_argument(name).expect("argument") };
    let option = |name| -> &dyn Completable { definition.get_option(name).expect("option") };
    for input in [
        argument("file"),
        argument("files"),
        option("config"),
        option("includes"),
    ] {
        let suggestions = completed(input);
        assert_eq!(
            Some(PathSuggestion::Paths),
            suggestions.get_path_suggestion()
        );
        assert_eq!(Vec::<String>::new(), values(&suggestions));
    }

    let suggestions = completed(option("source"));
    assert_eq!(None, suggestions.get_path_suggestion());
    assert_eq!(vec!["-"], values(&suggestions));
}

#[test]
fn testNumericArgumentIsConvertedOrRejected() {
    let received = Received::default();
    let mut command = command(Function::closure(
        vec![
            Parameter::new("count").typed("int").with(argument()),
            Parameter::new("ratio")
                .typed("float")
                .optional(1.0)
                .with(argument()),
        ],
        receiving(&received),
    ));

    run(&mut command, php_array!["count" => "3", "ratio" => "1.5"]).expect("run");

    assert_eq!(
        vec![Value::Int(3), Value::Float(1.5)],
        *received.lock().expect("lock")
    );

    run(&mut command, php_array!["count" => "007", "ratio" => "1e3"]).expect("run");

    assert_eq!(
        vec![Value::Int(7), Value::Float(1000.0)],
        *received.lock().expect("lock")
    );

    let error = run(&mut command, php_array!["count" => "abc"]).expect_err("an exception");
    assert!(
        matches!(error, ConsoleError::InvalidArgument(_)),
        "{error:?}"
    );
    assert_eq!(
        "The value \"abc\" is not valid for the \"count\" argument. Expected a value of type \"int\".",
        error.message()
    );
}

#[test]
fn testNumericOptionIsConvertedOrRejected() {
    let received = Received::default();
    let mut command = command(Function::closure(
        vec![
            Parameter::new("ratio")
                .typed("float")
                .optional(1.0)
                .with(option()),
        ],
        receiving(&received),
    ));

    run(&mut command, php_array!["--ratio" => "1.5"]).expect("run");

    assert_eq!(vec![Value::Float(1.5)], *received.lock().expect("lock"));

    let error = run(&mut command, php_array!["--ratio" => "half"]).expect_err("an exception");
    assert!(matches!(error, ConsoleError::InvalidOption(_)), "{error:?}");
    assert_eq!(
        "The value \"half\" is not valid for the \"ratio\" option. Expected a value of type \"float\".",
        error.message()
    );
}

#[test]
fn testInvalidReturnType() {
    let mut command = command(Function::method(
        "class@anonymous",
        "__invoke",
        Vec::new(),
        |_| Ok(Value::Null),
    ));

    let error = run(&mut command, PhpArray::new()).expect_err("an exception");
    assert_eq!("TypeError", error.class());
    assert_eq!(
        "The command \"foo\" must return an integer value in the \"__invoke\" method, but \"null\" was returned.",
        error.message()
    );
}

/// `provideInputArguments()`.
fn provide_input_arguments() -> Vec<(&'static str, PhpArray, [Value; 4])> {
    vec![
        (
            "required & defaults",
            php_array!["a" => "x"],
            [
                Value::from("x"),
                Value::Null,
                Value::from(""),
                Value::Array(PhpArray::new()),
            ],
        ),
        (
            "required & with-value",
            php_array!["a" => "x", "b" => "y", "c" => "z", "d" => php_array!["d"]],
            [
                Value::from("x"),
                Value::from("y"),
                Value::from("z"),
                Value::Array(php_array!["d"]),
            ],
        ),
        (
            "required & without-value",
            php_array!["a" => "x", "b" => Value::Null, "c" => Value::Null, "d" => Value::Null],
            [
                Value::from("x"),
                Value::Null,
                Value::from(""),
                Value::Array(PhpArray::new()),
            ],
        ),
    ]
}

#[test]
fn testInputArguments() {
    for (name, parameters, expected) in provide_input_arguments() {
        let received = Received::default();
        let mut command = command(
            Function::closure(
                vec![
                    Parameter::new("a").typed("string").with(argument()),
                    Parameter::new("b").typed("?string").with(argument()),
                    Parameter::new("c")
                        .typed("string")
                        .optional("")
                        .with(argument()),
                    Parameter::new("d")
                        .typed("array")
                        .optional(Value::Array(PhpArray::new()))
                        .with(argument()),
                ],
                receiving(&received),
            )
            .bound_to(this()),
        );

        run(&mut command, parameters).expect("run");

        assert_eq!(expected.to_vec(), *received.lock().expect("lock"), "{name}");
    }
}

/// `provideBinaryInputOptions()`.
fn provide_binary_input_options() -> Vec<(&'static str, PhpArray, [Value; 3])> {
    vec![
        (
            "defaults",
            PhpArray::new(),
            [Value::Bool(true), Value::Bool(false), Value::Null],
        ),
        (
            "positive",
            php_array!["--a" => Value::Null, "--b" => Value::Null, "--c" => Value::Null],
            [Value::Bool(true), Value::Bool(true), Value::Bool(true)],
        ),
        (
            "negative",
            php_array!["--no-a" => Value::Null, "--no-c" => Value::Null],
            [Value::Bool(false), Value::Bool(false), Value::Bool(false)],
        ),
    ]
}

#[test]
fn testBinaryInputOptions() {
    for (name, parameters, expected) in provide_binary_input_options() {
        let received = Received::default();
        let mut command = command(
            Function::closure(
                vec![
                    Parameter::new("a")
                        .typed("bool")
                        .optional(true)
                        .with(option()),
                    Parameter::new("b")
                        .typed("bool")
                        .optional(false)
                        .with(option()),
                    Parameter::new("c")
                        .typed("?bool")
                        .optional(Value::Null)
                        .with(option()),
                ],
                receiving(&received),
            )
            .bound_to(this()),
        );

        run(&mut command, parameters).expect("run");

        assert_eq!(expected.to_vec(), *received.lock().expect("lock"), "{name}");
    }
}

/// `provideNonBinaryInputOptions()`.
fn provide_non_binary_input_options() -> Vec<(&'static str, PhpArray, [Value; 12])> {
    vec![
        (
            "defaults",
            PhpArray::new(),
            [
                Value::from(""),
                Value::Array(PhpArray::new()),
                Value::Array(php_array!["a", "b"]),
                Value::Bool(false),
                Value::Null,
                Value::Null,
                Value::Int(0),
                Value::Null,
                Value::Float(0.0),
                Value::Null,
                Value::Bool(false),
                Value::Bool(false),
            ],
        ),
        (
            "with-value",
            php_array![
                "--a" => "x",
                "--b" => php_array!["z"],
                "--c" => php_array!["c", "d"],
                "--d" => "v",
                "--e" => "w",
                "--f" => php_array!["q"],
                "--g" => 1,
                "--h" => 2,
                "--i" => 3.1,
                "--j" => 4.2,
                "--k" => 5,
                "--l" => 6.3,
            ],
            [
                Value::from("x"),
                Value::Array(php_array!["z"]),
                Value::Array(php_array!["c", "d"]),
                Value::from("v"),
                Value::from("w"),
                Value::Array(php_array!["q"]),
                Value::Int(1),
                Value::Int(2),
                Value::Float(3.1),
                Value::Float(4.2),
                Value::Int(5),
                Value::Float(6.3),
            ],
        ),
        (
            "without-value",
            php_array!["--d" => Value::Null, "--k" => Value::Null, "--l" => Value::Null],
            [
                Value::from(""),
                Value::Array(PhpArray::new()),
                Value::Array(php_array!["a", "b"]),
                Value::Bool(true),
                Value::Null,
                Value::Null,
                Value::Int(0),
                Value::Null,
                Value::Float(0.0),
                Value::Null,
                Value::Bool(true),
                Value::Bool(true),
            ],
        ),
    ]
}

#[test]
fn testNonBinaryInputOptions() {
    for (name, parameters, expected) in provide_non_binary_input_options() {
        let received = Received::default();
        let mut command = command(
            Function::closure(
                vec![
                    Parameter::new("a")
                        .typed("string")
                        .optional("")
                        .with(option()),
                    Parameter::new("b")
                        .typed("array")
                        .optional(Value::Array(PhpArray::new()))
                        .with(option()),
                    Parameter::new("c")
                        .typed("array")
                        .optional(Value::Array(php_array!["a", "b"]))
                        .with(option()),
                    Parameter::new("d")
                        .typed("bool|string")
                        .optional(false)
                        .with(option()),
                    Parameter::new("e")
                        .typed("?string")
                        .optional(Value::Null)
                        .with(option()),
                    Parameter::new("f")
                        .typed("?array")
                        .optional(Value::Null)
                        .with(option()),
                    Parameter::new("g").typed("int").optional(0).with(option()),
                    Parameter::new("h")
                        .typed("?int")
                        .optional(Value::Null)
                        .with(option()),
                    Parameter::new("i")
                        .typed("float")
                        .optional(0.0)
                        .with(option()),
                    Parameter::new("j")
                        .typed("?float")
                        .optional(Value::Null)
                        .with(option()),
                    Parameter::new("k")
                        .typed("bool|int")
                        .optional(false)
                        .with(option()),
                    Parameter::new("l")
                        .typed("bool|float")
                        .optional(false)
                        .with(option()),
                ],
                receiving(&received),
            )
            .bound_to(this()),
        );

        run(&mut command, parameters).expect("run");

        assert_eq!(expected.to_vec(), *received.lock().expect("lock"), "{name}");
    }
}

/// `provideInvalidOptionDefinitions()`.
fn provide_invalid_option_definitions() -> Vec<(&'static str, Parameter)> {
    vec![
        ("no-default", Parameter::new("a").typed("string")),
        (
            "nullable-bool-default-true",
            Parameter::new("a").typed("?bool").optional(true),
        ),
        (
            "nullable-bool-default-false",
            Parameter::new("a").typed("?bool").optional(false),
        ),
        (
            "invalid-union-type",
            Parameter::new("a").typed("array|bool").optional(false),
        ),
        (
            "union-type-cannot-allow-null",
            Parameter::new("a")
                .typed("string|bool|null")
                .optional(Value::Null),
        ),
        (
            "union-type-default-true",
            Parameter::new("a").typed("string|bool").optional(true),
        ),
        (
            "union-type-default-string",
            Parameter::new("a").typed("string|bool").optional("foo"),
        ),
        (
            "nullable-string-not-null-default",
            Parameter::new("a").typed("?string").optional("foo"),
        ),
        (
            "nullable-array-not-null-default",
            Parameter::new("a")
                .typed("?array")
                .optional(Value::Array(PhpArray::new())),
        ),
    ]
}

#[test]
fn testInvalidOptionDefinition() {
    for (name, parameter) in provide_invalid_option_definitions() {
        let command = command(Function::closure(vec![parameter.with(option())], |_| {
            Ok(Value::Null)
        }));

        let error = command.try_get_definition().expect_err(name);
        assert!(matches!(error, ConsoleError::Logic(_)), "{name}: {error:?}");
    }
}

#[test]
fn testInvalidRequiredValueOptionEvenWithDefault() {
    let mut command = command(Function::closure(
        vec![
            Parameter::new("a")
                .typed("string")
                .optional("a")
                .with(option()),
        ],
        |_| Ok(Value::Null),
    ));

    let error = run(&mut command, php_array!["--a" => Value::Null]).expect_err("an exception");
    assert!(matches!(error, ConsoleError::InvalidOption(_)), "{error:?}");
    assert_eq!("The \"--a\" option requires a value.", error.message());
}

#[test]
fn testHelpersInjection() {
    let mut command = Command::new(Some("foo"), None).expect("new Command");
    let application = Application::new("UNKNOWN", "UNKNOWN");
    command.set_application(Some(application.handle().clone()));
    let called = Arc::new(Mutex::new(0));
    let counter = called.clone();
    command.set_code(Code::from(
        Function::closure(
            vec![
                Parameter::new("input").typed(INPUT_INTERFACE),
                Parameter::new("output").typed(OUTPUT_INTERFACE),
                Parameter::new("cursor").typed(CURSOR),
                Parameter::new("io").typed(SYMFONY_STYLE),
                Parameter::new("application").typed(APPLICATION),
                Parameter::new("command").typed(COMMAND),
            ],
            move |invocation| {
                assert!(matches!(
                    invocation.arguments.as_slice(),
                    [
                        Arg::Input,
                        Arg::Output,
                        Arg::Cursor,
                        Arg::Style,
                        Arg::Application,
                        Arg::Command
                    ]
                ));
                *counter.lock().expect("lock") += 1;
                Ok(Value::Int(0))
            },
        )
        .bound_to(this()),
    ));

    run(&mut command, PhpArray::new()).expect("run");
    assert_eq!(1, *called.lock().expect("lock"));
}

#[test]
fn testNullableHelpersInjection() {
    let mut application = Application::new("UNKNOWN", "UNKNOWN");
    let handle = application.handle().clone();

    let mut command = Command::new(Some("foo"), None).expect("new Command");
    command.set_code(Code::from(Function::closure(
        vec![
            Parameter::new("input").typed(&format!("?{INPUT_INTERFACE}")),
            Parameter::new("output").typed(&format!("?{OUTPUT_INTERFACE}")),
            Parameter::new("cursor").typed(&format!("?{CURSOR}")),
            Parameter::new("io").typed(&format!("?{SYMFONY_STYLE}")),
            Parameter::new("app").typed(&format!("?{APPLICATION}")),
            Parameter::new("cmd").typed(&format!("?{COMMAND}")),
            Parameter::new("name")
                .typed("?string")
                .optional(Value::Null)
                .with(argument()),
            Parameter::new("format")
                .typed("?string")
                .optional(Value::Null)
                .with(option()),
        ],
        move |invocation| {
            assert!(matches!(
                &invocation.arguments[..6],
                [
                    Arg::Input,
                    Arg::Output,
                    Arg::Cursor,
                    Arg::Style,
                    Arg::Application,
                    Arg::Command
                ]
            ));
            assert!(
                invocation
                    .application
                    .as_ref()
                    .is_some_and(|app| *app == handle)
            );
            assert_eq!(Some("foo"), invocation.command.get_name());
            assert_eq!(Value::from("test"), invocation.value(6));
            assert_eq!(Value::from("json"), invocation.value(7));

            Ok(Value::Int(0))
        },
    )));

    let command = application
        .add_command(command)
        .expect("addCommand")
        .expect("command");

    let mut tester = CommandTester::new(command);
    tester
        .execute(
            php_array!["name" => "test", "--format" => "json"],
            ExecuteOptions::default(),
        )
        .expect("execute");

    // assertCommandIsSuccessful()
    assert_eq!(Ok(0), tester.get_status_code());
}

#[test]
fn testNullableApplicationInjectionWithoutApplication() {
    let command = command(Function::closure(
        vec![
            Parameter::new("app").typed(&format!("?{APPLICATION}")),
            Parameter::new("name")
                .typed("?string")
                .optional(Value::Null)
                .with(argument()),
            Parameter::new("format")
                .typed("?string")
                .optional(Value::Null)
                .with(option()),
        ],
        |invocation| {
            assert!(matches!(invocation.arguments[0], Arg::Application));
            assert!(invocation.application.is_none());
            assert_eq!(Value::from("test"), invocation.value(1));
            assert_eq!(Value::from("json"), invocation.value(2));

            Ok(Value::Int(0))
        },
    ));

    let mut tester = CommandTester::new(command);
    tester
        .execute(
            php_array!["name" => "test", "--format" => "json"],
            ExecuteOptions::default(),
        )
        .expect("execute");

    // assertCommandIsSuccessful()
    assert_eq!(Ok(0), tester.get_status_code());
}

/// `StringEnum::class`.
pub const STRING_ENUM: &str = "Symfony\\Component\\Console\\Tests\\Command\\StringEnum";

/// `enum StringEnum: string { case Image = 'image'; case Video = 'video'; }`.
pub fn declare_string_enum() {
    register_enum(
        STRING_ENUM,
        &[
            ("Image", Some(Value::from("image"))),
            ("Video", Some(Value::from("video"))),
        ],
    );
}

/// `StringEnum::$name`.
pub fn string_enum(name: &str) -> Value {
    declare_string_enum();
    enum_cases(STRING_ENUM)
        .and_then(|cases| cases.into_iter().find(|c| c.name() == name))
        .map(|case| Value::Object(case.object()))
        .expect("a case")
}

/// The case name of an enum value, `null` for another value.
pub fn case_name(value: &Value) -> Option<String> {
    let Value::Object(object) = value else {
        return None;
    };
    object
        .properties()
        .get(&php2rs_compatibility_tools::value::Key::from("name"))
        .and_then(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned())
}

/// `Assert::assertSame(StringEnum::Image, $enum)`,
/// `Assert::assertSame(StringEnum::Image, $enumWithDefault)` and
/// `Assert::assertNull($nullableEnum)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a command code callback returns a Result"
)]
fn assert_image_image_null(invocation: &mut Invocation<'_>) -> Result<Value, ConsoleError> {
    assert_eq!(Some("Image".to_owned()), case_name(&invocation.value(0)));
    assert_eq!(Some("Image".to_owned()), case_name(&invocation.value(1)));
    assert_eq!(Value::Null, invocation.value(2));

    Ok(Value::Int(0))
}

#[test]
fn testEnumArgument() {
    declare_string_enum();
    let mut command = command(Function::closure(
        vec![
            Parameter::new("enum").typed(STRING_ENUM).with(argument()),
            Parameter::new("enumWithDefault")
                .typed(STRING_ENUM)
                .optional(string_enum("Image"))
                .with(argument()),
            Parameter::new("nullableEnum")
                .typed(&format!("?{STRING_ENUM}"))
                .optional(Value::Null)
                .with(argument()),
        ],
        assert_image_image_null,
    ));
    let definition = command.try_get_definition().expect("getDefinition").clone();

    let enum_input_argument = definition.get_argument("enum").expect("argument");
    assert!(enum_input_argument.is_required());
    assert_eq!(&Value::Null, enum_input_argument.get_default());
    assert!(enum_input_argument.has_completion());

    let enum_with_default_input_argument = definition
        .get_argument("enum-with-default")
        .expect("argument");
    assert!(!enum_with_default_input_argument.is_required());
    assert_eq!(
        &Value::from("image"),
        enum_with_default_input_argument.get_default()
    );
    assert!(enum_with_default_input_argument.has_completion());

    let nullable_enum_input_argument = definition.get_argument("nullable-enum").expect("argument");
    assert!(!nullable_enum_input_argument.is_required());
    assert_eq!(&Value::Null, nullable_enum_input_argument.get_default());
    assert!(nullable_enum_input_argument.has_completion());

    let mut suggestions = CompletionSuggestions::default();
    enum_input_argument
        .complete(
            &CompletionInput::from_tokens(Vec::new(), 0),
            &mut suggestions,
        )
        .expect("complete");
    assert_eq!(vec!["image", "video"], values(&suggestions));

    run(&mut command, php_array!["enum" => "image"]).expect("run");

    let error = run(&mut command, php_array!["enum" => "incorrect"]).expect_err("an exception");
    assert!(
        matches!(error, ConsoleError::InvalidArgument(_)),
        "{error:?}"
    );
    assert_eq!(
        "The value \"incorrect\" is not valid for the \"enum\" argument. Supported values are \"image\", \"video\".",
        error.message()
    );
}

#[test]
fn testEnumOption() {
    declare_string_enum();
    let mut command = command(Function::closure(
        vec![
            Parameter::new("enum")
                .typed(STRING_ENUM)
                .optional(string_enum("Video"))
                .with(option()),
            Parameter::new("enumWithDefault")
                .typed(STRING_ENUM)
                .optional(string_enum("Image"))
                .with(option()),
            Parameter::new("nullableEnum")
                .typed(&format!("?{STRING_ENUM}"))
                .optional(Value::Null)
                .with(option()),
        ],
        assert_image_image_null,
    ));
    let definition = command.try_get_definition().expect("getDefinition").clone();

    let enum_input_option = definition.get_option("enum").expect("option");
    assert!(enum_input_option.is_value_required());
    assert_eq!(&Value::from("video"), enum_input_option.get_default());
    assert!(enum_input_option.has_completion());

    let enum_with_default_input_option =
        definition.get_option("enum-with-default").expect("option");
    assert!(enum_with_default_input_option.is_value_required());
    assert_eq!(
        &Value::from("image"),
        enum_with_default_input_option.get_default()
    );
    assert!(enum_with_default_input_option.has_completion());

    let nullable_enum_input_option = definition.get_option("nullable-enum").expect("option");
    assert!(nullable_enum_input_option.is_value_required());
    assert_eq!(&Value::Null, nullable_enum_input_option.get_default());
    assert!(nullable_enum_input_option.has_completion());

    let mut suggestions = CompletionSuggestions::default();
    enum_input_option
        .complete(
            &CompletionInput::from_tokens(Vec::new(), 0),
            &mut suggestions,
        )
        .expect("complete");
    assert_eq!(vec!["image", "video"], values(&suggestions));

    run(&mut command, php_array!["--enum" => "image"]).expect("run");

    let error = run(&mut command, php_array!["--enum" => "incorrect"]).expect_err("an exception");
    assert!(matches!(error, ConsoleError::InvalidOption(_)), "{error:?}");
    assert_eq!(
        "The value \"incorrect\" is not valid for the \"enum\" option. Supported values are \"image\", \"video\".",
        error.message()
    );
}

#[test]
fn testVariadicEnumArgument() {
    declare_string_enum();
    let received = Received::default();
    let mut command = command(Function::closure(
        vec![
            Parameter::new("enums")
                .typed(STRING_ENUM)
                .variadic()
                .with(argument()),
        ],
        receiving(&received),
    ));

    run(
        &mut command,
        php_array!["enums" => php_array!["video", "image"]],
    )
    .expect("run");

    let received: Vec<Option<String>> = received
        .lock()
        .expect("lock")
        .iter()
        .map(case_name)
        .collect();
    assert_eq!(
        vec![Some("Video".to_owned()), Some("Image".to_owned())],
        received
    );
}

#[test]
fn testVariadicEnumOption() {
    declare_string_enum();
    let received = Received::default();
    let mut command = command(Function::closure(
        vec![
            Parameter::new("enums")
                .typed(STRING_ENUM)
                .variadic()
                .with(option()),
        ],
        receiving(&received),
    ));

    run(&mut command, php_array!["--enums" => php_array!["image"]]).expect("run");

    let names: Vec<Option<String>> = received
        .lock()
        .expect("lock")
        .iter()
        .map(case_name)
        .collect();
    assert_eq!(vec![Some("Image".to_owned())], names);

    let error = run(
        &mut command,
        php_array!["--enums" => php_array!["image", "incorrect"]],
    )
    .expect_err("an exception");
    assert!(matches!(error, ConsoleError::InvalidOption(_)), "{error:?}");
    assert_eq!(
        "The value \"incorrect\" is not valid for the \"enums\" option. Supported values are \"image\", \"video\".",
        error.message()
    );
}

#[test]
fn testGetCode() {
    let invokable_test_command = Value::Object(Arc::new(TestCase));
    let mut function = Function::method(TEST_CLASS, "__invoke", Vec::new(), returns_zero)
        .with_callable(invokable_test_command.clone());
    // #[AsCommand('invokable:test')] of InvokableTestCommand
    function.class_attribute = Some(AsCommand::new("invokable:test"));
    let command = Command::new(None, Some(Code::from(function))).expect("command");

    let Some(Code::Function(function)) = command.get_code() else {
        panic!("an invokable code");
    };
    let code = InvokableCommand::new(function.clone(), None)
        .get_code()
        .cloned()
        .expect("the callable");
    assert!(invokable_test_command.identical(&code));
}

#[test]
fn testAskDefaultIsRejectedForArrayArgument() {
    let mut command = Command::new(Some("foo"), None).expect("command");
    command.set_code(Code::from(Function::closure(
        vec![
            Parameter::new("values")
                .typed("array")
                .with(argument())
                .with(Ask::new("Add a value").with_default(0)),
        ],
        |_| Ok(Value::Null),
    )));

    let error = command.try_get_definition().expect_err("a LogicException");

    assert_eq!(
        "Symfony\\Component\\Console\\Exception\\LogicException",
        error.class()
    );
    assert!(
        error.message().contains(
            "The \"Symfony\\Component\\Console\\Attribute\\Ask::$default\" value is not supported for the array \"$values\""
        ),
        "{}",
        error.message()
    );
}

#[test]
fn testAskWithInputFileAndConstraints() {
    symfony_validator::console_question::register();
    let png_data = php2rs_compatibility_tools::value::base64::decode(
        b"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
    );
    let temp_file = std::env::temp_dir().join(format!("test_image_{}.png", std::process::id()));
    std::fs::write(&temp_file, png_data).expect("file_put_contents");
    let path = temp_file.to_string_lossy().into_owned();

    let mut tester = CommandTester::from_code(Code::from(
        invokable_fixtures::input_file_and_constraints_command(),
    ))
    .expect("CommandTester");
    tester.set_inputs([path.as_str()]);
    let status = tester.execute(
        PhpArray::new(),
        ExecuteOptions {
            interactive: Some(true),
            ..ExecuteOptions::default()
        },
    );
    let display = tester.get_display(false);
    let _ = std::fs::remove_file(&temp_file);

    // assertCommandIsSuccessful()
    assert_eq!(0, status.expect("status"));
    let display = display.expect("display");
    assert!(display.contains("Provide an image file:"), "{display}");
    assert!(display.contains("Filename:"), "{display}");
    assert!(display.contains("Valid: yes"), "{display}");
}

#[test]
fn testAskWithVariadicInputFilesCollectsAndStacks() {
    let [a, b] = ["a", "b"].map(|name| {
        let path = std::env::temp_dir()
            .join(format!("sf_input_files_{name}_{}.txt", std::process::id()))
            .to_string_lossy()
            .into_owned();
        std::fs::write(&path, name).expect("file_put_contents");
        path
    });

    let mut tester = CommandTester::from_code(Code::from(
        invokable_fixtures::input_files_variadic_command(),
    ))
    .expect("CommandTester");
    // First answer drops two files at once, the second stacks one more, an empty answer ends.
    let both = format!("{a} {b}");
    tester.set_inputs([both.as_str(), a.as_str(), ""]);
    let status = tester.execute(
        PhpArray::new(),
        ExecuteOptions {
            interactive: Some(true),
            ..ExecuteOptions::default()
        },
    );
    for path in [a, b] {
        let _ = std::fs::remove_file(path);
    }

    // assertCommandIsSuccessful()
    assert_eq!(0, status.expect("status"));
    let display = tester.get_display(false).expect("display");
    assert!(display.contains("Provide files:"), "{display}");
    assert!(display.contains("Count: 3"), "{display}");
}

#[test]
fn testAskWithCustomValidatorIsNotOverwritten() {
    let mut tester =
        CommandTester::from_code(Code::from(invokable_fixtures::custom_validator_command()))
            .expect("CommandTester");
    tester.set_inputs(["invalid", "valid"]);
    let status = tester.execute(
        PhpArray::new(),
        ExecuteOptions {
            interactive: Some(true),
            ..ExecuteOptions::default()
        },
    );

    // assertCommandIsSuccessful()
    assert_eq!(0, status.expect("status"));
    let display = tester.get_display(false).expect("display");
    assert!(display.contains("Enter a value:"), "{display}");
    assert!(display.contains("Value must be \"valid\""), "{display}");
    assert!(display.contains("Value: valid"), "{display}");
}

#[test]
fn testCommandInjection() {
    let mut application = Application::new("UNKNOWN", "UNKNOWN");

    let mut command = Command::new(Some("test-cmd"), None).expect("command");
    command.set_code(Code::from(Function::closure(
        vec![
            Parameter::new("cmd").typed(COMMAND),
            Parameter::new("arg")
                .typed("string")
                .optional("default")
                .with(argument()),
        ],
        |invocation| {
            assert!(matches!(invocation.arguments.first(), Some(Arg::Command)));
            assert_eq!(Some("test-cmd"), invocation.command.get_name());
            assert!(invocation.value(1).identical(&Value::from("value")));

            Ok(Value::Int(0))
        },
    )));

    let command = application
        .add_command(command)
        .expect("addCommand")
        .expect("added");

    let mut tester = CommandTester::new(command);
    tester
        .execute(php_array!["arg" => "value"], ExecuteOptions::default())
        .expect("execute");

    // assertCommandIsSuccessful()
    assert_eq!(Ok(0), tester.get_status_code());
}

#[test]
fn testDefaultArgumentResolversWithoutApplication() {
    let command = command(Function::closure(
        vec![
            Parameter::new("date").typed("DateTime"),
            Parameter::new("name")
                .typed("string")
                .optional("default")
                .with(argument()),
        ],
        |invocation| {
            assert!(matches!(&invocation.value(0), Value::Object(o) if o.instance_of("DateTime")));
            assert!(invocation.value(1).identical(&Value::from("test")));

            Ok(Value::Int(0))
        },
    ));

    let mut tester = CommandTester::new(command);
    tester
        .execute(php_array!["name" => "test"], ExecuteOptions::default())
        .expect("execute");

    // assertCommandIsSuccessful()
    assert_eq!(Ok(0), tester.get_status_code());
}

/// `CustomType::class`.
const CUSTOM_TYPE: &str = "Symfony\\Component\\Console\\Tests\\Command\\CustomType";

/// `new CustomType($value)`.
#[derive(Debug)]
struct CustomType(String);

impl PhpObject for CustomType {
    fn class(&self) -> &str {
        CUSTOM_TYPE
    }

    fn properties(&self) -> PhpArray {
        php_array!["value" => self.0.as_str()]
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(CUSTOM_TYPE)
    }
}

/// `CustomTypeValueResolver`.
#[derive(Debug)]
struct CustomTypeValueResolver;

impl ValueResolverInterface for CustomTypeValueResolver {
    #[expect(clippy::unnecessary_literal_bound, reason = "the trait's signature")]
    fn class(&self) -> &str {
        "Symfony\\Component\\Console\\Tests\\Command\\CustomTypeValueResolver"
    }

    fn resolve(
        &self,
        _argument_name: &str,
        input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>, ConsoleError> {
        if member.get_type_name() != Some(CUSTOM_TYPE) {
            return Ok(Vec::new());
        }

        let name = if input.has_argument("name") {
            input
                .get_argument("name")?
                .to_php_string()
                .map_or_default(|s| s.to_string_lossy().into_owned())
        } else {
            "default".to_owned()
        };

        Ok(vec![Value::new_object(CustomType(format!(
            "resolved:from-{name}"
        )))])
    }
}

#[test]
fn testCustomArgumentResolverViaApplication() {
    let mut resolvers: Vec<Arc<dyn ValueResolverInterface>> =
        vec![Arc::new(CustomTypeValueResolver)];
    resolvers.extend(ArgumentResolver::get_default_argument_value_resolvers());
    let custom_argument_resolver = ArgumentResolver::with_resolvers(resolvers);

    let mut application = Application::new("UNKNOWN", "UNKNOWN");
    application.set_argument_resolver(Arc::new(custom_argument_resolver));

    let mut command = Command::new(Some("foo"), None).expect("command");
    command.set_code(Code::from(Function::closure(
        vec![
            Parameter::new("custom").typed(CUSTOM_TYPE),
            Parameter::new("name")
                .typed("string")
                .optional("default")
                .with(argument()),
        ],
        |invocation| {
            let custom = invocation.value(0);
            assert!(
                matches!(&custom, Value::Object(o) if o.instance_of(CUSTOM_TYPE)),
                "{custom:?}"
            );
            let value = custom
                .as_object()
                .and_then(|o| {
                    o.properties()
                        .get(&php2rs_compatibility_tools::value::Key::from("value"))
                        .cloned()
                })
                .unwrap_or(Value::Null);
            assert!(value.identical(&Value::from("resolved:from-app-test")));
            assert!(invocation.value(1).identical(&Value::from("app-test")));

            Ok(Value::Int(0))
        },
    )));

    let command = application
        .add_command(command)
        .expect("addCommand")
        .expect("added");

    let mut tester = CommandTester::new(command);
    tester
        .execute(php_array!["name" => "app-test"], ExecuteOptions::default())
        .expect("execute");

    // assertCommandIsSuccessful()
    assert_eq!(Ok(0), tester.get_status_code());
}

#[test]
fn testDefaultArgumentResolversWithMapDateTimeArgument() {
    let command = command(Function::closure(
        vec![
            Parameter::new("date")
                .typed("DateTimeImmutable")
                .with(argument())
                .with(MapDateTime::new(None, None, None).expect("MapDateTime")),
        ],
        |invocation| {
            let date = invocation.value(0);
            assert!(matches!(&date, Value::Object(o) if o.instance_of("DateTimeImmutable")));
            let formatted = php2rs_compatibility_tools::date::object::date_of(&date)
                .expect("a date")
                .format("Y-m-d");
            assert_eq!("2026-01-15", formatted);

            Ok(Value::Int(0))
        },
    ));

    let mut tester = CommandTester::new(command);
    tester
        .execute(
            php_array!["date" => "2026-01-15"],
            ExecuteOptions::default(),
        )
        .expect("execute");

    // assertCommandIsSuccessful()
    assert_eq!(Ok(0), tester.get_status_code());
}

/// `new Application()` whose argument resolver resolves the services of
/// `test:method` (`s`) from a service locator.
fn application_with_services(service: Factory) -> Application {
    let command_locator = ServiceLocator::default().with("s", service);
    let locator = ServiceLocator::default().with(
        "test:method",
        Arc::new(move || Ok(Value::new_object(command_locator.clone()))),
    );
    let mut application = Application::new("UNKNOWN", "UNKNOWN");
    application.set_argument_resolver(Arc::new(ArgumentResolver::with_resolvers(vec![Arc::new(
        ServiceValueResolver::new(Arc::new(locator)),
    )])));
    application
}

#[test]
fn testServiceArgumentIsResolvedWhenCommandIsInvokedByAbbreviation() {
    let service = Value::new_object(StdClass);

    let mut application = application_with_services(returns(service.clone()));

    let mut command = Command::new(Some("test:method"), None).expect("command");
    command.set_code(Code::from(Function::closure(
        vec![Parameter::new("s").typed("stdClass")],
        move |invocation| {
            assert!(service.identical(&invocation.value(0)));

            Ok(Value::Int(0))
        },
    )));

    application.add_command(command).expect("addCommand");
    application.set_auto_exit(false);

    // "t:m" is an abbreviation resolved by Application::find() to "test:method"; the service locator
    // registered by RegisterCommandArgumentLocatorsPass is only keyed by the canonical command name,
    // so the resolver must not key its lookup off the raw, still-abbreviated user input.
    let mut tester = ApplicationTester::new(application);
    let status = tester.run(php_array!["command" => "t:m"], AppRunOptions::default());

    // assertCommandIsSuccessful()
    assert_eq!(
        0,
        status.expect("status"),
        "{:?}",
        tester.get_display(false)
    );
}

#[test]
fn testServiceArgumentIsResolvedDuringInteractWhenCommandIsInvokedByAbbreviation() {
    let mut application = application_with_services(Arc::new(|| Ok(Value::new_object(StdClass))));

    let class = "Symfony\\Component\\Console\\Tests\\Fixtures\\InvokableWithServiceArgumentDuringInteractTestCommand";
    let mut command = Command::new(Some("test:method"), None).expect("command");
    command.set_code(Code::from(
        Function::method(
            class,
            "__invoke",
            vec![Parameter::new("s").typed("stdClass")],
            returns_zero,
        )
        .with_methods(vec![ClassMethod::interact(Function::method(
            class,
            "before",
            vec![Parameter::new("s").typed("stdClass")],
            |_| Ok(Value::Null),
        ))]),
    ));

    application.add_command(command).expect("addCommand");
    application.set_auto_exit(false);

    // The #[Interact] method runs before Command::run() gets a chance to validate its input, so the
    // "command" argument normalization must happen early enough to also cover this resolution pass.
    let mut tester = ApplicationTester::new(application);
    let status = tester.run(
        php_array!["command" => "t:m"],
        AppRunOptions {
            interactive: Some(true),
            ..AppRunOptions::default()
        },
    );

    // assertCommandIsSuccessful()
    assert_eq!(
        0,
        status.expect("status"),
        "{:?}",
        tester.get_display(false)
    );
}

/// What an anonymous subclass's method keeps in `$this->called`.
type Called = Arc<Mutex<String>>;

/// `new class extends Command { public function __invoke(): int; ... }`,
/// with `execute()` too when `overrides_execute`.
struct InvokableSubclass {
    called: Called,
    overrides_execute: bool,
}

impl CommandHandler for InvokableSubclass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Command\\Command@anonymous"
    }

    fn invoke(&self) -> Option<Function> {
        let called = self.called.clone();
        Some(Function::method(
            "Symfony\\Component\\Console\\Command\\Command@anonymous",
            "__invoke",
            Vec::new(),
            move |_| {
                "__invoke".clone_into(&mut called.lock().expect("lock"));
                Ok(Value::Int(0))
            },
        ))
    }

    fn overrides_execute(&self) -> bool {
        self.overrides_execute
    }

    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64, ConsoleError> {
        if !self.overrides_execute {
            return BaseCommand.execute(command, input, output);
        }
        "execute".clone_into(&mut self.called.lock().expect("lock"));
        Ok(0)
    }
}

/// Runs the subclass and returns `$command->called`.
fn run_subclass(overrides_execute: bool) -> String {
    let called = Called::default();
    let mut command = Command::with_handler(
        InvokableSubclass {
            called: called.clone(),
            overrides_execute,
        },
        None,
    )
    .expect("command");

    run(&mut command, PhpArray::new()).expect("run");
    called.lock().expect("lock").clone()
}

#[test]
fn testCallInvokeMethodWhenExtendingCommandClass() {
    assert_eq!("__invoke", run_subclass(false));
}

#[test]
fn testExecuteHasPriorityOverInvokeMethod() {
    assert_eq!("execute", run_subclass(true));
}

/// `new class implements SignalableCommandInterface` of
/// testSignalsOfAnInvokableWrappedInAClosure.
#[derive(Debug, Default)]
struct SignalableInvokable {
    handled: Mutex<Vec<i64>>,
}

const SIGNALABLE_INVOKABLE: &str = "SignalableCommandInterface@anonymous";

impl PhpObject for SignalableInvokable {
    fn class(&self) -> &str {
        SIGNALABLE_INVOKABLE
    }

    fn properties(&self) -> PhpArray {
        let handled: Vec<Value> = self
            .handled
            .lock()
            .expect("not poisoned")
            .iter()
            .map(|s| Value::Int(*s))
            .collect();
        php_array!["handled" => Value::Array(PhpArray::list(handled))]
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(SIGNALABLE_INVOKABLE)
            || class.eq_ignore_ascii_case(
                php2rs_rustfony_console::command::signalable_command_interface::SIGNALABLE_COMMAND_INTERFACE,
            )
    }

    fn methods(&self) -> Vec<String> {
        ["__invoke", "run", "getSubscribedSignals", "handleSignal"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("getSubscribedSignals") {
            return Some(Ok(Value::Array(php_array![1, 2])));
        }
        if name.eq_ignore_ascii_case("handleSignal") {
            if let Some(Value::Int(signal)) = arguments.first() {
                self.handled.lock().expect("not poisoned").push(*signal);
            }
            return Some(Ok(Value::Int(3)));
        }
        if name.eq_ignore_ascii_case("__invoke") || name.eq_ignore_ascii_case("run") {
            return Some(Ok(Value::Int(0)));
        }
        None
    }
}

#[test]
fn testSignalsOfAnInvokableWrappedInAClosure() {
    let invokable = Arc::new(SignalableInvokable::default());
    let value = Value::Object(invokable.clone());

    // \Closure::fromCallable($invokable), \Closure::fromCallable([$invokable, 'run']), $invokable->run(...)
    for method in ["__invoke", "run", "run"] {
        let code = Function::method(SIGNALABLE_INVOKABLE, method, Vec::new(), |_| {
            Ok(Value::Int(0))
        })
        .bound_to(value.clone());
        let mut command = Command::new(Some("signal"), None).expect("ok");
        command.set_code(Code::from(code));

        assert_eq!(vec![1, 2], command.get_subscribed_signals().expect("ok"));
        assert_eq!(Some(3), command.handle_signal(1, Some(0)).expect("ok"));
    }

    assert_eq!(
        vec![1, 1, 1],
        *invokable.handled.lock().expect("not poisoned")
    );
}

/// `new class('signal') extends Command`, whose constructor sets a
/// static closure as its code.
struct StaticClosureCommand;

impl CommandHandler for StaticClosureCommand {
    fn configure(&mut self, command: &mut Command) -> Result<(), ConsoleError> {
        command.set_code(Code::closure(|_, _| Ok(0)));
        Ok(())
    }
}

#[test]
fn testAClosureBoundToTheCommandDoesNotHandleItsSignals() {
    let command = Command::with_handler(StaticClosureCommand, Some("signal")).expect("ok");

    assert_eq!(
        Vec::<i64>::new(),
        command.get_subscribed_signals().expect("ok")
    );
    assert_eq!(None, command.handle_signal(1, Some(0)).expect("ok"));
}
