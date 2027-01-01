//! The user password hasher, the factory and a hasher called with PHP
//! values, checked against `tests/data/objects_by_name.json`, recorded by
//! `oracle/recorders/objects_by_name.php` (`scripts/record.sh
//! objects-by-name`). Each case here makes the same calls as the recorder's
//! case of the same name.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_password_hasher::objects::{
    get_password_hasher, hash_password, is_password_valid, needs_rehash,
};
use php2rs_rustfony_password_hasher::{HasherConfig, PasswordHasherFactory, UserPasswordHasher};
use rstest::{fixture, rstest};

const USER: &str = "Symfony\\Component\\Security\\Core\\User\\PasswordAuthenticatedUserInterface";
const SALTED_USER: &str =
    "Symfony\\Component\\Security\\Core\\User\\LegacyPasswordAuthenticatedUserInterface";
const USER_WITH_HASHER: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\PasswordHasherAwareInterface";

fn recorded(name: &str) -> Outcome {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("data/objects_by_name.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    outcome(&case["outcome"]).unwrap()
}

/// The result of a call, as the recorder writes it.
fn told(result: Result<Value, Thrown>) -> Outcome {
    match result {
        Ok(value) => Outcome::Value(value),
        Err(thrown) => Outcome::Throws {
            class: thrown.class,
            message: thrown.message.to_string(),
        },
    }
}

/// `Customer`, `SaltedCustomer` and `CustomerWithHasher` of the recorder:
/// each has its own interface besides that of `Customer`.
#[derive(Debug)]
struct Customer {
    interface: &'static str,
    password: Value,
}

impl PhpObject for Customer {
    fn class(&self) -> &'static str {
        "Customer"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        ["Customer", "Buyer", USER, self.interface].contains(&class)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name {
            "getPassword" => self.password.clone(),
            "getSalt" if self.interface == SALTED_USER => "salt".into(),
            "getPasswordHasherName" if self.interface == USER_WITH_HASHER => "old".into(),
            _ => return None,
        }))
    }
}

fn user(interface: &'static str, password: impl Into<Value>) -> Value {
    let password = password.into();
    Value::new_object(Customer {
        interface,
        password,
    })
}

#[fixture]
fn factory() -> PasswordHasherFactory {
    let hasher = |algorithm: &str, as_base64: bool, iterations: i64| {
        HasherConfig::options(php_array![
            "algorithm" => algorithm,
            "encode_as_base64" => as_base64,
            "iterations" => iterations,
        ])
    };
    PasswordHasherFactory::new([
        ("old", hasher("md5", false, 1)),
        ("Customer", hasher("sha256", true, 3)),
    ])
}

/// `$hasher->hashPassword($user, $plain)`.
fn hash(factory: PasswordHasherFactory, user: Value, plain: &str) -> Result<Value, Thrown> {
    let hasher = UserPasswordHasher::new(Arc::new(factory));
    hash_password(&hasher, &[user, plain.into()])
}

#[rstest]
#[case::hash("hash", USER, "secret")]
#[case::with_the_salt_of_the_user("hash_with_the_salt_of_the_user", SALTED_USER, "secret")]
#[case::with_the_hasher_that_the_user_names(
    "hash_with_the_hasher_that_the_user_names",
    USER_WITH_HASHER,
    "secret"
)]
#[case::too_long("hash_a_password_that_is_too_long", USER, &"a".repeat(4097))]
fn a_password_is_hashed_as_in_php(
    factory: PasswordHasherFactory,
    #[case] name: &str,
    #[case] interface: &'static str,
    #[case] plain: &str,
) {
    let hashed = hash(factory, user(interface, Value::Null), plain);

    assert_eq!(told(hashed), recorded(name));
}

#[rstest]
#[case::valid("a_valid_password", USER, "secret")]
#[case::valid_with_salt("a_valid_password_with_salt", SALTED_USER, "secret")]
#[case::wrong("a_wrong_password", USER, "Secret")]
fn a_password_is_checked_as_in_php(
    factory: PasswordHasherFactory,
    #[case] name: &str,
    #[case] interface: &'static str,
    #[case] plain: &str,
) {
    let hasher = UserPasswordHasher::new(Arc::new(factory));
    let hashed = hash_password(&hasher, &[user(interface, Value::Null), "secret".into()]);
    let user = user(interface, hashed.unwrap());

    let is_valid = is_password_valid(&hasher, &[user, plain.into()]);

    assert_eq!(told(is_valid), recorded(name));
}

#[rstest]
fn a_user_without_a_password_is_refused(factory: PasswordHasherFactory) {
    let hasher = UserPasswordHasher::new(Arc::new(factory));
    let user = user(USER, Value::Null);

    let is_valid = is_password_valid(&hasher, &[user, "secret".into()]);

    assert_eq!(told(is_valid), recorded("a_user_without_a_password"));
}

#[rstest]
fn a_hash_needs_no_rehash(factory: PasswordHasherFactory) {
    let hasher = UserPasswordHasher::new(Arc::new(factory));

    let needed = needs_rehash(&hasher, &[user(USER, "hash")]);

    assert_eq!(told(needed), recorded("needs_rehash"));
}

#[rstest]
#[case::of_a_user("hasher_of_a_user", user(USER, Value::Null), "hash", vec!["secret".into()])]
#[case::of_a_name("hasher_of_a_name", "old".into(), "hash", vec!["secret".into(), "salt".into()])]
#[case::verifies(
    "hasher_verifies",
    "old".into(),
    "verify",
    vec!["5ebe2294ecd0e0f08eab7690d2a6ee69".into(), "secret".into()]
)]
fn the_factory_gives_a_hasher(
    factory: PasswordHasherFactory,
    #[case] name: &str,
    #[case] subject: Value,
    #[case] method: &str,
    #[case] arguments: Vec<Value>,
) {
    let hasher = get_password_hasher(&factory, &[subject]).unwrap();

    let answer = hasher.as_object().unwrap().call_method(method, &arguments);

    assert_eq!(told(answer.unwrap()), recorded(name));
}

/// The class information of an entity does not name its interfaces.
#[rstest]
fn a_hasher_is_configured_for_an_interface() {
    let options = php_array!["algorithm" => "md5", "encode_as_base64" => false, "iterations" => 1];
    let factory = PasswordHasherFactory::new([("Buyer", HasherConfig::options(options))]);

    let hashed = hash(factory, user(USER, Value::Null), "secret");

    assert_eq!(told(hashed), recorded("hash_for_an_interface"));
}

#[rstest]
fn a_hasher_has_its_class(factory: PasswordHasherFactory) {
    let hasher = get_password_hasher(&factory, &["old".into()]).unwrap();

    let class = Value::from(hasher.as_object().unwrap().class());

    assert_eq!(told(Ok(class)), recorded("hasher_class"));
}

#[rstest]
fn an_unknown_name_has_no_hasher(factory: PasswordHasherFactory) {
    let hasher = get_password_hasher(&factory, &["unknown".into()]);

    assert_eq!(told(hasher), recorded("hasher_of_an_unknown_name"));
}
