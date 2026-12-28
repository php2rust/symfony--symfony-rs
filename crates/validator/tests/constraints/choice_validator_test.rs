//! Port of ChoiceValidatorTest.php. The test case object, its callback
//! methods and the `choice_callback()` function are declared here as
//! PHP would see them, and their bodies registered with
//! `choice::register_method()` and `choice::register_function()`.
//!
//! Upstream: symfony/validator Tests/Constraints/ChoiceValidatorTest.php

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::reflection::{
    Binding, ClassInfo, MethodInfo, PropertyStore,
};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Value};
use php2rs_rustfony_validator::constraints::choice::{
    self, Choice, ChoiceCallback, ChoiceOptions, ChoiceValidator,
};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use symfony_type_info::class_table;

const NAMESPACE: &str = "Symfony\\Component\\Validator\\Tests\\Constraints";

/// `ChoiceValidatorTest::class`.
const TEST_CLASS: &str = "Symfony\\Component\\Validator\\Tests\\Constraints\\ChoiceValidatorTest";

fn foo_bar() -> Value {
    strings(&["foo", "bar"])
}

fn strings(values: &[&str]) -> Value {
    Value::Array(
        (0_i64..)
            .zip(values.iter().map(|&v| Value::from(v)))
            .collect(),
    )
}

fn ints(values: &[i64]) -> PhpArray {
    (0_i64..)
        .zip(values.iter().map(|&v| Value::Int(v)))
        .collect()
}

fn choices(values: &[&str]) -> Option<PhpArray> {
    match strings(values) {
        Value::Array(array) => Some(array),
        _ => None,
    }
}

#[expect(clippy::unnecessary_wraps, reason = "a given optional argument")]
fn message(text: &str) -> Option<String> {
    Some(text.to_owned())
}

static DECLARED: Once = Once::new();

/// Declares `ChoiceValidatorTest` (its callback methods) and
/// `choice_callback()`, with their bodies.
fn declare() {
    DECLARED.call_once(|| {
        let method = |name: &str, binding: Binding| {
            let mut method = MethodInfo::new(name);
            TEST_CLASS.clone_into(&mut method.class);
            method.binding = binding;
            method
        };
        let mut info = ClassInfo::new(TEST_CLASS);
        info.methods = vec![
            method("staticCallback", Binding::Static),
            method("objectMethodCallback", Binding::Instance),
            method("staticCallbackInvalid", Binding::Static),
        ];
        class_table::declare_class(info);
        choice::register_method(TEST_CLASS, "staticCallback", |_| Ok(foo_bar()));
        choice::register_method(TEST_CLASS, "objectMethodCallback", |_| Ok(foo_bar()));
        choice::register_method(TEST_CLASS, "staticCallbackInvalid", |_| Ok(Value::Null));

        let function = format!("{NAMESPACE}\\choice_callback");
        class_table::declare_function(&function);
        choice::register_function(&function, |_| Ok(foo_bar()));
    });
}

/// The test case object, `$this` in `setObject($this)`.
#[derive(Debug)]
struct ThisTest {
    store: PropertyStore,
}

