//! Port of FormErrorIteratorTest.php.
//!
//! Upstream: symfony/form Tests/FormErrorIteratorTest.php

#![expect(clippy::unwrap_used, reason = "a panic is a test failure")]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{form_type, text_type};
use php2rs_rustfony_form::form_builder_interface::FormBuilderInterface;
use php2rs_rustfony_form::form_error::{self, FormError};
use php2rs_rustfony_form::form_error_iterator::{self, ErrorItem, errors_of};
use php2rs_rustfony_form::form_interface::Child;
use php2rs_rustfony_form::forms::create_form_factory;
use php2rs_rustfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;
use php2rs_rustfony_form::{FormBuilder, FormFactory, FormRegistry};
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_event_dispatcher::EventDispatcher;
use symfony_validator::constraint_violation::{ConstraintViolation, ViolationObject};

/// `new FormError($message, null, [], null, new ConstraintViolation($message,
/// null, [], null, '', null, null, $code))`.
fn error(message: &str, code: &str) -> php2rs_rustfony_form::form_error::FormErrorRef {
    let cause = ConstraintViolation::new(
        message,
        None,
        PhpArray::new(),
        Value::Null,
        Some(String::new()),
        Value::Null,
    )
    .with_code(Some(code.to_owned()));
    FormError::new(
        message,
        None,
        PhpArray::new(),
        None,
        ViolationObject::value(Arc::new(cause)),
    )
}

#[test]
fn testFindByCodes() -> Result<(), Error> {
    // `findByCodesProvider()`.
    let find_by_codes_provider: [(&[&str], usize); 3] =
        [(&["code1"], 2), (&["code1", "code2"], 3), (&["code3"], 0)];
    for (code, violations_count) in find_by_codes_provider {
        let form_builder = FormBuilder::new(
            Some("form"),
            None,
            Arc::new(EventDispatcher::new()),
            FormFactory::new(Arc::new(FormRegistry::new(
                Vec::new(),
                Arc::new(ResolvedFormTypeFactory),
            ))),
            PhpArray::new(),
        )?;

        let form = form_builder.get_form()?;

        form.add_error(error("Error 1!", "code1"))?;
        form.add_error(error("Error 2!", "code1"))?;
        form.add_error(error("Error 3!", "code2"))?;
        let form_errors = form.get_errors(false, true)?;

        let specific_form_errors = form_errors.find_by_codes(code);
        assert_eq!(violations_count, specific_form_errors.count(), "{code:?}");
    }
    Ok(())
}

#[test]
fn testFindByCodesInNestedErrors() -> Result<(), Error> {
    let form = create_form_factory().create(form_type::CLASS, Value::Null, PhpArray::new())?;
    for name in ["foo", "bar"] {
        let options = PhpArray::new();
        form.add(
            Child::Name(name.to_owned()),
            Some(text_type::CLASS),
            &options,
        )?;
    }
    let bar = form.get("bar")?;
    let error1 = error("Error 1!", "code1");
    let error4 = error("Error 4!", "code1");
    form.add_error(Arc::clone(&error1))?;
    form.get("foo")?.add_error(error("Error 2!", "code2"))?;
    bar.add_error(error("Error 3!", "code2"))?;
    bar.add_error(Arc::clone(&error4))?;

    let found = form.get_errors(true, false)?.find_by_codes(&["code1"]);

    assert_eq!(2, found.into_iter().count());
    assert!(matches!(found.offset_get(0)?, ErrorItem::Error(error) if Arc::ptr_eq(error, &error1)));
    let ErrorItem::Iterator(nested) = found.offset_get(1)? else {
        panic!("not a nested iterator");
    };
    assert!(Arc::ptr_eq(&bar, nested.get_form()));
    assert_eq!(1, nested.into_iter().count());
    assert!(
        matches!(nested.offset_get(0)?, ErrorItem::Error(error) if Arc::ptr_eq(error, &error4))
    );
    Ok(())
}

/// An iterator with an error and the errors of the child form.
fn nested() -> Result<Value, Error> {
    let factory = create_form_factory();
    let builder =
        factory.create_named_builder("form", form_type::CLASS, Value::Null, PhpArray::new())?;
    builder.add("child".into(), None, PhpArray::new())?;
    let form = builder.get_form()?;
    form.add_error(error("One", "code1"))?;
    form.get("child")?.add_error(error("Two", "code2"))?;
    Ok(form.get_errors(true, false)?.to_value())
}

/// `shown()` of the recorder.
fn shown(result: Result<Value, Thrown>) -> Json {
    let value = match result {
        Ok(value) => value,
        Err(thrown) => {
            return json!({"thrown": thrown.class, "message": text(&thrown.message.into())});
        }
    };
    let Some(object) = value.as_object() else {
        return match value {
            Value::Null => Json::Null,
            Value::Bool(value) => value.into(),
            Value::Int(value) => value.into(),
            value => text(&value).into(),
        };
    };
    let call = |method| text(&object.call_method(method, &[]).unwrap().unwrap());
    match object.class() {
        form_error::CLASS => json!({"error": call("getMessage")}),
        form_error_iterator::CLASS => json!({"iterator": call("__toString")}),
        _ => json!({"form": call("getName")}),
    }
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// An argument of a recorded call.
fn argument(value: &Json) -> Value {
    match value {
        Json::Number(number) => number.as_i64().unwrap().into(),
        Json::Array(items) => PhpArray::list(items.iter().map(argument)).into(),
        value => value.as_str().unwrap().into(),
    }
}

/// The calls that `scripts/record.sh form-error-iterator` recorded.
#[rstest]
fn the_methods_by_name_are_those_of_php(
    #[values(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27
    )]
    case: usize,
) {
    let recorded: Json = serde_json::from_str(include_str!("data/error_iterator.json")).unwrap();
    let iterator = nested().unwrap();
    let mut result = Ok(Value::Null);

    for call in recorded[case]["calls"].as_array().unwrap() {
        let call = call.as_array().unwrap();
        let target = match &result {
            Ok(value) if errors_of(value).is_some() => value.clone(),
            _ => iterator.clone(),
        };
        let arguments: Vec<Value> = call[1..].iter().map(argument).collect();
        let target = target.as_object().unwrap();
        result = target
            .call_method(call[0].as_str().unwrap(), &arguments)
            .unwrap();
    }

    assert_eq!(shown(result), recorded[case]["result"]);
}
