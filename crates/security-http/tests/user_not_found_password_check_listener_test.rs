//! Port of `Tests/EventListener/UserNotFoundPasswordCheckListenerTest.php`.
//!
//! `assertSame()` of an exception compares its class and message.
//!
//! Upstream: symfony/security-http Tests/EventListener/UserNotFoundPasswordCheckListenerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_security_http::authenticator::passport::Passport;
use php2rs_rustfony_security_http::authenticator::passport::badge::UserBadge;
use php2rs_rustfony_security_http::authenticator::passport::credentials::PasswordCredentials;
use php2rs_rustfony_security_http::event::CheckPassportEvent;
use php2rs_rustfony_security_http::event_listener::{
    UserCheckerListener, UserNotFoundPasswordCheckListener,
};
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface as _, EventDispatcher, EventDispatcherInterface,
};
use symfony_password_hasher::hasher::password_hasher_factory_interface::HasherSubject;
use symfony_password_hasher::{
    HasherConfig, NativePasswordHasher, PasswordHasherFactory, PasswordHasherFactoryInterface,
    PasswordHasherInterface,
};
use symfony_security_core::Error;
use symfony_security_core::exception::Class;
use symfony_security_core::user::in_memory_user::IN_MEMORY_USER;
use symfony_security_core::user::in_memory_user_checker::InMemoryUserChecker;
use symfony_security_core::user::{InMemoryUser, UserRef};

use crate::common::{LDAP_BADGE, RecordingHasher, StubBadge};
use crate::fixtures::DummyAuthenticator;

/// `$this->createMock(PasswordHasherFactoryInterface::class)`: records the
/// calls and has no hasher.
#[derive(Default)]
struct MockHasherFactory {
    calls: Mutex<Vec<String>>,
}

impl PasswordHasherFactoryInterface for MockHasherFactory {
    fn get_password_hasher(
        &self,
        user: HasherSubject<'_>,
    ) -> Result<Arc<dyn PasswordHasherInterface>, symfony_password_hasher::Error> {
        let class = match user {
            HasherSubject::Class(class) => class.name.to_owned(),
            HasherSubject::Object(_) => "an object".to_owned(),
        };
        self.calls.lock().unwrap().push(class);
        Err(symfony_password_hasher::Error::runtime(
            "No password hasher has been configured.",
        ))
    }
}

/// `new UserBadge('unknown', static fn () => null)`.
fn unknown_user_badge() -> UserBadge {
    UserBadge::with_loader("unknown", |_, _| Ok(None)).unwrap()
}

/// `new Passport(new UserBadge('unknown', static fn () => null), new
/// PasswordCredentials($password))`.
fn unknown_user_passport(password: &str) -> Passport {
    Passport::new(
        unknown_user_badge(),
        PasswordCredentials::new(password),
        Vec::new(),
    )
}

fn create_event(passport: Passport) -> CheckPassportEvent {
    CheckPassportEvent::new(DummyAuthenticator::shared(), passport)
}

/// The listener of an `InMemoryUser` provider.
fn listener(
    hasher_factory: Arc<dyn PasswordHasherFactoryInterface>,
) -> UserNotFoundPasswordCheckListener {
    UserNotFoundPasswordCheckListener::new(hasher_factory, IN_MEMORY_USER, false)
}

fn check_passport(
    listener: &UserNotFoundPasswordCheckListener,
    passport: Passport,
) -> Result<(), Error> {
    listener.check_passport(&mut create_event(passport))
}

/// `checkPassport()` throws a `UserNotFoundException`.
fn assert_user_not_found(listener: &UserNotFoundPasswordCheckListener, passport: Passport) {
    let e = check_passport(listener, passport).unwrap_err();
    assert!(e.is_a("UserNotFoundException"), "{e:?}");
}

/// `checkPassport()` passes and asks for no hasher.
fn assert_does_nothing(passport: Passport) {
    let hasher_factory = Arc::new(MockHasherFactory::default());

    check_passport(&listener(hasher_factory.clone()), passport).unwrap();

    assert_eq!(0, hasher_factory.calls.lock().unwrap().len());
}

#[test]
fn testHashesThePresentedPasswordWhenTheUserIsNotFound() {
    let hasher = Arc::new(RecordingHasher::default());
    let listener = listener(hasher.factory());

    let badge = UserBadge::with_loader("unknown", |_, _| {
        Err(Error::new(Class::UserNotFound(None), "not in this house"))
    })
    .unwrap();
    let e = check_passport(
        &listener,
        Passport::new(badge, PasswordCredentials::new("ThePa$$word"), Vec::new()),
    )
    .unwrap_err();

    assert!(e.is_a("UserNotFoundException"));
    assert_eq!("not in this house", e.message);
    assert_eq!(["ThePa$$word"], *hasher.hashed());
    assert_eq!(0, hasher.verified().len());
}

#[test]
fn testHashesThePasswordOfEachLogin() {
    let hasher = Arc::new(RecordingHasher::default());
    let listener = listener(hasher.factory());

    for _ in 0..2 {
        assert_user_not_found(&listener, unknown_user_passport("ThePa$$word"));
    }

    assert_eq!(2, hasher.hashed().len());
    assert_eq!(0, hasher.verified().len());
}

