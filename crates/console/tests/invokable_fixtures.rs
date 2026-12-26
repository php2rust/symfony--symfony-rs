//! The invokable commands of upstream's test fixtures that use the
//! interactive attributes (`#[Ask]`, `#[AskChoice]`, `#[Interact]`) and
//! `#[MapInput]`. Each command's `__invoke()` (and `#[Interact]` method)
//! is a declared [`Function`]; each input class is declared with its
//! properties, their attributes and its methods; each enum with its cases.
//!
//! Upstream: symfony/console Tests/Fixtures/InvokableWithInteractiveAttributesTestCommand.php Tests/Fixtures/InvokableWithInteractiveChoiceAttributeTestCommand.php Tests/Fixtures/InvokableWithInteractiveHiddenQuestionAttributeTestCommand.php Tests/Fixtures/InvokableWithAskCommand.php Tests/Fixtures/InvokableWithAskArrayCommand.php Tests/Fixtures/InvokableWithInputTestCommand.php Tests/Fixtures/InvokableWithCustomValidatorTestCommand.php Tests/Fixtures/InvokableWithInputFileTestCommand.php Tests/Fixtures/InvokableWithInputFilesArrayTestCommand.php Tests/Fixtures/InvokableWithInputFilesDtoTestCommand.php Tests/Fixtures/InvokableWithInputFilesVariadicTestCommand.php Tests/Fixtures/InvokableWithTypedAskChoiceInputCommand.php Tests/Fixtures/InvokableWithReadonlyAskChoiceInputCommand.php Tests/Fixtures/InvokableWithTypedAskInputCommand.php Tests/Fixtures/InvokableWithReadonlyAskInputCommand.php

#![expect(
    clippy::expect_used,
    reason = "a fixture's failed step is a test failure"
)]

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, PropertyKind};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_rustfony_console::attribute::argument::Argument;
use php2rs_rustfony_console::attribute::as_command::AsCommand;
use php2rs_rustfony_console::attribute::ask::Ask;
use php2rs_rustfony_console::attribute::ask_choice::AskChoice;
use php2rs_rustfony_console::attribute::interact::ClassMethod;
use php2rs_rustfony_console::attribute::map_input::{
    InputClassDocs, MapInput, register_documented_input_class, register_input_class_with_methods,
};
use php2rs_rustfony_console::attribute::option::Option as OptionAttribute;
use php2rs_rustfony_console::attribute::reflection::doc_block_type_resolver::FileContext;
use php2rs_rustfony_console::attribute::reflection::reflection_member::{
    MemberAttribute, Parameter,
};
use php2rs_rustfony_console::command::command::SUCCESS;
use php2rs_rustfony_console::command::invokable_command::{
    Arg, Function, Invocation, OUTPUT_INTERFACE, SYMFONY_STYLE,
};
use php2rs_rustfony_console::exception::{ConsoleError, Result};
use php2rs_rustfony_console::input::file::input_file::{INPUT_FILE_CLASS, InputFile};
use php2rs_rustfony_console::output::output::OutputInterface as _;
use php2rs_rustfony_console::php::{backed_enum_value, register_enum};
use php2rs_rustfony_console::style::symfony_style::SymfonyStyle;

/// The fixtures' namespace.
const NAMESPACE: &str = "Symfony\\Component\\Console\\Tests\\Fixtures\\";

/// A class of the fixtures' namespace.
fn class(name: &str) -> String {
    format!("{NAMESPACE}{name}")
}

/// `$object->$name`, `null` when it is not initialized.
pub fn property(object: &Value, name: &str) -> Value {
    object
        .as_object()
        .and_then(|object| object.property(name.as_bytes()))
        .unwrap_or(Value::Null)
}

/// `$object->$name = $value`.
pub fn set_property(object: &Value, name: &str, value: Value) {
    object
        .as_object()
        .and_then(|object| object.property_store())
        .expect("an input object")
        .set(name, value);
}

