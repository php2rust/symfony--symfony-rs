//! Port of Symfony\Component\Console\Tests\ArgumentResolver\ValueResolver\MapInputValueResolverTest.php.
//!
//! The test file's input classes are declared to the resolver
//! (`register_input_class`) and, for the validator, to the class table
//! of symfony/type-info with their constraint attributes. The validator
//! is symfony/validator's (`enableAttributeMapping()`) through its
//! `InputValidatorAdapter`.
//!
//! Upstream: symfony/console Tests/ArgumentResolver/ValueResolver/MapInputValueResolverTest.php

#![expect(
    clippy::expect_used,
    reason = "a helper's failed step is a test failure"
)]

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo};
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_console::argument_resolver::value_resolver::backed_enum_value_resolver::BackedEnumValueResolver;
use php2rs_rustfony_console::argument_resolver::value_resolver::builtin_type_value_resolver::BuiltinTypeValueResolver;
use php2rs_rustfony_console::argument_resolver::value_resolver::date_time_value_resolver::DateTimeValueResolver;
use php2rs_rustfony_console::argument_resolver::value_resolver::input_file_value_resolver::InputFileValueResolver;
use php2rs_rustfony_console::argument_resolver::value_resolver::map_input_value_resolver::{
    INPUT_VALIDATION_FAILED_EXCEPTION, InputValidator, MapInputValueResolver,
};
use php2rs_rustfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use php2rs_rustfony_console::attribute::argument::Argument;
use php2rs_rustfony_console::attribute::map_input::{
    InputClassDocs, MapInput, register_documented_input_class, register_input_class,
};
use php2rs_rustfony_console::attribute::option::Option as OptionAttribute;
use php2rs_rustfony_console::attribute::reflection::doc_block_type_resolver::FileContext;
use php2rs_rustfony_console::attribute::reflection::reflection_member::{
    MemberAttribute, Parameter, ReflectionMember,
};
use php2rs_rustfony_console::exception::{ConsoleError, Result};
use php2rs_rustfony_console::input::file::input_file::{INPUT_FILE_CLASS, InputFile};
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::input::input_argument::InputArgument;
use php2rs_rustfony_console::input::input_definition::Item;
use php2rs_rustfony_console::input::input_option::{InputOption, VALUE_IS_ARRAY, VALUE_REQUIRED};
use php2rs_rustfony_console::php::{enum_cases, register_enum};
use symfony_type_info::class_table::{self, ClassKind};
use symfony_validator::console_input::InputValidatorAdapter;
use symfony_validator::php::attribute::{
    self, Argument as AttributeArgument, Attribute, ClassAttributes,
};
use symfony_validator::validator_builder::ValidatorBuilder;

use crate::resolver_support::{closure, input, invoke};

const NAMESPACE: &str = "Symfony\\Component\\Console\\Tests\\ArgumentResolver\\ValueResolver\\";
const ASSERT: &str = "Symfony\\Component\\Validator\\Constraints\\";

fn class(name: &str) -> String {
    format!("{NAMESPACE}{name}")
}

/// A public typed property, with a default value or none.
fn property(class: &str, ty: &str, name: &str, default: Option<Value>) -> PropertyInfo {
    let mut property = PropertyInfo::new(name).typed(ty);
    class.clone_into(&mut property.class);
    if let Some(default) = default {
        property = property.default_value(default);
    }
    property
}

/// `DummyStatus::$name`.
fn status(name: &str) -> Value {
    enum_cases(&class("DummyStatus"))
        .and_then(|cases| cases.into_iter().find(|c| c.name() == name))
        .map(|case| Value::Object(case.object()))
        .expect("a case")
}

/// Declares an input class: to the resolver with its console attributes,
/// to the class table and the validator with its constraints.
fn declare_class(name: &str, properties: Vec<(PropertyInfo, MemberAttribute, Vec<Attribute>)>) {
    let mut info = ClassInfo::new(&class(name));
    let mut console_attributes = Vec::new();
    let mut constraints = ClassAttributes::default();
    for (property, console_attribute, property_constraints) in properties {
        console_attributes.push((property.name.clone(), vec![console_attribute]));
        if !property_constraints.is_empty() {
            constraints
                .properties
                .push((property.name.clone(), property_constraints));
        }
        info = info.property(property);
    }
    class_table::declare(info.clone(), ClassKind::Class);
    attribute::declare(&info.name, constraints);
    register_input_class(info, &console_attributes);
}

