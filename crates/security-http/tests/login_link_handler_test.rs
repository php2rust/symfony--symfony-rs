//! Port of Symfony\Component\Security\Http\Tests\LoginLink\LoginLinkHandlerTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Tests/LoginLink/LoginLinkHandlerTest.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::clock::time;
use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, Fields, TimeZone};
use php2rs_compatibility_tools::value::url::{http_build_query, rawurlencode};
use php2rs_compatibility_tools::value::{
    Handle, Key, PhpArray, PhpObject, PhpString, Thrown, Value, php_array,
};
use php2rs_rustfony_security_http::login_link::exception::{
    EXPIRED_LOGIN_LINK_EXCEPTION, INVALID_LOGIN_LINK_EXCEPTION,
};
use php2rs_rustfony_security_http::login_link::{
    LoginLinkHandler, LoginLinkHandlerInterface, LoginLinkOptions, LoginLinkUrlGenerator,
};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};
use rstest::{fixture, rstest};
use symfony_cache::array_adapter::ArrayAdapter;
use symfony_cache::cache_item::CacheItem;
use symfony_clock::MockClock;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_property_access::PropertyAccess;
use symfony_routing::exception::Error as RoutingError;
use symfony_routing::request_context::RequestContext;
use symfony_routing::url_generator::ReferenceType;
use symfony_security_core::Error;
use symfony_security_core::exception::Class;
use symfony_security_core::signature::{ExpiredSignatureStorage, SignatureHasher};
use symfony_security_core::user::user_provider_interface::UserProviderInterface;
use symfony_security_core::user::{UserInterface, UserRef};

const TEST_USER: &str =
    "Symfony\\Component\\Security\\Http\\Tests\\LoginLink\\TestLoginLinkHandlerUser";
const URL: &str =
    "https://example.com/login/verify?user=weaverryan&hash=abchash&expires=1601235000";

/// `class TestLoginLinkHandlerUser implements UserInterface`.
#[derive(Debug, Clone)]
struct TestLoginLinkHandlerUser {
    username: String,
    email_property: String,
    password_property: String,
    last_authenticated_at: Value,
}

impl TestLoginLinkHandlerUser {
    fn new(username: &str, email: &str, password: &str, last_authenticated_at: Value) -> Self {
        Self {
            username: username.to_owned(),
            email_property: email.to_owned(),
            password_property: password.to_owned(),
            last_authenticated_at,
        }
    }

    fn user(self) -> UserRef {
        Arc::new(self)
    }
}

impl PhpObject for TestLoginLinkHandlerUser {
    fn class(&self) -> &str {
        TEST_USER
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("username", Value::from(self.username.as_str()));
        properties.insert("emailProperty", Value::from(self.email_property.as_str()));
        properties.insert(
            "passwordProperty",
            Value::from(self.password_property.as_str()),
        );
        properties.insert("lastAuthenticatedAt", self.last_authenticated_at.clone());
        properties
    }

    fn methods(&self) -> Vec<String> {
        [
            "getRoles",
            "getPassword",
            "getUserIdentifier",
            "eraseCredentials",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "getroles" => Some(Ok(Value::Array(PhpArray::new()))),
            "getpassword" => Some(Ok(Value::from(self.password_property.as_str()))),
            "getuseridentifier" => Some(Ok(Value::from(self.username.as_str()))),
            "erasecredentials" => Some(Ok(Value::Null)),
            _ => None,
        }
    }
}

impl UserInterface for TestLoginLinkHandlerUser {
    fn get_roles(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_user_identifier(&self) -> String {
        self.username.clone()
    }
}

/// `class TestLoginLinkHandlerUserProvider implements
/// UserProviderInterface`.
#[derive(Default)]
struct TestLoginLinkHandlerUserProvider {
    users: Mutex<HashMap<String, TestLoginLinkHandlerUser>>,
}

impl TestLoginLinkHandlerUserProvider {
    fn create_user(&self, user: &TestLoginLinkHandlerUser) {
        self.users
            .lock()
            .unwrap()
            .insert(user.username.clone(), user.clone());
    }
}

impl UserProviderInterface for TestLoginLinkHandlerUserProvider {
    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error> {
        Ok(self.users.lock().unwrap()[&user.get_user_identifier()]
            .clone()
            .user())
    }