/// The value as PHP's string concatenation shows it.
pub fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `implode(',', $value)`.
fn implode(value: &Value) -> String {
    match value {
        Value::Array(values) => values.values().map(text).collect::<Vec<_>>().join(","),
        _ => String::new(),
    }
}

/// `$io->writeln($line)` for each line.
fn writeln(invocation: &mut Invocation<'_>, lines: &[String]) -> Result<Value> {
    let mut io = SymfonyStyle::new(invocation.input, invocation.output)?;
    for line in lines {
        io.writeln(line)?;
    }
    Ok(Value::Int(SUCCESS))
}

/// `$object->$name ??= $io->ask($question)`.
fn ask_unless_set(
    invocation: &mut Invocation<'_>,
    object: &Value,
    name: &str,
    question: &str,
) -> Result<()> {
    if property(object, name).is_null() {
        let answer =
            SymfonyStyle::new(invocation.input, invocation.output)?.ask(question, None, None)?;
        set_property(object, name, answer);
    }
    Ok(())
}

/// A public typed property of `class`.
pub fn typed(class: &str, ty: &str, name: &str) -> PropertyInfo {
    let mut property = PropertyInfo::new(name).typed(ty);
    class.clone_into(&mut property.class);
    property
}

/// Declares an input class: its properties with their attributes, and its
/// methods.
pub fn declare(
    name: &str,
    properties: Vec<(PropertyInfo, Vec<MemberAttribute>)>,
    methods: Vec<ClassMethod>,
) {
    let mut info = ClassInfo::new(name);
    let mut attributes = Vec::new();
    for (property, on_property) in properties {
        attributes.push((property.name.clone(), on_property));
        info = info.property(property);
    }
    register_input_class_with_methods(info, &attributes, methods);
}

/// `#[Argument]`.
fn argument() -> MemberAttribute {
    Argument::default().into()
}

/// `#[MapInput]`.
fn map_input() -> MemberAttribute {
    MapInput::default().into()
}

/// `#[AsCommand($name)]` on the class.
fn named(function: Function, name: &str) -> Function {
    let mut function = function;
    function.class_attribute = Some(AsCommand::new(name));
    function
}

/// Declares `DummyDto`, `DummyDto2` and `Arg2`.
fn declare_dummy_dtos() {
    static DECLARE: Once = Once::new();
    DECLARE.call_once(|| {
        register_enum(
            &class("Arg2"),
            &[
                ("ARG2_VALUE", Some(Value::from("arg2-value"))),
                ("ARG22_VALUE", Some(Value::from("arg22-value"))),
            ],
        );
        let dto2 = class("DummyDto2");
        declare(
            &dto2,
            vec![
                (
                    typed(&dto2, "string", "arg6"),
                    vec![argument(), Ask::new("Enter arg6").into()],
                ),
                (
                    typed(&dto2, "string", "arg7"),
                    vec![argument(), Ask::new("Enter arg7").into()],
                ),
                (
                    typed(&dto2, "bool", "arg8"),
                    vec![argument(), Ask::new("Enter arg8").into()],
                ),
                (
                    typed(&dto2, "array", "arg9"),
                    vec![argument(), Ask::new("Enter arg9").into()],
                ),
            ],
            vec![ClassMethod::interact(Function::method(
                &dto2,
                "prompt",
                vec![Parameter::new("io").typed(SYMFONY_STYLE)],
                |invocation| {
                    let this = invocation.this.clone().expect("$this");
                    ask_unless_set(invocation, &this, "arg7", "Enter arg7")?;
                    Ok(Value::Null)
                },
            ))],
        );
        let dto = class("DummyDto");
        declare(
            &dto,
            vec![
                (
                    typed(&dto, &class("Arg2"), "arg2"),
                    vec![argument(), Ask::new("Enter arg2").into()],
                ),
                (
                    typed(&dto, "string", "arg3"),
                    vec![argument(), Ask::new("Enter arg3").into()],
                ),
                (typed(&dto, "string", "arg4"), vec![argument()]),
                (typed(&dto, "string", "arg5"), vec![argument()]),
                (typed(&dto, &dto2, "dummyDto2"), vec![map_input()]),
            ],
            vec![ClassMethod::interact(Function::method(
                &dto,
                "prompt",
                vec![Parameter::new("io").typed(SYMFONY_STYLE)],
                |invocation| {
                    let this = invocation.this.clone().expect("$this");
                    ask_unless_set(invocation, &this, "arg4", "Enter arg4")?;
                    Ok(Value::Null)
                },
            ))],
        );
    });
}

