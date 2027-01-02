//! Port of the upstream tests `Tests/Signature/SignatureHasherTest.php`
//! and `Tests/Signature/ExpiredSignatureStorageTest.php`.
//!
//! Upstream: symfony/security-core Tests/Signature/SignatureHasherTest.php Tests/Signature/ExpiredSignatureStorageTest.php

use std::sync::{Arc, Mutex, OnceLock};

use php2rs_compatibility_tools::value::datetime::{
    DateTimeImmutable, Fields, date_default_timezone_get,
};
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value, php_array};
use php2rs_rustfony_security_core::exception::Error;
use php2rs_rustfony_security_core::signature::signature_hasher::PropertyAccessorRef;
use php2rs_rustfony_security_core::signature::{ExpiredSignatureStorage, SignatureHasher};
use php2rs_rustfony_security_core::user::{UserInterface, UserRef};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable, Ttl};
use rstest::{fixture, rstest};
use symfony_cache::array_adapter::ArrayAdapter;
use symfony_cache::cache_item::CacheItem;
use symfony_clock::MockClock;
use symfony_property_access::PropertyAccess;

use crate::common::user;

const EXPIRED_SIGNATURE: &str =
    "Symfony\\Component\\Security\\Core\\Signature\\Exception\\ExpiredSignatureException";
const INVALID_SIGNATURE: &str =
    "Symfony\\Component\\Security\\Core\\Signature\\Exception\\InvalidSignatureException";

/// The `TestSignatureUser*` classes: a user with one more getter.
#[derive(Debug)]
struct SignatureUser {
    class: &'static str,
    username: String,
    getter: &'static str,
    value: Value,
}

impl SignatureUser {
    fn user(class: &'static str, username: &str, getter: &'static str, value: Value) -> UserRef {
        Arc::new(Self {
            class,
            username: username.to_owned(),
            getter,
            value,
        })
    }
}

impl PhpObject for SignatureUser {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["getUserIdentifier", "getRoles", self.getter]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case(self.getter) {
            return Some(Ok(self.value.clone()));
        }
        match name.to_ascii_lowercase().as_str() {
            "getuseridentifier" => Some(Ok(Value::from(self.username.as_str()))),
            "getroles" => Some(Ok(Value::Array(PhpArray::list([Value::from("ROLE_USER")])))),
            _ => None,
        }
    }
}

impl UserInterface for SignatureUser {
    fn get_roles(&self) -> Vec<String> {
        vec!["ROLE_USER".to_owned()]
    }

    fn get_user_identifier(&self) -> String {
        self.username.clone()
    }
}

/// `new TestSignatureUser($username, $password)`.
fn test_signature_user(username: &str, password: &str) -> UserRef {
    SignatureUser::user(
        "TestSignatureUser",
        username,
        "getPassword",
        Value::from(password),
    )
}

/// `enum TestUserStatus { case Active; case Inactive; case Pending; }`.
fn test_user_status(case: &str) -> Value {
    let cases: Vec<(String, Option<Value>)> = ["Active", "Inactive", "Pending"]
        .map(|name| (name.to_owned(), None))
        .to_vec();
    enum_case("TestUserStatus", &cases, case)
}

/// `enum TestUserRole: string { case Admin = 'admin'; ... }`.
fn test_user_role(case: &str) -> Value {
    let cases: Vec<(String, Option<Value>)> =
        [("Admin", "admin"), ("User", "user"), ("Guest", "guest")]
            .map(|(name, value)| (name.to_owned(), Some(Value::from(value))))
            .to_vec();
    enum_case("TestUserRole", &cases, case)
}

fn enum_case(class: &str, cases: &[(String, Option<Value>)], case: &str) -> Value {
    let case = EnumCase::declare(class, cases)
        .into_iter()
        .find(|c| c.name() == case)
        .unwrap();
    Value::Object(case.object())
}

/// `new class implements \Stringable { ... }`.
#[derive(Debug)]
struct StringableValue;

impl PhpObject for StringableValue {
    fn class(&self) -> &'static str {
        "Stringable@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from("stringable-value"))
    }

    fn is_stringable(&self) -> bool {
        true
    }
}

/// `PropertyAccess::createPropertyAccessor()`.
#[fixture]
fn property_accessor() -> PropertyAccessorRef {
    Arc::new(PropertyAccess::create_property_accessor())
}

