//! Port of Symfony\Component\Ldap\Security\LdapBadge.php: the passport
//! badge that asks for the password to be checked with an LDAP bind.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Security/LdapBadge.php

use std::sync::atomic::{AtomicBool, Ordering};

use symfony_security_http::authenticator::passport::badge::BadgeInterface;

/// `LdapBadge::class`.
pub const CLASS: &str = "Symfony\\Component\\Ldap\\Security\\LdapBadge";

/// `class LdapBadge implements BadgeInterface`.
#[derive(Debug)]
pub struct LdapBadge {
    resolved: AtomicBool,
    ldap_service_id: String,
    dn_string: String,
    search_dn: String,
    search_password: String,
    query_string: String,
}

impl LdapBadge {
    /// `new LdapBadge($ldapServiceId)`, with the default DN string
    /// `{user_identifier}` and no search.
    pub fn new(ldap_service_id: impl Into<String>) -> Self {
        Self::with_options(ldap_service_id, "{user_identifier}", "", "", None)
    }

    /// `new LdapBadge($ldapServiceId, $dnString, $searchDn,
    /// $searchPassword, $queryString)`.
    pub fn with_options(
        ldap_service_id: impl Into<String>,
        dn_string: &str,
        search_dn: &str,
        search_password: &str,
        query_string: Option<&str>,
    ) -> Self {
        Self {
            resolved: AtomicBool::new(false),
            ldap_service_id: ldap_service_id.into(),
            dn_string: dn_string.to_owned(),
            search_dn: search_dn.to_owned(),
            search_password: search_password.to_owned(),
            query_string: query_string.unwrap_or_default().to_owned(),
        }
    }

    /// `getLdapServiceId()`.
    pub fn get_ldap_service_id(&self) -> &str {
        &self.ldap_service_id
    }

    /// `getDnString()`.
    pub fn get_dn_string(&self) -> &str {
        &self.dn_string
    }

    /// `getSearchDn()`.
    pub fn get_search_dn(&self) -> &str {
        &self.search_dn
    }

    /// `getSearchPassword()`.
    pub fn get_search_password(&self) -> &str {
        &self.search_password
    }

    /// `getQueryString()`.
    pub fn get_query_string(&self) -> &str {
        &self.query_string
    }

    /// `markResolved()`.
    pub fn mark_resolved(&self) {
        self.resolved.store(true, Ordering::SeqCst);
    }
}

impl BadgeInterface for LdapBadge {
    fn class(&self) -> &str {
        CLASS
    }

    fn is_resolved(&self) -> bool {
        self.resolved.load(Ordering::SeqCst)
    }
}
