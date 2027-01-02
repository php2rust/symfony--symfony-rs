//! RequestHeaderValueResolverTest.php at symfony/http-kernel v8.2.2, on
//! `RequestHeaderValueResolver`. Names and assertions are PHPUnit's; an
//! `AcceptHeader` argument is an `AcceptHeaderObject`, compared by its
//! header (`assertEquals()` compares the objects' properties).
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolver/RequestHeaderValueResolverTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value};
use php2rs_rustfony_http_kernel::argument_resolver::ValueResolverInterface;
use php2rs_rustfony_http_kernel::controller_metadata::ArgumentMetadata;
use php2rs_rustfony_http_kernel::exception::{HttpException, instance_of, message_of};
use php2rs_rustfony_http_kernel::request_header_value_resolver::{
    ACCEPT_HEADER_CLASS, AcceptHeaderObject, MapRequestHeader, RequestHeaderValueResolver,
};
use rstest::rstest;
use symfony_http_foundation::accept_header::AcceptHeader;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;

const NEAR_MISS: &str = "Symfony\\Component\\HttpKernel\\Exception\\NearMissValueResolverException";
const DATE_TIME: &str = "DateTimeImmutable";

fn metadata(name: &str, type_name: &str, header: Option<&str>) -> ArgumentMetadata {
    ArgumentMetadata::new(
        name,
        Some(type_name),
        false,
        false,
        Value::Null,
        false,
        vec![MapRequestHeader::new(header).object()],
        "n/a",
    )
}

fn request_with(parameter: &str, value: &str) -> RequestHandle {
    let request = Handle::new(Request::create("/").unwrap());
    request
        .with_mut(|r| r.headers_mut().set(parameter.as_bytes(), value, true))
        .unwrap();
    request
}

fn strings(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::string(*v))))
}

#[test]
fn testWrongType() {
    let metadata = metadata("accept", "int", None);

    let request = Handle::new(Request::create("/").unwrap());

    let resolver = RequestHeaderValueResolver;
    let e = resolver.resolve(&request, &metadata).unwrap_err();
    assert!(instance_of(e.as_ref(), "LogicException"));
}

#[rstest]
#[case::with_accept(
    "accept",
    "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8"
)]
#[case::with_accept_language("accept-language", "en-us,en;q=0.5")]
#[case::with_host("host", "localhost")]
#[case::with_user_agent("user-agent", "Symfony")]
fn testWithStringType(#[case] parameter: &str, #[case] value: &str) {
    let resolver = RequestHeaderValueResolver;

    let metadata = metadata("variableName", "string", Some(parameter));

    let request = request_with(parameter, value);

    let arguments = resolver.resolve(&request, &metadata).unwrap();

    assert_eq!(vec![Value::string(value)], arguments);
}

#[rstest]
#[case::with_accept(
    "accept",
    "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
    &["text/html", "application/xhtml+xml", "application/xml", "*/*"]
)]
#[case::with_accept_language("accept-language", "en-us,en;q=0.5", &["en_US", "en"])]
#[case::with_host("host", "localhost", &["localhost"])]
#[case::with_user_agent("user-agent", "Symfony", &["Symfony"])]
fn testWithArrayType(#[case] parameter: &str, #[case] value: &str, #[case] expected: &[&str]) {
    let resolver = RequestHeaderValueResolver;

    let metadata = metadata("variableName", "array", Some(parameter));

    let request = request_with(parameter, value);

    let arguments = resolver.resolve(&request, &metadata).unwrap();

    assert_eq!(vec![strings(expected)], arguments);
}

#[rstest]
#[case::with_accept(
    "accept",
    "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8"
)]
#[case::with_accept_language("accept-language", "en-us,en;q=0.5")]
#[case::with_host("host", "localhost")]
#[case::with_user_agent("user-agent", "Symfony")]
fn testWithAcceptHeaderType(#[case] parameter: &str, #[case] value: &str) {
    let resolver = RequestHeaderValueResolver;

    let metadata = metadata("variableName", ACCEPT_HEADER_CLASS, Some(parameter));

    let request = request_with(parameter, value);

    let arguments = resolver.resolve(&request, &metadata).unwrap();

    assert_eq!(1, arguments.len());
    assert_eq!(
        Some(&AcceptHeader::from_string(Some(value.as_bytes()))),
        AcceptHeaderObject::of(&arguments[0])
    );
}

