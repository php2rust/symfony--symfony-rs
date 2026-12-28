//! Port of EnumFormTypeGuesserTest.php, with the fixtures
//! EnumFormTypeGuesserCase.php and EnumFormTypeGuesserChildCase.php.
//!
//! Upstream: symfony/form Tests/EnumFormTypeGuesserTest.php Tests/Fixtures/EnumFormTypeGuesserCase.php Tests/Fixtures/EnumFormTypeGuesserChildCase.php

use std::sync::Once;

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, Visibility};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::enum_form_type_guesser::EnumFormTypeGuesser;
use php2rs_rustfony_form::extension::core::types::enum_type;
use php2rs_rustfony_form::form_type_guesser_interface::FormTypeGuesserInterface;
use php2rs_rustfony_form::guess::{HIGH_CONFIDENCE, TypeGuess, ValueGuess};
use php2rs_rustfony_form::php;
use symfony_type_info::class_table;

type Result<T = (), E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

const CASE: &str = "Symfony\\Component\\Form\\Tests\\Fixtures\\EnumFormTypeGuesserCase";
const CHILD_CASE: &str = "Symfony\\Component\\Form\\Tests\\Fixtures\\EnumFormTypeGuesserChildCase";
const CASE_ENUM: &str = "Symfony\\Component\\Form\\Tests\\Fixtures\\EnumFormTypeGuesserCaseEnum";
const BACKED_CASE_ENUM: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\BackedEnumFormTypeGuesserCaseEnum";

/// `enum EnumFormTypeGuesserCaseEnum { case Foo; case Bar; }`.
fn case_enum_cases() -> Vec<Value> {
    let cases = [("Foo".to_owned(), None), ("Bar".to_owned(), None)];
    EnumCase::declare(CASE_ENUM, &cases)
        .into_iter()
        .map(|case| Value::Object(case.object()))
        .collect()
}

/// `enum BackedEnumFormTypeGuesserCaseEnum: string { case Foo = 'foo'; case Bar = 'bar'; }`.
fn backed_case_enum_cases() -> Vec<Value> {
    let cases = [
        ("Foo".to_owned(), Some(Value::from("foo"))),
        ("Bar".to_owned(), Some(Value::from("bar"))),
    ];
    EnumCase::declare(BACKED_CASE_ENUM, &cases)
        .into_iter()
        .map(|case| Value::Object(case.object()))
        .collect()
}

/// Declares the fixture classes and enums.
fn declare_fixtures() {
    static DECLARED: Once = Once::new();
    DECLARED.call_once(|| {
        php::register_enum(CASE_ENUM, false, case_enum_cases);
        php::register_enum(BACKED_CASE_ENUM, true, backed_case_enum_cases);
        let typed = |name: &str, ty: &str| PropertyInfo::new(name).typed(ty);
        let case = ClassInfo::new(CASE)
            .property(typed("string", "string"))
            .property(typed(
                "undefinedEnum",
                "Symfony\\Component\\Form\\Tests\\Fixtures\\UndefinedEnum",
            ))
            .property(typed("enum", CASE_ENUM))
            .property(typed("nullableEnum", &format!("?{CASE_ENUM}")))
            .property(typed("backedEnum", BACKED_CASE_ENUM))
            .property(typed("nullableBackedEnum", &format!("?{BACKED_CASE_ENUM}")))
            .property(typed(
                "enumUnion",
                &format!("{CASE_ENUM}|{BACKED_CASE_ENUM}"),
            ))
            .property(typed(
                "enumIntersection",
                &format!("{CASE_ENUM}&{BACKED_CASE_ENUM}"),
            ))
            .property(typed("privateEnum", CASE_ENUM).visibility(Visibility::Private));
        let child = ClassInfo::new(CHILD_CASE).extends(&case);
        class_table::declare_class(case);
        class_table::declare_class(child);
    });
}

