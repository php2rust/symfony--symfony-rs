//! Port of Symfony\Component\Security\Core\User\OidcUserProvider.php: the
//! provider of the OIDC users that are built from the claims an OIDC
//! provider returned.
//!
//! OIDC users are self-contained: the user is built from the claims
//! collected during authentication, and returned as it is when the session
//! is refreshed. The claims cannot define the security identity nor grant
//! roles. A feature that loads a user by its identifier alone (such as
//! `switch_user`) cannot use this provider.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core User/OidcUserProvider.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::oidc_user::{OIDC_USER, OidcUser};
use super::user_interface::UserRef;
use super::user_provider_interface::{AttributesBasedUserProviderInterface, UserProviderInterface};
use crate::exception::{Class, Error};

/// `OidcUserProvider::class`.
pub const OIDC_USER_PROVIDER: &str = "Symfony\\Component\\Security\\Core\\User\\OidcUserProvider";

/// `final class OidcUserProvider implements
/// AttributesBasedUserProviderInterface`.
#[derive(Debug, Default, Clone, Copy)]
pub struct OidcUserProvider;

/// `filterPrivilegedClaims($claims)`: drops the claims that would be mapped
/// onto the "roles" and "userIdentifier" arguments of the user. The name is
/// reduced to its letters and digits in lower case, to also catch its
/// variants.
fn filter_privileged_claims(claims: &PhpArray) -> PhpArray {
    let mut filtered = claims.clone();
    for (key, _) in claims.iter() {
        let Key::Str(name) = key else {
            continue;
        };
        let normalized: Vec<u8> = name
            .as_bytes()
            .iter()
            .filter(|byte| byte.is_ascii_alphanumeric())
            .map(u8::to_ascii_lowercase)
            .collect();
        if normalized == b"roles" || normalized == b"useridentifier" {
            filtered.remove(key);
        }
    }
    filtered
}

impl UserProviderInterface for OidcUserProvider {
    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error> {
        if user.class() != OIDC_USER && !user.instance_of(OIDC_USER) {
            return Err(Error::new(
                Class::UnsupportedUser,
                format!("Instances of \"{}\" are not supported.", user.class()),
            ));
        }

        Ok(Arc::clone(user))
    }

    fn supports_class(&self, class: &str) -> bool {
        class == OIDC_USER
    }

    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, Error> {
        self.load_user_by_identifier_with_attributes(identifier, &PhpArray::new())
    }

    fn class(&self) -> &'static str {
        OIDC_USER_PROVIDER
    }

    fn as_attributes_based(&self) -> Option<&dyn AttributesBasedUserProviderInterface> {
        Some(self)
    }
}

impl AttributesBasedUserProviderInterface for OidcUserProvider {
    /// `$attributes` are the claims that the OIDC authenticator collected.
    fn load_user_by_identifier_with_attributes(
        &self,
        identifier: &str,
        attributes: &PhpArray,
    ) -> Result<UserRef, Error> {
        if !matches!(attributes.get(&Key::from("sub")), Some(Value::String(sub)) if !sub.is_empty())
        {
            return Err(Error::new(
                Class::UserNotFound(Some(identifier.to_owned())),
                format!(
                    "The \"{OIDC_USER_PROVIDER}\" provider cannot load a user by its identifier alone: OIDC users are built from the claims collected during authentication."
                ),
            ));
        }

        // the identifier is the one the caller validated, and not a claim
        // picked from the attributes
        let mut claims = PhpArray::new();
        claims.insert("user_identifier", Value::from(identifier));
        for (name, value) in filter_privileged_claims(attributes).iter() {
            claims.insert(name.clone(), value.clone());
        }

        Ok(OidcUser::from_claims(&claims)?.into_ref())
    }
}
