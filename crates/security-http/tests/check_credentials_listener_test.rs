//! Port of `Tests/EventListener/CheckCredentialsListenerTest.php`.
//!
//! Upstream: symfony/security-http Tests/EventListener/CheckCredentialsListenerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_security_http::authenticator::passport::Passport;
use php2rs_rustfony_security_http::authenticator::passport::badge::{
    BadgeInterface, PasswordUpgradeBadge, UserBadge, password_upgrade_badge,
};
use php2rs_rustfony_security_http::authenticator::passport::credentials::{
    CustomCredentials, PasswordCredentials,
};
use php2rs_rustfony_security_http::event::CheckPassportEvent;
use php2rs_rustfony_security_http::event_listener::CheckCredentialsListener;
use rstest::{fixture, rstest};
use symfony_password_hasher::hasher::password_hasher_factory_interface::{
    HasherSubject, PasswordHasherFactoryInterface,
};
use symfony_password_hasher::{
    HasherConfig, MessageDigestPasswordHasher, PasswordHasherFactory, PasswordHasherInterface,
};
use symfony_security_core::user::in_memory_user::IN_MEMORY_USER;
use symfony_security_core::user::{InMemoryUser, UserRef};

use crate::common::{RecordingHasher, empty_hasher_factory, plaintext_hasher_factory};
use crate::fixtures::{DummyAuthenticator, SaltedUser};

#[fixture]
fn user() -> UserRef {
    Arc::new(InMemoryUser::new(Some("wouter"), Some("password-hash"), Vec::new(), true).unwrap())
}

/// `$this->createMock(PasswordHasherInterface::class)`: `verify()` answers
/// `valid` and records its arguments.
struct MockHasher {
    valid: bool,
    verify_calls: Mutex<Vec<(String, String)>>,
}

impl MockHasher {
    fn returning(valid: bool) -> Arc<Self> {
        Arc::new(Self {
            valid,
            verify_calls: Mutex::default(),
        })
    }
}

impl PasswordHasherInterface for MockHasher {
    fn hash(
        &self,
        _plain_password: &str,
        _salt: Option<&str>,
    ) -> Result<String, symfony_password_hasher::Error> {
        Ok(String::new())
    }

    fn verify(
        &self,
        hashed_password: &str,
        plain_password: &str,
        _salt: Option<&str>,
    ) -> Result<bool, symfony_password_hasher::Error> {
        self.verify_calls
            .lock()
            .unwrap()
            .push((hashed_password.to_owned(), plain_password.to_owned()));
        Ok(self.valid)
    }

    fn needs_rehash(&self, _hashed_password: &str) -> bool {
        false
    }

    fn class_name(&self) -> &'static str {
        "MockObject_PasswordHasherInterface"
    }
}

/// `new PasswordHasherFactory([InMemoryUser::class => $hasher])`.
fn factory(hasher: &Arc<MockHasher>) -> Arc<dyn PasswordHasherFactoryInterface> {
    let hasher: Arc<dyn PasswordHasherInterface> = hasher.clone();
    Arc::new(PasswordHasherFactory::new([(
        IN_MEMORY_USER,
        HasherConfig::Hasher(hasher),
    )]))
}

/// `$this->createMock(PasswordHasherFactory::class)` whose
/// `getPasswordHasher()` must never be called.
#[derive(Default)]
struct NeverCalledFactory {
    calls: AtomicUsize,
}

impl PasswordHasherFactoryInterface for NeverCalledFactory {
    fn get_password_hasher(
        &self,
        _user: HasherSubject<'_>,
    ) -> Result<Arc<dyn PasswordHasherInterface>, symfony_password_hasher::Error> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Err(symfony_password_hasher::Error::runtime(
            "getPasswordHasher() is never called",
        ))
    }
}

fn user_badge(user: &UserRef) -> UserBadge {
    let user = user.clone();
    UserBadge::with_loader("wouter", move |_, _| Ok(Some(user.clone()))).unwrap()
}

/// `createEvent($passport)`.
fn create_event(passport: Passport) -> CheckPassportEvent {
    CheckPassportEvent::new(DummyAuthenticator::shared(), passport)
}