#[rstest]
#[case::with_has_default_value(true, Some("foo"), false, Some("foo"))]
#[case::with_no_is_nullable(false, None, true, None)]
fn testWithDefaultValueAndNull(
    #[case] has_default_value: bool,
    #[case] default_value: Option<&str>,
    #[case] is_nullable: bool,
    #[case] expected: Option<&str>,
) {
    let metadata = ArgumentMetadata::new(
        "wrong-header",
        Some("string"),
        false,
        has_default_value,
        default_value.map_or(Value::Null, Value::string),
        is_nullable,
        vec![MapRequestHeader::new(None).object()],
        "n/a",
    );

    let request = Handle::new(Request::create("/").unwrap());

    let resolver = RequestHeaderValueResolver;
    let arguments = resolver.resolve(&request, &metadata).unwrap();

    assert_eq!(vec![expected.map_or(Value::Null, Value::string)], arguments);
}

#[test]
fn testCamelCaseArgumentNameMapsToKebabCaseHeader() {
    let resolver = RequestHeaderValueResolver;

    let metadata = metadata("acceptEncoding", "string", None);

    let request = request_with("accept-encoding", "gzip, deflate");

    let arguments = resolver.resolve(&request, &metadata).unwrap();

    assert_eq!(vec![Value::string("gzip, deflate")], arguments);
}

#[test]
fn testWithNoDefaultAndNotNullable() {
    let metadata = metadata("variableName", "string", None);

    let resolver = RequestHeaderValueResolver;
    let e = resolver
        .resolve(&Handle::new(Request::create("/").unwrap()), &metadata)
        .unwrap_err();
    assert!(instance_of(
        e.as_ref(),
        "Symfony\\Component\\HttpKernel\\Exception\\HttpException"
    ));
    assert_eq!(
        PhpString::from("Missing header \"variable-name\"."),
        message_of(e.as_ref())
    );
}

#[test]
fn testWithNoDefaultAndNotNullableArray() {
    let metadata = metadata("variableName", "array", None);

    let resolver = RequestHeaderValueResolver;
    let arguments = resolver
        .resolve(&Handle::new(Request::create("/").unwrap()), &metadata)
        .unwrap();

    assert_eq!(vec![Value::Array(PhpArray::new())], arguments);
}

#[test]
fn testStagingArgumentTypesItCannotBuild() {
    let metadata = metadata("since", DATE_TIME, Some("x-since"));
    let request = request_with("x-since", "2026-01-15");

    let e = RequestHeaderValueResolver
        .resolve(&request, &metadata)
        .unwrap_err();

    assert!(instance_of(e.as_ref(), NEAR_MISS));
    assert_eq!(
        PhpString::from(
            "#[MapRequestHeader] cannot build controller argument \"$since\" of type \"DateTimeImmutable\" by itself; no resolver converted the staged value."
        ),
        message_of(e.as_ref())
    );
    // the raw value is left in the attributes for a type-aware resolver
    // further down the chain
    assert_eq!(
        Value::string("2026-01-15"),
        request.with(|r| r.attributes().get("since", Value::Null))
    );
}

#[test]
fn testMissingHeaderForAStagedArgumentType() {
    let metadata = metadata("since", DATE_TIME, Some("x-since"));

    let e = RequestHeaderValueResolver
        .resolve(&Handle::new(Request::create("/").unwrap()), &metadata)
        .unwrap_err();

    assert_eq!(
        Some(400),
        e.downcast_ref::<HttpException>()
            .map(HttpException::get_status_code)
    );
    assert_eq!(
        PhpString::from("Missing header \"x-since\"."),
        message_of(e.as_ref())
    );
}

#[test]
fn testMissingHeaderForANullableStagedArgumentType() {
    let metadata = ArgumentMetadata::new(
        "since",
        Some(DATE_TIME),
        false,
        false,
        Value::Null,
        true,
        vec![MapRequestHeader::new(Some("x-since")).object()],
        "n/a",
    );

    assert_eq!(
        vec![Value::Null],
        RequestHeaderValueResolver
            .resolve(&Handle::new(Request::create("/").unwrap()), &metadata)
            .unwrap()
    );
}

#[test]
fn testMissingHeaderForAStagedArgumentTypeWithDefaultValue() {
    let default = Value::new_object(DateTimeImmutable::new("2026-01-15", None).unwrap());
    let metadata = ArgumentMetadata::new(
        "since",
        Some(DATE_TIME),
        false,
        true,
        default.clone(),
        false,
        vec![MapRequestHeader::new(Some("x-since")).object()],
        "n/a",
    );

    let values = RequestHeaderValueResolver
        .resolve(&Handle::new(Request::create("/").unwrap()), &metadata)
        .unwrap();

    assert!(matches!(values.as_slice(), [value] if value.identical(&default)));
}
