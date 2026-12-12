//! Port of Symfony\Component\Security\Core\Authorization\Voter\AuthenticatedVoter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/Voter/AuthenticatedVoter.php

use php_value::Value;

use super::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, CacheableVoterInterface, Vote, VoterInterface,
    add_reason,
};
use crate::authentication::AuthenticationTrustResolverInterface;
use crate::authentication::token::TokenRef;
use crate::authentication::token::switch_user_token::SWITCH_USER_TOKEN;
use crate::authentication::token::token_interface::{OFFLINE_TOKEN_INTERFACE, is_instance_of};
use crate::exception::{Class, Error};

/// `AuthenticatedVoter::IS_AUTHENTICATED_FULLY`.
pub const IS_AUTHENTICATED_FULLY: &str = "IS_AUTHENTICATED_FULLY";
/// `AuthenticatedVoter::IS_AUTHENTICATED_REMEMBERED`.
pub const IS_AUTHENTICATED_REMEMBERED: &str = "IS_AUTHENTICATED_REMEMBERED";
/// `AuthenticatedVoter::IS_AUTHENTICATED`.
pub const IS_AUTHENTICATED: &str = "IS_AUTHENTICATED";
/// `AuthenticatedVoter::IS_IMPERSONATOR`.
pub const IS_IMPERSONATOR: &str = "IS_IMPERSONATOR";
/// `AuthenticatedVoter::IS_REMEMBERED`.
pub const IS_REMEMBERED: &str = "IS_REMEMBERED";
/// `AuthenticatedVoter::PUBLIC_ACCESS`.
pub const PUBLIC_ACCESS: &str = "PUBLIC_ACCESS";

/// `AuthenticatedVoter::class`.
pub const AUTHENTICATED_VOTER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\AuthenticatedVoter";

/// `class AuthenticatedVoter`.
pub struct AuthenticatedVoter {
    authentication_trust_resolver: Box<dyn AuthenticationTrustResolverInterface>,
}

impl AuthenticatedVoter {
    /// `new AuthenticatedVoter($authenticationTrustResolver)`.
    pub fn new(
        authentication_trust_resolver: Box<dyn AuthenticationTrustResolverInterface>,
    ) -> Self {
        Self {
            authentication_trust_resolver,
        }
    }
}

impl VoterInterface for AuthenticatedVoter {
    fn vote(
        &self,
        token: &TokenRef,
        _subject: &Value,
        attributes: &[Value],
        mut vote: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        if let [Value::String(only)] = attributes
            && only.as_bytes() == PUBLIC_ACCESS.as_bytes()
        {
            add_reason(&mut vote, "Access is public.");

            return Ok(ACCESS_GRANTED);
        }

        let resolver = &self.authentication_trust_resolver;
        let token_ref = Some(&**token);
        let mut result = ACCESS_ABSTAIN;
        for attribute in attributes {
            let Value::String(attribute) = attribute else {
                continue;
            };
            let attribute = attribute.to_string_lossy();
            let attribute = attribute.as_ref();
            if ![
                IS_AUTHENTICATED_FULLY,
                IS_AUTHENTICATED_REMEMBERED,
                IS_AUTHENTICATED,
                IS_IMPERSONATOR,
                IS_REMEMBERED,
            ]
            .contains(&attribute)
            {
                continue;
            }

            if is_instance_of(&**token, OFFLINE_TOKEN_INTERFACE) {
                return Err(Error::new(
                    Class::InvalidArgument,
                    "Cannot decide on authentication attributes when an offline token is used.",
                ));
            }

            result = ACCESS_DENIED;

            if (attribute == IS_AUTHENTICATED_FULLY || attribute == IS_AUTHENTICATED_REMEMBERED)
                && resolver.is_full_fledged(token_ref)
            {
                add_reason(&mut vote, "The user is fully authenticated.");

                return Ok(ACCESS_GRANTED);
            }

            if attribute == IS_AUTHENTICATED_REMEMBERED && resolver.is_remember_me(token_ref) {
                add_reason(&mut vote, "The user is remembered.");

                return Ok(ACCESS_GRANTED);
            }

            if attribute == IS_AUTHENTICATED && resolver.is_authenticated(token_ref) {
                add_reason(&mut vote, "The user is authenticated.");

                return Ok(ACCESS_GRANTED);
            }

            if attribute == IS_REMEMBERED && resolver.is_remember_me(token_ref) {
                add_reason(&mut vote, "The user is remembered.");

                return Ok(ACCESS_GRANTED);
            }

            if attribute == IS_IMPERSONATOR && is_instance_of(&**token, SWITCH_USER_TOKEN) {
                add_reason(&mut vote, "The user is impersonating another user.");

                return Ok(ACCESS_GRANTED);
            }
        }

        if result == ACCESS_DENIED {
            add_reason(&mut vote, "The user is not appropriately authenticated.");
        }

        Ok(result)
    }

    fn as_cacheable(&self) -> Option<&dyn CacheableVoterInterface> {
        Some(self)
    }

    fn name(&self) -> String {
        AUTHENTICATED_VOTER.to_owned()
    }
}

impl CacheableVoterInterface for AuthenticatedVoter {
    fn supports_attribute(&self, attribute: &str) -> bool {
        [
            IS_AUTHENTICATED_FULLY,
            IS_AUTHENTICATED_REMEMBERED,
            IS_AUTHENTICATED,
            IS_IMPERSONATOR,
            IS_REMEMBERED,
            PUBLIC_ACCESS,
        ]
        .contains(&attribute)
    }

    fn supports_type(&self, _subject_type: &str) -> bool {
        true
    }
}