/// `new TypeGuess(FormEnumType::class, ['class' => $enum], Guess::HIGH_CONFIDENCE)`.
fn type_guess(enum_: &str) -> Result<TypeGuess> {
    let mut options = PhpArray::new();
    options.insert("class", Value::from(enum_));
    Ok(TypeGuess::new(enum_type::CLASS, options, HIGH_CONFIDENCE)?)
}

/// `new ValueGuess($required, Guess::HIGH_CONFIDENCE)`.
fn value_guess(required: bool) -> Result<ValueGuess> {
    Ok(ValueGuess::new(Value::from(required), HIGH_CONFIDENCE)?)
}

#[test]
fn testGuessType() -> Result {
    declare_fixtures();
    let provide_guess_type_cases = [
        (
            "Undefined class",
            None,
            "UndefinedClass",
            "undefinedProperty",
        ),
        ("Undefined property", None, CASE, "undefinedProperty"),
        (
            "Undefined property of a child class",
            None,
            CHILD_CASE,
            "undefinedProperty",
        ),
        ("Undefined enum", None, CASE, "undefinedEnum"),
        ("Non-enum property", None, CASE, "string"),
        ("Enum property", Some(type_guess(CASE_ENUM)?), CASE, "enum"),
        (
            "Nullable enum property",
            Some(type_guess(CASE_ENUM)?),
            CASE,
            "nullableEnum",
        ),
        (
            "Backed enum property",
            Some(type_guess(BACKED_CASE_ENUM)?),
            CASE,
            "backedEnum",
        ),
        (
            "Nullable backed enum property",
            Some(type_guess(BACKED_CASE_ENUM)?),
            CASE,
            "nullableBackedEnum",
        ),
        (
            "Private enum property",
            Some(type_guess(CASE_ENUM)?),
            CASE,
            "privateEnum",
        ),
        (
            "Private enum property of a parent class",
            Some(type_guess(CASE_ENUM)?),
            CHILD_CASE,
            "privateEnum",
        ),
        ("Enum union property", None, CASE, "enumUnion"),
        ("Enum intersection property", None, CASE, "enumIntersection"),
    ];
    for (name, expected, class, property) in provide_guess_type_cases {
        let type_guesser = EnumFormTypeGuesser::new();
        let type_guess = type_guesser.guess_type(class, property)?;
        assert_eq!(expected.as_ref(), type_guess.as_deref(), "{name}");
    }
    Ok(())
}

#[test]
fn testGuessRequired() -> Result {
    declare_fixtures();
    let provide_guess_required_cases = [
        ("Unknown class", None, "UndefinedClass", "undefinedProperty"),
        ("Unknown property", None, CASE, "undefinedProperty"),
        ("Undefined enum", None, CASE, "undefinedEnum"),
        ("Non-enum property", None, CASE, "string"),
        ("Enum property", Some(value_guess(true)?), CASE, "enum"),
        (
            "Nullable enum property",
            Some(value_guess(false)?),
            CASE,
            "nullableEnum",
        ),
        (
            "Backed enum property",
            Some(value_guess(true)?),
            CASE,
            "backedEnum",
        ),
        (
            "Nullable backed enum property",
            Some(value_guess(false)?),
            CASE,
            "nullableBackedEnum",
        ),
        (
            "Private enum property",
            Some(value_guess(true)?),
            CASE,
            "privateEnum",
        ),
        (
            "Private enum property of a parent class",
            Some(value_guess(true)?),
            CHILD_CASE,
            "privateEnum",
        ),
        ("Enum union property", None, CASE, "enumUnion"),
        ("Enum intersection property", None, CASE, "enumIntersection"),
    ];
    for (name, expected, class, property) in provide_guess_required_cases {
        let type_guesser = EnumFormTypeGuesser::new();
        let value_guess = type_guesser.guess_required(class, property)?;
        assert_eq!(expected.as_ref(), value_guess.as_deref(), "{name}");
    }
    Ok(())
}
