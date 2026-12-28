//! Port of `Tests/EventListener/UserProviderListenerTest.php`.
//!
//! Upstream: symfony/security-http Tests/EventListener/UserProviderListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_security_http::authenticator::passport::Passport;
use php2rs_rustfony_security_http::authenticator::passport::badge::{UserBadge, user_badge};
use php2rs_rustfony_security_http::event::CheckPassportEvent;
use php2rs_rustfony_security_http::event_listener::UserProviderListener;
use rstest::{fixture, rstest};
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_core::user::user_interface::EquatableInterface;
use symfony_security_core::user::{InMemoryUser, UserRef};

use crate::fixtures::DummyAuthenticator;

/// `setUp()`.
struct Setup {
    user_provider: Arc<InMemoryUserProvider>,
    listener: UserProviderListener,
}

#[fixture]
fn setup() -> Setup {
    let user_provider = Arc::new(InMemoryUserProvider::new(&PhpArray::new()).unwrap());
    Setup {
        listener: UserProviderListener::new(user_provider.clone()),
        user_provider,
    }
}

#[rstest]
fn testSetUserProvider(setup: Setup) {
    let passport = Passport::self_validating(
        UserBadge::new("wouter", None, None, None).unwrap(),
        Vec::new(),
    );

    let mut event = CheckPassportEvent::new(DummyAuthenticator::shared(), passport);
    setup.listener.check_passport(&mut event);
    let mut passport = event.into_passport();

    let user = InMemoryUser::new(Some("wouter"), None, Vec::new(), true).unwrap();
    let user_ref: UserRef = Arc::new(user.clone());
    setup.user_provider.create_user(&user_ref).unwrap();
    assert!(user.is_equal_to(&*passport.get_user().unwrap()));
}

#[rstest]
#[case::loader(Passport::self_validating(
    UserBadge::with_loader("wouter", |_, _| Ok(None)).unwrap(),
    Vec::new(),
))]
fn testNotOverrideUserLoader(setup: Setup, #[case] passport: Passport) {
    let loader_before = passport
        .badge::<UserBadge>(user_badge::CLASS)
        .and_then(|badge| badge.get_user_loader());
    let mut event = CheckPassportEvent::new(DummyAuthenticator::shared(), passport);
    setup.listener.check_passport(&mut event);
    let passport = event.into_passport();

    let loader_after = passport
        .badge::<UserBadge>(user_badge::CLASS)
        .and_then(|badge| badge.get_user_loader());
    assert!(Arc::ptr_eq(&loader_before.unwrap(), &loader_after.unwrap()));
}