/// The test file's classes, once.
fn declare() {
    static DECLARED: Once = Once::new();
    DECLARED.call_once(|| {
        register_enum(
            &class("DummyStatus"),
            &[
                ("Pending", Some(Value::from("pending"))),
                ("Active", Some(Value::from("active"))),
                ("Inactive", Some(Value::from("inactive"))),
            ],
        );
        let dummy = class("DummyInput");
        declare_class(
            "DummyInput",
            vec![
                (
                    property(&dummy, "string", "username", None),
                    Argument::default().into(),
                    vec![],
                ),
                (
                    property(&dummy, "?string", "email", Some(Value::Null)),
                    OptionAttribute::default().into(),
                    vec![],
                ),
            ],
        );
        let dated = class("DummyInputWithDateTimeAndEnum");
        declare_class(
            "DummyInputWithDateTimeAndEnum",
            vec![
                (
                    property(&dated, "DateTimeImmutable", "createdAt", None),
                    Argument::default().into(),
                    vec![],
                ),
                (
                    property(
                        &dated,
                        &class("DummyStatus"),
                        "status",
                        Some(status("Pending")),
                    ),
                    OptionAttribute::default().into(),
                    vec![],
                ),
            ],
        );
        for (name, email_groups) in [
            ("DummyValidatedInput", None),
            ("DummyGroupValidatedInput", Some("strict")),
        ] {
            let validated = class(name);
            let mut email = Attribute::new(&format!("{ASSERT}Email"));
            if let Some(group) = email_groups {
                email = email.named(
                    "groups",
                    AttributeArgument::Value(Value::Array(PhpArray::list([Value::from(group)]))),
                );
            }
            declare_class(
                name,
                vec![
                    (
                        property(&validated, "string", "username", None),
                        Argument::default().into(),
                        vec![Attribute::new(&format!("{ASSERT}NotBlank"))],
                    ),
                    (
                        property(&validated, "?string", "email", Some(Value::Null)),
                        OptionAttribute::default().into(),
                        vec![email],
                    ),
                ],
            );
        }
    });
}

/// `new MapInputValueResolver(new BuiltinTypeValueResolver(), new
/// BackedEnumValueResolver(), new DateTimeValueResolver(), $validator)`.
fn resolver(validator: Option<Arc<dyn InputValidator>>) -> MapInputValueResolver {
    declare();
    MapInputValueResolver::new(
        Arc::new(BuiltinTypeValueResolver),
        Arc::new(BackedEnumValueResolver),
        Arc::new(DateTimeValueResolver::default()),
        validator,
    )
}

/// `Validation::createValidatorBuilder()->enableAttributeMapping()->getValidator()`.
fn validator() -> Arc<dyn InputValidator> {
    let mut builder = ValidatorBuilder::new();
    builder
        .enable_attribute_mapping()
        .expect("enableAttributeMapping");
    Arc::new(InputValidatorAdapter(builder.get_validator()))
}

/// `new ArrayInput($parameters, new InputDefinition([new
/// InputArgument($argument), new InputOption($option)]))`.
fn username_email(parameters: PhpArray) -> Input {
    input(
        parameters,
        vec![
            Item::from(InputArgument::simple("username", None, "").expect("argument")),
            Item::from(InputOption::simple("email", None, None, "").expect("option")),
        ],
    )
}

/// `$resolver->resolve('input', $input, new ReflectionMember(...))` of
/// `#[MapInput(...)] $class $input`.
fn resolve(
    resolver: &MapInputValueResolver,
    input: &Input,
    class_name: &str,
    map_input: MapInput,
) -> Result<Vec<Value>> {
    let parameter = Parameter::new("input")
        .typed(&class(class_name))
        .with(map_input);
    resolver.resolve(
        "input",
        input,
        &ReflectionMember::new(&parameter, &invoke()),
    )
}

/// `$object->$name`.
fn property_of(object: &Value, name: &str) -> Value {
    object
        .as_object()
        .and_then(|o| o.property(name.as_bytes()))
        .unwrap_or(Value::Null)
}

