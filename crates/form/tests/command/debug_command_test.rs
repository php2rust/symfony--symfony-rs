//! Port of DebugCommandTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Tests/Command/DebugCommandTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::command::DebugCommand;
use php2rs_rustfony_form::command::debug_command::get_core_types;
use php2rs_rustfony_form::data_class_type::DataClassType;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{form_type, text_type};
use php2rs_rustfony_form::form_extension_interface::{FormExtensionInterface, FormExtensionRef};
use php2rs_rustfony_form::form_registry::{FormRegistry, register_type};
use php2rs_rustfony_form::form_type_extension_interface::FormTypeExtensionRef;
use php2rs_rustfony_form::form_type_guesser_interface::FormTypeGuesserRef;
use php2rs_rustfony_form::form_type_interface::{FormTypeInterface, FormTypeRef};
use php2rs_rustfony_form::php::{OPTIONS, closure_declaration};
use php2rs_rustfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;
use symfony_console::application::Application;
use symfony_console::exception::ConsoleError;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_options_resolver::{
    DEFAULT_DEPRECATION_MESSAGE, DefaultValue, OptionClosure, OptionsResolver,
};

use crate::console::descriptor::abstract_descriptor_test_case::string_matches_format;
use crate::fixtures::debug;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// This file, as the closures' declarations name it.
const FILE: &str = "Tests/Command/DebugCommandTest.php";

/// An options resolver error, as a form error.
fn resolver_error(error: &symfony_options_resolver::exception::Error) -> Error {
    Error::php(php2rs_compatibility_tools::value::Thrown::new(
        error.class().name(),
        error.message().clone(),
        0,
    ))
}

/// `FooType` of this test.
#[derive(Debug, Default, Clone, Copy)]
struct FooType;

impl FooType {
    const CLASS: &'static str = "Symfony\\Component\\Form\\Tests\\Command\\FooType";
}

