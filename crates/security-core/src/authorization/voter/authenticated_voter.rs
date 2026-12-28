//! Port of Symfony\Component\Security\Core\Authorization\Voter\AuthenticatedVoter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/Voter/AuthenticatedVoter.php

use php2rs_compatibility_tools::value::Value;
use symfony_deprecation_contracts::trigger_deprecation;

use super::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, CacheableVoterInterface, Vote, VoterInterface,
    add_reason,
};
use crate::authentication::AuthenticationTrustResolverInterface;
use crate::authentication::token::switch_user_token::SWITCH_USER_TOKEN;
use crate::authentication::token::token_interface::{OFFLINE_TOKEN_INTERFACE, is_instance_of};
use crate::authentication::token::{TokenInterface, TokenRef};
use crate::exception::{Class, Error};

/// `AuthenticatedVoter::IS_AUTHENTICATED_VERY_RECENTLY`.
pub const IS_AUTHENTICATED_VERY_RECENTLY: &str = "IS_AUTHENTICATED_VERY_RECENTLY";
/// `AuthenticatedVoter::IS_AUTHENTICATED_RECENTLY`.
pub const IS_AUTHENTICATED_RECENTLY: &str = "IS_AUTHENTICATED_RECENTLY";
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

/// `AuthenticatedVoter::DENIAL_REASONS`, the most restrictive first: only
/// the reason of the strictest attribute that failed is reported.
const DENIAL_REASONS: [(&str, &str); 7] = [
    (
        IS_AUTHENTICATED_VERY_RECENTLY,
        "The user did not authenticate very recently.",
    ),
    (
        IS_AUTHENTICATED_RECENTLY,
        "The user is not authenticated recently enough.",
    ),
    (
        IS_AUTHENTICATED_FULLY,
        "The user is not fully authenticated.",
    ),
    (
        IS_AUTHENTICATED_REMEMBERED,
        "The user is neither fully authenticated nor remembered.",
    ),
    (IS_AUTHENTICATED, "The user is not authenticated."),
    (
        IS_IMPERSONATOR,
        "The user is not impersonating another user.",
    ),
    (IS_REMEMBERED, "The user is not remembered."),
];

/// `in_array($name, $attributes, true)`.
fn contains(attributes: &[Value], name: &str) -> bool {
    attributes
        .iter()
        .any(|attribute| matches!(attribute, Value::String(s) if s.as_bytes() == name.as_bytes()))
}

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

    /// The trust resolver's answer for one of the two recency attributes,
    /// or `None` when its class does not have the method.
    fn recency(&self, token: Option<&dyn TokenInterface>, attribute: &str) -> Option<bool> {
        let resolver = &self.authentication_trust_resolver;
        if attribute == IS_AUTHENTICATED_RECENTLY {
            resolver.is_authenticated_recently(token)
        } else {
            resolver.is_authenticated_very_recently(token)
        }
    }

    /// `canTellRecency($attribute)`: a new authentication only cures the
    /// denial when its recency can be read. Otherwise the user would be
    /// sent back to the login form after each authentication.
    fn can_tell_recency(&self, attribute: &str) -> bool {
        self.recency(None, attribute).is_some()
    }

    /// `isAuthenticatedRecently($token, $attribute)`.
    fn is_authenticated_recently(&self, token: &TokenRef, attribute: &str) -> bool {
        self.recency(Some(&**token), attribute).unwrap_or_else(|| {
            let method = if attribute == IS_AUTHENTICATED_RECENTLY {
                "isAuthenticatedRecently"
            } else {
                "isAuthenticatedVeryRecently"
            };
            trigger_deprecation(
                b"symfony/security-core",
                b"8.2",
                format!(
                    "Not implementing \"{}::{method}()\" is deprecated, the method will be added to the interface in 9.0; \"{attribute}\" is denied until then.",
                    self.authentication_trust_resolver.debug_type()
                )
                .as_bytes(),
            );
            false
        })
    }

    /// What the vote says about a denial.
    fn explain_denial(&self, token: &TokenRef, attributes: &[Value], vote: &mut Vote) {
        if let Some((_, reason)) = DENIAL_REASONS
            .iter()
            .find(|(denied, _)| contains(attributes, denied))
        {
            vote.add_reason(*reason);
        }

        let Some(attribute) = [
            IS_AUTHENTICATED_VERY_RECENTLY,
            IS_AUTHENTICATED_RECENTLY,
            IS_AUTHENTICATED_FULLY,
        ]
        .into_iter()
        .find(|attribute| contains(attributes, attribute)) else {
            return;
        };
        // a remembered user only has to prove their credentials again, while
        // anyone else has to log in
        let cures = if attribute == IS_AUTHENTICATED_FULLY {
            self.authentication_trust_resolver
                .is_remember_me(Some(&**token))
        } else {
            self.can_tell_recency(attribute)
        };
        if cures {
            vote.request_re_authentication(attribute);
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
                IS_AUTHENTICATED_VERY_RECENTLY,
                IS_AUTHENTICATED_RECENTLY,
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

            // a guest is never authenticated, while how an offline user
            // authenticated is unknown
            if is_instance_of(&**token, OFFLINE_TOKEN_INTERFACE) && token.get_user().is_some() {
                return Err(Error::new(
                    Class::InvalidArgument,
                    "Cannot decide on authentication attributes when an offline token is used.",
                ));
            }

            result = ACCESS_DENIED;

            // being full fledged is an invariant of the attribute, not part
            // of the strategy: a remember-me cookie is no proof that the
            // user still holds the credentials
            if (attribute == IS_AUTHENTICATED_RECENTLY
                || attribute == IS_AUTHENTICATED_VERY_RECENTLY)
                && resolver.is_full_fledged(token_ref)
                && self.is_authenticated_recently(token, attribute)
            {
                add_reason(
                    &mut vote,
                    if attribute == IS_AUTHENTICATED_RECENTLY {
                        "The user authenticated recently."
                    } else {
                        "The user authenticated very recently."
                    },
                );

                return Ok(ACCESS_GRANTED);
            }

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

        if result == ACCESS_DENIED
            && let Some(vote) = vote
        {
            self.explain_denial(token, attributes, vote);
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
            IS_AUTHENTICATED_VERY_RECENTLY,
            IS_AUTHENTICATED_RECENTLY,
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