/// `InvokableWithInteractiveAttributesTestCommand` with `DummyDto`,
/// `DummyDto2` and `Arg2`.
pub fn interactive_attributes_command() -> Function {
    declare_dummy_dtos();

    let command = class("InvokableWithInteractiveAttributesTestCommand");
    named(
        Function::method(
            &command,
            "__invoke",
            vec![
                Parameter::new("io").typed(SYMFONY_STYLE),
                Parameter::new("arg1")
                    .typed("string")
                    .with(Argument::default())
                    .with(Ask::new("Enter arg1")),
                Parameter::new("dto")
                    .typed(&class("DummyDto"))
                    .with(MapInput::default()),
            ],
            |invocation| {
                let arg1 = text(&invocation.value(1));
                let dto = invocation.value(2);
                let dto2 = property(&dto, "dummyDto2");
                let arg2 = backed_enum_value(&property(&dto, "arg2")).unwrap_or(Value::Null);
                let arg8 = if property(&dto2, "arg8").is_truthy() {
                    "yes"
                } else {
                    "no"
                };
                writeln(
                    invocation,
                    &[
                        format!("Arg1: {arg1}"),
                        format!("Arg2: {}", text(&arg2)),
                        format!("Arg3: {}", text(&property(&dto, "arg3"))),
                        format!("Arg4: {}", text(&property(&dto, "arg4"))),
                        format!("Arg5: {}", text(&property(&dto, "arg5"))),
                        format!("Arg6: {}", text(&property(&dto2, "arg6"))),
                        format!("Arg7: {}", text(&property(&dto2, "arg7"))),
                        format!("Arg8: {arg8}"),
                        format!("Arg9: {}", implode(&property(&dto2, "arg9"))),
                    ],
                )
            },
        )
        .with_methods(vec![ClassMethod::interact(Function::method(
            &command,
            "prompt",
            vec![
                Parameter::new("io").typed(SYMFONY_STYLE),
                Parameter::new("dto")
                    .typed(&class("DummyDto"))
                    .with(MapInput::default()),
            ],
            |invocation| {
                let dto = invocation.value(1);
                ask_unless_set(invocation, &dto, "arg5", "Enter arg5")?;
                Ok(Value::Null)
            },
        ))]),
        "invokable:interactive:question",
    )
}