fn class_of(value: &Value) -> String {
    value.as_object().map_or_default(|o| o.class().to_owned())
}

#[test]
fn testResolveMapInput() {
    let resolver = resolver(None);
    let input = username_email(php_array!["username" => "john", "--email" => "john@example.com"]);

    let result = resolve(&resolver, &input, "DummyInput", MapInput::default()).expect("resolve");

    assert_eq!(1, result.len());
    assert_eq!(class("DummyInput"), class_of(&result[0]));
    assert_eq!(Value::from("john"), property_of(&result[0], "username"));
    assert_eq!(
        Value::from("john@example.com"),
        property_of(&result[0], "email")
    );
}

#[test]
fn testDoesNotResolveWithoutAttribute() {
    let resolver = resolver(None);
    let input = input(
        php_array!["username" => "john"],
        vec![Item::from(
            InputArgument::simple("username", None, "").expect("argument"),
        )],
    );
    let parameter = Parameter::new("username").typed("string");

    let result = resolver
        .resolve(
            "username",
            &input,
            &ReflectionMember::new(&parameter, &closure()),
        )
        .expect("resolve");

    assert_eq!(Vec::<Value>::new(), result);
}

#[test]
fn testDoesNotResolveBuiltinTypes() {
    let resolver = resolver(None);
    let input = input(
        php_array!["count" => "5"],
        vec![Item::from(
            InputArgument::simple("count", None, "").expect("argument"),
        )],
    );
    let parameter = Parameter::new("count").typed("int");

    let result = resolver
        .resolve(
            "count",
            &input,
            &ReflectionMember::new(&parameter, &closure()),
        )
        .expect("resolve");

    assert_eq!(Vec::<Value>::new(), result);
}

#[test]
fn testResolvesDateTimeAndBackedEnum() {
    let resolver = resolver(None);
    let input = input(
        php_array!["created-at" => "2024-01-15", "--status" => "active"],
        vec![
            Item::from(InputArgument::simple("created-at", None, "").expect("argument")),
            Item::from(InputOption::simple("status", None, None, "").expect("option")),
        ],
    );

    let result = resolve(
        &resolver,
        &input,
        "DummyInputWithDateTimeAndEnum",
        MapInput::default(),
    )
    .expect("resolve");

    assert_eq!(1, result.len());
    assert_eq!(class("DummyInputWithDateTimeAndEnum"), class_of(&result[0]));
    let created_at = property_of(&result[0], "createdAt");
    assert_eq!("DateTimeImmutable", class_of(&created_at));
    assert_eq!(
        "2024-01-15",
        date_of(&created_at).expect("a date").format("Y-m-d")
    );
    // assertSame(DummyStatus::Active, ...): the same case of the enum
    let status_value = property_of(&result[0], "status");
    assert_eq!(class("DummyStatus"), class_of(&status_value));
    assert_eq!(Value::from("Active"), property_of(&status_value, "name"));
}

#[test]
fn testResolvesBackedEnumList() {
    let resolver = resolver(None);
    let input = input(
        php_array!["--statuses" => php_array!["active", "pending"]],
        vec![Item::from(
            InputOption::simple("statuses", None, Some(VALUE_REQUIRED | VALUE_IS_ARRAY), "")
                .expect("option"),
        )],
    );
    let name = class("DummyInputWithEnumList");
    register_documented_input_class(
        ClassInfo::new(&name).property(property(
            &name,
            "array",
            "statuses",
            Some(Value::Array(PhpArray::new())),
        )),
        &[(
            "statuses".to_owned(),
            vec![OptionAttribute::default().into()],
        )],
        Vec::new(),
        &InputClassDocs {
            file: Some(Arc::new(FileContext::new(
                NAMESPACE.trim_end_matches('\\'),
                &[],
            ))),
            constructor: None,
            properties: vec![(
                "statuses".to_owned(),
                "/** @var list<DummyStatus> */".to_owned(),
            )],
        },
    );

    let result = resolve(
        &resolver,
        &input,
        "DummyInputWithEnumList",
        MapInput::default(),
    )
    .expect("resolve");

    assert_eq!(1, result.len());
    assert_eq!(name, class_of(&result[0]));
    let Value::Array(statuses) = property_of(&result[0], "statuses") else {
        panic!("a list");
    };
    let statuses: Vec<(String, Value)> = statuses
        .values()
        .map(|status| (class_of(status), property_of(status, "name")))
        .collect();
    assert_eq!(
        vec![
            (class("DummyStatus"), Value::from("Active")),
            (class("DummyStatus"), Value::from("Pending")),
        ],
        statuses
    );
}

