//! Port of Symfony\Component\Ldap\Tests\Security\CheckLdapCredentialsListenerTest.php.
//!
//! Upstream: symfony/ldap Tests/Security/CheckLdapCredentialsListenerTest.php

use std::sync::{Arc, Mutex};

use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_ldap::exception::Class;
use symfony_ldap::ldap_interface::ESCAPE_FILTER;
use symfony_ldap::security::check_ldap_credentials_listener::{LdapFactory, ServiceLocator};
use symfony_ldap::security::{CheckLdapCredentialsListener, LdapBadge};
use symfony_ldap::{Entry, Error as LdapError, LdapInterface};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::exception::Class as SecurityClass;
use symfony_security_core::user::InMemoryUser;
use symfony_security_http::authentication::authenticator_manager::AuthenticatorInterface;
use symfony_security_http::authenticator::passport::Passport;
use symfony_security_http::authenticator::passport::badge::{BadgeInterface, BadgeRef, UserBadge};
use symfony_security_http::authenticator::passport::credentials::PasswordCredentials;
use symfony_security_http::event::CheckPassportEvent;

use crate::support::{MockCollection, MockLdap, MockQuery, lock};

const TEST_AUTHENTICATOR: &str = "Symfony\\Component\\Ldap\\Tests\\Security\\TestAuthenticator";

/// `class TestAuthenticator implements AuthenticatorInterface`.
pub struct TestAuthenticator;

impl AuthenticatorInterface for TestAuthenticator {
    fn class(&self) -> &str {
        TEST_AUTHENTICATOR
    }

    fn supports(&self, _request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(None)
    }

    fn authenticate(&self, _request: &RequestHandle) -> Result<Passport, Throwable> {
        unreachable!("not expected")
    }

    fn on_authentication_success(
        &self,
        _request: &RequestHandle,
        _token: &TokenRef,
        _firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }

    fn on_authentication_failure(
        &self,
        _request: &RequestHandle,
        _exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }

    fn create_token(
        &self,
        _passport: &mut Passport,
        _firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        unreachable!("not expected")
    }
}

fn authenticator() -> Arc<dyn AuthenticatorInterface> {
    Arc::new(TestAuthenticator)
}

fn user_badge() -> UserBadge {
    UserBadge::new("test", None, None, None).unwrap()
}

#[test]
fn testShouldNotCheckPassport() {
    for passport in provideShouldNotCheckPassport() {
        let ldap = Arc::new(MockLdap::default());
        let listener = create_listener(Some(Arc::clone(&ldap)));
        listener
            .on_check_passport(&mut CheckPassportEvent::new(authenticator(), passport))
            .unwrap();
        assert_eq!(0, ldap.bind_calls());
    }
}

fn provideShouldNotCheckPassport() -> Vec<Passport> {
    // ldap already resolved
    let badge = LdapBadge::new("app.ldap");
    badge.mark_resolved();
    vec![
        // no LdapBadge
        Passport::new(user_badge(), PasswordCredentials::new("s3cret"), Vec::new()),
        Passport::new(
            user_badge(),
            PasswordCredentials::new("s3cret"),
            vec![Arc::new(badge) as BadgeRef],
        ),
    ]
}

#[test]
fn testPasswordCredentialsAlreadyResolvedThrowsException() {
    let badge = PasswordCredentials::new("s3cret");
    badge.mark_resolved();
    assert!(badge.is_resolved());
    let passport = Passport::new(
        user_badge(),
        badge,
        vec![Arc::new(LdapBadge::new("app.ldap")) as BadgeRef],
    );

    let listener = create_listener(None);
    let error = listener
        .on_check_passport(&mut CheckPassportEvent::new(authenticator(), passport))
        .unwrap_err();
    assert!(error.is_a("\\LogicException"));
    assert_eq!(
        "LDAP authentication password verification cannot be completed because something else has already resolved the PasswordCredentials.",
        error.message
    );
}

#[test]
fn testInvalidLdapServiceId() {
    let listener = create_listener(None);
    let error = listener
        .on_check_passport(&mut create_event(
            "s3cr3t",
            Some(LdapBadge::new("not_existing_ldap_service")),
        ))
        .unwrap_err();
    assert!(error.is_a("\\LogicException"));
    assert_eq!(
        "Cannot check credentials using the \"not_existing_ldap_service\" ldap service, as such service is not found. Did you maybe forget to add the \"ldap\" service tag to this service?",
        error.message
    );
}

#[test]
fn testWrongPassport() {
    for passport in provideWrongPassportData() {
        let listener = create_listener(None);
        let error = listener
            .on_check_passport(&mut CheckPassportEvent::new(authenticator(), passport))
            .unwrap_err();
        assert!(error.is_a("\\LogicException"));
        assert_eq!(
            format!(
                "LDAP authentication requires a passport containing password credentials, authenticator \"{TEST_AUTHENTICATOR}\" does not fulfill these requirements."
            ),
            error.message
        );
    }
}