#[rstest]
#[case::valid("ThePa$$word", true, true)]
#[case::invalid("Invalid", false, false)]
fn testPasswordAuthenticated(
    user: UserRef,
    #[case] password: &str,
    #[case] password_valid: bool,
    #[case] result: bool,
) {
    let hasher = MockHasher::returning(password_valid);
    let hasher_factory = factory(&hasher);

    let credentials = Arc::new(PasswordCredentials::new(password));
    let mut passport = Passport::self_validating(user_badge(&user), Vec::new());
    passport.add_badge(credentials.clone(), None);
    let outcome =
        CheckCredentialsListener::new(hasher_factory).check_passport(&mut create_event(passport));

    assert_eq!(
        vec![("password-hash".to_owned(), password.to_owned())],
        *hasher.verify_calls.lock().unwrap()
    );
    if result {
        outcome.unwrap();
        assert!(credentials.is_resolved());
    } else {
        let e = outcome.unwrap_err();
        assert!(e.is_a("BadCredentialsException"));
        assert_eq!("The presented password is invalid.", e.message);
    }
}

#[rstest]
fn testEmptyPassword(user: UserRef) {
    let hasher_factory = Arc::new(NeverCalledFactory::default());

    let mut event = create_event(Passport::new(
        user_badge(&user),
        PasswordCredentials::new(""),
        Vec::new(),
    ));

    let e = CheckCredentialsListener::new(hasher_factory.clone())
        .check_passport(&mut event)
        .unwrap_err();
    assert!(e.is_a("BadCredentialsException"));
    assert_eq!("The presented password cannot be empty.", e.message);
    assert_eq!(0, hasher_factory.calls.load(Ordering::SeqCst));
}

#[rstest]
#[case::checked(true)]
#[case::failed(false)]
fn testCustomAuthenticated(user: UserRef, #[case] result: bool) {
    let hasher_factory = Arc::new(NeverCalledFactory::default());

    let mut password = PhpArray::new();
    password.insert("password", Value::from("foo"));
    let credentials = Arc::new(CustomCredentials::new(
        move |_, _| Ok(Value::Bool(result)),
        Value::Array(password),
    ));
    let mut passport = Passport::self_validating(user_badge(&user), Vec::new());
    passport.add_badge(credentials.clone(), None);
    let outcome = CheckCredentialsListener::new(hasher_factory.clone())
        .check_passport(&mut create_event(passport));

    if result {
        outcome.unwrap();
        assert!(credentials.is_resolved());
    } else {
        assert!(outcome.unwrap_err().is_a("BadCredentialsException"));
    }
    assert_eq!(0, hasher_factory.calls.load(Ordering::SeqCst));
}

#[rstest]
fn testNoCredentialsBadgeProvided(user: UserRef) {
    let hasher_factory = Arc::new(NeverCalledFactory::default());

    let mut event = create_event(Passport::self_validating(user_badge(&user), Vec::new()));
    CheckCredentialsListener::new(hasher_factory.clone())
        .check_passport(&mut event)
        .unwrap();
    assert_eq!(0, hasher_factory.calls.load(Ordering::SeqCst));
}

#[rstest]
fn testAddsPasswordUpgradeBadge(user: UserRef) {
    let hasher = MockHasher::returning(true);
    let hasher_factory = factory(&hasher);

    let passport = Passport::new(
        user_badge(&user),
        PasswordCredentials::new("ThePa$$word"),
        Vec::new(),
    );
    let mut event = create_event(passport);
    CheckCredentialsListener::new(hasher_factory)
        .check_passport(&mut event)
        .unwrap();
    let passport = event.into_passport();

    assert_eq!(1, hasher.verify_calls.lock().unwrap().len());
    assert!(passport.has_badge(password_upgrade_badge::CLASS));
    let badge = passport
        .badge::<PasswordUpgradeBadge>(password_upgrade_badge::CLASS)
        .unwrap();
    assert_eq!(
        "ThePa$$word",
        badge.get_and_erase_plaintext_password().unwrap()
    );
}

