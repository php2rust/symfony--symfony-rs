//! Port of Symfony\Component\HttpKernel\Tests\Controller\ArgumentResolver\UploadedFileValueResolverTest.php:
//! `#[MapUploadedFile]` arguments through `RequestPayloadValueResolver`,
//! with the real serializer and validator (their `http-kernel`
//! adapters). The uploaded files are upstream's fixtures: the tests skip
//! with a note when `upstream/` is not fetched.
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolver/UploadedFileValueResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_http_kernel::argument_resolver::ValueResolverInterface;
use php2rs_rustfony_http_kernel::controller_metadata::ArgumentMetadata;
use php2rs_rustfony_http_kernel::event::ControllerArgumentsEvent;
use php2rs_rustfony_http_kernel::exception::{HttpException, Throwable};
use php2rs_rustfony_http_kernel::map_payload_attribute::MapUploadedFile;
use php2rs_rustfony_http_kernel::request_payload_value_resolver::RequestPayloadValueResolver;
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::uploaded_file::UploadedFile;
use symfony_serializer::Serializer;
use symfony_serializer::http_kernel::PayloadSerializerAdapter;
use symfony_validator::constraints::Common;
use symfony_validator::constraints::file::{File, FileOptions};
use symfony_validator::exception::{Class, Error};
use symfony_validator::http_kernel::PayloadValidatorAdapter;
use symfony_validator::validator::ConstraintObject;
use symfony_validator::validator_builder::ValidatorBuilder;

use crate::event_fixtures::{MAIN_REQUEST, empty_closure, kernel};
use crate::payload_fixtures::{self, UPLOADED_FILE};

/// `self::FIXTURES_BASE_PATH`.
fn fixtures_base_path() -> String {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../upstream/symfony/http-kernel/Tests/Fixtures/Controller/ArgumentResolver/UploadedFile"
    )
    .to_owned()
}

/// Whether `upstream/` is fetched; a note on stderr when it is not.
fn upstream_fetched() -> bool {
    let fetched = std::path::Path::new(&fixtures_base_path()).is_dir();
    if !fetched {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
    }
    fetched
}

/// `new RequestPayloadValueResolver(new Serializer(), (new
/// ValidatorBuilder())->getValidator())`.
fn resolver() -> RequestPayloadValueResolver {
    payload_fixtures::declare();
    let serializer = Serializer::new(Vec::new(), Vec::new(), PhpArray::new()).unwrap();
    let validator = ValidatorBuilder::new().get_validator();
    RequestPayloadValueResolver::new(
        Arc::new(PayloadSerializerAdapter(serializer)),
        Some(Arc::new(PayloadValidatorAdapter(validator))),
        None,
        None,
        None,
    )
}

/// `new UploadedFile(self::FIXTURES_BASE_PATH."/$name", $name,
/// 'text/plain', null, true)`.
fn uploaded_file(name: &str) -> Value {
    let file = UploadedFile::new(
        format!("{}/{name}", fixtures_base_path()),
        name,
        Some(PhpString::from("text/plain")),
        None,
        true,
    )
    .unwrap();
    Value::new_object(file)
}

/// `Request::create('/', 'POST', files: $files, server:
/// ['HTTP_CONTENT_TYPE' => 'multipart/form-data'])`.
fn post(files: PhpArray) -> RequestHandle {
    let request = Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("POST")),
            files,
            server: php_array! { "HTTP_CONTENT_TYPE" => "multipart/form-data" },
            ..Create::default()
        },
    )
    .unwrap();
    Handle::new(request)
}

/// `provideContext()`'s request: `foo` is the small file, `bar` the big
/// one, `baz` both.
fn request() -> RequestHandle {
    let small = uploaded_file("file-small.txt");
    let big = uploaded_file("file-big.txt");
    post(php_array! {
        "foo" => small.clone(),
        "bar" => big.clone(),
        "baz" => Value::Array(PhpArray::list([small, big])),
    })
}

