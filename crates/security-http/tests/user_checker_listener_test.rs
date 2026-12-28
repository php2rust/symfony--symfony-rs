//! Port of `Tests/EventListener/UserCheckerListenerTest.php`.
//!
//! Upstream: symfony/security-http Tests/EventListener/UserCheckerListenerTest.php

use std::sync::{Arc, Mutex};

use php2rs_rustfony_security_http::authenticator::passport::Passport;
use php2rs_rustfony_security_http::authenticator::passport::badge::{
    BadgeRef, PreAuthenticatedUserBadge, UserBadge,
};
use php2rs_rustfony_security_http::authenticator::passport::credentials::PasswordCredentials;
use php2rs_rustfony_security_http::authenticator::token::PostAuthenticationToken;
use php2rs_rustfony_security_http::event::CheckPassportEvent;
use php2rs_rustfony_security_http::event_listener::UserCheckerListener;
use rstest::{fixture, rstest};
use symfony_password_hasher::PasswordHasherFactoryInterface;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::event::AuthenticationSuccessEvent;
use symfony_security_core::exception::Class;
use symfony_security_core::user::user_checker_interface::UserCheckerInterface;
use symfony_security_core::user::{InMemoryUser, UserRef};

use crate::common::{
    LDAP_BADGE, RecordingHasher, StubBadge, empty_hasher_factory, plaintext_hasher_factory,
};
use crate::fixtures::DummyAuthenticator;

/// `$this->createMock(UserCheckerInterface::class)`, recording the calls.
#[derive(Default)]
struct MockUserChecker {
    /// What `checkPreAuth()` throws.
    pre_auth_exception: Option<Error>,
    pre_auth: Mutex<Vec<UserRef>>,
    post_auth: Mutex<Vec<(UserRef, Option<TokenRef>)>>,
}

impl UserCheckerInterface for MockUserChecker {
    fn check_pre_auth(&self, user: &UserRef) -> Result<(), Error> {
        self.pre_auth.lock().unwrap().push(user.clone());
        self.pre_auth_exception.clone().map_or(Ok(()), Err)
    }

    fn check_post_auth(&self, user: &UserRef, token: Option<&TokenRef>) -> Result<(), Error> {
        self.post_auth
            .lock()
            .unwrap()
            .push((user.clone(), token.cloned()));
        Ok(())
    }
}

/// `setUp()`.
struct Setup {
    user_checker: Arc<MockUserChecker>,
    listener: UserCheckerListener,
    user: UserRef,
}

#[fixture]
fn setup() -> Setup {
    let user_checker = Arc::new(MockUserChecker::default());
    Setup {
        listener: UserCheckerListener::new(user_checker.clone(), None, false),
        user_checker,
        user: Arc::new(InMemoryUser::new(Some("test"), None, Vec::new(), true).unwrap()),
    }
}

impl Setup {
    fn user_badge(&self) -> UserBadge {
        let user = self.user.clone();
        UserBadge::with_loader("test", move |_, _| Ok(Some(user.clone()))).unwrap()
    }

    /// `createCheckPassportEvent($passport)`.
    fn create_check_passport_event(&self, passport: Option<Passport>) -> CheckPassportEvent {
        let passport =
            passport.unwrap_or_else(|| Passport::self_validating(self.user_badge(), Vec::new()));

        CheckPassportEvent::new(DummyAuthenticator::shared(), passport)
    }

    fn token(&self) -> TokenRef {
        Arc::new(PostAuthenticationToken::new(self.user.clone(), "main", Vec::new()).unwrap())
    }
}

#[rstest]
fn testPreAuth(setup: Setup) {
    setup
        .listener
        .pre_check_credentials(&mut setup.create_check_passport_event(None))
        .unwrap();

    let calls = setup.user_checker.pre_auth.lock().unwrap();
    assert_eq!(1, calls.len());
    assert!(Arc::ptr_eq(&calls[0], &setup.user));
}

#[rstest]
fn testPreAuthenticatedBadge(setup: Setup) {
    let badge: BadgeRef = Arc::new(PreAuthenticatedUserBadge);
    let passport = Passport::self_validating(setup.user_badge(), vec![badge]);
    setup
        .listener
        .pre_check_credentials(&mut setup.create_check_passport_event(Some(passport)))
        .unwrap();

    assert!(setup.user_checker.pre_auth.lock().unwrap().is_empty());
}

#[rstest]
fn testPostAuthValidCredentials(setup: Setup) {
    setup
        .listener
        .post_check_credentials(&AuthenticationSuccessEvent::new(setup.token()))
        .unwrap();

    let calls = setup.user_checker.post_auth.lock().unwrap();
    assert_eq!(1, calls.len());
    assert!(Arc::ptr_eq(&calls[0].0, &setup.user));
}