/// `InvokableWithInteractiveChoiceAttributeTestCommand` with `ChoiceDto`
/// and `ChoiceStatus`.
pub fn interactive_choice_command() -> Function {
    static DECLARE: Once = Once::new();
    DECLARE.call_once(|| {
        register_enum(
            &class("ChoiceStatus"),
            &[
                ("Active", Some(Value::from("active"))),
                ("Inactive", Some(Value::from("inactive"))),
                ("Pending", Some(Value::from("pending"))),
            ],
        );
        let dto = class("ChoiceDto");
        declare(
            &dto,
            vec![
                (
                    typed(&dto, "string", "size"),
                    vec![
                        argument(),
                        AskChoice::new("Select a size", ["small", "medium", "large"])
                            .with_default("medium")
                            .into(),
                    ],
                ),
                (
                    typed(&dto, &class("ChoiceStatus"), "status"),
                    vec![
                        argument(),
                        AskChoice::new("Select a status", Vec::<Value>::new()).into(),
                    ],
                ),
                (
                    typed(&dto, "array", "features"),
                    vec![
                        argument(),
                        AskChoice::new("Select features", ["auth", "api", "cache"]).into(),
                    ],
                ),
            ],
            Vec::new(),
        );
    });

    named(
        Function::method(
            &class("InvokableWithInteractiveChoiceAttributeTestCommand"),
            "__invoke",
            vec![
                Parameter::new("io").typed(SYMFONY_STYLE),
                Parameter::new("color")
                    .typed("string")
                    .with(Argument::default())
                    .with(AskChoice::new("Select a color", ["red", "green", "blue"])),
                Parameter::new("dto")
                    .typed(&class("ChoiceDto"))
                    .with(MapInput::default()),
            ],
            |invocation| {
                let color = text(&invocation.value(1));
                let dto = invocation.value(2);
                let status = backed_enum_value(&property(&dto, "status")).unwrap_or(Value::Null);
                writeln(
                    invocation,
                    &[
                        format!("Color: {color}"),
                        format!("Size: {}", text(&property(&dto, "size"))),
                        format!("Status: {}", text(&status)),
                        format!("Features: {}", implode(&property(&dto, "features"))),
                    ],
                )
            },
        ),
        "invokable:interactive:choice",
    )
}

/// `InvokableWithInteractiveHiddenQuestionAttributeTestCommand` with
/// `DtoWithHiddenQuestionArg`.
pub fn interactive_hidden_question_command() -> Function {
    static DECLARE: Once = Once::new();
    DECLARE.call_once(|| {
        let dto = class("DtoWithHiddenQuestionArg");
        declare(
            &dto,
            vec![(
                typed(&dto, "string", "arg1"),
                vec![argument(), Ask::new("Enter arg1").hidden().into()],
            )],
            Vec::new(),
        );
    });

    named(
        Function::method(
            &class("InvokableWithInteractiveHiddenQuestionAttributeTestCommand"),
            "__invoke",
            vec![
                Parameter::new("io").typed(SYMFONY_STYLE),
                Parameter::new("dto")
                    .typed(&class("DtoWithHiddenQuestionArg"))
                    .with(MapInput::default()),
            ],
            |invocation| {
                let dto = invocation.value(1);
                writeln(
                    invocation,
                    &[format!("Arg1: {}", text(&property(&dto, "arg1")))],
                )
            },
        ),
        "invokable:interactive:question",
    )
}

/// `InvokableWithAskCommand`.
pub fn ask_command() -> Function {
    named(
        Function::method(
            &class("InvokableWithAskCommand"),
            "__invoke",
            vec![
                Parameter::new("io").typed(SYMFONY_STYLE),
                Parameter::new("name")
                    .typed("string")
                    .with(Argument::default())
                    .with(Ask::new("What is your name?")),
            ],
            |invocation| {
                let name = text(&invocation.value(1));
                writeln(invocation, &[format!("Hello {name}")])
            },
        ),
        "invokable:ask",
    )
}

/// `InvokableWithAskArrayCommand`.
pub fn ask_array_command() -> Function {
    named(
        Function::method(
            &class("InvokableWithAskArrayCommand"),
            "__invoke",
            vec![
                Parameter::new("io").typed(SYMFONY_STYLE),
                Parameter::new("values")
                    .typed("array")
                    .with(Argument::default())
                    .with(Ask::new("Add a value")),
            ],
            |invocation| {
                let values = implode(&invocation.value(1));
                writeln(invocation, &[format!("Values: {values}")])
            },
        ),
        "invokable:ask:array",
    )
}