/// `new SignatureHasher($propertyAccessor, [$property], 'secret')`.
fn hasher(property_accessor: PropertyAccessorRef, properties: &[&str]) -> SignatureHasher {
    SignatureHasher::new(
        property_accessor,
        properties.iter().map(|p| (*p).to_owned()).collect(),
        b"secret",
        None,
        None,
    )
    .unwrap()
}

fn time() -> i64 {
    php2rs_compatibility_tools::value::clock::time()
}

fn assert_is_a(result: Result<(), Error>, class: &str) {
    let e = result.unwrap_err();
    assert!(e.is_a(class), "{class} expected, {} thrown", e.class.name());
}

#[rstest]
fn testComputeSignatureHash(property_accessor: PropertyAccessorRef) {
    let user = test_signature_user("john", "my-password");
    let hasher = hasher(property_accessor, &["password"]);

    let expires = time() + 3600;
    let hash = hasher.compute_signature_hash(&user, expires).unwrap();

    assert_ne!(hash, "");
}

#[rstest]
fn testVerifySignatureHashValid(property_accessor: PropertyAccessorRef) {
    let user = test_signature_user("john", "my-password");
    let hasher = hasher(property_accessor, &["password"]);

    let expires = time() + 3600;
    let hash = hasher.compute_signature_hash(&user, expires).unwrap();

    hasher.verify_signature_hash(&user, expires, &hash).unwrap();
}

#[rstest]
fn testVerifySignatureHashExpired(property_accessor: PropertyAccessorRef) {
    let user = test_signature_user("john", "my-password");
    let hasher = hasher(property_accessor, &["password"]);

    let expires = time() - 3600;
    let hash = hasher.compute_signature_hash(&user, expires).unwrap();

    assert_is_a(
        hasher.verify_signature_hash(&user, expires, &hash),
        EXPIRED_SIGNATURE,
    );
}

#[rstest]
fn testVerifySignatureHashInvalid(property_accessor: PropertyAccessorRef) {
    let user = test_signature_user("john", "my-password");
    let hasher = hasher(property_accessor, &["password"]);

    let expires = time() + 3600;

    assert_is_a(
        hasher.verify_signature_hash(&user, expires, "invalid-hash"),
        INVALID_SIGNATURE,
    );
}

#[rstest]
fn testVerifySignatureHashChangedPropertyInvalidates(property_accessor: PropertyAccessorRef) {
    let user = test_signature_user("john", "my-password");
    let hasher = hasher(property_accessor, &["password"]);

    let expires = time() + 3600;
    let hash = hasher.compute_signature_hash(&user, expires).unwrap();

    let user_with_new_password = test_signature_user("john", "new-password");

    assert_is_a(
        hasher.verify_signature_hash(&user_with_new_password, expires, &hash),
        INVALID_SIGNATURE,
    );
}

/// A hash of a user whose `$getter` returns `$value` is accepted.
fn assert_round_trip(property_accessor: PropertyAccessorRef, property: &str, user: &UserRef) {
    let hasher = hasher(property_accessor, &[property]);

    let expires = time() + 3600;
    let hash = hasher.compute_signature_hash(user, expires).unwrap();

    hasher.verify_signature_hash(user, expires, &hash).unwrap();
}

#[rstest]
fn testComputeSignatureHashWithDateTimeProperty(property_accessor: PropertyAccessorRef) {
    let date = DateTimeImmutable::from_fields(
        Fields {
            year: 2024,
            month: 1,
            day: 15,
            hour: 10,
            minute: 30,
            second: 0,
            microsecond: 0,
        },
        date_default_timezone_get(),
    );
    let user = SignatureUser::user(
        "TestSignatureUserWithDate",
        "john",
        "getCreatedAt",
        date.object(),
    );
    assert_round_trip(property_accessor, "createdAt", &user);
}

#[rstest]
fn testComputeSignatureHashWithEnumProperty(property_accessor: PropertyAccessorRef) {
    let user = SignatureUser::user(
        "TestSignatureUserWithEnum",
        "john",
        "getStatus",
        test_user_status("Active"),
    );
    assert_round_trip(property_accessor, "status", &user);
}

#[rstest]
fn testComputeSignatureHashWithBackedEnumProperty(property_accessor: PropertyAccessorRef) {
    let user = SignatureUser::user(
        "TestSignatureUserWithBackedEnum",
        "john",
        "getRole",
        test_user_role("Admin"),
    );
    assert_round_trip(property_accessor, "role", &user);
}

