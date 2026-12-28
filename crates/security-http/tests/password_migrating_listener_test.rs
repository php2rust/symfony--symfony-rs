//! Port of `Tests/EventListener/PasswordMigratingListenerTest.php`.
//!
//! Upstream: symfony/security-http Tests/EventListener/PasswordMigratingListenerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_security_http::authenticator::passport::Passport;
use php2rs_rustfony_security_http::authenticator::passport::badge::{
    BadgeRef, PasswordUpgradeBadge, UserBadge,
};
use php2rs_rustfony_security_http::event::LoginSuccessEvent;
use php2rs_rustfony_security_http::event_listener::PasswordMigratingListener;
use rstest::rstest;
use symfony_password_hasher::hasher::password_hasher_factory_interface::{
    HasherSubject, PasswordHasherFactoryInterface,
};
use symfony_password_hasher::{HasherConfig, PasswordHasherFactory, PasswordHasherInterface};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::NullToken;
use symfony_security_core::user::in_memory_user::IN_MEMORY_USER;
use symfony_security_core::user::password_upgrader_interface::PasswordUpgraderInterface;
use symfony_security_core::user::user_interface::{
    PasswordAuthenticatedUserInterface, UserInterface,
};
use symfony_security_core::user::user_provider_interface::UserProviderInterface;
use symfony_security_core::user::{InMemoryUser, UserRef};

use crate::common::request;
use crate::fixtures::DummyAuthenticator;

/// The stub hasher of `setUp()`: every hash needs a rehash, and hashing
/// gives `new-hash`.
struct StubEncoder;

impl PasswordHasherInterface for StubEncoder {
    fn hash(
        &self,
        _plain_password: &str,
        _salt: Option<&str>,
    ) -> Result<String, symfony_password_hasher::Error> {
        Ok("new-hash".to_owned())
    }

    fn verify(
        &self,
        _hashed_password: &str,
        _plain_password: &str,
        _salt: Option<&str>,
    ) -> Result<bool, symfony_password_hasher::Error> {
        Ok(false)
    }

    fn needs_rehash(&self, _hashed_password: &str) -> bool {
        true
    }

    fn class_name(&self) -> &'static str {
        "MockObject_PasswordHasherInterface"
    }
}

/// `setUp()`'s user and listener.
fn set_up(password: Option<&str>) -> (UserRef, PasswordMigratingListener) {
    let user: UserRef =
        Arc::new(InMemoryUser::new(Some("John"), password, Vec::new(), true).unwrap());
    let encoder: Arc<dyn PasswordHasherInterface> = Arc::new(StubEncoder);
    let hasher_factory = Arc::new(PasswordHasherFactory::new([(
        IN_MEMORY_USER,
        HasherConfig::Hasher(encoder),
    )]));
    (user, PasswordMigratingListener::new(hasher_factory))
}

/// `$this->createMock(PasswordHasherFactoryInterface::class)` whose
/// `getPasswordHasher()` must never be called.
#[derive(Default)]
struct NeverCalledFactory {
    calls: Mutex<usize>,
}

impl PasswordHasherFactoryInterface for NeverCalledFactory {
    fn get_password_hasher(
        &self,
        _user: HasherSubject<'_>,
    ) -> Result<Arc<dyn PasswordHasherInterface>, symfony_password_hasher::Error> {
        *self.calls.lock().unwrap() += 1;
        Err(symfony_password_hasher::Error::runtime(
            "getPasswordHasher() is never called",
        ))
    }
}

/// `TestMigratingUserProvider`, mocked: `loadUserByIdentifier()` gives the
/// user, and `upgradePassword()` calls are recorded.
struct MockMigratingUserProvider {
    user: Option<UserRef>,
    upgrades: Mutex<Vec<(UserRef, String)>>,
}

impl MockMigratingUserProvider {
    fn new(user: Option<UserRef>) -> Arc<Self> {
        Arc::new(Self {
            user,
            upgrades: Mutex::default(),
        })
    }
}

impl UserProviderInterface for MockMigratingUserProvider {
    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error> {
        Ok(user.clone())
    }

    fn supports_class(&self, _class: &str) -> bool {
        false
    }

    fn load_user_by_identifier(&self, _identifier: &str) -> Result<UserRef, Error> {
        self.user.clone().ok_or_else(|| {
            Error::php(
                "TypeError",
                "loadUserByIdentifier(): Return value must be of type UserInterface, none returned",
            )
        })
    }

    fn as_password_upgrader(&self) -> Option<&dyn PasswordUpgraderInterface> {
        Some(self)
    }
}

impl PasswordUpgraderInterface for MockMigratingUserProvider {
    fn upgrade_password(&self, user: &UserRef, new_hashed_password: &str) -> Result<(), Error> {
        self.upgrades
            .lock()
            .unwrap()
            .push((user.clone(), new_hashed_password.to_owned()));
        Ok(())
    }
}