#[test]
fn testHashesOnlyWithTheBestHasherOfAMigratingHasher() {
    let best_hasher = Arc::new(RecordingHasher::default());
    let legacy_hasher = Arc::new(RecordingHasher::default());

    let hasher_factory = PasswordHasherFactory::new([
        (
            IN_MEMORY_USER,
            HasherConfig::instance(
                best_hasher.clone(),
                php_array!["migrate_from" => php_array!["legacy"]],
            ),
        ),
        ("legacy", HasherConfig::Hasher(legacy_hasher.clone())),
    ]);

    assert_user_not_found(
        &listener(Arc::new(hasher_factory)),
        unknown_user_passport("ThePa$$word"),
    );

    assert_eq!(1, best_hasher.hashed().len());
    assert_eq!(0, best_hasher.verified().len());
    assert_eq!(0, legacy_hasher.hashed().len());
    assert_eq!(0, legacy_hasher.verified().len());
}

#[test]
fn testIgnoresPasswordsTooLongToBeHashed() {
    let hasher = NativePasswordHasher::new(None, None, Some(4), None).unwrap();
    let hasher_factory =
        PasswordHasherFactory::new([(IN_MEMORY_USER, HasherConfig::Hasher(Arc::new(hasher)))]);

    assert_user_not_found(
        &listener(Arc::new(hasher_factory)),
        unknown_user_passport(&"a".repeat(4097)),
    );
}

#[test]
fn testRunsBeforeTheUserChecker() {
    let hasher = Arc::new(RecordingHasher::default());

    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_subscriber(Arc::new(UserCheckerListener::new(
            Arc::new(InMemoryUserChecker),
            None,
            false,
        )))
        .unwrap();
    dispatcher
        .add_subscriber(Arc::new(listener(hasher.factory())))
        .unwrap();

    let e = dispatcher
        .dispatch(
            &mut create_event(unknown_user_passport("ThePa$$word")),
            None,
        )
        .unwrap_err();

    assert!(
        e.downcast_ref::<Error>()
            .unwrap()
            .is_a("UserNotFoundException")
    );
    assert_eq!(1, hasher.hashed().len());
}

#[test]
fn testDoesNothingWhenTheUserIsFound() {
    let hasher_factory = Arc::new(MockHasherFactory::default());

    let user: UserRef = Arc::new(
        InMemoryUser::new(Some("wouter"), Some("password-hash"), Vec::new(), true).unwrap(),
    );
    let loaded = user.clone();
    let badge = UserBadge::with_loader("wouter", move |_, _| Ok(Some(loaded.clone()))).unwrap();
    let mut event = create_event(Passport::new(
        badge,
        PasswordCredentials::new("ThePa$$word"),
        Vec::new(),
    ));

    listener(hasher_factory.clone())
        .check_passport(&mut event)
        .unwrap();

    assert!(Arc::ptr_eq(
        &user,
        &event.into_passport().get_user().unwrap()
    ));
    assert_eq!(0, hasher_factory.calls.lock().unwrap().len());
}

#[test]
fn testDoesNothingWhenNoHasherIsConfigured() {
    let hasher_factory = Arc::new(MockHasherFactory::default());
    let listener = listener(hasher_factory.clone());

    for _ in 0..2 {
        assert_user_not_found(&listener, unknown_user_passport("ThePa$$word"));
    }

    assert_eq!([IN_MEMORY_USER], **hasher_factory.calls.lock().unwrap());
}

#[test]
fn testLetsOtherExceptionsPropagate() {
    let hasher_factory = Arc::new(MockHasherFactory::default());

    let badge = UserBadge::with_loader("wouter", |_, _| {
        Err(Error::new(Class::AuthenticationService, "out of service"))
    })
    .unwrap();
    let e = check_passport(
        &listener(hasher_factory.clone()),
        Passport::new(badge, PasswordCredentials::new("ThePa$$word"), Vec::new()),
    )
    .unwrap_err();

    assert!(e.is_a("AuthenticationServiceException"));
    assert_eq!("out of service", e.message);
    assert_eq!(0, hasher_factory.calls.lock().unwrap().len());
}

#[test]
fn testDoesNothingWithoutPasswordCredentials() {
    assert_does_nothing(Passport::self_validating(unknown_user_badge(), Vec::new()));
}

#[test]
fn testDoesNothingWithResolvedPasswordCredentials() {
    let credentials = PasswordCredentials::new("ThePa$$word");
    credentials.mark_resolved();

    assert_does_nothing(Passport::new(unknown_user_badge(), credentials, Vec::new()));
}

#[test]
fn testDoesNothingWithAnEmptyPassword() {
    assert_does_nothing(unknown_user_passport(""));
}

/// A passport with a password and an LDAP badge.
fn ldap_passport() -> Passport {
    let mut passport = unknown_user_passport("ThePa$$word");
    // the badge is registered under the name of the LDAP badge so that the test doesn't need symfony/ldap
    passport.add_badge(Arc::new(StubBadge), Some(LDAP_BADGE));
    passport
}

#[test]
fn testDoesNothingWithAnLdapBadge() {
    assert_does_nothing(ldap_passport());
}

#[test]
fn testHashesThePasswordOfAnLdapLoginWhenAskedTo() {
    let hasher = Arc::new(RecordingHasher::default());
    let listener = UserNotFoundPasswordCheckListener::new(hasher.factory(), IN_MEMORY_USER, true);

    assert_user_not_found(&listener, ldap_passport());

    assert_eq!(["ThePa$$word"], *hasher.hashed());
}
