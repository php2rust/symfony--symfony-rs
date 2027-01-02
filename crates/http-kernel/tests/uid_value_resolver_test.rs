//! UidValueResolverTest.php at symfony/http-kernel v8.2.3, on
//! `UidValueResolver`, with the test's `TestCustomUid` and
//! `TestAbstractCustomUid` classes (both `extends UuidV1`) declared in a
//! `DependencyInjection` class registry, as PHP knows them. Names, cases and
//! assertions are PHPUnit's.
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolver/UidValueResolverTest.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_http_kernel::argument_resolver::ValueResolverInterface;
use php2rs_rustfony_http_kernel::controller_metadata::ArgumentMetadata;
use php2rs_rustfony_http_kernel::exception::{class_of, message_of};
use php2rs_rustfony_http_kernel::uid_value_resolver::{Uid, UidValue, UidValueResolver};
use rstest::rstest;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_uid::{AbstractUid, Ulid, UlidClass, Uuid, UuidClass, ulid, uuid};

const TEST_CUSTOM_UID: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Controller\\ArgumentResolver\\TestCustomUid";
const TEST_ABSTRACT_CUSTOM_UID: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Controller\\ArgumentResolver\\TestAbstractCustomUid";
const ABSTRACT_UID: &str = "Symfony\\Component\\Uid\\AbstractUid";
const ULID_FACTORY: &str = "Symfony\\Component\\Uid\\Factory\\UlidFactory";
const NOT_FOUND: &str = "Symfony\\Component\\HttpKernel\\Exception\\NotFoundHttpException";

/// `new UidValueResolver()`, PHP knowing the test's classes.
fn resolver() -> UidValueResolver {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class(TEST_CUSTOM_UID).with_parent(UuidClass::V1.name()));
    registry.add_class(
        ClassMetadata::class(TEST_ABSTRACT_CUSTOM_UID)
            .with_parent(UuidClass::V1.name())
            .with_abstract(true),
    );
    registry.add_class(ClassMetadata::class(ULID_FACTORY));
    UidValueResolver::with_classes(Some(Arc::new(registry)))
}

/// `new Request([], [], $attributes)`.
fn request(attributes: Vec<(&str, Value)>) -> RequestHandle {
    let request = Handle::new(Request::default());
    request.with_mut(|r| {
        for (name, value) in attributes {
            r.attributes_mut().set(name, value);
        }
    });
    request
}

/// `new ArgumentMetadata($name, $type, $variadic, false, null)`.
fn argument(name: &str, type_name: Option<&str>, variadic: bool) -> ArgumentMetadata {
    ArgumentMetadata::simple(name, type_name, variadic, false, Value::Null)
}

/// `(string) $uuidV4 = new UuidV4()`.
static UUID_V4: LazyLock<String> =
    LazyLock::new(|| Uuid::new_of(UuidClass::V4, None).unwrap().to_string());

/// `$uuidV1 = new UuidV1()`.
static UUID_V1: LazyLock<Uuid> = LazyLock::new(|| Uuid::new_of(UuidClass::V1, None).unwrap());

/// `$ulid = Ulid::fromBase32('01FQC6Y03WDZ73DQY9RXQMPHB1')`.
static ULID: LazyLock<Ulid> = LazyLock::new(|| {
    Ulid::from_base32(
        ulid::Static::Class(UlidClass::Ulid),
        b"01FQC6Y03WDZ73DQY9RXQMPHB1",
    )
    .unwrap()
});

/// `$customUid = new TestCustomUid()`.
static CUSTOM_UID: LazyLock<Uuid> = LazyLock::new(|| {
    let v1 = Uuid::new_of(UuidClass::V1, None).unwrap();
    Uuid::from_string_as(
        uuid::Static::SubclassOf(UuidClass::V1, TEST_CUSTOM_UID),
        v1.uid().as_bytes(),
    )
    .unwrap()
});

fn uuid_v4() -> Value {
    Value::string(UUID_V4.as_str())
}

