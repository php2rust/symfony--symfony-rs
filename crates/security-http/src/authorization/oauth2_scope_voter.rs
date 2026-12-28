//! Port of Symfony\Component\Security\Http\Authorization\OAuth2ScopeVoter.php:
//! grants access when the access token carries the `OAuth2` scopes an attribute
//! requires.
//!
//! An attribute lists the scopes it requires between parentheses, separated
//! by spaces: `OAUTH2_SCOPE(profile:read admin:manage)` requires both of
//! them. Requiring any of several scopes instead takes an expression that
//! checks each of them. The scopes the token was granted are read from the
//! attribute that `AccessTokenAuthenticator` fills in.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authorization/OAuth2ScopeVoter.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authorization::voter::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, CacheableVoterInterface, Vote, VoterInterface,
    add_reason,
};

use crate::authenticator::access_token_authenticator::SCOPE_ATTRIBUTE;

/// `OAuth2ScopeVoter::class`.
pub const OAUTH2_SCOPE_VOTER: &str =
    "Symfony\\Component\\Security\\Http\\Authorization\\OAuth2ScopeVoter";

/// `REQUIRED_SCOPES`: the key of `Vote::$extraData` under which a denying
/// vote lists the scopes the denied attributes require.
pub const REQUIRED_SCOPES: &str = "oauth2_required_scopes";

const ATTRIBUTE_PREFIX: &str = "OAUTH2_SCOPE(";

/// `\s` of PCRE.
pub(crate) fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')
}

/// `array_unique($scopes)`.
pub(crate) fn unique(scopes: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut unique: Vec<String> = Vec::new();
    for scope in scopes {
        if !unique.contains(&scope) {
            unique.push(scope);
        }
    }
    unique
}

/// `getRequiredScopes($attribute)`: the scopes an attribute requires, all
/// of which are required, or `None` when the attribute is not one of this
/// voter or lists no scope, so that an attribute of another voter is left
/// alone and a malformed one is abstained on rather than silently honored.
pub fn get_required_scopes(attribute: &str) -> Option<Vec<String>> {
    let scopes: Vec<String> = attribute
        .strip_prefix(ATTRIBUTE_PREFIX)?
        .strip_suffix(')')?
        .split(is_space)
        .filter(|scope| !scope.is_empty())
        .map(str::to_owned)
        .collect();

    (!scopes.is_empty()).then_some(scopes)
}

/// The scopes that an attribute value requires.
pub(crate) fn required_scopes_of(attribute: &Value) -> Option<Vec<String>> {
    match attribute {
        Value::String(attribute) => get_required_scopes(&attribute.to_string_lossy()),
        _ => None,
    }
}

/// `class OAuth2ScopeVoter implements CacheableVoterInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct OAuth2ScopeVoter;

impl OAuth2ScopeVoter {
    /// `getGrantedScopes($token)`.
    fn get_granted_scopes(token: &TokenRef) -> Result<Vec<String>, Error> {
        if !token.has_attribute(SCOPE_ATTRIBUTE) {
            return Ok(Vec::new());
        }

        Ok(match token.get_attribute(SCOPE_ATTRIBUTE)? {
            Value::Array(scopes) => strings(&scopes),
            _ => Vec::new(),
        })
    }
}

/// `array_filter($values, \is_string(...))`.
pub(crate) fn strings(values: &PhpArray) -> Vec<String> {
    values
        .iter()
        .filter_map(|(_, value)| match value {
            Value::String(value) => Some(value.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect()
}

impl VoterInterface for OAuth2ScopeVoter {
    fn vote(
        &self,
        token: &TokenRef,
        _subject: &Value,
        attributes: &[Value],
        mut vote: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        let mut result = ACCESS_ABSTAIN;
        let granted_scopes = Self::get_granted_scopes(token)?;
        let mut denied_scopes = Vec::new();
        let mut missing_scopes = Vec::new();

        for required_scopes in attributes.iter().filter_map(required_scopes_of) {
            result = ACCESS_DENIED;

            let missing: Vec<String> = required_scopes
                .iter()
                .filter(|scope| !granted_scopes.contains(scope))
                .cloned()
                .collect();
            if missing.is_empty() {
                add_reason(
                    &mut vote,
                    format!(
                        "The access token was granted {}.",
                        required_scopes.join(", ")
                    ),
                );

                return Ok(ACCESS_GRANTED);
            }

            denied_scopes.extend(required_scopes);
            missing_scopes.extend(missing);
        }

        if result == ACCESS_DENIED
            && let Some(vote) = vote
        {
            vote.add_reason(format!(
                "The access token was not granted {}.",
                unique(missing_scopes).join(", ")
            ));
            vote.extra_data.insert(
                REQUIRED_SCOPES,
                Value::Array(PhpArray::list(
                    unique(denied_scopes).into_iter().map(Value::from),
                )),
            );
        }

        Ok(result)
    }

    fn as_cacheable(&self) -> Option<&dyn CacheableVoterInterface> {
        Some(self)
    }

    fn name(&self) -> String {
        OAUTH2_SCOPE_VOTER.to_owned()
    }
}

impl CacheableVoterInterface for OAuth2ScopeVoter {
    fn supports_attribute(&self, attribute: &str) -> bool {
        attribute.starts_with(ATTRIBUTE_PREFIX)
    }

    fn supports_type(&self, _subject_type: &str) -> bool {
        true
    }
}
