//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\FormLoginLdapFactory.php:
//! the `form_login_ldap` firewall key, `form_login` with an LDAP bind
//! (`LdapFactoryTrait`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Security/Factory/FormLoginLdapFactory.php

use super::{FormLoginFactory, LdapVariant};

/// `class FormLoginLdapFactory extends FormLoginFactory` with `use LdapFactoryTrait`.
pub type FormLoginLdapFactory = LdapVariant<FormLoginFactory>;

/// `new FormLoginLdapFactory()`.
#[must_use]
pub fn form_login_ldap_factory() -> FormLoginLdapFactory {
    LdapVariant::new(FormLoginFactory::new())
}