/// Declares `UserDto`, `UserGroupDto` and `UserStatus`.
fn declare_user_dtos() {
    static DECLARE: Once = Once::new();
    DECLARE.call_once(|| {
        let status = class("UserStatus");
        register_enum(
            &status,
            &[
                ("Unverified", Some(Value::from("unverified"))),
                ("Verified", Some(Value::from("verified"))),
                ("Locked", Some(Value::from("locked"))),
            ],
        );
        let group = class("UserGroupDto");
        declare(
            &group,
            vec![
                (
                    typed(&group, "string", "name").default_value(Value::from("users")),
                    vec![OptionAttribute::named("group").into()],
                ),
                (
                    typed(&group, "string", "description")
                        .default_value(Value::from("Standard Users")),
                    vec![OptionAttribute::named("group-description").into()],
                ),
            ],
            Vec::new(),
        );
        let user = class("UserDto");
        let unverified = php2rs_rustfony_console::php::enum_cases(&status)
            .and_then(|cases| cases.into_iter().next())
            .map(|case| Value::Object(case.object()))
            .expect("UserStatus::Unverified");
        declare(
            &user,
            vec![
                (
                    typed(&user, "string", "name"),
                    vec![Argument::named("username").into()],
                ),
                (typed(&user, "string", "email"), vec![argument()]),
                (typed(&user, "string", "password"), vec![argument()]),
                (typed(&user, &group, "group"), vec![map_input()]),
                (
                    typed(&user, "bool", "admin").default_value(Value::Bool(false)),
                    vec![OptionAttribute::default().into()],
                ),
                (
                    typed(&user, "bool", "active").default_value(Value::Bool(true)),
                    vec![OptionAttribute::default().into()],
                ),
                (
                    typed(&user, &status, "status").default_value(unverified),
                    vec![OptionAttribute::default().into()],
                ),
            ],
            vec![ClassMethod::interact(Function::method(
                &user,
                "interact",
                vec![Parameter::new("io").typed(SYMFONY_STYLE)],
                |invocation| {
                    let this = invocation.this.clone().expect("$this");
                    if property(&this, "password").is_null() {
                        set_property(
                            &this,
                            "password",
                            Value::from("user-dto-interactive-password"),
                        );
                    }
                    Ok(Value::Null)
                },
            ))],
        );
    });
}

/// `InvokableWithInputTestCommand` with `UserDto`, `UserGroupDto` and
/// `UserStatus`.
pub fn input_command() -> Function {
    declare_user_dtos();

    let command = class("InvokableWithInputTestCommand");
    named(
        Function::method(
            &command,
            "__invoke",
            vec![
                Parameter::new("io").typed(SYMFONY_STYLE),
                Parameter::new("user")
                    .typed(&class("UserDto"))
                    .with(MapInput::default()),
            ],
            |invocation| {
                let user = invocation.value(1);
                let group = property(&user, "group");
                let yes_no = |name: &str| {
                    if property(&user, name).is_truthy() {
                        "yes"
                    } else {
                        "no"
                    }
                };
                let status = backed_enum_value(&property(&user, "status")).unwrap_or(Value::Null);
                let lines = [
                    text(&property(&user, "name")),
                    text(&property(&user, "email")),
                    text(&property(&user, "password")),
                    yes_no("admin").to_owned(),
                    yes_no("active").to_owned(),
                    text(&status),
                    text(&property(&group, "name")),
                    text(&property(&group, "description")),
                ];
                writeln(invocation, &lines)
            },
        )
        .with_methods(vec![ClassMethod::interact(Function::method(
            &command,
            "interact",
            vec![
                Parameter::new("io").typed(SYMFONY_STYLE),
                Parameter::new("user")
                    .typed(&class("UserDto"))
                    .with(MapInput::default()),
            ],
            |invocation| {
                let user = invocation.value(1);
                if property(&user, "email").is_null() {
                    set_property(&user, "email", Value::from("user.interactive@command.com"));
                }
                Ok(Value::Null)
            },
        ))]),
        "invokable:input:test",
    )
}

