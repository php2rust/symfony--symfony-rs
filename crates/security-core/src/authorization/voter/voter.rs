//! Port of Symfony\Component\Security\Core\Authorization\Voter\Voter.php.
//!
//! A voter class implements [`Voter`] and gets `vote()` from [`vote`];
//! its `VoterInterface` implementation calls it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/Voter/Voter.php

use php2rs_compatibility_tools::value::Value;

use super::voter_interface::{ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, Vote};
use crate::authentication::token::TokenRef;
use crate::exception::{Class, Error};

/// `abstract class Voter`.
pub trait Voter: Send + Sync {
    /// `supports($attribute, $subject)`.
    fn supports(&self, attribute: &Value, subject: &Value) -> Result<bool, Error>;

    /// `voteOnAttribute($attribute, $subject, $token, $vote)`.
    fn vote_on_attribute(
        &self,
        attribute: &Value,
        subject: &Value,
        token: &TokenRef,
        vote: Option<&mut Vote>,
    ) -> Result<bool, Error>;

    /// `supportsAttribute($attribute)`.
    fn supports_attribute(&self, _attribute: &str) -> bool {
        true
    }

    /// `supportsType($subjectType)`.
    fn supports_type(&self, _subject_type: &str) -> bool {
        true
    }
}

/// `Voter::vote($token, $subject, $attributes, $vote)`.
pub fn vote<V: Voter + ?Sized>(
    voter: &V,
    token: &TokenRef,
    subject: &Value,
    attributes: &[Value],
    mut vote: Option<&mut Vote>,
) -> Result<i32, Error> {
    // abstain vote by default in case none of the attributes are supported
    let mut vote_result = ACCESS_ABSTAIN;

    for attribute in attributes {
        match voter.supports(attribute, subject) {
            Ok(true) => {}
            Ok(false) => continue,
            Err(e)
                if matches!(&e.class, Class::Php(thrown) if thrown.class == "TypeError")
                    && e.message.contains("::supports(): Argument #1 (")
                    // else a call that supports() made threw it
                    && string_attribute(attribute, "", "").is_err() =>
            {
                continue;
            }
            Err(e) => return Err(e),
        }

        // as soon as at least one attribute is supported, default is to deny access
        vote_result = ACCESS_DENIED;

        if let Some(vote) = vote.as_deref_mut() {
            vote.result = vote_result;
        }

        if voter.vote_on_attribute(attribute, subject, token, vote.as_deref_mut())? {
            // grant access as soon as at least one attribute returns a positive response
            if let Some(vote) = vote.as_deref_mut() {
                vote.result = ACCESS_GRANTED;
            }

            return Ok(ACCESS_GRANTED);
        }
    }

    if let Some(vote) = vote {
        vote.result = vote_result;
    }

    Ok(vote_result)
}

/// A `string $attribute` parameter of `$class::$method()`: PHP's coercion
/// of an int, float or `\Stringable` attribute, or its `TypeError`.
pub fn string_attribute(attribute: &Value, class: &str, method: &str) -> Result<String, Error> {
    match attribute {
        Value::String(s) => Ok(s.to_string_lossy().into_owned()),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
            php2rs_compatibility_tools::value::ops::to_string(attribute)
                .map(|s| s.to_string_lossy().into_owned())
                .map_err(Error::thrown)
        }
        Value::Object(object) if object.is_stringable() => {
            php2rs_compatibility_tools::value::ops::to_string(attribute)
                .map(|s| s.to_string_lossy().into_owned())
                .map_err(Error::thrown)
        }
        _ => Err(Error::php(
            "TypeError",
            format!(
                "{class}::{method}(): Argument #1 ($attribute) must be of type string, {} given",
                attribute.debug_type()
            ),
        )),
    }
}