/// `DummyTestPasswordAuthenticatedUser`: a password user without a
/// password.
#[derive(Debug)]
struct DummyTestPasswordAuthenticatedUser;

impl php2rs_compatibility_tools::value::PhpObject for DummyTestPasswordAuthenticatedUser {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Http\\Tests\\EventListener\\DummyTestPasswordAuthenticatedUser"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl UserInterface for DummyTestPasswordAuthenticatedUser {
    fn get_roles(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_user_identifier(&self) -> String {
        String::new()
    }

    fn as_password_authenticated(&self) -> Option<&dyn PasswordAuthenticatedUserInterface> {
        Some(self)
    }
}

impl PasswordAuthenticatedUserInterface for DummyTestPasswordAuthenticatedUser {
    fn get_password(&self) -> Option<String> {
        None
    }
}

/// `createEvent($passport)`.
fn create_event(passport: Passport) -> LoginSuccessEvent {
    LoginSuccessEvent::new(
        DummyAuthenticator::shared(),
        passport,
        NullToken::new_ref(),
        request(),
        None,
        "main",
        None,
    )
}

fn loaded(user: &UserRef) -> UserBadge {
    let user = user.clone();
    UserBadge::with_loader("test", move |_, _| Ok(Some(user.clone()))).unwrap()
}

fn dummy_user_badge() -> UserBadge {
    UserBadge::with_loader("test", |_, _| {
        Ok(Some(Arc::new(DummyTestPasswordAuthenticatedUser) as UserRef))
    })
    .unwrap()
}

fn upgrade_badge(password: &str, upgrader: Option<Arc<dyn PasswordUpgraderInterface>>) -> BadgeRef {
    Arc::new(PasswordUpgradeBadge::new(password, upgrader))
}

#[rstest]
#[case::no_password_upgrade_badge(Passport::self_validating(dummy_user_badge(), Vec::new()))]
#[case::blank_password(Passport::self_validating(
    dummy_user_badge(),
    vec![upgrade_badge("", Some(MockMigratingUserProvider::new(None)))],
))]
fn testUnsupportedEvents(#[case] passport: Passport) {
    let hasher_factory = Arc::new(NeverCalledFactory::default());

    PasswordMigratingListener::new(hasher_factory.clone())
        .on_login_success(&mut create_event(passport))
        .unwrap();
    assert_eq!(0, *hasher_factory.calls.lock().unwrap());
}

#[test]
fn testUpgradeWithUpgrader() {
    let (user, listener) = set_up(Some("old-hash"));
    let password_upgrader = MockMigratingUserProvider::new(None);

    let mut event = create_event(Passport::self_validating(
        loaded(&user),
        vec![upgrade_badge("pa$$word", Some(password_upgrader.clone()))],
    ));
    listener.on_login_success(&mut event).unwrap();

    let upgrades = password_upgrader.upgrades.lock().unwrap();
    assert_eq!(1, upgrades.len());
    assert!(Arc::ptr_eq(&upgrades[0].0, &user));
    assert_eq!("new-hash", upgrades[0].1);
}

#[test]
fn testUpgradeWithoutUpgrader() {
    let (user, listener) = set_up(Some("old-hash"));
    let user_loader = MockMigratingUserProvider::new(Some(user.clone()));

    // [$userLoader, 'loadUserByIdentifier']
    let badge = UserBadge::new("test", None, None, None).unwrap();
    badge.set_user_loader_provider(user_loader.clone());
    let mut event = create_event(Passport::self_validating(
        badge,
        vec![upgrade_badge("pa$$word", None)],
    ));
    listener.on_login_success(&mut event).unwrap();

    // $userLoader->loadUserByIdentifier(...)
    let badge = UserBadge::new("test", None, None, None).unwrap();
    badge.set_user_loader_provider(user_loader.clone());
    let mut event = create_event(Passport::self_validating(
        badge,
        vec![upgrade_badge("pa$$word", None)],
    ));
    listener.on_login_success(&mut event).unwrap();

    let upgrades = user_loader.upgrades.lock().unwrap();
    assert_eq!(2, upgrades.len());
    for (upgraded, hash) in upgrades.iter() {
        assert!(Arc::ptr_eq(upgraded, &user));
        assert_eq!("new-hash", hash);
    }
}

#[test]
fn testUserWithoutPassword() {
    let (user, _) = set_up(None);

    let hasher_factory = Arc::new(NeverCalledFactory::default());

    let mut event = create_event(Passport::self_validating(
        loaded(&user),
        vec![upgrade_badge("pa$$word", None)],
    ));
    PasswordMigratingListener::new(hasher_factory.clone())
        .on_login_success(&mut event)
        .unwrap();
    assert_eq!(0, *hasher_factory.calls.lock().unwrap());
}