#[rstest]
fn testEnumPropertyChangeInvalidatesSignature(property_accessor: PropertyAccessorRef) {
    let user = SignatureUser::user(
        "TestSignatureUserWithEnum",
        "john",
        "getStatus",
        test_user_status("Active"),
    );
    let hasher = hasher(property_accessor, &["status"]);

    let expires = time() + 3600;
    let hash = hasher.compute_signature_hash(&user, expires).unwrap();

    let user_with_new_status = SignatureUser::user(
        "TestSignatureUserWithEnum",
        "john",
        "getStatus",
        test_user_status("Inactive"),
    );

    assert_is_a(
        hasher.verify_signature_hash(&user_with_new_status, expires, &hash),
        INVALID_SIGNATURE,
    );
}

#[rstest]
fn testBackedEnumPropertyChangeInvalidatesSignature(property_accessor: PropertyAccessorRef) {
    let user = SignatureUser::user(
        "TestSignatureUserWithBackedEnum",
        "john",
        "getRole",
        test_user_role("Admin"),
    );
    let hasher = hasher(property_accessor, &["role"]);

    let expires = time() + 3600;
    let hash = hasher.compute_signature_hash(&user, expires).unwrap();

    let user_with_new_role = SignatureUser::user(
        "TestSignatureUserWithBackedEnum",
        "john",
        "getRole",
        test_user_role("User"),
    );

    assert_is_a(
        hasher.verify_signature_hash(&user_with_new_role, expires, &hash),
        INVALID_SIGNATURE,
    );
}

#[rstest]
fn testComputeSignatureHashWithStringableProperty(property_accessor: PropertyAccessorRef) {
    let user = SignatureUser::user(
        "TestSignatureUserWithStringable",
        "john",
        "getData",
        Value::new_object(StringableValue),
    );
    assert_round_trip(property_accessor, "data", &user);
}

#[rstest]
fn testComputeSignatureHashWithNullProperty(property_accessor: PropertyAccessorRef) {
    let user = SignatureUser::user(
        "TestSignatureUserWithNullable",
        "john",
        "getOptionalValue",
        Value::Null,
    );
    assert_round_trip(property_accessor, "optionalValue", &user);
}

#[rstest]
fn testComputeSignatureHashWithInvalidPropertyThrows(property_accessor: PropertyAccessorRef) {
    let user = SignatureUser::user(
        "TestSignatureUserWithArray",
        "john",
        "getData",
        Value::Array(PhpArray::list([Value::from("invalid")])),
    );
    let hasher = hasher(property_accessor, &["data"]);

    let expires = time() + 3600;

    let e = hasher.compute_signature_hash(&user, expires).unwrap_err();
    assert!(e.is_a("\\InvalidArgumentException"));
    assert!(
        e.message
            .contains("must return a value that can be cast to a string")
    );
}

#[rstest]
fn testAcceptSignatureHashValid(property_accessor: PropertyAccessorRef) {
    let user = test_signature_user("john", "my-password");
    let hasher = hasher(property_accessor, &["password"]);

    let expires = time() + 3600;
    let hash = hasher.compute_signature_hash(&user, expires).unwrap();

    hasher
        .accept_signature_hash("john", expires, &hash)
        .unwrap();
}

/// `':'.base64_encode('foo').'_'.base64_encode('bar')`: the squashed
/// parameters `['foo' => 'bar']`.
const SQUASHED_PARAMETERS: &str = ":Zm9v_YmFy";

#[rstest]
fn testAcceptSignatureHashWithParameters(property_accessor: PropertyAccessorRef) {
    let user = test_signature_user("john", "my-password");
    let hasher = hasher(property_accessor, &["password"]);

    let expires = time() + 3600;
    let parameters = php_array!["foo" => "bar"];
    let hash = hasher
        .compute_signature_hash_with(&user, expires, &parameters)
        .unwrap();

    hasher
        .accept_signature_hash_with("john", expires, &hash, &parameters)
        .unwrap();

    assert_is_a(
        hasher.accept_signature_hash(&format!("john{SQUASHED_PARAMETERS}"), expires, &hash),
        INVALID_SIGNATURE,
    );
}

