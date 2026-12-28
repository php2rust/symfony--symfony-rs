//! Port of Symfony\Component\Ldap\Tests\Security\LdapAuthenticatorTest.php.
//!
//! Upstream: symfony/ldap Tests/Security/LdapAuthenticatorTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Handle;
use php2rs_rustfony_ldap::security::ldap_badge::CLASS as LDAP_BADGE;
use php2rs_rustfony_ldap::security::{LdapAuthenticator, LdapBadge};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_http::authentication::authenticator_manager::AuthenticatorInterface;
use symfony_security_http::authenticator::passport::Passport;
use symfony_security_http::authenticator::passport::badge::UserBadge;
use symfony_security_http::authenticator::passport::credentials::PasswordCredentials;

use crate::support::lock;

/// The mock of the decorated authenticator: `authenticate()` once.
pub struct DecoratedAuthenticator {
    pub passport: Mutex<Option<Passport>>,
}

impl AuthenticatorInterface for DecoratedAuthenticator {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Http\\Authenticator\\AuthenticatorInterface@mock"
    }

    fn supports(&self, _request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        unreachable!("not expected")
    }

    fn authenticate(&self, _request: &RequestHandle) -> Result<Passport, Throwable> {
        Ok(lock(&self.passport).take().expect("authenticate() once"))
    }

    fn create_token(
        &self,
        _passport: &mut Passport,
        _firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        unreachable!("not expected")
    }

    fn on_authentication_success(
        &self,
        _request: &RequestHandle,
        _token: &TokenRef,
        _firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        unreachable!("not expected")
    }

    fn on_authentication_failure(
        &self,
        _request: &RequestHandle,
        _exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        unreachable!("not expected")
    }
}

#[test]
fn testAuthenticate() {
    let passport = Passport::new(
        UserBadge::new("test", None, None, None).unwrap(),
        PasswordCredentials::new("s3cret"),
        Vec::new(),
    );
    let decorated = Arc::new(DecoratedAuthenticator {
        passport: Mutex::new(Some(passport)),
    });

    let authenticator = LdapAuthenticator::new(decorated, "serviceId");
    let request: RequestHandle = Handle::new(Request::new(Parameters::default()).unwrap());
    // The passport is a PHP object: the one the decorated authenticator
    // returned is the one that has the badge.
    let passport = authenticator.authenticate(&request).unwrap();

    let badge = passport.badge::<LdapBadge>(LDAP_BADGE);
    assert!(badge.is_some());
    assert_eq!("serviceId", badge.unwrap().get_ldap_service_id());
}

#[test]
fn testAuthenticatePassesLdapUsersOnlyToTheBadge() {
    for ldap_users_only in [false, true] {
        let decorated = Arc::new(DecoratedAuthenticator {
            passport: Mutex::new(Some(Passport::new(
                UserBadge::new("test", None, None, None).unwrap(),
                PasswordCredentials::new("s3cret"),
                Vec::new(),
            ))),
        });
        let authenticator =
            LdapAuthenticator::new(decorated, "serviceId").with_ldap_users_only(ldap_users_only);
        let request: RequestHandle = Handle::new(Request::new(Parameters::default()).unwrap());
        let passport = authenticator.authenticate(&request).unwrap();
        let badge = passport.badge::<LdapBadge>(LDAP_BADGE).unwrap();
        assert_eq!(ldap_users_only, badge.is_ldap_users_only());
    }
}