/// `getMockBuilder(Passport::class)->onlyMethods(['addBadge'])` with the
/// user badge, the credentials and a `PasswordUpgradeBadge`: the mocked
/// `addBadge()` keeps none of them, so the passport has no badge, and the
/// listener adds none.
fn passport_with_mocked_add_badge() -> Passport {
    Passport::default()
}

#[rstest]
fn testAddsNoPasswordUpgradeBadgeIfItAlreadyExists() {
    let hasher = MockHasher::returning(true);
    let hasher_factory = factory(&hasher);

    let mut event = create_event(passport_with_mocked_add_badge());
    CheckCredentialsListener::new(hasher_factory)
        .check_passport(&mut event)
        .unwrap();

    assert!(hasher.verify_calls.lock().unwrap().is_empty());
    assert!(
        !event
            .into_passport()
            .has_badge(password_upgrade_badge::CLASS)
    );
}

#[rstest]
fn testAddsNoPasswordUpgradeBadgeIfPasswordIsInvalid() {
    let hasher = MockHasher::returning(true);
    let hasher_factory = factory(&hasher);

    let mut event = create_event(passport_with_mocked_add_badge());
    CheckCredentialsListener::new(hasher_factory)
        .check_passport(&mut event)
        .unwrap();

    assert!(hasher.verify_calls.lock().unwrap().is_empty());
    assert!(
        !event
            .into_passport()
            .has_badge(password_upgrade_badge::CLASS)
    );
}

/// The salt of a `LegacyPasswordAuthenticatedUserInterface` goes to the
/// hasher.
#[rstest]
#[case::salt_of_the_hash("salt", true)]
#[case::other_salt("other", false)]
fn password_of_a_user_with_a_salt(#[case] salt: &'static str, #[case] valid: bool) {
    let hasher: Arc<dyn PasswordHasherInterface> =
        Arc::new(MessageDigestPasswordHasher::new("sha512", true, 2));
    let password = hasher.hash("ThePa$$word", Some("salt")).unwrap();
    let user: UserRef = Arc::new(SaltedUser { password, salt });
    let factory = PasswordHasherFactory::new([("SaltedUser", HasherConfig::Hasher(hasher))]);
    let mut passport = Passport::self_validating(user_badge(&user), Vec::new());
    passport.add_badge(Arc::new(PasswordCredentials::new("ThePa$$word")), None);

    let outcome = CheckCredentialsListener::new(Arc::new(factory))
        .check_passport(&mut create_event(passport));
    assert_eq!(valid, outcome.is_ok());
}

/// `checkPassport()` for `new InMemoryUser('wouter', null)`.
fn check_user_without_password(
    hasher_factory: Arc<dyn PasswordHasherFactoryInterface>,
    password: &str,
) {
    let user: UserRef =
        Arc::new(InMemoryUser::new(Some("wouter"), None, Vec::new(), true).unwrap());
    let mut event = create_event(Passport::new(
        user_badge(&user),
        PasswordCredentials::new(password),
        Vec::new(),
    ));

    let e = CheckCredentialsListener::new(hasher_factory)
        .check_passport(&mut event)
        .unwrap_err();
    assert!(e.is_a("BadCredentialsException"));
    assert_eq!("The presented password is invalid.", e.message);
}

#[test]
fn testUserWithoutPasswordHashesThePresentedPassword() {
    let hasher = Arc::new(RecordingHasher::default());

    check_user_without_password(hasher.factory(), "ThePa$$word");

    assert_eq!(["ThePa$$word"], *hasher.hashed());
    assert_eq!(0, hasher.verified().len());
}

#[rstest]
#[case::no_hasher(empty_hasher_factory(), "ThePa$$word")]
#[case::too_long(plaintext_hasher_factory(), &"a".repeat(4097))]
fn testUserWithoutPasswordAndUnhashablePassword(
    #[case] hashers: Arc<dyn PasswordHasherFactoryInterface>,
    #[case] password: &str,
) {
    check_user_without_password(hashers, password);
}
