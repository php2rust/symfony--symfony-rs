//! ConstantFunctionProviderTest.php at symfony/expression-language v8.2.2.
//!
//! The tests that `eval()` a compiled expression compare the compiled
//! source with the source PHP 8.4.27 ran, and PHP's result with upstream's
//! assertion (`tests/data/constants.json`, `scripts/record.sh
//! expression-language-constants`). The "precompiled" calls need
//! `CompiledExpressionLanguage`, which runs generated PHP files and is not
//! ported.
//!
//! Upstream: symfony/expression-language Tests/ConstantFunctionProviderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_expression_language::{
    Class, ConstantFunctionProvider, Error, Exception, ExpressionLanguage,
};
use serde_json::{Value as Json, json};

const FIXTURES: &str = "Symfony\\Component\\ExpressionLanguage\\Tests\\Fixtures";

fn fixture(name: &str) -> String {
    format!("{FIXTURES}\\{name}")
}

/// The fixtures, `PHP_VERSION` and `E_ALL`.
fn registry() -> Registry {
    let mut registry = Registry::with_core();
    registry.define("PHP_VERSION", Value::from("8.4.27"));
    let constants = fixture("FooConstants");
    registry.define(
        format!("{constants}::class"),
        Value::from(constants.as_str()),
    );
    registry.define(format!("{constants}::ROLE_ADMIN"), Value::from("admin"));
    registry.define(format!("{constants}::SECRET"), Value::from("secret"));
    let foo_enum = fixture("FooEnum");
    registry.define_enum(&foo_enum, vec![EnumCase::new(&foo_enum, "Foo", None)]);
    let backed = fixture("FooBackedEnum");
    registry.define_enum(
        &backed,
        vec![EnumCase::new(&backed, "Bar", Some(Value::from("Foo")))],
    );
    registry
}

/// `\PHP_EOL`.
const PHP_EOL: &str = if cfg!(windows) { "\r\n" } else { "\n" };

fn language(allowed_constants: &[&str]) -> ExpressionLanguage {
    let provider = ConstantFunctionProvider::new(allowed_constants, Arc::new(registry())).unwrap();
    ExpressionLanguage::with(None, &[&provider]).unwrap()
}

/// The calls that `data/constants.json` has from PHP on Linux, with the
/// `PHP_EOL` of this system.
fn data() -> Json {
    let mut data: Json = serde_json::from_str(include_str!("data/constants.json")).unwrap();
    for row in data["calls"].as_array_mut().unwrap() {
        if row[2] == "PHP_EOL" && row[4][0] == "returns" {
            row[4][1] = json!(PHP_EOL);
            row[6][1] = json!(PHP_EOL);
        }
    }
    data
}

/// The allowed constants of a recorded row.
fn allowed(row: &Json) -> Vec<&str> {
    row[0]
        .as_array()
        .unwrap()
        .iter()
        .map(|constant| constant.as_str().unwrap())
        .collect()
}

/// The outcome in the form of the recorder.
fn outcome(result: &Result<Value, Error>) -> Json {
    match result {
        Ok(Value::Object(object)) => {
            let case = object.downcast_ref::<EnumCase>().unwrap();
            json!(["returns", ["case", object.class(), case.name()]])
        }
        Ok(Value::Bool(value)) => json!(["returns", value]),
        Ok(value) => json!(["returns", value.to_php_string().unwrap().to_string_lossy()]),
        Err(error) => json!([
            "throws",
            error.class().name(),
            error.message().to_string_lossy()
        ]),
    }
}

fn values(pairs: &[(&str, &str)]) -> PhpArray {
    pairs
        .iter()
        .map(|(name, value)| (Key::from(*name), Value::from(*value)))
        .collect()
}