/// `InvokableWithCustomValidatorTestCommand`, whose validator is its
/// static `validate()`.
pub fn custom_validator_command() -> Function {
    named(
        Function::method(
            &class("InvokableWithCustomValidatorTestCommand"),
            "__invoke",
            vec![
                Parameter::new("output").typed(OUTPUT_INTERFACE),
                Parameter::new("value")
                    .typed("string")
                    .with(Argument::default())
                    .with(Ask::new("Enter a value:").with_validator(|value| {
                        if text(&value) != "valid" {
                            return Err(ConsoleError::Thrown(Thrown::new(
                                "RuntimeException",
                                "Value must be \"valid\"",
                                0,
                            )));
                        }
                        Ok(value)
                    })),
            ],
            |invocation| {
                let value = text(&invocation.value(1));
                invocation.output.writeln(&format!("Value: {value}"))?;
                Ok(Value::Int(SUCCESS))
            },
        ),
        "app:custom-validator",
    )
}

/// `InvokableWithInputFileTestCommand`.
pub fn input_file_command() -> Function {
    named(
        Function::method(
            &class("InvokableWithInputFileTestCommand"),
            "__invoke",
            vec![
                Parameter::new("output").typed(OUTPUT_INTERFACE),
                Parameter::new("file")
                    .typed(INPUT_FILE_CLASS)
                    .with(Argument::default())
                    .with(Ask::new("Provide a file:")),
            ],
            |invocation| {
                let value = invocation.value(1);
                let file = InputFile::of(&value).expect("an InputFile");
                let filename = String::from_utf8_lossy(file.get_filename()).into_owned();
                let valid = if file.is_valid() { "yes" } else { "no" };
                invocation
                    .output
                    .writeln(&format!("Filename: {filename}"))?;
                invocation.output.writeln(&format!("Valid: {valid}"))?;
                Ok(Value::Int(SUCCESS))
            },
        ),
        "app:input-file",
    )
}

/// The import of `InputFile` in a file of the fixtures' namespace.
pub fn input_file_context() -> Arc<FileContext> {
    Arc::new(FileContext::new(NAMESPACE, &[INPUT_FILE_CLASS]))
}

/// Writes the number of files and the name of each.
fn write_files<'a>(
    invocation: &mut Invocation<'_>,
    files: impl Iterator<Item = &'a Value>,
) -> Result<Value> {
    let names: Vec<String> = files
        .map(|file| {
            let file = InputFile::of(file).expect("an InputFile");
            String::from_utf8_lossy(file.get_filename()).into_owned()
        })
        .collect();
    invocation
        .output
        .writeln(&format!("Count: {}", names.len()))?;
    for name in names {
        invocation.output.writeln(&format!("Filename: {name}"))?;
    }
    Ok(Value::Int(SUCCESS))
}

/// Writes the files of a list.
fn write_file_list(invocation: &mut Invocation<'_>, files: &Value) -> Result<Value> {
    let Value::Array(files) = files else {
        panic!("a list of files: {files:?}");
    };
    write_files(invocation, files.values())
}

/// `InvokableWithInputFilesArrayTestCommand`.
pub fn input_files_array_command() -> Function {
    named(
        Function::method(
            &class("InvokableWithInputFilesArrayTestCommand"),
            "__invoke",
            vec![
                Parameter::new("output").typed(OUTPUT_INTERFACE),
                Parameter::new("files")
                    .typed("array")
                    .documented("/**\n * @param InputFile[] $files\n */")
                    .in_file(&input_file_context())
                    .with(Argument::default()),
            ],
            |invocation| {
                let files = invocation.value(1);
                write_file_list(invocation, &files)
            },
        ),
        "app:input-files-array",
    )
}