    fn supports_class(&self, class: &str) -> bool {
        class == TEST_USER
    }

    /// A clone of the user.
    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, Error> {
        self.users
            .lock()
            .unwrap()
            .get(identifier)
            .map(|user| user.clone().user())
            .ok_or_else(|| Error::new(Class::UserNotFound(None), ""))
    }
}

/// The `ArrayAdapter` that the test reads as the expired signature
/// storage writes it.
#[derive(Clone, Default)]
pub(crate) struct SharedPool(pub(crate) Arc<ArrayAdapter>);

impl CacheItemPoolInterface for SharedPool {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        self.0.get_item(key)
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        self.0.get_items(keys)
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.0.has_item(key)
    }

    fn clear(&self) -> bool {
        self.0.clear()
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.0.delete_item(key)
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        self.0.delete_items(keys)
    }

    fn save(&self, item: &CacheItem) -> bool {
        self.0.save(item)
    }

    fn save_deferred(&self, item: &CacheItem) -> bool {
        self.0.save_deferred(item)
    }

    fn commit(&self) -> bool {
        self.0.commit()
    }
}

/// `$this->createMock(UrlGeneratorInterface::class)`: `generate()`
/// returns [`URL`]; the calls are recorded.
#[derive(Default)]
struct MockRouter {
    generated: Mutex<Vec<(Vec<u8>, PhpArray, ReferenceType)>>,
    get_context_calls: Mutex<usize>,
    contexts: Mutex<Vec<RequestContext>>,
}

impl LoginLinkUrlGenerator for MockRouter {
    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<PhpString, RoutingError> {
        self.generated
            .lock()
            .unwrap()
            .push((name.to_vec(), parameters, reference_type));
        Ok(PhpString::from(URL))
    }

    fn get_context(&self) -> RequestContext {
        *self.get_context_calls.lock().unwrap() += 1;
        RequestContext::default()
    }

    fn set_context(&self, context: RequestContext) {
        self.contexts.lock().unwrap().push(context);
    }
}

struct Case {
    user_provider: Arc<TestLoginLinkHandlerUserProvider>,
    expired_link_cache: SharedPool,
}

/// `setUp()`.
#[fixture]
fn case() -> Case {
    Case {
        user_provider: Arc::new(TestLoginLinkHandlerUserProvider::default()),
        expired_link_cache: SharedPool::default(),
    }
}

/// The default extra fields of `createSignatureHash()`.
const EXTRA_FIELDS: [(&str, &str); 2] = [
    ("emailProperty", "ryan@symfonycasts.com"),
    ("passwordProperty", "pwhash"),
];

/// `createSignatureHash($username, $expires, $extraFields)`.
fn create_signature_hash(username: &str, expires: i64, extra_fields: &[(&str, &str)]) -> String {
    create_signature_hash_with(username, expires, extra_fields, &PhpArray::new())
}

/// `createSignatureHash($username, $expires, $extraFields, $parameters)`.
fn create_signature_hash_with(
    username: &str,
    expires: i64,
    extra_fields: &[(&str, &str)],
    parameters: &PhpArray,
) -> String {
    let hasher = SignatureHasher::new(
        Arc::new(PropertyAccess::create_property_accessor()),
        extra_fields
            .iter()
            .map(|(key, _)| (*key).to_owned())
            .collect(),
        b"s3cret",
        None,
        None,
    )
    .unwrap();
    let field = |name: &str| {
        extra_fields
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| *value)
    };
    let user = TestLoginLinkHandlerUser::new(
        username,
        field("emailProperty").unwrap_or(""),
        field("passwordProperty").unwrap_or(""),
        field("lastAuthenticatedAt").map_or(Value::Null, Value::from),
    )
    .user();
    hasher
        .compute_signature_hash_with(&user, expires, parameters)
        .unwrap()
}