/// `new Assert\File(maxSize: $max_size)`.
fn file_constraint(max_size: i64) -> Value {
    let file = File::new(FileOptions {
        max_size: Some(Value::Int(max_size)),
        common: Common::default(),
        ..FileOptions::default()
    })
    .unwrap();
    ConstraintObject::value(Arc::new(file))
}

/// `new ArgumentMetadata($name, $type, $isVariadic, $hasDefaultValue,
/// $defaultValue, $isNullable, [$attribute::class => $attribute])`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "ArgumentMetadata's constructor"
)]
fn argument(
    name: &str,
    ty: &str,
    is_variadic: bool,
    default_value: Option<Value>,
    is_nullable: bool,
    attribute: MapUploadedFile,
) -> ArgumentMetadata {
    ArgumentMetadata::new(
        name,
        Some(ty),
        is_variadic,
        default_value.is_some(),
        default_value.unwrap_or(Value::Null),
        is_nullable,
        vec![attribute.object()],
        "n/a",
    )
}

/// `resolve()`, then `onKernelControllerArguments()` on an event made of
/// the values it returned: the event's arguments.
fn resolve_with(
    resolver: &RequestPayloadValueResolver,
    request: &RequestHandle,
    argument: &ArgumentMetadata,
) -> Result<Vec<Value>, Throwable> {
    let arguments = resolver.resolve(request, argument)?;
    let event = ControllerArgumentsEvent::with_controller(
        kernel(),
        empty_closure(),
        arguments,
        request.clone(),
        Some(MAIN_REQUEST),
    );
    resolver.on_kernel_controller_arguments(&event)?;
    Ok(event.get_arguments())
}

fn resolve(argument: &ArgumentMetadata) -> Result<Vec<Value>, Throwable> {
    resolve_with(&resolver(), &request(), argument)
}

/// `$data instanceof UploadedFile`, its `getFilename()` and `getSize()`.
fn file_of(value: &Value) -> (bool, String, Option<i64>) {
    match value.as_object() {
        Some(object) => match object.downcast_ref::<UploadedFile>() {
            Some(file) => (
                object.instance_of(UPLOADED_FILE) || object.class() == UPLOADED_FILE,
                String::from_utf8_lossy(file.file().get_filename()).into_owned(),
                file.file().get_size().unwrap(),
            ),
            None => (false, String::new(), None),
        },
        None => (false, String::new(), None),
    }
}

/// `$data[$index]` of a list.
fn item(value: &Value, index: i64) -> Value {
    value
        .as_array()
        .and_then(|a| {
            a.get(&php2rs_compatibility_tools::value::Key::Int(index))
                .cloned()
        })
        .unwrap_or(Value::Null)
}

/// `count($data)`.
fn count(value: &Value) -> usize {
    value.as_array().map_or(0, PhpArray::len)
}

/// The `HttpException` thrown: its message, and the violations' property
/// paths of its `ValidationFailedException` previous.
fn http_exception(error: &Throwable) -> Option<(String, Option<Vec<String>>)> {
    let exception = error.downcast_ref::<HttpException>()?;
    let paths = exception
        .get_previous()
        .and_then(|p| p.downcast_ref::<Error>())
        .and_then(|e| match &e.class {
            Class::ValidationFailed(failed) => Some(
                failed
                    .1
                    .iter()
                    .map(|v| v.get_property_path().to_owned())
                    .collect(),
            ),
            _ => None,
        });
    Some((
        exception.get_message().to_string_lossy().into_owned(),
        paths,
    ))
}

fn small() -> (bool, String, Option<i64>) {
    (true, "file-small.txt".to_owned(), Some(36))
}

fn big() -> (bool, String, Option<i64>) {
    (true, "file-big.txt".to_owned(), Some(71))
}