/// `calls()`: the function `function` on the constant `name`, by a
/// variable and by a literal, evaluated here and compiled in PHP. All give
/// `expected`, an outcome without the class of an exception.
fn assert_calls(allowed_constants: &[&str], function: &str, name: &str, expected: &Json) {
    let data = data();
    let row = data["calls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| allowed(row) == allowed_constants && row[1] == function && row[2] == name)
        .unwrap_or_else(|| panic!("no recorded call of {function}({name:?})"));
    let language = language(allowed_constants);
    let variable = format!("{function}(name)");
    let escaped: String = name
        .chars()
        .map(|c| match c {
            '\\' => "\\\\".to_owned(),
            '"' => "\\\"".to_owned(),
            '\n' => "\\n".to_owned(),
            c => c.to_string(),
        })
        .collect();
    let literal = format!("{function}(\"{escaped}\")");

    let names = PhpArray::list([Value::from("name")]);
    let compiled = language.compile(variable.as_str(), &names).unwrap();
    assert_eq!(row[3], compiled.to_string_lossy().as_ref());
    let compiled = language
        .compile(literal.as_str(), &PhpArray::new())
        .unwrap();
    assert_eq!(row[5], compiled.to_string_lossy().as_ref());

    let variable = language.evaluate(variable.as_str(), &values(&[("name", name)]));
    let literal = language.evaluate(literal.as_str(), &PhpArray::new());
    for (way, outcome) in [
        ("evaluated variable", &outcome(&variable)),
        ("compiled variable", &row[4]),
        ("evaluated literal", &outcome(&literal)),
        ("compiled literal", &row[6]),
    ] {
        assert_eq!(expected, outcome, "{way}");
    }
}

#[test]
fn testAllowedConstant() {
    let constants = fixture("FooConstants");
    let foo_enum = fixture("FooEnum");
    let role_admin = &*format!("{constants}::ROLE_ADMIN");
    let secret = &*format!("{constants}::SECRET");
    for (allowed_constants, name, expected) in [
        (vec![role_admin], role_admin, json!("admin")),
        (
            vec![&*format!("{constants}::ROLE_*")],
            role_admin,
            json!("admin"),
        ),
        (vec![&*format!("{constants}::*")], secret, json!("secret")),
        (
            vec!["Symfony\\Component\\ExpressionLanguage\\Tests\\*::*"],
            secret,
            json!("secret"),
        ),
        (
            vec![role_admin],
            &*format!("\\{role_admin}"),
            json!("admin"),
        ),
        (
            vec![&*format!("\\{role_admin}")],
            role_admin,
            json!("admin"),
        ),
        (vec!["PHP_VERSION"], "PHP_VERSION", json!("8.4.27")),
        (vec!["PHP_*"], "PHP_EOL", json!(PHP_EOL)),
        (vec!["E_ALL", secret], secret, json!("secret")),
        (
            vec![&*format!("{foo_enum}::*")],
            &*format!("{foo_enum}::Foo"),
            json!(["case", foo_enum, "Foo"]),
        ),
    ] {
        assert_calls(
            &allowed_constants,
            "constant",
            name,
            &json!(["returns", expected]),
        );
    }
}

/// The outcome of a call that throws `exception`.
fn throws(exception: Exception, message: &str) -> Json {
    json!(["throws", exception.name(), message])
}

#[test]
fn testDeniedConstant() {
    let constants = fixture("FooConstants");
    let secret = &*format!("{constants}::SECRET");
    let all = &*format!("{constants}::*");
    for (allowed_constants, name) in [
        (vec![], "PHP_VERSION"),
        (vec!["PHP_*"], "E_ALL"),
        (vec![&*format!("{constants}::ROLE_*")], secret),
        (vec![all], &*format!("{constants}X::SECRET")),
        (
            vec![all],
            &*format!("{}::SECRET", constants.to_ascii_lowercase()),
        ),
        (vec![&*format!("{FIXTURES}\\*")], secret),
        (vec!["PHP_VERSION"], "Foo\\PHP_VERSION"),
        (vec!["PHP_VERSION"], "PHP_VERSION\n"),
        (vec!["PHP_VERSION"], "\\\\PHP_VERSION"),
        (vec!["*::*"], "self::SECRET"),
        (vec!["*::*"], "static::SECRET"),
        (vec!["*::*"], "parent::SECRET"),
        (vec!["*::*"], "\\self::SECRET"),
        (vec!["*::*"], "SELF::SECRET"),
    ] {
        let message = format!("Constant \"{name}\" is not allowed.");
        assert_calls(
            &allowed_constants,
            "constant",
            name,
            &throws(Exception::RuntimeException, &message),
        );
    }
}

#[test]
fn testAllowedEnum() {
    let backed = fixture("FooBackedEnum");
    assert_calls(
        &[&format!("{FIXTURES}\\Foo*Enum::*")],
        "enum",
        &format!("{backed}::Bar"),
        &json!(["returns", ["case", backed, "Bar"]]),
    );
}

#[test]
fn testDeniedEnum() {
    let name = format!("{}::Bar", fixture("FooBackedEnum"));
    assert_calls(
        &[&format!("{}::*", fixture("FooEnum"))],
        "enum",
        &name,
        &throws(
            Exception::RuntimeException,
            &format!("Enum case \"{name}\" is not allowed."),
        ),
    );
}

#[test]
fn testAllowedConstantThatIsNotAnEnumCase() {
    let constants = fixture("FooConstants");
    let name = format!("{constants}::SECRET");
    assert_calls(
        &[&format!("{constants}::*")],
        "enum",
        &name,
        &throws(
            Exception::TypeError,
            &format!("The string \"{name}\" is not the name of a valid enum case."),
        ),
    );
}

/// The recorded row of `expression`, after the check of the compiled
/// source.
fn literal(expression: &str, names: &[&str]) -> (ExpressionLanguage, Json) {
    let data = data();
    let row = data["literals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row[1] == expression)
        .unwrap_or_else(|| panic!("no recorded {expression}"));
    let language = language(&allowed(row));
    let names = PhpArray::list(names.iter().map(|name| Value::from(*name)));
    let compiled = language.compile(expression, &names).unwrap();
    assert_eq!(row[2], compiled.to_string_lossy().as_ref());
    (language, row.clone())
}

#[test]
fn testLiteralNamesAreCheckedWhenCompiling() {
    for (expression, compiled) in [
        ("constant(\"PHP_VERSION\")", "\\constant(\"PHP_VERSION\")"),
        (
            "enum(\"PHP_VERSION\")",
            "(\\constant(\"PHP_VERSION\") instanceof \\UnitEnum ? \\constant(\"PHP_VERSION\") : throw new \\Symfony\\Component\\ExpressionLanguage\\Exception\\TypeError('The string \"PHP_VERSION\" is not the name of a valid enum case.'))",
        ),
        (
            "constant(\"E_ALL\")",
            "(throw new \\Symfony\\Component\\ExpressionLanguage\\Exception\\RuntimeException('Constant \"E_ALL\" is not allowed.'))",
        ),
        (
            "enum(\"E_ALL\")",
            "(throw new \\Symfony\\Component\\ExpressionLanguage\\Exception\\RuntimeException('Enum case \"E_ALL\" is not allowed.'))",
        ),
    ] {
        let (_, row) = literal(expression, &[]);
        assert_eq!(row[2], compiled);
    }
    let (_, row) = literal("true or constant(\"E_ALL\")", &[]);
    assert_eq!(row[3], json!(["returns", true]));
}

#[test]
fn testCompiledCodeDoesNotOverwriteVariables() {
    let secret = format!("{}::SECRET", fixture("FooConstants"));
    let foo = format!("{}::Foo", fixture("FooEnum"));
    let values = values(&[("name", &secret), ("enumName", &foo), ("v", "!")]);
    let escaped = foo.replace('\\', "\\\\");
    for expression in [
        "constant(name) ~ v",
        "enum(enumName).name ~ v",
        &format!("enum(\"{escaped}\").name ~ v"),
    ] {
        let (language, row) = literal(expression, &["name", "enumName", "v"]);
        let evaluated = language.evaluate(expression, &values);
        assert_eq!(outcome(&evaluated), row[3], "{expression}");
    }
}

#[test]
fn testClassNameWithoutConstantIsRejected() {
    for class in [&*fixture("FooConstants"), &*fixture("FooEnum"), "Countable"] {
        let error = ConstantFunctionProvider::new(&[class], Arc::new(registry())).unwrap_err();
        assert_eq!(
            error.class(),
            &Class::Component(Exception::InvalidArgumentException)
        );
        assert_eq!(
            error.message().to_string_lossy(),
            format!("\"{class}\" is a class name, use \"{class}::*\" to allow its constants.")
        );
    }
}
