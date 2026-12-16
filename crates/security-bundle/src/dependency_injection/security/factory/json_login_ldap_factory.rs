//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\JsonLoginLdapFactory.php:
//! the `json_login_ldap` firewall key, `json_login` with an LDAP bind
//! (`LdapFactoryTrait`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/JsonLoginLdapFactory.php

use super::{JsonLoginFactory, LdapVariant};

/// `class JsonLoginLdapFactory extends JsonLoginFactory` with `use LdapFactoryTrait`.
pub type JsonLoginLdapFactory = LdapVariant<JsonLoginFactory>;

/// `new JsonLoginLdapFactory()`.
#[must_use]
pub fn json_login_ldap_factory() -> JsonLoginLdapFactory {
    LdapVariant::new(JsonLoginFactory::new())
}