#[test]
fn testDefaults() {
    if !upstream_fetched() {
        return;
    }
    let argument = argument(
        "foo",
        UPLOADED_FILE,
        false,
        None,
        false,
        MapUploadedFile::default(),
    );

    let data = resolve(&argument).unwrap();

    assert_eq!(small(), file_of(&data[0]));
}

#[test]
fn testEmpty() {
    if !upstream_fetched() {
        return;
    }
    let argument = argument(
        "qux",
        UPLOADED_FILE,
        false,
        None,
        false,
        MapUploadedFile::default(),
    );

    let error = resolve(&argument).unwrap_err();

    assert!(error.downcast_ref::<HttpException>().is_some());
}

#[test]
fn testEmptyArrayUploadedFileArgument() {
    let request = post(php_array! { "qux" => Value::Array(PhpArray::new()) });
    let argument = argument(
        "qux",
        UPLOADED_FILE,
        false,
        None,
        false,
        MapUploadedFile::default(),
    );

    let error = resolve_with(&resolver(), &request, &argument).unwrap_err();

    assert!(error.downcast_ref::<HttpException>().is_some());
}

#[test]
fn testEmptyArrayArgument() {
    if !upstream_fetched() {
        return;
    }
    let argument = argument(
        "qux",
        "array",
        false,
        None,
        false,
        MapUploadedFile::default(),
    );

    let data = resolve(&argument).unwrap();

    assert_eq!(vec![Value::Array(PhpArray::new())], data);
}

#[test]
fn testCustomName() {
    if !upstream_fetched() {
        return;
    }
    let attribute = MapUploadedFile {
        name: Some("bar".to_owned()),
        ..MapUploadedFile::default()
    };
    let argument = argument("foo", UPLOADED_FILE, false, None, false, attribute);

    let data = resolve(&argument).unwrap();

    assert_eq!(big(), file_of(&data[0]));
}

#[test]
fn testConstraintsWithoutViolation() {
    if !upstream_fetched() {
        return;
    }
    let attribute = MapUploadedFile {
        constraints: file_constraint(100),
        ..MapUploadedFile::default()
    };
    let argument = argument("bar", UPLOADED_FILE, false, None, false, attribute);

    let data = resolve(&argument).unwrap();

    assert_eq!(big(), file_of(&data[0]));
}

/// `expectException(HttpException::class)` and
/// `expectExceptionMessageMatches('/^$path: The file is too large/')`.
fn too_large(error: &Throwable, path: &str) -> bool {
    http_exception(error)
        .is_some_and(|(message, _)| message.starts_with(&format!("{path}: The file is too large")))
}

#[test]
fn testConstraintsWithViolation() {
    if !upstream_fetched() {
        return;
    }
    let attribute = MapUploadedFile {
        constraints: file_constraint(50),
        ..MapUploadedFile::default()
    };
    let argument = argument("bar", UPLOADED_FILE, false, None, false, attribute);

    let error = resolve(&argument).unwrap_err();

    assert!(too_large(&error, "bar"), "{error}");
}

#[test]
fn testConstraintsViolationHasArgumentNameAsPropertyPath() {
    if !upstream_fetched() {
        return;
    }
    let attribute = MapUploadedFile {
        constraints: file_constraint(50),
        ..MapUploadedFile::default()
    };
    let argument = argument("bar", UPLOADED_FILE, false, None, false, attribute);

    let error = resolve(&argument).unwrap_err();

    assert_eq!(
        Some(Some("bar".to_owned())),
        http_exception(&error).map(|(_, paths)| paths.and_then(|p| p.first().cloned()))
    );
}

#[test]
fn testMultipleFilesArray() {
    if !upstream_fetched() {
        return;
    }
    let argument = argument(
        "baz",
        "array",
        false,
        None,
        false,
        MapUploadedFile::default(),
    );

    let data = resolve(&argument).unwrap();

    assert_eq!(
        (2, small(), big()),
        (
            count(&data[0]),
            file_of(&item(&data[0], 0)),
            file_of(&item(&data[0], 1))
        )
    );
}

