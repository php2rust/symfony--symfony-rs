//! ProblemNormalizerTest.php at symfony/serializer. The kernel's
//! `HttpException` is a small PHP object here (status, message and the
//! previous exception).
//!
//! Upstream: symfony/serializer Tests/Normalizer/ProblemNormalizerTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value, php_array};
use php2rs_rustfony_serializer::exception::{Error, ErrorObject};
use php2rs_rustfony_serializer::normalizer::{NormalizerInterface, ProblemNormalizer};
use php2rs_rustfony_serializer::serializer::Serializer;
use php2rs_rustfony_serializer::{Component, Link, SerializerAwareInterface};
use symfony_error_handler::Throwable;
use symfony_error_handler::exception::flatten_exception::FlattenException;

/// `new HttpException($statusCode, $message, $previous)`.
#[derive(Debug, Clone)]
struct HttpException {
    status_code: i64,
    message: String,
    /// `getPrevious()`.
    previous: Value,
    /// The previous exception, for `FlattenException`.
    previous_throwable: Thrown,
}

impl Throwable for HttpException {
    fn class(&self) -> String {
        "Symfony\\Component\\HttpKernel\\Exception\\HttpException".to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.message.as_str())
    }

    fn previous(&self) -> Option<Box<dyn Throwable + '_>> {
        Some(Box::new(self.previous_throwable.clone()))
    }

    fn http_status(&self) -> Option<(i64, PhpArray)> {
        Some((self.status_code, PhpArray::new()))
    }
}

impl PhpObject for HttpException {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\HttpKernel\\Exception\\HttpException"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "Symfony\\Component\\HttpKernel\\Exception\\HttpExceptionInterface"
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        (name == "getPrevious").then(|| Ok(self.previous.clone()))
    }
}

fn http_exception(previous: Error) -> HttpException {
    HttpException {
        status_code: 422,
        message: "Validation Failed".to_owned(),
        previous_throwable: previous.to_thrown(),
        previous: ErrorObject::value(previous),
    }
}

/// `FlattenException::createFromThrowable($exception)`.
fn flatten(exception: &dyn Throwable) -> Value {
    Value::new_object(FlattenException::create_from_throwable(
        exception,
        None,
        PhpArray::new(),
    ))
}

/// `$this->normalizer->normalize(FlattenException::createFromThrowable($exception),
/// null, ['exception' => $exception])` with `new Serializer()`.
fn normalize_http_exception(exception: HttpException) -> PhpArray {
    normalize_with(exception, Vec::new())
}

/// The same with `new Serializer($normalizers)`.
fn normalize_with(exception: HttpException, normalizers: Vec<Component>) -> PhpArray {
    let normalizer = ProblemNormalizer::new(false, PhpArray::new(), None);
    let serializer = Serializer::new(normalizers, Vec::new(), PhpArray::new()).unwrap();
    normalizer.set_serializer(Link::Strong(serializer as Component));
    let data = flatten(&exception);
    match normalizer
        .normalize(
            &data,
            None,
            &php_array!["exception" => Value::new_object(exception)],
        )
        .unwrap()
    {
        Value::Array(array) => array,
        other => panic!("{other:?}"),
    }
}

fn violation(result: &PhpArray, index: i64, key: &str) -> Value {
    result
        .get(&"violations".into())
        .unwrap()
        .as_array()
        .unwrap()
        .get(&index.into())
        .unwrap()
        .as_array()
        .unwrap()
        .get(&key.into())
        .unwrap()
        .clone()
}

fn count_violations(result: &PhpArray) -> usize {
    result
        .get(&"violations".into())
        .unwrap()
        .as_array()
        .unwrap()
        .len()
}

#[test]
fn testSupportNormalization() {
    let normalizer = ProblemNormalizer::new(false, PhpArray::new(), None);
    let supports = |data: &Value| {
        normalizer
            .supports_normalization(data, None, &PhpArray::new())
            .unwrap()
    };
    let exception = Thrown::new("Exception", "", 0);
    assert!(supports(&flatten(&exception)));
    assert!(!supports(&ErrorObject::value(Error::php(exception))));
    assert!(!supports(&StdClass::object(PhpArray::new())));
}

#[test]
fn testNormalize() {
    let expected = php_array![
        "type" => "https://tools.ietf.org/html/rfc2616#section-10",
        "title" => "An error occurred",
        "status" => 500,
        "detail" => "Internal Server Error",
    ];

    let normalizer = ProblemNormalizer::new(false, PhpArray::new(), None);
    let result = normalizer
        .normalize(
            &flatten(&Thrown::new("RuntimeException", "Error", 0)),
            None,
            &PhpArray::new(),
        )
        .unwrap();
    assert!(result.identical(&Value::Array(expected)), "{result:?}");
}