impl Case {
    /// `createLinker($options, $extraProperties)`.
    fn create_linker(
        &self,
        router: Option<Arc<MockRouter>>,
        max_uses: Option<i64>,
        lifetime: Option<i64>,
        extra_properties: &[&str],
    ) -> LoginLinkHandler {
        let storage = ExpiredSignatureStorage::new(self.expired_link_cache.clone(), 360);
        LoginLinkHandler::new(
            router.unwrap_or_default(),
            self.user_provider.clone(),
            Arc::new(
                SignatureHasher::new(
                    Arc::new(PropertyAccess::create_property_accessor()),
                    extra_properties.iter().map(|&p| p.to_owned()).collect(),
                    b"s3cret",
                    Some(storage),
                    max_uses,
                )
                .unwrap(),
            ),
            LoginLinkOptions {
                route_name: Some("app_check_login_link_route".to_owned()),
                lifetime: lifetime.unwrap_or(600),
            },
        )
    }

    /// `$this->expiredLinkCache->getItem(rawurlencode($signature))`.
    fn expired_link_item(&self, signature: &str) -> CacheItem {
        self.expired_link_cache
            .get_item(&rawurlencode(signature.as_bytes()))
            .unwrap()
    }
}

/// `Request::create($uri)`.
fn create(uri: &str) -> RequestHandle {
    Handle::new(Request::create(uri).unwrap())
}

/// The one `generate()` call is for the check route with the user, an
/// expiration `lifetime` seconds away and the hash of `extra_fields`.
fn assert_generated(router: &MockRouter, lifetime: i64, extra_fields: &[(&str, &str)]) {
    let generated = router.generated.lock().unwrap();
    assert_eq!(generated.len(), 1, "generate() must be called once");
    let (name, parameters, reference_type) = &generated[0];
    let get = |key: &str| {
        parameters
            .get(&php2rs_compatibility_tools::value::Key::from(key))
            .cloned()
    };
    let expires = match get("expires") {
        Some(Value::Int(expires)) => expires,
        other => panic!("no expires: {other:?}"),
    };
    // allow a small expiration offset to avoid time-sensitivity
    assert!((time() + lifetime - expires).abs() <= 1);
    assert_eq!(
        (name.as_slice(), get("user"), get("hash"), *reference_type),
        (
            b"app_check_login_link_route".as_slice(),
            Some(Value::from("weaverryan")),
            Some(Value::from(
                create_signature_hash("weaverryan", expires, extra_fields).as_str()
            )),
            ReferenceType::AbsoluteUrl
        )
    );
}

/// `provideCreateLoginLinkData()`: the user's last authentication date,
/// the extra properties, and whether a request is given.
#[rstest]
#[case::with_request(Value::Null, &EXTRA_FIELDS, true)]
#[case::without_request(Value::Null, &EXTRA_FIELDS, false)]
#[case::no_last_authentication(Value::Null, &[("lastAuthenticatedAt", "")], false)]
#[case::last_authentication(
    DateTimeImmutable::from_fields(
        Fields { year: 2020, month: 6, day: 1, hour: 0, minute: 0, second: 0, microsecond: 0 },
        TimeZone::Offset(0),
    )
    .object(),
    &[("lastAuthenticatedAt", "2020-06-01T00:00:00+00:00")],
    false
)]
fn testCreateLoginLink(
    case: Case,
    #[case] last_authenticated_at: Value,
    #[case] extra_properties: &[(&str, &str)],
    #[case] with_request: bool,
) {
    let user = TestLoginLinkHandlerUser::new(
        "weaverryan",
        "ryan@symfonycasts.com",
        "pwhash",
        last_authenticated_at,
    )
    .user();
    let request = with_request.then(|| create("https://example.com"));
    let router = Arc::new(MockRouter::default());
    let properties: Vec<&str> = extra_properties.iter().map(|(key, _)| *key).collect();

    let login_link = case
        .create_linker(Some(router.clone()), None, None, &properties)
        .create_login_link(&user, request.as_ref(), None, &PhpArray::new())
        .unwrap();

    assert_eq!(login_link.get_url(), URL);
    assert_generated(&router, 600, extra_properties);
    if let Some(request) = &request {
        let mut expected = RequestContext::default();
        request.with_mut(|r| {
            expected
                .from_request(r)
                .unwrap()
                .set_parameter(b"_locale", Value::String(r.get_locale()));
        });
        assert_eq!(*router.get_context_calls.lock().unwrap(), 1);
        assert_eq!(
            *router.contexts.lock().unwrap(),
            vec![expected, RequestContext::default()]
        );
    } else {
        assert_eq!(router.contexts.lock().unwrap().len(), 0);
    }
}

