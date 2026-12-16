//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\HttpBasicLdapFactory.php:
//! the `http_basic_ldap` firewall key, `http_basic` with an LDAP bind
//! (`LdapFactoryTrait`).
//!
//! Upstream's `create()` (the services of the authentication providers
//! that Symfony 6 removed) is called by nothing and is not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/HttpBasicLdapFactory.php

use super::{HttpBasicFactory, LdapVariant};

/// `class HttpBasicLdapFactory extends HttpBasicFactory` with `use LdapFactoryTrait`.
pub type HttpBasicLdapFactory = LdapVariant<HttpBasicFactory>;

/// `new HttpBasicLdapFactory()`.
#[must_use]
pub fn http_basic_ldap_factory() -> HttpBasicLdapFactory {
    LdapVariant::new(HttpBasicFactory)
}