#[rstest]
fn testAcceptSignatureHashRejectsParametersReadFromTheIdentifier(
    property_accessor: PropertyAccessorRef,
) {
    let user = test_signature_user(&format!("john{SQUASHED_PARAMETERS}"), "my-password");
    let hasher = hasher(property_accessor, &["password"]);

    let expires = time() + 3600;
    let hash = hasher.compute_signature_hash(&user, expires).unwrap();

    assert_is_a(
        hasher.accept_signature_hash_with("john", expires, &hash, &php_array!["foo" => "bar"]),
        INVALID_SIGNATURE,
    );
}

#[rstest]
fn testAcceptSignatureHashExpired(property_accessor: PropertyAccessorRef) {
    let hasher = hasher(property_accessor, &[]);

    let expires = time() - 3600;

    let e = hasher
        .accept_signature_hash("john", expires, "any-hash")
        .unwrap_err();
    assert!(e.is_a(EXPIRED_SIGNATURE));
    assert_eq!("Signature has expired.", e.message);
}

#[rstest]
fn testAcceptSignatureHashInvalid(property_accessor: PropertyAccessorRef) {
    let hasher = hasher(property_accessor, &[]);

    let expires = time() + 3600;

    assert_is_a(
        hasher.accept_signature_hash("john", expires, "invalid-hash"),
        INVALID_SIGNATURE,
    );
}

/// `new SignatureHasher(..., 'secret', null, null, $clock)`.
fn hasher_with_clock(
    property_accessor: PropertyAccessorRef,
) -> (SignatureHasher, Arc<MockClock>, i64) {
    let clock = Arc::new(MockClock::new("2020-01-01 00:00:00 UTC", None).unwrap());
    let expires = clock.now().get_timestamp() + 3600;
    let hasher = hasher(property_accessor, &["password"]).with_clock(clock.clone());
    (hasher, clock, expires)
}

#[rstest]
fn testAcceptSignatureHashExpiresWithTheClock(property_accessor: PropertyAccessorRef) {
    let user = test_signature_user("john", "my-password");
    let (hasher, clock, expires) = hasher_with_clock(property_accessor);
    let hash = hasher.compute_signature_hash(&user, expires).unwrap();

    hasher
        .accept_signature_hash("john", expires, &hash)
        .unwrap();

    clock.sleep(3601).unwrap();

    assert_is_a(
        hasher.accept_signature_hash("john", expires, &hash),
        EXPIRED_SIGNATURE,
    );
}

#[rstest]
fn testVerifySignatureHashExpiresWithTheClock(property_accessor: PropertyAccessorRef) {
    let user = test_signature_user("john", "my-password");
    let (hasher, clock, expires) = hasher_with_clock(property_accessor);
    let hash = hasher.compute_signature_hash(&user, expires).unwrap();

    hasher.verify_signature_hash(&user, expires, &hash).unwrap();

    clock.sleep(3601).unwrap();

    assert_is_a(
        hasher.verify_signature_hash(&user, expires, &hash),
        EXPIRED_SIGNATURE,
    );
}

#[rstest]
#[case::no_secret(&[])]
#[case::an_empty_one(&[b"secret".as_slice(), b""])]
fn testConstructorThrowsOnEmptySecretInAList(
    property_accessor: PropertyAccessorRef,
    #[case] secrets: &[&[u8]],
) {
    let e = SignatureHasher::with_secrets(property_accessor, Vec::new(), secrets, None, None)
        .unwrap_err();
    assert!(e.is_a("Symfony\\Component\\Security\\Core\\Exception\\InvalidArgumentException"));
    assert_eq!("A non-empty secret is required.", e.message);
}

/// `new SignatureHasher($propertyAccessor, ['password'], $secrets)`.
fn hasher_with(property_accessor: &PropertyAccessorRef, secrets: &[&str]) -> SignatureHasher {
    let secrets: Vec<&[u8]> = secrets.iter().map(|secret| secret.as_bytes()).collect();
    SignatureHasher::with_secrets(
        Arc::clone(property_accessor),
        vec!["password".to_owned()],
        &secrets,
        None,
        None,
    )
    .unwrap()
}

#[rstest]
fn testComputeSignatureHashWithTheFirstOfSeveralSecrets(property_accessor: PropertyAccessorRef) {
    let user = test_signature_user("john", "my-password");
    let expires = time() + 3600;
    let hasher = hasher_with(&property_accessor, &["new-secret", "old-secret"]);

    assert_eq!(
        hasher_with(&property_accessor, &["new-secret"])
            .compute_signature_hash(&user, expires)
            .unwrap(),
        hasher.compute_signature_hash(&user, expires).unwrap()
    );
}