#[rstest]
fn testCreateLoginLinkWithLifetime(case: Case) {
    let router = Arc::new(MockRouter::default());
    let user =
        TestLoginLinkHandlerUser::new("weaverryan", "ryan@symfonycasts.com", "pwhash", Value::Null)
            .user();

    let login_link = case
        .create_linker(
            Some(router.clone()),
            None,
            None,
            &["emailProperty", "passwordProperty"],
        )
        .create_login_link(&user, None, Some(1000), &PhpArray::new())
        .unwrap();

    assert_eq!(login_link.get_url(), URL);
    assert_generated(&router, 1000, &EXTRA_FIELDS);
}

/// `new TestLoginLinkHandlerUser('weaverryan', 'ryan@symfonycasts.com',
/// 'pwhash')`.
fn weaverryan() -> TestLoginLinkHandlerUser {
    TestLoginLinkHandlerUser::new("weaverryan", "ryan@symfonycasts.com", "pwhash", Value::Null)
}

const PROPERTIES: [&str; 2] = ["emailProperty", "passwordProperty"];

/// `expectException($class)` (and `expectExceptionMessage($message)`).
fn assert_error(result: Result<UserRef, Error>, class: &str, message: Option<&str>) {
    let Err(e) = result else {
        panic!("{class} expected");
    };
    assert!(e.is_a(class), "{e:?}");
    if let Some(message) = message {
        assert_eq!(e.message, message);
    }
}

#[rstest]
fn testConsumeLoginLink(case: Case) {
    let expires = time() + 500;
    let signature = create_signature_hash("weaverryan", expires, &EXTRA_FIELDS);
    let request = create(&format!(
        "/login/verify?user=weaverryan&hash={signature}&expires={expires}"
    ));
    let user = weaverryan();
    case.user_provider.create_user(&user);
    let linker = case.create_linker(None, Some(3), None, &PROPERTIES);

    let actual_user = linker.consume_login_link(&request).unwrap();

    assert_eq!(actual_user.properties(), user.properties());
    assert_eq!(case.expired_link_item(&signature).get(), Value::Int(1));
}

#[rstest]
fn testConsumeLoginLinkWithExpired(case: Case) {
    let expires = time() - 500;
    let signature = create_signature_hash("weaverryan", expires, &EXTRA_FIELDS);
    let request = create(&format!(
        "/login/verify?user=weaverryan&hash={signature}&expires={expires}"
    ));
    let linker = case.create_linker(None, Some(3), None, &PROPERTIES);

    assert_error(
        linker.consume_login_link(&request),
        EXPIRED_LOGIN_LINK_EXCEPTION,
        None,
    );
}

#[rstest]
fn testConsumeLoginLinkWithUserNotFound(case: Case) {
    let request = create(&format!(
        "/login/verify?user=weaverryan&hash=thehash&expires={}",
        time() + 500
    ));
    let linker = case.create_linker(None, None, None, &PROPERTIES);

    assert_error(
        linker.consume_login_link(&request),
        INVALID_LOGIN_LINK_EXCEPTION,
        None,
    );
}