#[test]
fn testMultipleFilesArrayConstraints() {
    if !upstream_fetched() {
        return;
    }
    let attribute = MapUploadedFile {
        constraints: file_constraint(50),
        ..MapUploadedFile::default()
    };
    let argument = argument("baz", "array", false, None, false, attribute);

    let error = resolve(&argument).unwrap_err();

    assert!(too_large(&error, "baz[1]"), "{error}");
}

#[test]
fn testSingleFileVariadic() {
    if !upstream_fetched() {
        return;
    }
    let argument = argument(
        "foo",
        UPLOADED_FILE,
        true,
        None,
        false,
        MapUploadedFile::default(),
    );

    let data = resolve(&argument).unwrap();

    assert_eq!(
        (1, small()),
        (data.len(), file_of(data.first().unwrap_or(&Value::Null)))
    );
}

#[test]
fn testMultipleFilesVariadic() {
    if !upstream_fetched() {
        return;
    }
    let argument = argument(
        "baz",
        UPLOADED_FILE,
        true,
        None,
        false,
        MapUploadedFile::default(),
    );

    let data = resolve(&argument).unwrap();

    assert_eq!(
        (2, small(), big()),
        (data.len(), file_of(&data[0]), file_of(&data[1]))
    );
}

#[test]
fn testMultipleFilesVariadicConstraints() {
    if !upstream_fetched() {
        return;
    }
    let attribute = MapUploadedFile {
        constraints: file_constraint(50),
        ..MapUploadedFile::default()
    };
    let argument = argument("baz", UPLOADED_FILE, true, None, false, attribute);

    let error = resolve(&argument).unwrap_err();

    assert!(too_large(&error, "baz[1]"), "{error}");
}

#[test]
fn testShouldAllowEmptyWhenNullable() {
    if !upstream_fetched() {
        return;
    }
    let argument = argument(
        "qux",
        UPLOADED_FILE,
        false,
        None,
        true,
        MapUploadedFile::default(),
    );

    let data = resolve(&argument).unwrap();

    assert_eq!(vec![Value::Null], data);
}

#[test]
fn testShouldAllowEmptyWhenNullableArray() {
    if !upstream_fetched() {
        return;
    }
    let argument = argument(
        "qux",
        "array",
        false,
        None,
        true,
        MapUploadedFile::default(),
    );

    let data = resolve(&argument).unwrap();

    assert_eq!(vec![Value::Null], data);
}

#[test]
fn testShouldAllowEmptyWhenHasDefaultValue() {
    if !upstream_fetched() {
        return;
    }
    let argument = argument(
        "qux",
        UPLOADED_FILE,
        false,
        Some(Value::string("default-value")),
        false,
        MapUploadedFile::default(),
    );

    let data = resolve(&argument).unwrap();

    assert_eq!(vec![Value::string("default-value")], data);
}

