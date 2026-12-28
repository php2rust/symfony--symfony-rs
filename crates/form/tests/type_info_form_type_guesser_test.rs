//! Port of TypeInfoFormTypeGuesserTest.php.
//!
//! Upstream: symfony/form Tests/TypeInfoFormTypeGuesserTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{
    checkbox_type, date_interval_type, date_time_type, integer_type, number_type,
};
use php2rs_rustfony_form::form_type_guesser_interface::FormTypeGuesserInterface;
use php2rs_rustfony_form::guess::{LOW_CONFIDENCE, MEDIUM_CONFIDENCE, TypeGuess, ValueGuess};
use php2rs_rustfony_form::type_info_form_type_guesser::TypeInfoFormTypeGuesser;
use symfony_cache::ArrayAdapter;
use symfony_type_info::reflection::Subject;
use symfony_type_info::type_context::TypeContext;
use symfony_type_info::type_resolver::TypeResolverInterface;
use symfony_type_info::{Exception, Type};

use crate::fixtures::classes::{self, TYPE_INFO_CASE as CASE, TYPE_INFO_CHILD_CASE as CHILD_CASE};

/// The mock whose `resolve()` is never called.
pub struct NeverResolver;

impl TypeResolverInterface for NeverResolver {
    fn resolve(&self, _: &Subject<'_>, _: Option<&TypeContext>) -> Result<Type, Exception> {
        panic!("resolve() must not be called");
    }
}

/// A guesser that reads the guesses another one put in the cache.
fn cached_guesser(class: &str, property: &str) -> Result<TypeInfoFormTypeGuesser, Error> {
    let cache = Arc::new(ArrayAdapter::new());
    TypeInfoFormTypeGuesser::new(None, Some(Arc::clone(&cache) as _))
        .guess_type(class, property)?;

    Ok(TypeInfoFormTypeGuesser::new(
        Some(Arc::new(NeverResolver)),
        Some(cache),
    ))
}

fn assert_guess_type(
    guesser: &TypeInfoFormTypeGuesser,
    name: &str,
    expected: Option<(&str, Option<&str>)>,
    class: &str,
    property: &str,
) -> Result<(), Error> {
    let expected = expected
        .map(|(type_, input)| {
            let options = input.map_or_else(PhpArray::new, |input| arr!["input" => input]);
            TypeGuess::new(type_, options, MEDIUM_CONFIDENCE)
        })
        .transpose()?;

    assert_eq!(
        expected.as_ref(),
        guesser.guess_type(class, property)?.as_deref(),
        "{name}"
    );
    Ok(())
}

/// A type and its `input` option.
type ExpectedType = Option<(&'static str, Option<&'static str>)>;

/// The data provider `provideGuessTypeCases`: the type and its `input`
/// option.
const GUESS_TYPE_CASES: &[(&str, ExpectedType, &str, &str)] = &[
    ("undefined class", None, "UndefinedClass", "property"),
    ("undefined property", None, CASE, "undefined"),
    ("untyped", None, CASE, "untyped"),
    ("mixed", None, CASE, "mixed"),
    ("string", None, CASE, "string"),
    ("union", None, CASE, "union"),
    ("array", None, CASE, "array"),
    ("enumeration", None, CASE, "enum"),
    (
        "date time immutable subclass",
        None,
        CASE,
        "dateTimeSubclass",
    ),
    ("int", Some((integer_type::CLASS, None)), CASE, "int"),
    (
        "nullable int",
        Some((integer_type::CLASS, None)),
        CASE,
        "nullableInt",
    ),
    (
        "private int",
        Some((integer_type::CLASS, None)),
        CASE,
        "privateInt",
    ),
    (
        "private int of a parent class",
        Some((integer_type::CLASS, None)),
        CHILD_CASE,
        "privateInt",
    ),
    ("float", Some((number_type::CLASS, None)), CASE, "float"),
    ("bool", Some((checkbox_type::CLASS, None)), CASE, "bool"),
    (
        "nullable bool",
        Some((checkbox_type::CLASS, None)),
        CASE,
        "nullableBool",
    ),
    (
        "date time interface",
        Some((date_time_type::CLASS, Some("datetime_immutable"))),
        CASE,
        "dateTimeInterface",
    ),
    (
        "date time",
        Some((date_time_type::CLASS, Some("datetime"))),
        CASE,
        "dateTime",
    ),
    (
        "nullable date time immutable",
        Some((date_time_type::CLASS, Some("datetime_immutable"))),
        CASE,
        "dateTimeImmutable",
    ),
    (
        "date point",
        Some((date_time_type::CLASS, Some("date_point"))),
        CASE,
        "datePoint",
    ),
    (
        "date interval",
        Some((date_interval_type::CLASS, None)),
        CASE,
        "dateInterval",
    ),
];

#[test]
fn testGuessType() -> Result<(), Error> {
    classes::load();
    let guesser = TypeInfoFormTypeGuesser::new(None, None);
    for (name, expected, class, property) in GUESS_TYPE_CASES {
        assert_guess_type(&guesser, name, *expected, class, property)?;
    }
    Ok(())
}

#[test]
fn testGuessTypeFromCache() -> Result<(), Error> {
    classes::load();
    for (name, expected, class, property) in GUESS_TYPE_CASES {
        let guesser = cached_guesser(class, property)?;
        assert_guess_type(&guesser, name, *expected, class, property)?;
    }
    Ok(())
}

fn assert_guess_required(
    guesser: &TypeInfoFormTypeGuesser,
    name: &str,
    is_guessed: bool,
    class: &str,
    property: &str,
) -> Result<(), Error> {
    let expected = is_guessed
        .then(|| ValueGuess::new(Value::Bool(false), LOW_CONFIDENCE))
        .transpose()?;

    assert_eq!(
        expected.as_ref(),
        guesser.guess_required(class, property)?.as_deref(),
        "{name}"
    );
    Ok(())
}

/// The data provider `provideGuessRequiredCases`: whether the guess is
/// `new ValueGuess(false, Guess::LOW_CONFIDENCE)` or `null`.
const GUESS_REQUIRED_CASES: &[(&str, bool, &str, &str)] = &[
    ("undefined class", false, "UndefinedClass", "property"),
    ("undefined property", false, CASE, "undefined"),
    ("untyped", false, CASE, "untyped"),
    ("mixed", false, CASE, "mixed"),
    ("string", false, CASE, "string"),
    ("int", false, CASE, "int"),
    ("date time", false, CASE, "dateTime"),
    ("nullable string", true, CASE, "nullableString"),
    ("nullable int", true, CASE, "nullableInt"),
    (
        "private nullable int of a parent class",
        true,
        CHILD_CASE,
        "privateInt",
    ),
    (
        "nullable date time immutable",
        true,
        CASE,
        "dateTimeImmutable",
    ),
    ("bool", true, CASE, "bool"),
    ("nullable bool", true, CASE, "nullableBool"),
];

#[test]
fn testGuessRequired() -> Result<(), Error> {
    classes::load();
    let guesser = TypeInfoFormTypeGuesser::new(None, None);
    for (name, guessed, class, property) in GUESS_REQUIRED_CASES {
        assert_guess_required(&guesser, name, *guessed, class, property)?;
    }
    Ok(())
}

#[test]
fn testGuessRequiredFromCache() -> Result<(), Error> {
    classes::load();
    for (name, guessed, class, property) in GUESS_REQUIRED_CASES {
        let guesser = cached_guesser(class, property)?;
        assert_guess_required(&guesser, name, *guessed, class, property)?;
    }
    Ok(())
}
