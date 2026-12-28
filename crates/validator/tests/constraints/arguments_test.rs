//! `new $class(...$arguments)` for constraint classes: how PHP binds the
//! arguments (messages from PHP 8.4, without the file and line PHP adds),
//! and the constraints the built-in factories build.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::arguments::{Arguments, new_constraint};
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::constraints::regex::{Regex, RegexOptions};
use php2rs_rustfony_validator::exception::Error;

use crate::common::TestResult;

const REGEX: &str = "Symfony\\Component\\Validator\\Constraints\\Regex";

fn error(class: &str, arguments: Arguments) -> Option<(String, String)> {
    new_constraint(class, arguments)
        .err()
        .map(|e: Error| (e.class_name(), e.message))
}

#[test]
fn unknownNamedParameter() {
    assert_eq!(
        error(REGEX, Arguments::new().named("foo", Value::Int(1))),
        Some((
            "Error".to_owned(),
            "Unknown named parameter $foo".to_owned()
        ))
    );
}

#[test]
fn namedParameterOverwritesPositional() {
    assert_eq!(
        error(
            REGEX,
            Arguments::new()
                .with(Value::string("/a/"))
                .named("pattern", Value::string("/b/"))
        ),
        Some((
            "Error".to_owned(),
            "Named parameter $pattern overwrites previous argument".to_owned()
        ))
    );
}

#[test]
fn tooFewArguments() {
    assert_eq!(
        error(REGEX, Arguments::new()),
        Some((
            "ArgumentCountError".to_owned(),
            format!(
                "Too few arguments to function {REGEX}::__construct(), 0 passed and at least 1 expected"
            )
        ))
    );
}

#[test]
fn requiredParameterNotPassed() {
    assert_eq!(
        error(REGEX, Arguments::new().named("message", Value::string("x"))),
        Some((
            "ArgumentCountError".to_owned(),
            format!("{REGEX}::__construct(): Argument #1 ($pattern) not passed")
        ))
    );
}

#[test]
fn positionalAfterNamedWhenUnpacking() {
    let mut array = PhpArray::new();
    array.insert("message", Value::string("x"));
    array.insert(0, Value::string("/a/"));
    assert_eq!(
        Arguments::unpack(&array)
            .err()
            .map(|e| (e.class_name(), e.message)),
        Some((
            "Error".to_owned(),
            "Cannot use positional argument after named argument during unpacking".to_owned()
        ))
    );
}

#[test]
fn typeError() {
    assert_eq!(
        error(REGEX, Arguments::new().with(Value::Array(PhpArray::new()))),
        Some((
            "TypeError".to_owned(),
            format!(
                "{REGEX}::__construct(): Argument #1 ($pattern) must be of type ?string, array given"
            )
        ))
    );
}

#[test]
fn unknownClass() {
    assert_eq!(
        error("App\\Constraint\\Unknown", Arguments::new()),
        Some((
            "Error".to_owned(),
            "Class \"App\\Constraint\\Unknown\" not found".to_owned()
        ))
    );
}

#[test]
fn buildsWithPositionalAndNamedArguments() -> TestResult {
    let built = new_constraint(
        REGEX,
        Arguments::new()
            .with(Value::string("/^a/"))
            .named("match", Value::Bool(false)),
    )?;
    let expected = Regex::new(RegexOptions {
        pattern: Some("/^a/".to_owned()),
        r#match: Some(false),
        ..RegexOptions::default()
    })?;
    assert_eq!(built.downcast_ref::<Regex>(), Some(&expected));
    Ok(())
}

#[test]
fn optionsArrayIsRefused() {
    assert_eq!(
        error(
            NotNull::CLASS,
            Arguments::new().with(Value::Array(PhpArray::new()))
        ),
        Some((
            "Symfony\\Component\\Validator\\Exception\\InvalidArgumentException".to_owned(),
            format!(
                "Passing an array of options to configure the \"{}\" constraint is no longer supported.",
                NotNull::CLASS
            )
        ))
    );
}