#[rstest]
#[case::variadic_argument(false, request(vec![("foo", uuid_v4())]), argument("foo", Some(UuidClass::V4.name()), true))]
#[case::no_attribute_for_argument(false, request(vec![]), argument("foo", Some(UuidClass::V4.name()), false))]
#[case::attribute_is_not_a_string(false, request(vec![("foo", Value::Array(PhpArray::list([Value::string("bar")])))]), argument("foo", Some(UuidClass::V4.name()), false))]
#[case::argument_has_no_type(false, request(vec![("foo", uuid_v4())]), argument("foo", None, false))]
#[case::argument_type_is_not_a_class(false, request(vec![("foo", uuid_v4())]), argument("foo", Some("string"), false))]
#[case::argument_type_is_not_a_subclass_of_abstract_uid(false, request(vec![("foo", uuid_v4())]), argument("foo", Some(ULID_FACTORY), false))]
#[case::abstract_uid_is_not_supported(false, request(vec![("foo", uuid_v4())]), argument("foo", Some(ABSTRACT_UID), false))]
#[case::known_subclass(true, request(vec![("foo", uuid_v4())]), argument("foo", Some(UuidClass::V4.name()), false))]
#[case::format_does_not_matter(true, request(vec![("foo", uuid_v4())]), argument("foo", Some(UlidClass::Ulid.name()), false))]
fn testSupports(
    #[case] expected: bool,
    #[case] request: RequestHandle,
    #[case] argument: ArgumentMetadata,
) {
    assert_eq!(
        resolver().resolve(&request, &argument).unwrap().len(),
        usize::from(expected)
    );
}

/// The uid a `provideResolveOK()` case expects, and the request's string.
fn resolve_ok_case(case: usize) -> (Uid, String) {
    let v1 = || Uid::Uuid(UUID_V1.clone());
    let ulid = || Uid::Ulid(ULID.clone());
    let custom = || Uid::Uuid(CUSTOM_UID.clone());
    match case {
        0 => (v1(), UUID_V1.to_string()),
        1 => (v1(), UUID_V1.to_base58()),
        2 => (v1(), UUID_V1.to_base32()),
        3 => (ulid(), ULID.to_string()),
        4 => (ulid(), ULID.to_base58()),
        5 => (ulid(), ULID.to_rfc4122()),
        6 => (custom(), CUSTOM_UID.to_string()),
        7 => (custom(), CUSTOM_UID.to_base58()),
        _ => (custom(), CUSTOM_UID.to_base32()),
    }
}

#[rstest]
fn testResolveOK(#[values(0, 1, 2, 3, 4, 5, 6, 7, 8)] case: usize) {
    let (expected, request_uid) = resolve_ok_case(case);
    let class = expected.as_abstract().class().to_owned();

    let resolved = resolver()
        .resolve(
            &request(vec![("id", Value::string(request_uid.as_str()))]),
            &argument("id", Some(&class), false),
        )
        .unwrap();

    assert_eq!(
        resolved.iter().map(UidValue::of).collect::<Vec<_>>(),
        vec![Some(expected)]
    );
}

#[rstest]
#[case::bad_value_for_uuid("ccc".to_owned(), UuidClass::V1.name())]
#[case::bad_value_for_ulid("ccc".to_owned(), UlidClass::Ulid.name())]
#[case::bad_value_for_custom_uid("ccc".to_owned(), TEST_CUSTOM_UID)]
#[case::bad_uuid_version(UUID_V4.clone(), UuidClass::V1.name())]
fn testResolveKO(#[case] request_uid: String, #[case] argument_type: &str) {
    let error = resolver()
        .resolve(
            &request(vec![("id", Value::string(request_uid.as_str()))]),
            &argument("id", Some(argument_type), false),
        )
        .unwrap_err();

    assert_eq!(
        (class_of(error.as_ref()), message_of(error.as_ref())),
        (
            NOT_FOUND,
            "The uid for the \"id\" parameter is invalid.".into()
        )
    );
}

#[test]
fn testResolveAbstractClass() {
    let error = resolver()
        .resolve(
            &request(vec![("id", Value::string(UUID_V1.to_string()))]),
            &argument("id", Some(TEST_ABSTRACT_CUSTOM_UID), false),
        )
        .unwrap_err();

    assert_eq!(
        (class_of(error.as_ref()), message_of(error.as_ref())),
        (
            "Error",
            format!("Cannot instantiate abstract class {TEST_ABSTRACT_CUSTOM_UID}").into()
        )
    );
}
