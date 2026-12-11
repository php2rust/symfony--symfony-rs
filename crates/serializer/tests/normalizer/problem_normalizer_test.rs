//! ProblemNormalizerTest.php at symfony/serializer. The kernel's
//! `HttpException` is a small PHP object here (status, message and the
//! previous exception).
//!
//! Upstream: symfony/serializer Tests/Normalizer/ProblemNormalizerTest.php

use php_value::object::StdClass;
use php_value::{PhpArray, PhpObject, PhpString, Thrown, Value, php_array};
use symfony_error_handler::Throwable;
use symfony_error_handler::exception::flatten_exception::FlattenException;
use symfony_serializer::exception::{Error, ErrorObject};
use symfony_serializer::normalizer::{NormalizerInterface, ProblemNormalizer};
use symfony_serializer::serializer::Serializer;
use symfony_serializer::{Component, Link, SerializerAwareInterface};

/// `new HttpException($statusCode, $message, $previous)`.
#[derive(Debug, Clone)]
struct HttpException {
    status_code: i64,
    message: String,
    previous: Error,
}

impl Throwable for HttpException {
    fn class(&self) -> String {
        "Symfony\\Component\\HttpKernel\\Exception\\HttpException".to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.message.as_str())
    }

    fn previous(&self) -> Option<Box<dyn Throwable + '_>> {
        Some(Box::new(self.previous.to_thrown()))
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
        (name == "getPrevious").then(|| Ok(ErrorObject::value(self.previous.clone())))
    }
}

fn http_exception(previous: Error) -> HttpException {
    HttpException {
        status_code: 422,
        message: "Validation Failed".to_owned(),
        previous,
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
    let normalizer = ProblemNormalizer::new(false, PhpArray::new(), None);
    let serializer = Serializer::new(Vec::new(), Vec::new(), PhpArray::new()).unwrap();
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