#[rstest]
fn testConsumeLoginLinkWithDifferentSignature(case: Case) {
    let request = create(&format!(
        "/login/verify?user=weaverryan&hash=fake_hash&expires={}",
        time() + 500
    ));
    let linker = case.create_linker(None, None, None, &PROPERTIES);

    assert_error(
        linker.consume_login_link(&request),
        INVALID_LOGIN_LINK_EXCEPTION,
        None,
    );
}

#[rstest]
fn testConsumeLoginLinkExceedsMaxUsage(case: Case) {
    let expires = time() + 500;
    let signature = create_signature_hash("weaverryan", expires, &EXTRA_FIELDS);
    let request = create(&format!(
        "/login/verify?user=weaverryan&hash={signature}&expires={expires}"
    ));
    case.user_provider.create_user(&weaverryan());
    let mut item = case.expired_link_item(&signature);
    item.set(Value::Int(3));
    case.expired_link_cache.save(&item);
    let linker = case.create_linker(None, Some(3), None, &PROPERTIES);

    assert_error(
        linker.consume_login_link(&request),
        EXPIRED_LOGIN_LINK_EXCEPTION,
        None,
    );
}

/// `consumeLoginLink()` of a malformed link to an existing user throws
/// an `InvalidLoginLinkException`.
fn assert_malformed_link_with_user(case: &Case, uri: &str) {
    case.user_provider.create_user(&weaverryan());
    let linker = case.create_linker(None, None, None, &PROPERTIES);

    assert_error(
        linker.consume_login_link(&create(uri)),
        INVALID_LOGIN_LINK_EXCEPTION,
        None,
    );
}

#[rstest]
fn testConsumeLoginLinkWithMissingHash(case: Case) {
    assert_malformed_link_with_user(&case, "/login/verify?user=weaverryan&expires=10000");
}

#[rstest]
fn testConsumeLoginLinkWithMissingExpiration(case: Case) {
    assert_malformed_link_with_user(&case, "/login/verify?user=weaverryan&hash=thehash");
}

#[rstest]
fn testConsumeLoginLinkWithInvalidExpiration(case: Case) {
    assert_malformed_link_with_user(
        &case,
        "/login/verify?user=weaverryan&hash=thehash&expires=%E2%80%AA1000000000%E2%80%AC",
    );
}

#[rstest]
fn testConsumeLoginLinkWithInvalidHash(case: Case) {
    assert_malformed_link_with_user(
        &case,
        "/login/verify?user=weaverryan&hash[]=an&hash[]=array&expires=1000000000",
    );
}

#[rstest]
fn testConsumeLoginLinkWithMissingUser(case: Case) {
    let request = create(&format!(
        "/login/verify?hash=thehash&expires={}",
        time() + 500
    ));
    let linker = case.create_linker(None, None, None, &PROPERTIES);

    assert_error(
        linker.consume_login_link(&request),
        INVALID_LOGIN_LINK_EXCEPTION,
        Some("Missing \"user\" parameter."),
    );
}

#[rstest]
fn testConsumeLoginLinkWithArrayUser(case: Case) {
    let request = create(&format!(
        "/login/verify?user[]=weaverryan&hash=thehash&expires={}",
        time() + 500
    ));
    let linker = case.create_linker(None, None, None, &PROPERTIES);

    assert_error(
        linker.consume_login_link(&request),
        INVALID_LOGIN_LINK_EXCEPTION,
        Some("Invalid \"user\" parameter."),
    );
}

#[rstest]
fn testConsumeLoginLinkWithArrayExpiration(case: Case) {
    let request = create("/login/verify?user=weaverryan&hash=thehash&expires[]=1000000000");
    let linker = case.create_linker(None, None, None, &PROPERTIES);

    assert_error(
        linker.consume_login_link(&request),
        INVALID_LOGIN_LINK_EXCEPTION,
        Some("Invalid \"expires\" parameter."),
    );
}

#[rstest]
fn testConsumeLoginLinkWithOverflowingExpiration(case: Case) {
    assert_invalid_expiration(&case, "99999999999999999999");
}

#[rstest]
fn testConsumeLoginLinkWithExpirationAboveIntegerRange(case: Case) {
    assert_invalid_expiration(&case, "9223372036854775808");
}