#[test]
fn testNormalizePartialDenormalizationException() {
    let expected = php_array![
        "type" => "https://symfony.com/errors/validation",
        "title" => "Validation Failed",
        "status" => 422,
        "detail" => "foo: This value should be of type int.",
        "violations" => php_array![
            php_array![
                "propertyPath" => "foo",
                "title" => "This value should be of type int.",
                "template" => "This value should be of type {{ type }}.",
                "parameters" => php_array!["{{ type }}" => "int"],
                "hint" => "Invalid value",
            ],
        ],
    ];

    let exception =
        Error::for_unexpected_data_type("Invalid value", &Value::Null, &["int"], Some("foo"), true);
    let exception =
        Error::partial_denormalization(Value::from("Validation Failed"), vec![exception], &[]);
    let result = normalize_http_exception(http_exception(exception));
    assert!(
        Value::Array(result.clone()).identical(&Value::Array(expected)),
        "{result:?}"
    );
}

#[test]
fn testNormalizePartialDenormalizationExceptionWithExtraAttributes() {
    let exception = Error::partial_denormalization(
        Value::Array(PhpArray::new()),
        Vec::new(),
        &[Error::extra_attributes(vec![
            "foo".to_owned(),
            "bar".to_owned(),
        ])],
    );
    let result = normalize_http_exception(http_exception(exception));

    assert_eq!(
        result.get(&"type".into()),
        Some(&Value::from("https://symfony.com/errors/validation"))
    );
    assert_eq!(
        result.get(&"title".into()),
        Some(&Value::from("Validation Failed"))
    );
    assert_eq!(count_violations(&result), 2);
    assert_eq!(violation(&result, 0, "propertyPath"), Value::from("foo"));
    assert_eq!(
        violation(&result, 0, "title"),
        Value::from("This attribute was not expected.")
    );
    assert_eq!(violation(&result, 1, "propertyPath"), Value::from("bar"));
    assert_eq!(
        result.get(&"detail".into()),
        Some(&Value::from(
            "foo: This attribute was not expected.\nbar: This attribute was not expected."
        ))
    );
}

#[test]
fn testNormalizePartialDenormalizationExceptionWithMixedErrors() {
    let not_normalizable =
        Error::for_unexpected_data_type("Invalid", &Value::Null, &["int"], Some("price"), true);
    let exception = Error::partial_denormalization(
        Value::Array(PhpArray::new()),
        vec![not_normalizable],
        &[Error::extra_attributes(vec!["extra".to_owned()])],
    );
    let result = normalize_http_exception(http_exception(exception));

    assert_eq!(count_violations(&result), 2);
    assert_eq!(violation(&result, 0, "propertyPath"), Value::from("price"));
    assert_eq!(
        violation(&result, 0, "title"),
        Value::from("This value should be of type int.")
    );
    assert_eq!(violation(&result, 1, "propertyPath"), Value::from("extra"));
    assert_eq!(
        violation(&result, 1, "title"),
        Value::from("This attribute was not expected.")
    );
}

/// `ValidationFailedException` of the validator or of messenger: its
/// `getViolations()`.
#[derive(Debug, Clone)]
struct ValidationFailedException {
    class: &'static str,
    violations: Value,
}

impl PhpObject for ValidationFailedException {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        (name == "getViolations").then(|| Ok(self.violations.clone()))
    }
}

/// `new HttpException(422, 'Validation Failed', new $class(..., new
/// ConstraintViolationList([new ConstraintViolation('Invalid value', '',
/// [], '', null, null)])))`, normalized with a
/// `ConstraintViolationListNormalizer`.
fn normalize_validation_failed(class: &'static str) -> PhpArray {
    use std::sync::Arc;

    use php2rs_rustfony_serializer::normalizer::ConstraintViolationListNormalizer;
    use symfony_validator::constraint_violation_list::ListObject;
    use symfony_validator::{ConstraintViolation, ConstraintViolationList};

    let violations = ListObject::value(ConstraintViolationList::from_violations([Arc::new(
        ConstraintViolation::new(
            "Invalid value",
            Some(PhpString::from("")),
            PhpArray::new(),
            Value::from(""),
            None,
            Value::Null,
        ),
    )]));
    let exception = HttpException {
        status_code: 422,
        message: "Validation Failed".to_owned(),
        previous: Value::new_object(ValidationFailedException { class, violations }),
        previous_throwable: Thrown::new(class, "Object(stdClass).:\n    Invalid value\n", 0),
    };
    normalize_with(
        exception,
        vec![Arc::new(ConstraintViolationListNormalizer::default()) as Component],
    )
}

fn expected_validation_failed() -> PhpArray {
    php_array![
        "type" => "https://symfony.com/errors/validation",
        "title" => "Validation Failed",
        "status" => 422,
        "detail" => "Invalid value",
        "violations" => php_array![php_array![
            "propertyPath" => "",
            "title" => "Invalid value",
            "template" => "",
            "parameters" => PhpArray::new(),
        ]],
    ]
}

#[test]
fn testNormalizeValidationFailedException() {
    assert_eq!(
        expected_validation_failed(),
        normalize_validation_failed(
            "Symfony\\Component\\Validator\\Exception\\ValidationFailedException"
        )
    );
}

#[test]
fn testNormalizeMessageValidationFailedException() {
    assert_eq!(
        expected_validation_failed(),
        normalize_validation_failed(
            "Symfony\\Component\\Messenger\\Exception\\ValidationFailedException"
        )
    );
}
