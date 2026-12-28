//! Port of `Tests/Validator/Constraints/UserPasswordValidatorTestCase.php`
//! (an abstract test case upstream). The token storage holds a token of
//! an `InMemoryUser` with the password `s3Cr3t`; the hasher factory gives
//! a hasher that records its `verify()` calls and answers as the test
//! says. The upstream cases with an options array (`Doctrine style`) and
//! the salt of a `UserInterface` mock do not apply to Symfony 8: the
//! constraint takes no options array, and only a
//! `LegacyPasswordAuthenticatedUserInterface` gives a salt.
//!
//! Upstream: symfony/security-core Tests/Validator/Constraints/UserPasswordValidatorTestCase.php

use std::cell::RefCell;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_security_core::authentication::token::UsernamePasswordToken;
use php2rs_rustfony_security_core::authentication::token::storage::{
    TokenStorage, TokenStorageInterface,
};
use php2rs_rustfony_security_core::user::{InMemoryUser, OAuth2User, UserRef};
use php2rs_rustfony_security_core::validator::constraints::{UserPassword, UserPasswordValidator};
use rstest::rstest;
use symfony_password_hasher::hasher::password_hasher_factory_interface::HasherSubject;
use symfony_password_hasher::{
    Error as HasherError, PasswordHasherFactoryInterface, PasswordHasherInterface,
};
use symfony_validator::constraint_validator_factory::ConstraintValidatorRef;
use symfony_validator::constraints::Common;
use symfony_validator::exception::Class;
use symfony_validator::test::ConstraintValidatorTestCase;

const PASSWORD: &str = "s3Cr3t";

/// The `verify()` calls of a [`MockHasher`].
type Calls = Arc<Mutex<Vec<(String, String, Option<String>)>>>;

/// A hasher whose `verify()` gives `valid` and records its arguments.
struct MockHasher {
    valid: bool,
    calls: Calls,
}

impl PasswordHasherInterface for MockHasher {
    fn hash(&self, plain_password: &str, _salt: Option<&str>) -> Result<String, HasherError> {
        Ok(plain_password.to_owned())
    }

    fn verify(&self, hashed: &str, plain: &str, salt: Option<&str>) -> Result<bool, HasherError> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((hashed.to_owned(), plain.to_owned(), salt.map(str::to_owned)));
        Ok(self.valid)
    }

    fn needs_rehash(&self, _hashed_password: &str) -> bool {
        false
    }

    fn class_name(&self) -> &'static str {
        "MockPasswordHasher"
    }
}

/// `createHasherFactory($hasher)`: every user gets the hasher.
struct MockFactory(Arc<MockHasher>);

impl PasswordHasherFactoryInterface for MockFactory {
    fn get_password_hasher(
        &self,
        _user: HasherSubject<'_>,
    ) -> Result<Arc<dyn PasswordHasherInterface>, HasherError> {
        Ok(Arc::clone(&self.0) as Arc<dyn PasswordHasherInterface>)
    }
}

/// What `createValidator()` builds the validator from (it is a plain
/// `fn`, so the test sets these first).
struct Setup {
    user: Option<UserRef>,
    valid: bool,
    calls: Calls,
}

thread_local! {
    static SETUP: RefCell<Option<Setup>> = const { RefCell::new(None) };
}

fn create_validator() -> ConstraintValidatorRef {
    SETUP.with_borrow(|setup| {
        let setup = setup.as_ref().unwrap();
        let storage = TokenStorage::new();
        if let Some(user) = &setup.user {
            let token = UsernamePasswordToken::new(Arc::clone(user), "main", Vec::new()).unwrap();
            storage.set_token(Some(Arc::new(token))).unwrap();
        }
        let hasher = Arc::new(MockHasher {
            valid: setup.valid,
            calls: Arc::clone(&setup.calls),
        });
        Arc::new(UserPasswordValidator::new(
            Arc::new(storage),
            Arc::new(MockFactory(hasher)),
        ))
    })
}