impl FormTypeInterface for FooType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        (|| {
            resolver.set_required("foo")?;
            resolver.set_defined("bar")?;
            resolver.set_deprecated("bar", "vendor/package", "1.1", DEFAULT_DEPRECATION_MESSAGE)?;
            resolver.set_default(
                "empty_data",
                DefaultValue::lazy(|options| {
                    let foo_value = options.offset_get("foo")?;

                    Ok(
                        php2rs_rustfony_form::callable::Callable::new(move |arguments| {
                            let compound = arguments
                                .first()
                                .and_then(php2rs_rustfony_form::form_interface::form_of)
                                .is_some_and(|form| form.get_config().get_compound());
                            Ok(if compound {
                                Value::Array(PhpArray::list([foo_value.clone()]))
                            } else {
                                foo_value.clone()
                            })
                        })
                        .to_value(),
                    )
                })
                .declared(closure_declaration(
                    Self::CLASS,
                    FILE,
                    (304, 308),
                    &[(OPTIONS, "options")],
                )),
            )?;
            resolver.set_allowed_types("foo", "string")?;
            resolver.set_allowed_values(
                "foo",
                PhpArray::list([Value::from("bar"), Value::from("baz")]),
            )?;
            resolver.set_normalizer(
                "foo",
                OptionClosure::new(|_options, value| {
                    php2rs_compatibility_tools::value::ops::to_string(&value)
                        .map(Value::String)
                        .map_err(|thrown| {
                            symfony_options_resolver::exception::Error::other(
                                thrown.class,
                                thrown.message,
                            )
                        })
                })
                .declared(closure_declaration(
                    Self::CLASS,
                    FILE,
                    (311, 311),
                    &[(OPTIONS, "options"), ("", "value")],
                )),
            )?;
            resolver.set_info("foo", "Info")?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `InheritedOptionsType`: configures options of its parent `TextType`.
#[derive(Debug, Default, Clone, Copy)]
struct InheritedOptionsType;

impl InheritedOptionsType {
    const CLASS: &'static str = "Symfony\\Component\\Form\\Tests\\Command\\InheritedOptionsType";
}

impl FormTypeInterface for InheritedOptionsType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn get_parent(&self) -> Option<String> {
        Some(text_type::CLASS.to_owned())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        (|| {
            resolver.add_normalizer(
                "by_reference",
                OptionClosure::new(|_options, value| Ok(value)),
                false,
            )?;
            resolver.set_deprecated(
                "empty_data",
                "vendor/package",
                "1.1",
                DEFAULT_DEPRECATION_MESSAGE,
            )?;
            resolver.set_info("label", "Info")?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `['decorated' => false]`, with `interactive` when given.
fn undecorated(interactive: Option<bool>) -> ExecuteOptions {
    ExecuteOptions {
        decorated: Some(false),
        interactive,
        ..ExecuteOptions::default()
    }
}

/// The command input array.
fn input(entries: &[(&str, Value)]) -> PhpArray {
    let mut input = PhpArray::new();
    for (key, value) in entries {
        input.insert(*key, value.clone());
    }
    input
}

/// `new DebugCommand(new FormRegistry($extensions, new
/// ResolvedFormTypeFactory()), $namespaces, $types, [], [], null,
/// $dataClassTypes)` added to an application.
fn command(
    namespaces: Option<Vec<String>>,
    types: Vec<String>,
    extensions: Vec<FormExtensionRef>,
    data_class_types: Vec<String>,
) -> Result<symfony_console::application::SharedCommand, Box<dyn std::error::Error>> {
    register_type(FooType::CLASS, || Arc::new(FooType));
    register_type(InheritedOptionsType::CLASS, || {
        Arc::new(InheritedOptionsType)
    });
    debug::register();
    let form_registry = Arc::new(FormRegistry::new(
        extensions,
        Arc::new(ResolvedFormTypeFactory),
    ));
    let command = DebugCommand::command(
        form_registry,
        namespaces,
        types,
        Vec::new(),
        Vec::new(),
        data_class_types,
    )?;
    let mut application = Application::new("UNKNOWN", "UNKNOWN");
    application.add_command(command)?;
    Ok(application.find("debug:form")?)
}

/// `createCommandTester($namespaces, $types)`.
fn create_command_tester(
    namespaces: Option<&[&str]>,
    types: &[&str],
) -> Result<CommandTester, Box<dyn std::error::Error>> {
    let namespaces = namespaces.map(|n| n.iter().map(|s| (*s).to_owned()).collect());
    let types = types.iter().map(|s| (*s).to_owned()).collect();
    Ok(CommandTester::new(command(
        namespaces,
        types,
        Vec::new(),
        Vec::new(),
    )?))
}

/// The `InvalidArgumentException` (of symfony/console) a run failed with.
#[track_caller]
fn invalid_argument(result: Result<i64, ConsoleError>) -> String {
    match result {
        Err(ConsoleError::InvalidArgument(message)) => message,
        other => panic!("expected an InvalidArgumentException, got {other:?}"),
    }
}

#[test]
fn testDebugDefaults() -> TestResult {
    let mut tester = create_command_tester(None, &[])?;
    let ret = tester.execute(PhpArray::new(), undecorated(None))?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    assert!(tester.get_display(false)?.contains("Built-in form types"));
    Ok(())
}

#[test]
fn testDebugDeprecatedDefaults() -> TestResult {
    let mut tester = create_command_tester(
        Some(&["Symfony\\Component\\Form\\Tests\\Console\\Descriptor"]),
        &[text_type::CLASS, FooType::CLASS],
    )?;
    let ret = tester.execute(
        input(&[("--show-deprecated", Value::Bool(true))]),
        undecorated(None),
    )?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    assert_eq!(
        "\nBuilt-in form types (Symfony\\Component\\Form\\Extension\\Core\\Type)\n----------------------------------------------------------------\n\n TimezoneType\n\nService form types\n------------------\n\n * Symfony\\Component\\Form\\Tests\\Command\\FooType\n\n",
        tester.get_display(true)?
    );
    Ok(())
}

/// `UserData::class`.
const USER_DATA: &str = "Symfony\\Component\\Form\\Tests\\Fixtures\\AsFormType\\UserData";

/// `createCommandTester(extensions: $extensions, dataClassTypes: [UserData::class])`.
fn create_user_data_tester(
    extensions: Vec<FormExtensionRef>,
) -> Result<CommandTester, Box<dyn std::error::Error>> {
    Ok(CommandTester::new(command(
        None,
        Vec::new(),
        extensions,
        vec![USER_DATA.to_owned()],
    )?))
}

#[test]
fn testDebugDataClassTypesListing() -> TestResult {
    let mut tester = create_user_data_tester(Vec::new())?;
    let ret = tester.execute(PhpArray::new(), undecorated(None))?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    let display = tester.get_display(false)?;
    assert!(display.contains("Data class form types"));
    assert!(display.contains(USER_DATA));
    Ok(())
}

/// The anonymous extension that provides one data class type.
struct DataClassTypeExtension(Arc<DataClassType>);

impl FormExtensionInterface for DataClassTypeExtension {
    fn get_type(&self, _name: &str) -> Result<FormTypeRef, Error> {
        Ok(Arc::clone(&self.0) as FormTypeRef)
    }

    fn has_type(&self, name: &str) -> bool {
        name == self.0.get_data_class()
    }

    fn get_type_extensions(&self, _name: &str) -> Result<Vec<FormTypeExtensionRef>, Error> {
        Ok(Vec::new())
    }

    fn has_type_extensions(&self, _name: &str) -> bool {
        false
    }

    fn get_type_guesser(&self) -> Result<Option<FormTypeGuesserRef>, Error> {
        Ok(None)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[test]
fn testDebugDataClassTypeByFqcn() -> TestResult {
    let type_ = DataClassType::new(
        USER_DATA,
        form_type::CLASS,
        "user_data",
        Vec::new(),
        PhpArray::new(),
    );
    let mut tester =
        create_user_data_tester(vec![Arc::new(DataClassTypeExtension(Arc::new(type_)))])?;
    let ret = tester.execute(
        input(&[("class", Value::from(USER_DATA))]),
        undecorated(None),
    )?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    assert!(tester.get_display(false)?.contains("data_class"));
    Ok(())
}

#[test]
fn testDebugSingleFormType() -> TestResult {
    let mut tester = create_command_tester(None, &[])?;
    let ret = tester.execute(
        input(&[("class", Value::from("FormType"))]),
        undecorated(None),
    )?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    assert!(tester.get_display(false)?.contains(
        "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType (Block prefix: \"form\")"
    ));
    Ok(())
}

#[test]
fn testDebugDateTimeType() -> TestResult {
    let mut tester = create_command_tester(None, &[])?;
    let ret = tester.execute(
        input(&[("class", Value::from("DateTime"))]),
        undecorated(Some(false)),
    )?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    assert!(tester.get_display(false)?.contains(
        "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateTimeType (Block prefix: \"datetime\")"
    ));
    Ok(())
}

#[test]
fn testDebugFormTypeOption() -> TestResult {
    let mut tester = create_command_tester(None, &[])?;
    let ret = tester.execute(
        input(&[
            ("class", Value::from("FormType")),
            ("option", Value::from("method")),
        ]),
        undecorated(None),
    )?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    assert!(
        tester
            .get_display(false)?
            .contains("Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType (method)")
    );
    Ok(())
}

#[test]
fn testDebugSingleFormTypeNotFound() -> TestResult {
    let mut tester = create_command_tester(None, &[])?;
    let message = invalid_argument(tester.execute(
        input(&[("class", Value::from("NonExistentType"))]),
        undecorated(Some(false)),
    ));
    assert!(
        message.contains("Could not find type \"NonExistentType\""),
        "{message}"
    );
    Ok(())
}

#[test]
fn testDebugAmbiguousFormType() -> TestResult {
    let expected_message = "The type \"AmbiguousType\" is ambiguous.\n\nDid you mean one of these?\n    Symfony\\Component\\Form\\Tests\\Fixtures\\Debug\\A\\AmbiguousType\n    Symfony\\Component\\Form\\Tests\\Fixtures\\Debug\\B\\AmbiguousType";

    let mut tester = create_command_tester(
        Some(&[
            "Symfony\\Component\\Form\\Tests\\Fixtures\\Debug\\A",
            "Symfony\\Component\\Form\\Tests\\Fixtures\\Debug\\B",
        ]),
        &[],
    )?;

    let message = invalid_argument(tester.execute(
        input(&[("class", Value::from("AmbiguousType"))]),
        undecorated(Some(false)),
    ));
    assert!(message.contains(expected_message), "{message}");
    Ok(())
}

#[test]
fn testDebugAmbiguousFormTypeInteractive() -> TestResult {
    let mut tester = create_command_tester(
        Some(&[
            "Symfony\\Component\\Form\\Tests\\Fixtures\\Debug\\A",
            "Symfony\\Component\\Form\\Tests\\Fixtures\\Debug\\B",
        ]),
        &[],
    )?;

    tester.set_inputs(["0"]);
    let ret = tester.execute(
        input(&[("class", Value::from("AmbiguousType"))]),
        undecorated(Some(true)),
    )?;

    // assertCommandIsSuccessful()
    assert_eq!(0, ret, "Returns 0 in case of success");
    let output = tester.get_display(true)?;
    let format = "
 The type \"AmbiguousType\" is ambiguous.

Select one of the following form types to display its information: [%A\\A\\AmbiguousType]:
  [0] %A\\A\\AmbiguousType
  [1] %A\\B\\AmbiguousType
%A
%A\\A\\AmbiguousType (Block prefix: \"ambiguous\")
%A
";
    assert!(
        string_matches_format(format, &output),
        "{output:?} does not match format {format:?}"
    );
    Ok(())
}

#[test]
fn testDebugInvalidFormType() -> TestResult {
    let mut tester = create_command_tester(None, &[])?;
    let result = tester.execute(
        input(&[("class", Value::from("test"))]),
        ExecuteOptions::default(),
    );
    // expectException(\InvalidArgumentException::class)
    assert!(
        matches!(&result, Err(e) if e.is_invalid_argument()),
        "{result:?}"
    );
    Ok(())
}

#[test]
fn testDebugCustomFormTypeOption() -> TestResult {
    let mut tester = create_command_tester(Some(&[]), &[FooType::CLASS])?;
    let ret = tester.execute(
        input(&[
            ("class", Value::from(FooType::CLASS)),
            ("option", Value::from("foo")),
        ]),
        undecorated(None),
    )?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    let format = r#"
Symfony\Component\Form\Tests\Command\FooType (foo)
==================================================

 ---------------- -----------%s
  Info             "Info"    %s
 ---------------- -----------%s
  Required         true      %s
 ---------------- -----------%s
  Default          -         %s
 ---------------- -----------%s
  Allowed types    [         %s
                     "string"%s
                   ]         %s
 ---------------- -----------%s
  Allowed values   [         %s
                     "bar",  %s
                     "baz"   %s
                   ]         %s
 ---------------- -----------%s
  Normalizers      [         %s
                     Closure(%s
                       class:%s
                       file: %s
                       line: %s
                     }       %s
                   ]         %s
 ---------------- -----------%s
  Nested Options   -         %s
 ---------------- -----------%s

"#;
    let display = tester.get_display(true)?;
    assert!(
        string_matches_format(format, &display),
        "{display:?} does not match format {format:?}"
    );
    Ok(())
}

/// One completion data set: its name, the input and the suggestions.
type CompletionCase = (&'static str, Vec<&'static str>, Vec<String>);

/// `provideCompletionSuggestions()`.
fn provide_completion_suggestions() -> Result<Vec<CompletionCase>, Box<dyn std::error::Error>> {
    let button_options: Vec<String> = [
        "block_name",
        "block_prefix",
        "disabled",
        "label",
        "label_format",
        "row_attr",
        "label_html",
        "label_translation_parameters",
        "attr_translation_parameters",
        "attr",
        "translation_domain",
        "auto_initialize",
        "priority",
        "form_attr",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    Ok(vec![
        (
            "option --format",
            vec!["--format", ""],
            vec!["txt".to_owned(), "json".to_owned()],
        ),
        ("form_type", vec![""], get_core_types()?),
        (
            "option for FQCN",
            vec![
                "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType",
                "",
            ],
            button_options.clone(),
        ),
        (
            "option for short name",
            vec!["ButtonType", ""],
            button_options,
        ),
        (
            "option for ambiguous form type",
            vec!["Type", ""],
            Vec::new(),
        ),
        (
            "option for invalid form type",
            vec!["NotExistingFormType", ""],
            Vec::new(),
        ),
    ])
}

#[test]
fn testComplete() -> TestResult {
    for (name, input, expected_suggestions) in provide_completion_suggestions()? {
        let tester =
            CommandCompletionTester::new(command(None, Vec::new(), Vec::new(), Vec::new())?);
        assert_eq!(expected_suggestions, tester.complete(&input)?, "{name}");
    }
    Ok(())
}

#[test]
fn testDebugCustomFormTypeConfiguringInheritedOptions() -> TestResult {
    let mut tester = create_command_tester(Some(&[]), &[InheritedOptionsType::CLASS])?;
    let ret = tester.execute(
        input(&[("class", Value::from(InheritedOptionsType::CLASS))]),
        undecorated(None),
    )?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    let display = tester.get_display(true)?;
    assert!(
        string_matches_format(
            "%AOverridden options%AFormType%Aby_reference%Aempty_data%Alabel%A",
            &display
        ),
        "{display}"
    );
    Ok(())
}