fn assert_invalid_expiration(case: &Case, expires: &str) {
    let request = create(&format!(
        "/login/verify?user=weaverryan&hash=thehash&expires={expires}"
    ));

    let linker = case.create_linker(None, None, None, &PROPERTIES);
    assert_error(
        linker.consume_login_link(&request),
        INVALID_LOGIN_LINK_EXCEPTION,
        Some("Invalid \"expires\" parameter."),
    );
}

#[rstest]
fn testConsumeLoginLinkWithTrailingNewlineInExpiration(case: Case) {
    let expires = time() + 500;
    let signature = create_signature_hash("weaverryan", expires, &EXTRA_FIELDS);
    let request = create(&format!(
        "/login/verify?user=weaverryan&hash={signature}&expires={expires}%0A"
    ));
    case.user_provider.create_user(&weaverryan());

    let linker = case.create_linker(None, None, None, &PROPERTIES);
    assert_error(
        linker.consume_login_link(&request),
        INVALID_LOGIN_LINK_EXCEPTION,
        Some("Invalid \"expires\" parameter."),
    );
}

#[rstest]
fn testCreateLoginLinkWithExtraParameters(case: Case) {
    let router = Arc::new(MockRouter::default());

    case.create_linker(Some(router.clone()), None, None, &PROPERTIES)
        .create_login_link(
            &weaverryan().user(),
            None,
            None,
            &php_array!["ref" => "42", "foo" => "bar"],
        )
        .unwrap();

    let generated = router.generated.lock().unwrap();
    assert_eq!(1, generated.len());
    let (name, parameters, reference_type) = &generated[0];
    assert_eq!(b"app_check_login_link_route".as_slice(), name.as_slice());
    assert_eq!(ReferenceType::AbsoluteUrl, *reference_type);
    let get = |key: &str| parameters.get(&Key::from(key)).cloned();
    let Some(Value::Int(expires)) = get("expires") else {
        panic!("no expires");
    };
    let signed = php_array!["hash_parameters" => "foo,ref", "foo" => "bar", "ref" => "42"];
    for (key, value) in &signed {
        assert_eq!(Some(value), parameters.get(key));
    }
    assert_eq!(Some(Value::from("weaverryan")), get("user"));
    assert_eq!(
        Some(Value::from(
            create_signature_hash_with("weaverryan", expires, &EXTRA_FIELDS, &signed).as_str()
        )),
        get("hash")
    );
}

/// `Request::create('/login/verify?'.http_build_query($query))`.
fn verify_request(query: &PhpArray) -> RequestHandle {
    let query = http_build_query(query, b"&").unwrap();
    create(&format!(
        "/login/verify?{}",
        String::from_utf8(query).unwrap()
    ))
}

/// The query of a link whose `ref` is signed as `signed` and sent as `sent`.
fn ref_query(signed: &Value, sent: Option<Value>) -> PhpArray {
    let expires = time() + 500;
    let signature = create_signature_hash_with(
        "weaverryan",
        expires,
        &EXTRA_FIELDS,
        &php_array!["hash_parameters" => "ref", "ref" => signed.clone()],
    );

    let mut query = PhpArray::new();
    if let Some(sent) = sent {
        query.insert("ref", sent);
    }
    query.insert("hash_parameters", Value::from("ref"));
    query.insert("user", Value::from("weaverryan"));
    query.insert("expires", Value::Int(expires));
    query.insert("hash", Value::from(signature.as_str()));
    query
}

#[rstest]
#[case::string(Value::from("bar"), "bar")]
#[case::zero_int(Value::Int(0), "0")]
#[case::zero_string(Value::from("0"), "0")]
#[case::empty_string(Value::from(""), "")]
#[case::bool_false(Value::Bool(false), "0")]
#[case::bool_true(Value::Bool(true), "1")]
fn testConsumeLoginLinkWithExtraParameters(
    case: Case,
    #[case] value: Value,
    #[case] expected: &str,
) {
    let request = verify_request(&ref_query(&value, Some(value.clone())));

    assert_eq!(
        Value::from(expected),
        request.with(|r| r.query().get("ref", Value::Null).unwrap())
    );

    let user = weaverryan();
    case.user_provider.create_user(&user);

    let actual_user = case
        .create_linker(None, None, None, &PROPERTIES)
        .consume_login_link(&request)
        .unwrap();
    assert_eq!(user.properties(), actual_user.properties());
}