/// `InvokableWithInputFilesDtoTestCommand` with `UploadDto`.
pub fn input_files_dto_command() -> Function {
    static DECLARE: Once = Once::new();
    let dto = class("UploadDto");
    DECLARE.call_once(|| {
        register_documented_input_class(
            ClassInfo::new(&dto).property(typed(&dto, "array", "files")),
            &[("files".to_owned(), vec![argument()])],
            Vec::new(),
            &InputClassDocs {
                file: Some(input_file_context()),
                constructor: None,
                properties: vec![(
                    "files".to_owned(),
                    "/**\n * @var InputFile[]\n */".to_owned(),
                )],
            },
        );
    });

    named(
        Function::method(
            &class("InvokableWithInputFilesDtoTestCommand"),
            "__invoke",
            vec![
                Parameter::new("output").typed(OUTPUT_INTERFACE),
                Parameter::new("upload")
                    .typed(&dto)
                    .with(MapInput::default()),
            ],
            |invocation| {
                let files = property(&invocation.value(1), "files");
                write_file_list(invocation, &files)
            },
        ),
        "app:input-files-dto",
    )
}

/// `InvokableWithInputFilesVariadicTestCommand`.
pub fn input_files_variadic_command() -> Function {
    named(
        Function::method(
            &class("InvokableWithInputFilesVariadicTestCommand"),
            "__invoke",
            vec![
                Parameter::new("output").typed(OUTPUT_INTERFACE),
                Parameter::new("files")
                    .typed(INPUT_FILE_CLASS)
                    .variadic()
                    .with(Argument::default())
                    .with(Ask::new("Provide files:")),
            ],
            |invocation| {
                let files: Vec<Value> = invocation.arguments[1..].iter().map(Arg::value).collect();
                write_files(invocation, files.iter())
            },
        ),
        "app:input-files-variadic",
    )
}

/// `InvokableWithInputFileAndConstraintsTestCommand`.
pub fn input_file_and_constraints_command() -> Function {
    use symfony_validator::console_question::constraint;
    use symfony_validator::constraints::file::{File, FileOptions};

    let image = File::new(FileOptions {
        mime_types: Some(Value::Array(PhpArray::list([
            Value::from("image/png"),
            Value::from("image/jpeg"),
        ]))),
        ..FileOptions::default()
    })
    .expect("File");
    named(
        Function::method(
            &class("InvokableWithInputFileAndConstraintsTestCommand"),
            "__invoke",
            vec![
                Parameter::new("output").typed(OUTPUT_INTERFACE),
                Parameter::new("file")
                    .typed(INPUT_FILE_CLASS)
                    .with(Argument::default())
                    .with(
                        Ask::new("Provide an image file:")
                            .with_constraints(vec![constraint(Arc::new(image))]),
                    ),
            ],
            |invocation| {
                let value = invocation.value(1);
                let file = InputFile::of(&value).expect("an InputFile");
                let filename = String::from_utf8_lossy(file.get_filename()).into_owned();
                let valid = if file.is_valid() { "yes" } else { "no" };
                invocation
                    .output
                    .writeln(&format!("Filename: {filename}"))?;
                invocation.output.writeln(&format!("Valid: {valid}"))?;
                Ok(Value::Int(SUCCESS))
            },
        ),
        "app:input-file-constraints",
    )
}

/// `InvokableTestCommand`.
pub fn invokable_test_command() -> Function {
    named(
        Function::method(
            &class("InvokableTestCommand"),
            "__invoke",
            Vec::new(),
            |_| Ok(Value::Int(SUCCESS)),
        ),
        "invokable:test",
    )
}

