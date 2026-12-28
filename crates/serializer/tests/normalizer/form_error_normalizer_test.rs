//! FormErrorNormalizerTest.php at symfony/serializer. The forms are
//! stubs of `FormInterface` (what PHPUnit's `createStub()` returns: the
//! configured methods, and `false`, `[]` or `''` from the others); the
//! errors are `FormError`s as objects with `getMessage()` and
//! `getCause()`.
//!
//! Upstream: symfony/serializer Tests/Normalizer/FormErrorNormalizerTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_serializer::normalizer::{FormErrorNormalizer, NormalizerInterface};

/// `new FormError($message, ..., $cause)`.
#[derive(Debug, Clone)]
struct FormError {
    message: String,
    cause: Value,
}

impl PhpObject for FormError {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\FormError"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name {
            "getMessage" => Some(Ok(Value::from(self.message.as_str()))),
            "getCause" => Some(Ok(self.cause.clone())),
            _ => None,
        }
    }
}

fn error(message: &str, cause: Value) -> Value {
    Value::new_object(FormError {
        message: message.to_owned(),
        cause,
    })
}

/// `$this->createStub(FormInterface::class)` with some methods set.
#[derive(Debug, Clone, Default)]
struct FormStub {
    submitted: bool,
    children: Vec<Value>,
    errors: Vec<Value>,
    name: String,
}

impl PhpObject for FormStub {
    fn class(&self) -> &'static str {
        "MockObject_FormInterface"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "Symfony\\Component\\Form\\FormInterface"
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let value = match name {
            "isSubmitted" => Value::Bool(self.submitted),
            "isValid" => Value::Bool(false),
            "all" => Value::Array(PhpArray::list(self.children.clone())),
            // `new FormErrorIterator($form, $errors)`
            "getErrors" => Value::Array(PhpArray::list(self.errors.clone())),
            "getName" => Value::from(self.name.as_str()),
            _ => return None,
        };
        Some(Ok(value))
    }
}

fn form(stub: FormStub) -> Value {
    Value::new_object(stub)
}

/// `setUp()`'s form.
fn set_up_form() -> Value {
    form(FormStub {
        submitted: true,
        errors: vec![error("a", Value::from("f")), error("1", Value::Int(6))],
        ..FormStub::default()
    })
}

fn supports(data: &Value) -> bool {
    FormErrorNormalizer
        .supports_normalization(data, None, &PhpArray::new())
        .unwrap()
}

#[test]
fn testSupportsNormalizationWithWrongClass() {
    assert!(!supports(&Value::new_object(StdClass::from_array(
        PhpArray::new()
    ))));
}

#[test]
fn testSupportsNormalizationWithNotSubmittedForm() {
    assert!(!supports(&form(FormStub::default())));
}

#[test]
fn testSupportsNormalizationWithValidForm() {
    assert!(supports(&set_up_form()));
}

#[test]
fn testNormalize() {
    let expected = php_array![
        "code" => Value::Null,
        "title" => "Validation Failed",
        "type" => "https://symfony.com/errors/form",
        "errors" => php_array![
            php_array!["message" => "a", "cause" => "f"],
            php_array!["message" => "1", "cause" => 6],
        ],
    ];

    assert_equals(
        &Value::Array(expected),
        &FormErrorNormalizer
            .normalize(&set_up_form(), None, &PhpArray::new())
            .unwrap(),
    );
}

#[test]
fn testNormalizeWithChildren() {
    let expected = php_array![
        "code" => Value::Null,
        "title" => "Validation Failed",
        "type" => "https://symfony.com/errors/form",
        "errors" => php_array![php_array!["message" => "a", "cause" => Value::Null]],
        "children" => php_array![
            "form1" => php_array![
                "errors" => php_array![php_array!["message" => "b", "cause" => Value::Null]],
            ],
            "form2" => php_array![
                "errors" => php_array![php_array!["message" => "c", "cause" => Value::Null]],
                "children" => php_array![
                    "form3" => php_array![
                        "errors" => php_array![php_array!["message" => "d", "cause" => Value::Null]],
                    ],
                ],
            ],
        ],
    ];

    let form1 = form(FormStub {
        errors: vec![error("b", Value::Null)],
        name: "form1".to_owned(),
        ..FormStub::default()
    });
    let form3 = form(FormStub {
        errors: vec![error("d", Value::Null)],
        name: "form3".to_owned(),
        ..FormStub::default()
    });
    let form2 = form(FormStub {
        errors: vec![error("c", Value::Null)],
        name: "form2".to_owned(),
        children: vec![form3],
        ..FormStub::default()
    });
    let form = form(FormStub {
        submitted: true,
        children: vec![form1, form2],
        errors: vec![error("a", Value::Null)],
        ..FormStub::default()
    });

    assert_equals(
        &Value::Array(expected),
        &FormErrorNormalizer
            .normalize(&form, None, &PhpArray::new())
            .unwrap(),
    );
}

/// `assertEquals()` on arrays: keys in any order.
fn assert_equals(expected: &Value, actual: &Value) {
    assert!(
        php2rs_compatibility_tools::value::compare::loose_equals(expected, actual),
        "expected {expected:?}, got {actual:?}"
    );
}