/// `consumeLoginLink($request)` throws an `InvalidLoginLinkException`.
fn assert_rejected(case: &Case, request: &RequestHandle, message: Option<&str>) {
    case.user_provider.create_user(&weaverryan());

    assert_error(
        case.create_linker(None, None, None, &PROPERTIES)
            .consume_login_link(request),
        INVALID_LOGIN_LINK_EXCEPTION,
        message,
    );
}

#[rstest]
fn testConsumeLoginLinkRejectsATamperedExtraParameter(case: Case) {
    let query = ref_query(&Value::from("good"), Some(Value::from("tampered")));

    assert_rejected(&case, &verify_request(&query), None);
}

#[rstest]
fn testConsumeLoginLinkRejectsAStrippedExtraParameter(case: Case) {
    let query = ref_query(&Value::from("good"), None);

    assert_rejected(
        &case,
        &verify_request(&query),
        Some("Missing \"ref\" parameter."),
    );
}

#[rstest]
fn testConsumeLoginLinkRejectsAnAppendedParameterWithAnArrayValue(case: Case) {
    let expires = time() + 500;
    let signature = create_signature_hash("weaverryan", expires, &EXTRA_FIELDS);

    assert_rejected(
        &case,
        &create(&format!(
            "/login/verify?user=weaverryan&expires={expires}&hash={signature}&hash_parameters=x&x[]=1"
        )),
        Some("Invalid \"x\" parameter."),
    );
}

#[rstest]
fn testConsumeLoginLinkRejectsASignedParameterSentAsAnArray(case: Case) {
    let query = ref_query(&Value::from("good"), Some(Value::Array(php_array!["evil"])));

    assert_rejected(
        &case,
        &verify_request(&query),
        Some("Invalid \"ref\" parameter."),
    );
}

#[rstest]
fn testConsumeLoginLinkRejectsAMalformedParameterName(case: Case) {
    let expires = time() + 500;
    let signature = create_signature_hash("weaverryan", expires, &EXTRA_FIELDS);

    assert_rejected(
        &case,
        &create(&format!(
            "/login/verify?user=weaverryan&expires={expires}&hash={signature}&hash_parameters=a[b&a[x]=1"
        )),
        Some("Invalid \"a[b\" parameter."),
    );
}

#[rstest]
fn testConsumeLoginLinkExposesTheVerifiedParameters(case: Case) {
    case.user_provider.create_user(&weaverryan());
    let linker = case.create_linker(None, None, None, &PROPERTIES);
    let exposed = |request: &RequestHandle| {
        request.with(|r| r.attributes().get("_login_link_parameters", Value::Null))
    };

    let expires = time() + 500;
    let signed = php_array!["hash_parameters" => "foo,ref", "foo" => "bar", "ref" => "42"];
    let signature = create_signature_hash_with("weaverryan", expires, &EXTRA_FIELDS, &signed);

    let request = verify_request(&php_array![
        "foo" => "bar",
        "ref" => "42",
        "hash_parameters" => "foo,ref",
        "user" => "weaverryan",
        "expires" => expires,
        "hash" => signature.as_str(),
    ]);

    linker.consume_login_link(&request).unwrap();
    assert!(exposed(&request).identical(&Value::Array(php_array!["foo" => "bar", "ref" => "42"])));

    let signature = create_signature_hash("weaverryan", expires, &EXTRA_FIELDS);
    let request = create(&format!(
        "/login/verify?user=weaverryan&expires={expires}&hash={signature}"
    ));

    linker.consume_login_link(&request).unwrap();
    assert!(exposed(&request).identical(&Value::Array(PhpArray::new())));
}