/// `createUser()`: a user with the password `s3Cr3t`.
fn password_user() -> UserRef {
    Arc::new(InMemoryUser::new(Some("john"), Some(PASSWORD), Vec::new(), true).unwrap())
}

/// The test case, over `user`, with `verify()` giving `valid`.
fn test_case(user: Option<UserRef>, valid: bool) -> (ConstraintValidatorTestCase, Calls) {
    let calls = Calls::default();
    SETUP.set(Some(Setup {
        user,
        valid,
        calls: Arc::clone(&calls),
    }));
    (ConstraintValidatorTestCase::new(create_validator), calls)
}

fn constraint() -> UserPassword {
    UserPassword::new(Some("myMessage"), None, Common::default())
}

fn recorded(calls: &Calls) -> Vec<(String, String, Option<String>)> {
    calls.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

#[rstest]
fn testPasswordIsValid() {
    let (mut test, calls) = test_case(Some(password_user()), true);

    test.validate_with("secret", &constraint()).unwrap();

    test.assert_no_violation();
    assert_eq!(
        vec![(PASSWORD.to_owned(), "secret".to_owned(), None)],
        recorded(&calls)
    );
}

#[rstest]
fn testPasswordIsNotValid() {
    let (mut test, calls) = test_case(Some(password_user()), false);

    test.validate_with("secret", &constraint()).unwrap();

    test.build_violation("myMessage")
        .set_code(UserPassword::INVALID_PASSWORD_ERROR)
        .assert_raised();
    assert_eq!(1, recorded(&calls).len());
}

#[rstest]
#[case::null(Value::Null)]
#[case::empty(Value::from(""))]
fn testEmptyPasswordsAreNotValid(#[case] password: Value) {
    let (mut test, calls) = test_case(Some(password_user()), true);

    test.validate(&password, &constraint()).unwrap();

    test.build_violation("myMessage")
        .set_code(UserPassword::INVALID_PASSWORD_ERROR)
        .assert_raised();
    assert_eq!(0, recorded(&calls).len());
}

/// A user that is not a `PasswordAuthenticatedUserInterface` (upstream: a
/// `stdClass`, which a token here cannot hold).
#[rstest]
fn testUserIsNotValid() {
    let mut claims = PhpArray::new();
    claims.insert("sub", Value::from("john"));
    let user: UserRef = Arc::new(OAuth2User::new(&claims).unwrap());
    let (mut test, _) = test_case(Some(user), true);

    let error = test
        .validate_with("secret", &UserPassword::new(None, None, Common::default()))
        .unwrap_err();

    assert_eq!(
        (
            Class::ConstraintDefinition,
            "The \"Symfony\\Component\\Security\\Core\\User\\OAuth2User\" class must implement the \"Symfony\\Component\\Security\\Core\\User\\PasswordAuthenticatedUserInterface\" interface.".to_owned(),
        ),
        (error.class, error.message)
    );
}

/// A password that is not a string: `UnexpectedTypeException`.
#[rstest]
fn testPasswordMustBeAString() {
    let (mut test, _) = test_case(Some(password_user()), true);

    let error = test.validate(&Value::Int(42), &constraint()).unwrap_err();

    assert_eq!(
        (
            Class::UnexpectedType,
            "Expected argument of type \"string\", \"int\" given".to_owned()
        ),
        (error.class, error.message)
    );
}

/// A user without a password is never valid; the hasher is not asked.
#[rstest]
fn testUserWithoutPasswordIsNotValid() {
    let user: UserRef = Arc::new(InMemoryUser::new(Some("john"), None, Vec::new(), true).unwrap());
    let (mut test, calls) = test_case(Some(user), true);

    test.validate_with("secret", &constraint()).unwrap();

    test.build_violation("myMessage")
        .set_code(UserPassword::INVALID_PASSWORD_ERROR)
        .assert_raised();
    assert_eq!(0, recorded(&calls).len());
}