/// The violations of the `ValidationFailedException` in an
/// `HttpException`, as messages and property paths.
fn violations(error: &Throwable) -> Vec<(String, String)> {
    let failed = error
        .downcast_ref::<HttpException>()
        .and_then(HttpException::get_previous)
        .and_then(|p| p.downcast_ref::<Error>());
    match failed.map(|e| &e.class) {
        Some(Class::ValidationFailed(failed)) => failed
            .1
            .iter()
            .map(|v| {
                let message = v.get_message().to_php_string();
                (
                    message.to_string_lossy().into_owned(),
                    v.get_property_path().to_owned(),
                )
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn status(error: &Throwable) -> Option<i64> {
    error
        .downcast_ref::<HttpException>()
        .map(HttpException::get_status_code)
}

#[rstest]
#[case::array("array")]
#[case::iterable("iterable")]
fn testSingleFileForAListType(#[case] type_: &str) {
    if !upstream_fetched() {
        return;
    }
    let file = uploaded_file("file-small.txt");
    let request = post(php_array! { "foo" => file.clone() });
    let argument = argument("foo", type_, false, None, false, MapUploadedFile::default());

    let data = resolve_with(&resolver(), &request, &argument).unwrap();

    assert_eq!(1, data.len());
    assert!(data[0].identical(&Value::Array(PhpArray::list([file]))));
}

fn a_list(file: Value) -> PhpArray {
    PhpArray::list([file])
}

fn named_files(file: Value) -> PhpArray {
    php_array! { "a" => file }
}

fn nested_list(file: Value) -> PhpArray {
    PhpArray::list([file.clone(), Value::Array(a_list(file))])
}

#[rstest]
#[case::list(a_list, UPLOADED_FILE, false, false, "foo")]
#[case::named_files(named_files, UPLOADED_FILE, false, false, "foo")]
#[case::list_for_a_nullable_argument(a_list, UPLOADED_FILE, false, true, "foo")]
#[case::list_for_a_parent_class(
    a_list,
    "Symfony\\Component\\HttpFoundation\\File\\File",
    false,
    false,
    "foo"
)]
#[case::nested_list_for_a_variadic_argument(nested_list, UPLOADED_FILE, true, false, "foo[1]")]
fn testUnexpectedArray(
    #[case] files: fn(Value) -> PhpArray,
    #[case] type_: &str,
    #[case] is_variadic: bool,
    #[case] is_nullable: bool,
    #[case] expected_path: &str,
) {
    if !upstream_fetched() {
        return;
    }
    let request = post(php_array! { "foo" => files(uploaded_file("file-small.txt")) });
    let constraint = File::new(FileOptions::default()).unwrap();
    let attribute = MapUploadedFile {
        constraints: ConstraintObject::value(Arc::new(constraint)),
        validation_failed_status_code: 400,
        ..MapUploadedFile::default()
    };
    let argument = argument("foo", type_, is_variadic, None, is_nullable, attribute);

    let error = resolve_with(&resolver(), &request, &argument).unwrap_err();

    assert_eq!(
        (
            Some(400),
            vec![(
                "This value should be of type file.".to_owned(),
                expected_path.to_owned()
            )]
        ),
        (status(&error), violations(&error))
    );
}

#[test]
fn testUnexpectedArrayWithoutValidator() {
    if !upstream_fetched() {
        return;
    }
    payload_fixtures::declare();
    let serializer = Serializer::new(Vec::new(), Vec::new(), PhpArray::new()).unwrap();
    let resolver = RequestPayloadValueResolver::new(
        Arc::new(PayloadSerializerAdapter(serializer)),
        None,
        None,
        None,
        None,
    );
    let request = post(php_array! { "foo" => a_list(uploaded_file("file-small.txt")) });
    let argument = argument(
        "foo",
        UPLOADED_FILE,
        false,
        None,
        false,
        MapUploadedFile::default(),
    );

    let error = resolve_with(&resolver, &request, &argument).unwrap_err();

    assert_eq!(
        (
            Some(422),
            Some("Data expected to be of type \"file\" (\"array\" given).".to_owned())
        ),
        (
            status(&error),
            http_exception(&error).map(|(message, _)| message)
        )
    );
}

#[rstest]
#[case::array("array")]
#[case::union("Symfony\\Component\\HttpFoundation\\File\\UploadedFile|array")]
#[case::iterable("iterable")]
#[case::mixed("mixed")]
fn testNestedFilesAreKeptWhenTheTypeAcceptsArrays(#[case] type_: &str) {
    if !upstream_fetched() {
        return;
    }
    let file = uploaded_file("file-small.txt");
    let files = php_array! { 0 => file.clone(), "a" => a_list(file) };
    let request = post(php_array! { "foo" => files.clone() });
    let argument = argument("foo", type_, false, None, false, MapUploadedFile::default());

    let data = resolve_with(&resolver(), &request, &argument).unwrap();

    assert_eq!(1, data.len());
    assert!(data[0].identical(&Value::Array(files)));
}
