//! Port of Symfony\Component\Ldap\Security\LdapAuthenticator.php: wraps
//! an authenticator and adds an [`LdapBadge`] to its passports.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Security/LdapAuthenticator.php

use std::sync::Arc;

use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_http::authentication::authenticator_manager::AuthenticatorInterface;
use symfony_security_http::authenticator::passport::Passport;
use symfony_security_http::entry_point::{
    AuthenticationEntryPointInterface, NotAnEntryPointException,
};

use super::ldap_badge::LdapBadge;

/// `LdapAuthenticator::class`.
pub const CLASS: &str = "Symfony\\Component\\Ldap\\Security\\LdapAuthenticator";

const ENTRY_POINT_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\EntryPoint\\AuthenticationEntryPointInterface";

/// `class LdapAuthenticator implements AuthenticationEntryPointInterface,
/// InteractiveAuthenticatorInterface`.
pub struct LdapAuthenticator {
    authenticator: Arc<dyn AuthenticatorInterface>,
    ldap_service_id: String,
    dn_string: String,
    search_dn: String,
    search_password: String,
    query_string: String,
    ldap_users_only: bool,
}

impl std::fmt::Debug for LdapAuthenticator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LdapAuthenticator")
            .field("authenticator", &self.authenticator.class())
            .field("ldap_service_id", &self.ldap_service_id)
            .finish_non_exhaustive()
    }
}

impl LdapAuthenticator {
    /// `new LdapAuthenticator($authenticator, $ldapServiceId)`, with the
    /// default DN string and no search.
    pub fn new(authenticator: Arc<dyn AuthenticatorInterface>, ldap_service_id: &str) -> Self {
        Self::with_options(
            authenticator,
            ldap_service_id,
            "{user_identifier}",
            "",
            "",
            "",
        )
    }

    /// `new LdapAuthenticator($authenticator, $ldapServiceId, $dnString,
    /// $searchDn, $searchPassword, $queryString)`.
    pub fn with_options(
        authenticator: Arc<dyn AuthenticatorInterface>,
        ldap_service_id: &str,
        dn_string: &str,
        search_dn: &str,
        search_password: &str,
        query_string: &str,
    ) -> Self {
        Self {
            authenticator,
            ldap_service_id: ldap_service_id.to_owned(),
            dn_string: dn_string.to_owned(),
            search_dn: search_dn.to_owned(),
            search_password: search_password.to_owned(),
            query_string: query_string.to_owned(),
            ldap_users_only: false,
        }
    }

    /// The `$ldapUsersOnly` argument.
    #[must_use]
    pub const fn with_ldap_users_only(mut self, ldap_users_only: bool) -> Self {
        self.ldap_users_only = ldap_users_only;
        self
    }

    /// The decorated authenticator.
    pub const fn authenticator(&self) -> &Arc<dyn AuthenticatorInterface> {
        &self.authenticator
    }
}

impl AuthenticatorInterface for LdapAuthenticator {
    fn class(&self) -> &str {
        CLASS
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        self.authenticator.supports(request)
    }

    fn authenticate(&self, request: &RequestHandle) -> Result<Passport, Throwable> {
        let mut passport = self.authenticator.authenticate(request)?;
        passport.add_badge(
            Arc::new(
                LdapBadge::with_options(
                    self.ldap_service_id.as_str(),
                    &self.dn_string,
                    &self.search_dn,
                    &self.search_password,
                    Some(&self.query_string),
                )
                .with_ldap_users_only(self.ldap_users_only),
            ),
            None,
        );
        Ok(passport)
    }

    fn create_token(
        &self,
        passport: &mut Passport,
        firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        self.authenticator.create_token(passport, firewall_name)
    }

    fn on_authentication_success(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
        firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        self.authenticator
            .on_authentication_success(request, token, firewall_name)
    }

    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        self.authenticator
            .on_authentication_failure(request, exception)
    }

    fn as_entry_point(&self) -> Option<&dyn AuthenticationEntryPointInterface> {
        Some(self)
    }

    fn is_interactive(&self) -> bool {
        self.authenticator.is_interactive()
    }
}

impl AuthenticationEntryPointInterface for LdapAuthenticator {
    fn start(
        &self,
        request: &RequestHandle,
        auth_exception: Option<&Error>,
    ) -> Result<Response, Throwable> {
        let Some(entry_point) = self.authenticator.as_entry_point() else {
            return Err(std::sync::Arc::new(NotAnEntryPointException {
                message: format!(
                    "Decorated authenticator \"{}\" does not implement interface \"{ENTRY_POINT_INTERFACE}\".",
                    self.authenticator.class()
                ),
            }));
        };
        entry_point.start(request, auth_exception)
    }
}