/// A method of `MethodBasedTestCommand` (`#[AsCommand('app:cmd0')]`):
/// `__invoke` (`cmd0`), `cmd1` or `cmd2`, which write their name.
pub fn method_based_test_command(method: &str) -> Function {
    let mut parameters = vec![Parameter::new("o").typed(OUTPUT_INTERFACE)];
    if method == "cmd1" {
        parameters.push(
            Parameter::new("name")
                .typed("?string")
                .optional(Value::Null)
                .with(Argument::default()),
        );
    }
    let written = if method == "__invoke" { "cmd0" } else { method }.to_owned();
    let mut function = named(
        Function::method(
            &class("MethodBasedTestCommand"),
            method,
            parameters,
            move |invocation| {
                invocation.output.write(&written)?;
                Ok(Value::Int(SUCCESS))
            },
        ),
        "app:cmd0",
    );
    if method != "__invoke" {
        // #[AsCommand('cmd1')], #[AsCommand('cmd2')]
        function.method_attribute = Some(AsCommand::new(method));
    }
    function
}

/// A command that writes `line` of the mapped `$input`, an object of the
/// input class `dto` with these asked arguments.
fn mapped(
    command: &str,
    name: &str,
    dto: &str,
    arguments: &[(&str, &str, MemberAttribute, bool)],
    line: fn(&Value) -> String,
) -> Function {
    let dto = class(dto);
    let properties = arguments
        .iter()
        .map(|(property, ty, question, readonly)| {
            let mut property = typed(&dto, ty, property);
            if *readonly {
                property.kind = PropertyKind::Readonly;
            }
            (property, vec![argument(), question.clone()])
        })
        .collect();
    declare(&dto, properties, Vec::new());
    let function = Function::method(
        &class(command),
        "__invoke",
        vec![
            Parameter::new("io").typed(SYMFONY_STYLE),
            Parameter::new("input")
                .typed(&dto)
                .with(MapInput::default()),
        ],
        move |invocation| {
            let line = line(&invocation.value(1));
            writeln(invocation, &[line])
        },
    );
    named(function, name)
}

/// `InvokableWithTypedAskChoiceInputCommand`.
pub fn typed_ask_choice_input_command() -> Function {
    let color = AskChoice::new("Select a color", ["red", "green"]);
    let count = AskChoice::new("Select a count", [1, 2, 3]);
    mapped(
        "InvokableWithTypedAskChoiceInputCommand",
        "invokable:ask-choice:typed-input",
        "TypedAskChoiceInputDto",
        &[
            ("color", "string", color.into(), false),
            ("count", "int", count.into(), false),
        ],
        |input| {
            let color = text(&property(input, "color"));
            let count = text(&property(input, "count"));
            format!("Color: {color}, count: {count}")
        },
    )
}

/// `InvokableWithReadonlyAskChoiceInputCommand`.
pub fn readonly_ask_choice_input_command() -> Function {
    let color = AskChoice::new("Select a color", ["red", "green"]);
    mapped(
        "InvokableWithReadonlyAskChoiceInputCommand",
        "invokable:ask-choice:readonly-input",
        "ReadonlyAskChoiceInputDto",
        &[("color", "string", color.into(), true)],
        |input| format!("Color: {}", text(&property(input, "color"))),
    )
}

/// `InvokableWithTypedAskInputCommand`.
pub fn typed_ask_input_command() -> Function {
    mapped(
        "InvokableWithTypedAskInputCommand",
        "invokable:ask:typed-input",
        "TypedAskInputDto",
        &[
            ("name", "string", Ask::new("Enter a name").into(), false),
            ("count", "int", Ask::new("Enter a count").into(), false),
            ("ratio", "float", Ask::new("Enter a ratio").into(), false),
        ],
        |input| {
            let [name, count, ratio] =
                ["name", "count", "ratio"].map(|name| text(&property(input, name)));
            format!("Name: {name}, count: {count}, ratio: {ratio}")
        },
    )
}

/// `InvokableWithReadonlyAskInputCommand`.
pub fn readonly_ask_input_command() -> Function {
    mapped(
        "InvokableWithReadonlyAskInputCommand",
        "invokable:ask:readonly-input",
        "ReadonlyAskInputDto",
        &[("name", "string", Ask::new("Enter a name").into(), true)],
        |input| format!("Name: {}", text(&property(input, "name"))),
    )
}