impl PhpObject for ThisTest {
    fn class(&self) -> &str {
        TEST_CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}

fn this() -> Object {
    Arc::new(ThisTest {
        store: PropertyStore::new(&ClassInfo::new(TEST_CLASS)),
    })
}

fn test_case() -> ConstraintValidatorTestCase {
    declare();
    ConstraintValidatorTestCase::new(|| Arc::new(ChoiceValidator))
}

fn choice(options: ChoiceOptions) -> Choice {
    Choice::new(options)
}

#[track_caller]
fn assert_error(result: Result<(), Error>, matches: fn(&Class) -> bool, message: &str) {
    let Err(error) = result else {
        panic!("expected an exception");
    };
    assert!(matches(&error.class), "{error:?}");
    assert!(error.message.contains(message), "{error:?}");
}

#[test]
fn testExpectArrayIfMultipleIsTrue() {
    let mut test = test_case();
    let constraint = choice(ChoiceOptions {
        choices: choices(&["foo", "bar"]),
        multiple: Some(true),
        ..ChoiceOptions::default()
    });
    assert_error(
        test.validate(&Value::from("asdf"), &constraint),
        |class| matches!(class, Class::UnexpectedValue(_)),
        "",
    );
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::Null,
        &choice(ChoiceOptions {
            choices: choices(&["foo", "bar"]),
            ..ChoiceOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testChoicesOrCallbackExpected() {
    let mut test = test_case();
    assert_error(
        test.validate(&Value::from("foobar"), &choice(ChoiceOptions::default())),
        |class| matches!(class, Class::ConstraintDefinition),
        "",
    );
}

#[test]
fn testValidCallbackExpected() {
    let mut test = test_case();
    assert_error(
        test.validate(
            &Value::from("foobar"),
            &choice(ChoiceOptions {
                callback: ChoiceCallback::Name("abcd".to_owned()),
                ..ChoiceOptions::default()
            }),
        ),
        |class| matches!(class, Class::ConstraintDefinition),
        "",
    );
}

#[test]
fn testValidChoiceArray() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::from("bar"),
        &choice(ChoiceOptions {
            choices: choices(&["foo", "bar"]),
            ..ChoiceOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

/// `provideConstraintsWithCallbackFunction()`.
fn provide_constraints_with_callback_function() -> Vec<(&'static str, Choice)> {
    let callback = |callback| {
        choice(ChoiceOptions {
            callback,
            ..ChoiceOptions::default()
        })
    };
    vec![
        (
            "named arguments, namespaced function",
            callback(ChoiceCallback::Name(format!(
                "{NAMESPACE}\\choice_callback"
            ))),
        ),
        (
            "named arguments, closure",
            callback(ChoiceCallback::closure(|| Ok(foo_bar()))),
        ),
        (
            "named arguments, static method",
            callback(ChoiceCallback::array(TEST_CLASS, "staticCallback")),
        ),
    ]
}

#[test]
fn testValidChoiceCallbackFunction() -> Result<(), Error> {
    for (_name, constraint) in provide_constraints_with_callback_function() {
        let mut test = test_case();
        test.validate(&Value::from("bar"), &constraint)?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testValidChoiceCallbackContextMethod() -> Result<(), Error> {
    let mut test = test_case();
    // search $this for "staticCallback"
    test.set_object(Some(this()), None);
    let constraint = choice(ChoiceOptions {
        callback: ChoiceCallback::Name("staticCallback".to_owned()),
        ..ChoiceOptions::default()
    });
    test.validate(&Value::from("bar"), &constraint)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testInvalidChoiceCallbackContextMethod() {
    let mut test = test_case();
    // search $this for "staticCallbackInvalid"
    test.set_object(Some(this()), None);
    let constraint = choice(ChoiceOptions {
        callback: ChoiceCallback::Name("staticCallbackInvalid".to_owned()),
        ..ChoiceOptions::default()
    });
    assert_error(
        test.validate(&Value::from("bar"), &constraint),
        |class| matches!(class, Class::ConstraintDefinition),
        "The Choice constraint callback \"staticCallbackInvalid\" is expected to return an array, but returned \"null\".",
    );
}

#[test]
fn testValidChoiceCallbackContextObjectMethod() -> Result<(), Error> {
    let mut test = test_case();
    // search $this for "objectMethodCallback"
    test.set_object(Some(this()), None);
    let constraint = choice(ChoiceOptions {
        callback: ChoiceCallback::Name("objectMethodCallback".to_owned()),
        ..ChoiceOptions::default()
    });
    test.validate(&Value::from("bar"), &constraint)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testMultipleChoices() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &strings(&["baz", "bar"]),
        &choice(ChoiceOptions {
            choices: choices(&["foo", "bar", "baz"]),
            multiple: Some(true),
            ..ChoiceOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testInvalidChoice() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::from("baz"),
        &choice(ChoiceOptions {
            choices: choices(&["foo", "bar"]),
            message: message("myMessage"),
            ..ChoiceOptions::default()
        }),
    )?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "\"baz\"")
        .set_parameter("{{ choices }}", "\"foo\", \"bar\"")
        .set_code(Choice::NO_SUCH_CHOICE_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testInvalidChoiceEmptyChoices() -> Result<(), Error> {
    let mut test = test_case();
    let constraint = choice(ChoiceOptions {
        // May happen when the choices are provided dynamically, e.g. from
        // the DB or the model
        choices: Some(PhpArray::new()),
        message: message("myMessage"),
        ..ChoiceOptions::default()
    });
    test.validate(&Value::from("baz"), &constraint)?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "\"baz\"")
        .set_parameter("{{ choices }}", "")
        .set_code(Choice::NO_SUCH_CHOICE_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testInvalidChoiceMultiple() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &strings(&["foo", "baz"]),
        &choice(ChoiceOptions {
            choices: choices(&["foo", "bar"]),
            multiple_message: message("myMessage"),
            multiple: Some(true),
            ..ChoiceOptions::default()
        }),
    )?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "\"baz\"")
        .set_parameter("{{ choices }}", "\"foo\", \"bar\"")
        .set_invalid_value("baz")
        .set_code(Choice::NO_SUCH_CHOICE_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testTooFewChoices() -> Result<(), Error> {
    let mut test = test_case();
    let value = strings(&["foo"]);
    test.set_value(value.clone());
    test.validate(
        &value,
        &choice(ChoiceOptions {
            choices: choices(&["foo", "bar", "moo", "maa"]),
            multiple: Some(true),
            min: Some(2),
            min_message: message("myMessage"),
            ..ChoiceOptions::default()
        }),
    )?;
    test.build_violation("myMessage")
        .set_parameter("{{ limit }}", Value::Int(2))
        .set_invalid_value(value)
        .set_plural(2)
        .set_code(Choice::TOO_FEW_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testTooManyChoices() -> Result<(), Error> {
    let mut test = test_case();
    let value = strings(&["foo", "bar", "moo"]);
    test.set_value(value.clone());
    test.validate(
        &value,
        &choice(ChoiceOptions {
            choices: choices(&["foo", "bar", "moo", "maa"]),
            multiple: Some(true),
            max: Some(2),
            max_message: message("myMessage"),
            ..ChoiceOptions::default()
        }),
    )?;
    test.build_violation("myMessage")
        .set_parameter("{{ limit }}", Value::Int(2))
        .set_invalid_value(value)
        .set_plural(2)
        .set_code(Choice::TOO_MANY_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testStrictAllowsExactValue() -> Result<(), Error> {
    let mut test = test_case();
    let constraint = choice(ChoiceOptions {
        choices: Some(ints(&[1, 2])),
        ..ChoiceOptions::default()
    });
    test.validate(&Value::Int(2), &constraint)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testStrictDisallowsDifferentType() -> Result<(), Error> {
    let mut test = test_case();
    let constraint = choice(ChoiceOptions {
        choices: Some(ints(&[1, 2])),
        message: message("myMessage"),
        ..ChoiceOptions::default()
    });
    test.validate(&Value::from("2"), &constraint)?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "\"2\"")
        .set_parameter("{{ choices }}", "1, 2")
        .set_code(Choice::NO_SUCH_CHOICE_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testStrictWithMultipleChoices() -> Result<(), Error> {
    let mut test = test_case();
    let constraint = choice(ChoiceOptions {
        choices: Some(ints(&[1, 2, 3])),
        multiple: Some(true),
        multiple_message: message("myMessage"),
        ..ChoiceOptions::default()
    });
    let value: PhpArray = (0_i64..).zip([Value::Int(2), Value::from("3")]).collect();
    test.validate(&Value::Array(value), &constraint)?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "\"3\"")
        .set_parameter("{{ choices }}", "1, 2, 3")
        .set_invalid_value("3")
        .set_code(Choice::NO_SUCH_CHOICE_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testMatchFalse() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::from("foo"),
        &choice(ChoiceOptions {
            choices: choices(&["foo", "bar"]),
            r#match: Some(false),
            ..ChoiceOptions::default()
        }),
    )?;
    test.build_violation("The value you selected is not a valid choice.")
        .set_parameter("{{ value }}", "\"foo\"")
        .set_parameter("{{ choices }}", "\"foo\", \"bar\"")
        .set_code(Choice::NO_SUCH_CHOICE_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testMatchFalseWithMultiple() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &strings(&["ccc", "bar", "zzz"]),
        &choice(ChoiceOptions {
            choices: choices(&["foo", "bar"]),
            multiple: Some(true),
            r#match: Some(false),
            ..ChoiceOptions::default()
        }),
    )?;
    test.build_violation("One or more of the given values is invalid.")
        .set_parameter("{{ value }}", "\"bar\"")
        .set_parameter("{{ choices }}", "\"foo\", \"bar\"")
        .set_code(Choice::NO_SUCH_CHOICE_ERROR)
        .set_invalid_value("bar")
        .assert_raised();
    Ok(())
}