#[rstest]
fn testVerifySignatureHashWithAnyOfSeveralSecrets(property_accessor: PropertyAccessorRef) {
    let user = test_signature_user("john", "my-password");
    let expires = time() + 3600;
    let parameters = php_array! { "foo" => "bar" };
    let hash = hasher_with(&property_accessor, &["old-secret"])
        .compute_signature_hash_with(&user, expires, &parameters)
        .unwrap();
    let hasher = hasher_with(&property_accessor, &["new-secret", "old-secret"]);

    hasher
        .verify_signature_hash_with(&user, expires, &hash, &parameters)
        .unwrap();
    hasher
        .accept_signature_hash_with("john", expires, &hash, &parameters)
        .unwrap();
}

#[rstest]
fn testVerifySignatureHashOfAPurposeWithAnyOfSeveralSecrets(
    property_accessor: PropertyAccessorRef,
) {
    let user = test_signature_user("john", "my-password");
    let expires = time() + 3600;
    let hash = hasher_with(&property_accessor, &["old-secret"])
        .for_purpose("login_link")
        .compute_signature_hash(&user, expires)
        .unwrap();
    let hasher = || hasher_with(&property_accessor, &["new-secret", "old-secret"]);
    let login_link_hasher = hasher().for_purpose("login_link");

    login_link_hasher
        .verify_signature_hash(&user, expires, &hash)
        .unwrap();
    login_link_hasher
        .accept_signature_hash("john", expires, &hash)
        .unwrap();

    assert_is_a(
        hasher().verify_signature_hash(&user, expires, &hash),
        INVALID_SIGNATURE,
    );
}

#[rstest]
fn testVerifySignatureHashRejectsAHashFromAnotherSecret(property_accessor: PropertyAccessorRef) {
    let user = test_signature_user("john", "my-password");
    let expires = time() + 3600;
    let hash = hasher_with(&property_accessor, &["other-secret"])
        .compute_signature_hash(&user, expires)
        .unwrap();
    let hasher = hasher_with(&property_accessor, &["new-secret", "old-secret"]);

    assert_is_a(
        hasher.verify_signature_hash(&user, expires, &hash),
        INVALID_SIGNATURE,
    );
}

#[rstest]
fn testAcceptSignatureHashRejectsAHashFromAnotherSecret(property_accessor: PropertyAccessorRef) {
    let user = test_signature_user("john", "my-password");
    let expires = time() + 3600;
    let hash = hasher_with(&property_accessor, &["other-secret"])
        .compute_signature_hash(&user, expires)
        .unwrap();
    let hasher = hasher_with(&property_accessor, &["new-secret", "old-secret"]);

    assert_is_a(
        hasher.accept_signature_hash("john", expires, &hash),
        INVALID_SIGNATURE,
    );
}

#[rstest]
fn testVerifySignatureHashFromAPreviousSecretRejectsAChangedProperty(
    property_accessor: PropertyAccessorRef,
) {
    let expires = time() + 3600;
    let hash = hasher_with(&property_accessor, &["old-secret"])
        .compute_signature_hash(&test_signature_user("john", "my-password"), expires)
        .unwrap();
    let hasher = hasher_with(&property_accessor, &["new-secret", "old-secret"]);

    assert_is_a(
        hasher.verify_signature_hash(&test_signature_user("john", "new-password"), expires, &hash),
        INVALID_SIGNATURE,
    );
}

#[rstest]
fn testConstructorThrowsOnEmptySecret(property_accessor: PropertyAccessorRef) {
    let e = SignatureHasher::new(property_accessor, Vec::new(), b"", None, None).unwrap_err();
    assert!(e.is_a("Symfony\\Component\\Security\\Core\\Exception\\InvalidArgumentException"));
    assert_eq!("A non-empty secret is required.", e.message);
}

/// `ConcurrentUsageCache`: runs `$concurrentUsage` at the first
/// `getItem()`, then serves the pool.
struct ConcurrentUsageCache {
    pool: ArrayAdapter,
    concurrent_usage: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl CacheItemPoolInterface for ConcurrentUsageCache {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        let concurrent_usage = self.concurrent_usage.lock().unwrap().take();
        if let Some(concurrent_usage) = concurrent_usage {
            concurrent_usage();
        }

        self.pool.get_item(key)
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        self.pool.get_items(keys)
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.pool.has_item(key)
    }