#[rstest]
fn testTokenIsPassedToPost(setup: Setup) {
    let token = setup.token();
    setup
        .listener
        .post_check_credentials(&AuthenticationSuccessEvent::new(token.clone()))
        .unwrap();

    let calls = setup.user_checker.post_auth.lock().unwrap();
    assert_eq!(1, calls.len());
    assert!(Arc::ptr_eq(&calls[0].0, &setup.user));
    assert!(Arc::ptr_eq(calls[0].1.as_ref().unwrap(), &token));
}

impl Setup {
    /// `new Passport(new UserBadge('test', fn () => $this->user), new
    /// PasswordCredentials($password))`.
    fn password_passport(&self, password: &str) -> Passport {
        Passport::new(
            self.user_badge(),
            PasswordCredentials::new(password),
            Vec::new(),
        )
    }

    /// `preCheckCredentials()` with a user checker that throws a
    /// `DisabledException`, which must come out.
    fn assert_disabled(
        &self,
        hasher_factory: Option<Arc<dyn PasswordHasherFactoryInterface>>,
        hash_ldap_passwords: bool,
        passport: Passport,
    ) {
        let user_checker = Arc::new(MockUserChecker {
            pre_auth_exception: Some(Error::new(Class::Disabled, "disabled here")),
            ..MockUserChecker::default()
        });
        let listener =
            UserCheckerListener::new(user_checker.clone(), hasher_factory, hash_ldap_passwords);

        let e = listener
            .pre_check_credentials(&mut self.create_check_passport_event(Some(passport)))
            .unwrap_err();
        assert!(e.is_a("DisabledException"));
        assert_eq!("disabled here", e.message);

        let calls = user_checker.pre_auth.lock().unwrap();
        assert_eq!(1, calls.len());
        assert!(Arc::ptr_eq(&calls[0], &self.user));
    }
}

#[rstest]
fn testPreAuthFailureHashesThePresentedPassword(setup: Setup) {
    let hasher = Arc::new(RecordingHasher::default());

    setup.assert_disabled(
        Some(hasher.factory()),
        false,
        setup.password_passport("ThePa$$word"),
    );

    assert_eq!(["ThePa$$word"], *hasher.hashed());
}

#[rstest]
#[case::no_password_credentials(|setup: &Setup| {
    Passport::self_validating(setup.user_badge(), Vec::new())
})]
#[case::empty_password(|setup: &Setup| setup.password_passport(""))]
#[case::resolved_password(|setup: &Setup| {
    let credentials = PasswordCredentials::new("ThePa$$word");
    credentials.mark_resolved();

    Passport::new(setup.user_badge(), credentials, Vec::new())
})]
#[case::ldap(ldap_passport)]
fn testPreAuthFailureWithoutPasswordToHash(
    setup: Setup,
    #[case] create_passport: fn(&Setup) -> Passport,
) {
    let hasher = Arc::new(RecordingHasher::default());

    setup.assert_disabled(Some(hasher.factory()), false, create_passport(&setup));

    assert_eq!(0, hasher.hashed().len());
}

/// A passport with a password and an LDAP badge.
fn ldap_passport(setup: &Setup) -> Passport {
    let mut passport = setup.password_passport("ThePa$$word");
    passport.add_badge(Arc::new(StubBadge), Some(LDAP_BADGE));
    passport
}

#[rstest]
#[case::no_hasher_factory(None, "ThePa$$word")]
#[case::no_hasher(Some(empty_hasher_factory()), "ThePa$$word")]
#[case::too_long(Some(plaintext_hasher_factory()), &"a".repeat(4097))]
fn testPreAuthFailureWithUnhashablePassword(
    setup: Setup,
    #[case] hasher_factory: Option<Arc<dyn PasswordHasherFactoryInterface>>,
    #[case] password: &str,
) {
    setup.assert_disabled(hasher_factory, false, setup.password_passport(password));
}

#[rstest]
fn testPreAuthFailureHashesThePasswordOfAnLdapLoginWhenAskedTo(setup: Setup) {
    let hasher = Arc::new(RecordingHasher::default());

    setup.assert_disabled(Some(hasher.factory()), true, ldap_passport(&setup));

    assert_eq!(["ThePa$$word"], *hasher.hashed());
}

#[rstest]
fn testPreAuthSuccessDoesNotHashThePassword(setup: Setup) {
    let hasher = Arc::new(RecordingHasher::default());
    let listener =
        UserCheckerListener::new(setup.user_checker.clone(), Some(hasher.factory()), false);

    listener
        .pre_check_credentials(
            &mut setup.create_check_passport_event(Some(setup.password_passport("ThePa$$word"))),
        )
        .unwrap();

    let calls = setup.user_checker.pre_auth.lock().unwrap();
    assert_eq!(1, calls.len());
    assert!(Arc::ptr_eq(&calls[0], &setup.user));
    assert_eq!(0, hasher.hashed().len());
}