#[test]
fn testValidationPassesWithValidInput() {
    let resolver = resolver(Some(validator()));
    let input = username_email(php_array!["username" => "john", "--email" => "john@example.com"]);

    let result = resolve(
        &resolver,
        &input,
        "DummyValidatedInput",
        MapInput::default(),
    )
    .expect("resolve");

    assert_eq!(1, result.len());
    assert_eq!(Value::from("john"), property_of(&result[0], "username"));
    assert_eq!(
        Value::from("john@example.com"),
        property_of(&result[0], "email")
    );
}

#[test]
fn testValidationFailsWithInvalidInput() {
    let resolver = resolver(Some(validator()));
    let input = username_email(php_array!["username" => "", "--email" => "not-an-email"]);

    let Err(ConsoleError::Thrown(e)) = resolve(
        &resolver,
        &input,
        "DummyValidatedInput",
        MapInput::default(),
    ) else {
        panic!("Expected InputValidationFailedException was not thrown.");
    };
    assert_eq!(INPUT_VALIDATION_FAILED_EXCEPTION, e.class);
    let violations = match e.property("violations") {
        Some(Value::Array(list)) => list.len(),
        _ => 0,
    };
    assert!(violations > 0);
    let message = e.message.to_string_lossy();
    assert!(message.contains("username:"));
    assert!(message.contains("--email:"));
    assert!(!message.contains("Object("));
}

#[test]
fn testValidationSkippedWhenNoValidator() {
    let resolver = resolver(None);
    let input = username_email(php_array!["username" => "", "--email" => "not-an-email"]);

    let result = resolve(
        &resolver,
        &input,
        "DummyValidatedInput",
        MapInput::default(),
    )
    .expect("resolve");

    assert_eq!(1, result.len());
    assert_eq!(Value::from(""), property_of(&result[0], "username"));
}

#[test]
fn testValidationWithGroupsSkipsNonMatchingConstraints() {
    let resolver = resolver(Some(validator()));
    let input = username_email(php_array!["username" => "", "--email" => "john@example.com"]);

    let result = resolve(
        &resolver,
        &input,
        "DummyGroupValidatedInput",
        MapInput::new(Some(vec!["strict".to_owned()])),
    )
    .expect("resolve");

    assert_eq!(1, result.len());
    assert_eq!(Value::from(""), property_of(&result[0], "username"));
}

#[test]
fn testValidationWithGroupsEnforcesMatchingConstraints() {
    let resolver = resolver(Some(validator()));
    let input = username_email(php_array!["username" => "", "--email" => "not-an-email"]);

    let error = resolve(
        &resolver,
        &input,
        "DummyGroupValidatedInput",
        MapInput::new(Some(vec!["strict".to_owned()])),
    )
    .expect_err("an InputValidationFailedException");

    assert_eq!(INPUT_VALIDATION_FAILED_EXCEPTION, error.class());
}

#[test]
fn testResolvesInputFile() {
    let name = class("DummyInputWithInputFile");
    let file = property(&name, INPUT_FILE_CLASS, "file", None);
    declare_class(
        "DummyInputWithInputFile",
        vec![(file, Argument::default().into(), vec![])],
    );
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let input = input(
        php_array!["file" => path],
        vec![Item::from(
            InputArgument::simple("file", None, "").expect("argument"),
        )],
    );

    let result = resolve(
        &resolver(None).with_input_file_resolver(Some(Arc::new(InputFileValueResolver))),
        &input,
        "DummyInputWithInputFile",
        MapInput::default(),
    )
    .expect("resolve");

    assert_eq!(1, result.len());
    let file = property_of(&result[0], "file");
    let file = InputFile::of(&file).expect("an InputFile");
    assert_eq!(path.as_bytes(), file.get_pathname());
}