    fn clear(&self) -> bool {
        self.pool.clear()
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.pool.delete_item(key)
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        self.pool.delete_items(keys)
    }

    fn save(&self, item: &CacheItem) -> bool {
        self.pool.save(item)
    }

    fn save_deferred(&self, item: &CacheItem) -> bool {
        self.pool.save_deferred(item)
    }

    fn commit(&self) -> bool {
        self.pool.commit()
    }
}

#[rstest]
fn testVerifySignatureHashRejectsAConcurrentUsageBeyondMaxUses(
    property_accessor: PropertyAccessorRef,
) {
    let user = user("john", Some("pa$$word"), &[]);
    let expires = time() + 500;
    let hasher_cell: Arc<OnceLock<SignatureHasher>> = Arc::new(OnceLock::new());
    let hash_cell: Arc<OnceLock<String>> = Arc::new(OnceLock::new());

    // the same hash is verified a second time while the first verification
    // reads the usage counter
    let concurrent_usage = {
        let (hasher, hash, user) = (
            Arc::clone(&hasher_cell),
            Arc::clone(&hash_cell),
            Arc::clone(&user),
        );
        Box::new(move || {
            hasher
                .get()
                .unwrap()
                .verify_signature_hash(&user, expires, hash.get().unwrap())
                .unwrap();
        })
    };
    let cache = ConcurrentUsageCache {
        pool: ArrayAdapter::new(),
        concurrent_usage: Mutex::new(Some(concurrent_usage)),
    };
    let hasher = SignatureHasher::new(
        property_accessor,
        vec!["password".to_owned()],
        b"s3cret",
        Some(ExpiredSignatureStorage::new(cache, 360)),
        Some(1),
    )
    .unwrap();
    hash_cell
        .set(hasher.compute_signature_hash(&user, expires).unwrap())
        .unwrap();
    hasher_cell.set(hasher).unwrap();

    assert_is_a(
        hasher_cell
            .get()
            .unwrap()
            .verify_signature_hash(&user, expires, hash_cell.get().unwrap()),
        EXPIRED_SIGNATURE,
    );
}

// ExpiredSignatureStorageTest

#[test]
fn testUsage() {
    let cache = ArrayAdapter::new();
    let storage = ExpiredSignatureStorage::new(cache, 600);

    assert_eq!(0, storage.count_usages("hash+more").unwrap());
    storage.increment_usages("hash+more", None).unwrap();
    assert_eq!(1, storage.count_usages("hash+more").unwrap());
}

#[test]
fn testIncrementUsagesReturnsTheResultingCount() {
    let storage = ExpiredSignatureStorage::new(ArrayAdapter::new(), 600);

    assert_eq!(1, storage.increment_usages("hash+more", None).unwrap());
    assert_eq!(2, storage.increment_usages("hash+more", None).unwrap());
    assert_eq!(1, storage.increment_usages("another+hash", None).unwrap());
}

/// `createMock(CacheItemInterface::class)`: a hit holding `stored`,
/// recording its `expiresAfter()` calls.
#[derive(Debug, Clone)]
struct MockItem {
    expires_after: Arc<Mutex<Vec<Option<Ttl>>>>,
    stored: Value,
    value: Value,
}

impl CacheItemInterface for MockItem {
    fn get_key(&self) -> &[u8] {
        b""
    }

    fn get(&self) -> Value {
        self.stored.clone()
    }

    fn is_hit(&self) -> bool {
        true
    }

    fn set(&mut self, value: Value) -> &mut Self {
        self.value = value;
        self
    }

    fn expires_at(
        &mut self,
        _expiration: Option<&php2rs_compatibility_tools::date::DateTimeImmutable>,
    ) -> &mut Self {
        self
    }

    fn expires_after(&mut self, time: Option<Ttl>) -> &mut Self {
        self.expires_after.lock().unwrap().push(time);
        self
    }
}

/// `createMock(CacheItemPoolInterface::class)`: gives the item, records
/// the `getItem()` keys and saved items.
#[derive(Default)]
struct MockPool {
    item: Option<MockItem>,
    get_item: Arc<Mutex<Vec<Vec<u8>>>>,
    saved: Arc<Mutex<Vec<MockItem>>>,
}