fn provideWrongPassportData() -> Vec<Passport> {
    // no password credentials
    vec![Passport::self_validating(
        user_badge(),
        vec![Arc::new(LdapBadge::new("app.ldap")) as BadgeRef],
    )]
}

#[test]
fn testEmptyPasswordShouldThrowAnException() {
    let listener = create_listener(None);
    let error = listener
        .on_check_passport(&mut create_event("", None))
        .unwrap_err();
    assert!(matches!(error.class, SecurityClass::BadCredentials));
    assert_eq!("The presented password cannot be empty.", error.message);
}

#[test]
fn testBindFailureShouldThrowAnException() {
    let mut ldap = MockLdap::default().escape_argument();
    ldap.bind = Box::new(|_, _| Err(LdapError::empty(Class::InvalidCredentials)));

    let listener = create_listener(Some(Arc::new(ldap)));
    let error = listener
        .on_check_passport(&mut create_event("s3cr3t", None))
        .unwrap_err();
    assert!(matches!(error.class, SecurityClass::BadCredentials));
    assert_eq!("The presented password is invalid.", error.message);
}

/// The two binds the query tests expect, in order.
fn bind_series() -> crate::support::BindFn {
    let series = Mutex::new(vec![
        (Some("elsa".to_owned()), Some("test1234A$".to_owned())),
        (Some(String::new()), Some("s3cr3t".to_owned())),
    ]);
    Box::new(move |dn, password| {
        let expected = lock(&series).remove(0);
        assert_eq!(
            expected,
            (dn.map(str::to_owned), password.map(str::to_owned))
        );
        Ok(())
    })
}

#[test]
fn testQueryForDn() {
    let collection = MockCollection::new(1, vec![Entry::with_dn("")]);
    let query = MockQuery::new(collection);

    let mut ldap = MockLdap::default().query_returns(Arc::clone(&query) as _);
    ldap.bind = bind_series();
    ldap.escape = Box::new(|subject, ignore, flags| {
        assert_eq!(("Wouter", "", ESCAPE_FILTER), (subject, ignore, flags));
        "wouter".to_owned()
    });
    let ldap = Arc::new(ldap);

    let listener = create_listener(Some(Arc::clone(&ldap)));
    listener
        .on_check_passport(&mut create_event(
            "s3cr3t",
            Some(LdapBadge::with_options(
                "app.ldap",
                "{user_identifier}",
                "elsa",
                "test1234A$",
                Some("{user_identifier}_test"),
            )),
        ))
        .unwrap();

    assert_eq!(1, *lock(&query.executed));
    let queries = lock(&ldap.queries);
    assert_eq!(1, queries.len());
    assert_eq!(
        ("{user_identifier}", "wouter_test"),
        (queries[0].0.as_str(), queries[0].1.as_str())
    );
}

#[test]
fn testEmptyQueryResultShouldThrowAnException() {
    let collection = MockCollection::new(0, Vec::new());
    let query = MockQuery::new(collection);

    let mut ldap = MockLdap::default()
        .escape_argument()
        .query_returns(Arc::clone(&query) as _);
    ldap.bind = bind_series();
    let ldap = Arc::new(ldap);

    let listener = create_listener(Some(Arc::clone(&ldap)));
    let error = listener
        .on_check_passport(&mut create_event(
            "s3cr3t",
            Some(LdapBadge::with_options(
                "app.ldap",
                "{user_identifier}",
                "elsa",
                "test1234A$",
                Some("{user_identifier}_test"),
            )),
        ))
        .unwrap_err();
    assert!(matches!(error.class, SecurityClass::BadCredentials));
    assert_eq!("The presented user identifier is invalid.", error.message);
    assert_eq!(1, *lock(&query.executed));
    assert_eq!(1, lock(&ldap.queries).len());
}

fn create_event(password: &str, ldap_badge: Option<LdapBadge>) -> CheckPassportEvent {
    CheckPassportEvent::new(
        authenticator(),
        Passport::new(
            UserBadge::with_loader("Wouter", |_, _| {
                Ok(Some(
                    InMemoryUser::new(Some("Wouter"), None, vec!["ROLE_USER".to_owned()], true)?
                        .into_ref(),
                ))
            })
            .unwrap(),
            PasswordCredentials::new(password),
            vec![Arc::new(ldap_badge.unwrap_or_else(|| LdapBadge::new("app.ldap"))) as BadgeRef],
        ),
    )
}

fn create_listener(ldap: Option<Arc<MockLdap>>) -> CheckLdapCredentialsListener {
    let ldap = ldap.unwrap_or_else(|| Arc::new(MockLdap::default()));
    let factory: LdapFactory = Arc::new(move || Arc::clone(&ldap) as Arc<dyn LdapInterface>);
    CheckLdapCredentialsListener::new(Arc::new(ServiceLocator::new(vec![(
        "app.ldap".to_owned(),
        factory,
    )])))
}