/// `createLoginLink()` with `parameters` throws an
/// `\InvalidArgumentException`.
fn assert_not_created(case: &Case, parameters: &PhpArray, message: &str) {
    let e = case
        .create_linker(None, None, None, &PROPERTIES)
        .create_login_link(&weaverryan().user(), None, None, parameters)
        .unwrap_err();

    assert!(e.is_a("InvalidArgumentException"), "{e:?}");
    assert_eq!(message, e.message);
}

#[rstest]
#[case::user("user", "Login link parameter name \"user\" is reserved.")]
#[case::expires("expires", "Login link parameter name \"expires\" is reserved.")]
#[case::hash("hash", "Login link parameter name \"hash\" is reserved.")]
#[case::listing(
    "hash_parameters",
    "Login link parameter name \"hash_parameters\" is reserved."
)]
#[case::comma(
    "a,b",
    "Login link parameter names must match \"[A-Za-z0-9_-]+\", \"a,b\" given."
)]
#[case::brackets(
    "a[b]",
    "Login link parameter names must match \"[A-Za-z0-9_-]+\", \"a[b]\" given."
)]
#[case::dot(
    "a.b",
    "Login link parameter names must match \"[A-Za-z0-9_-]+\", \"a.b\" given."
)]
fn testCreateLoginLinkRejectsReservedAndMalformedParameterNames(
    case: Case,
    #[case] name: &str,
    #[case] expected_message: &str,
) {
    assert_not_created(&case, &php_array![name => "value"], expected_message);
}

#[rstest]
fn testCreateLoginLinkRejectsAnUnstringableParameterValue(case: Case) {
    assert_not_created(
        &case,
        &php_array!["ref" => php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new())],
        "Login link parameter \"ref\" must be a scalar or a stringable object, \"stdClass\" given.",
    );
}

/// A router whose `generate()` gives `/login/verify?` and the query.
struct QueryRouter;

impl LoginLinkUrlGenerator for QueryRouter {
    fn generate(
        &self,
        _name: &[u8],
        parameters: PhpArray,
        _reference_type: ReferenceType,
    ) -> Result<PhpString, RoutingError> {
        let mut url = b"/login/verify?".to_vec();
        url.extend(http_build_query(&parameters, b"&").unwrap());
        Ok(PhpString::from(url))
    }

    fn get_context(&self) -> RequestContext {
        RequestContext::default()
    }

    fn set_context(&self, _context: RequestContext) {}
}

#[rstest]
fn testLoginLinkExpiresWithTheClock(case: Case) {
    let clock = Arc::new(MockClock::new("2020-01-01 00:00:00 UTC", None).unwrap());
    let user = weaverryan();
    case.user_provider.create_user(&user);
    let signature_hasher = SignatureHasher::new(
        Arc::new(PropertyAccess::create_property_accessor()),
        PROPERTIES.map(str::to_owned).to_vec(),
        b"s3cret",
        Some(ExpiredSignatureStorage::new(
            case.expired_link_cache.clone(),
            360,
        )),
        None,
    )
    .unwrap()
    .with_clock(clock.clone());
    let linker = LoginLinkHandler::new(
        Arc::new(QueryRouter),
        case.user_provider,
        Arc::new(signature_hasher),
        LoginLinkOptions {
            route_name: Some("app_check_login_link_route".to_owned()),
            lifetime: 600,
        },
    )
    .with_clock(clock.clone());

    let login_link = linker
        .create_login_link(&user.clone().user(), None, None, &PhpArray::new())
        .unwrap();

    // 2020-01-01 00:10:00 UTC
    assert_eq!(1_577_837_400, login_link.get_expires_at().timestamp());
    assert_eq!(
        user.properties(),
        linker
            .consume_login_link(&create(login_link.get_url()))
            .unwrap()
            .properties()
    );

    clock.sleep(601).unwrap();

    assert_error(
        linker.consume_login_link(&create(login_link.get_url())),
        EXPIRED_LOGIN_LINK_EXCEPTION,
        None,
    );
}