impl CacheItemPoolInterface for MockPool {
    type Item = MockItem;

    fn get_item(&self, key: &[u8]) -> Result<MockItem, Throwable> {
        self.get_item.lock().unwrap().push(key.to_vec());
        Ok(self.item.clone().unwrap())
    }

    fn get_items(&self, _keys: &[&[u8]]) -> Result<Vec<MockItem>, Throwable> {
        Ok(Vec::new())
    }

    fn has_item(&self, _key: &[u8]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn clear(&self) -> bool {
        false
    }

    fn delete_item(&self, _key: &[u8]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn delete_items(&self, _keys: &[&[u8]]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn save(&self, item: &MockItem) -> bool {
        self.saved.lock().unwrap().push(item.clone());
        false
    }

    fn save_deferred(&self, _item: &MockItem) -> bool {
        false
    }

    fn commit(&self) -> bool {
        false
    }
}

/// A pool with one item, which holds `stored`.
fn mock_pool(stored: Value) -> (MockItem, MockPool) {
    let item = MockItem {
        expires_after: Arc::default(),
        stored,
        value: Value::Null,
    };
    let pool = MockPool {
        item: Some(item.clone()),
        ..MockPool::default()
    };
    (item, pool)
}

#[rstest]
#[case::testIncrementUsagesKeepsTheCounterForTheGivenLifetime(86400, 86400)]
#[case::testIncrementUsagesKeepsTheCounterForAtLeastTheConfiguredLifetime(60, 600)]
fn increment_usages_lifetime(#[case] lifetime: i64, #[case] expected: i64) {
    let (item, pool) = mock_pool(Value::Null);
    let saved = Arc::clone(&pool.saved);

    let storage = ExpiredSignatureStorage::new(pool, 600);

    let usages = storage.increment_usages("hash+more", Some(lifetime));
    assert_eq!(1, usages.unwrap());
    assert_eq!(
        vec![Some(Ttl::Seconds(expected))],
        *item.expires_after.lock().unwrap()
    );
    assert_eq!(1, saved.lock().unwrap().len());
}

/// The counter is kept during the second the signature expires at, since
/// the signature is still valid then, and at least for the configured
/// lifetime.
#[rstest]
#[case(600, 601)]
#[case(86400, 86401)]
#[case(60, 600)]
fn testVerifySignatureHashCountsUsagesUntilTheSignatureExpires(
    property_accessor: PropertyAccessorRef,
    #[case] validity: i64,
    #[case] counter_lifetime: i64,
) {
    let _clock = php2rs_compatibility_tools::value::clock::mock(1_800_000_000);
    let user = test_signature_user("john", "pa$$word");
    let expires = time() + validity;
    let (item, pool) = mock_pool(Value::Null);
    let saved = Arc::clone(&pool.saved);

    let hasher = SignatureHasher::new(
        property_accessor,
        vec!["password".to_owned()],
        b"s3cret",
        Some(ExpiredSignatureStorage::new(pool, 600)),
        Some(1),
    )
    .unwrap();
    let hash = hasher.compute_signature_hash(&user, expires).unwrap();
    hasher.verify_signature_hash(&user, expires, &hash).unwrap();

    assert_eq!(
        vec![Some(Ttl::Seconds(counter_lifetime))],
        *item.expires_after.lock().unwrap()
    );
    assert_eq!(1, saved.lock().unwrap().len());
}

#[rstest]
#[case::none_for_login_link("", "login_link")]
#[case::login_link_for_none("login_link", "")]
#[case::login_link_for_other("login_link", "other")]
fn testHashOfAnotherPurposeIsRejected(
    property_accessor: PropertyAccessorRef,
    #[case] signing_purpose: &str,
    #[case] verifying_purpose: &str,
) {
    let user = test_signature_user("john", "pa$$word");
    let expires = time() + 500;
    let hash = hasher(Arc::clone(&property_accessor), &["password"])
        .for_purpose(signing_purpose)
        .compute_signature_hash(&user, expires)
        .unwrap();
    let hasher = hasher(property_accessor, &["password"]).for_purpose(verifying_purpose);

    assert_is_a(
        hasher.accept_signature_hash("john", expires, &hash),
        INVALID_SIGNATURE,
    );
    assert_is_a(
        hasher.verify_signature_hash(&user, expires, &hash),
        INVALID_SIGNATURE,
    );
}

/// The hash is also the one PHP makes.
#[rstest]
fn testHashOfTheSamePurposeIsAccepted(property_accessor: PropertyAccessorRef) {
    let user = test_signature_user("john", "pa$$word");
    let expires = time() + 500;
    let hasher = hasher(property_accessor, &["password"]).for_purpose("login_link");
    let hash = hasher.compute_signature_hash(&user, expires).unwrap();

    hasher
        .accept_signature_hash("john", expires, &hash)
        .unwrap();
    hasher.verify_signature_hash(&user, expires, &hash).unwrap();

    assert_eq!(
        "86PX4xITHXrqadvz-E3AabtDc6C68gT-QMMxmhErUMk~OljKnVY-TYJeE-8y-kJ2VUHo-eHDA9brYu3wLykUrsc~",
        hasher.compute_signature_hash(&user, 2_000_000_000).unwrap()
    );
}

/// The counter already exists: an item fetched from the pool does not
/// carry its expiration.
#[test]
fn testIncrementUsagesAlwaysSetsAnExpiry() {
    let (item, pool) = mock_pool(Value::Int(1));
    let (get_item, saved) = (Arc::clone(&pool.get_item), Arc::clone(&pool.saved));

    let storage = ExpiredSignatureStorage::new(pool, 600);

    assert_eq!(2, storage.increment_usages("hash+more", None).unwrap());
    assert_eq!(vec![b"hash%2Bmore".to_vec()], *get_item.lock().unwrap());
    assert_eq!(
        vec![Some(Ttl::Seconds(600))],
        *item.expires_after.lock().unwrap()
    );
    let saved = saved.lock().unwrap();
    assert_eq!(1, saved.len());
    assert!(Arc::ptr_eq(&item.expires_after, &saved[0].expires_after));
}

#[rstest]
fn testHashLongerThanTwoHalvesIsRejected(property_accessor: PropertyAccessorRef) {
    let expires = time() + 500;
    let hasher = hasher_with(&property_accessor, &["s3cret"]);
    let hash = hasher
        .compute_signature_hash(&user("2147483647:john", Some("pa$$word"), &[]), expires)
        .unwrap();

    assert_is_a(
        hasher.accept_signature_hash("john", 2_147_483_647, &format!("{hash}:{expires}")),
        INVALID_SIGNATURE,
    );
}

/// `strtr(base64_encode(hash('sha256', ':'.base64_encode('pa$$word'),
/// true)), '+/=', '-_~')`, which PHP 8.4.27 gives.
const UNKEYED_FIELDS_HASH: &str = "xbiaaOpcbrBNtkIUdNatFyjN9ekXmPc7T9YZRXv4zfc~";

#[rstest]
fn testSecondHalfOfTheHashDependsOnTheSecret(property_accessor: PropertyAccessorRef) {
    let user = user("john", Some("pa$$word"), &[]);
    let expires = time() + 500;
    let hash = hasher_with(&property_accessor, &["s3cret"])
        .compute_signature_hash(&user, expires)
        .unwrap();
    let other_hash = hasher_with(&property_accessor, &["other"])
        .compute_signature_hash(&user, expires)
        .unwrap();

    assert_ne!(hash[44..], other_hash[44..]);
    assert_ne!(UNKEYED_FIELDS_HASH, &hash[44..]);
}

/// The hash is the one of PHP 8.4.27 for `$expires = 2000000000`, with the
/// unkeyed second half of older versions.
#[rstest]
fn testHashWithAnUnkeyedSecondHalfIsAccepted(property_accessor: PropertyAccessorRef) {
    let expires = 2_000_000_000;
    let hash = format!("cfl5AZ1B32Qd-KuU_ftk1fVBXFV5bD8mDK2574VDcqM~{UNKEYED_FIELDS_HASH}");
    let hasher = hasher_with(&property_accessor, &["s3cret"]);

    hasher
        .accept_signature_hash("john", expires, &hash)
        .unwrap();
    hasher
        .verify_signature_hash(&user("john", Some("pa$$word"), &[]), expires, &hash)
        .unwrap();

    assert_is_a(
        hasher.verify_signature_hash(&user("john", Some("other"), &[]), expires, &hash),
        INVALID_SIGNATURE,
    );
}
