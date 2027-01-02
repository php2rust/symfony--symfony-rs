//! A voter of an application that is a PHP object: a class that implements
//! `VoterInterface`, whose methods the access decision manager calls by
//! name.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value, ops};

use super::voter_interface::{CacheableVoterInterface, Vote, VoterInterface};
use crate::authentication::token::TokenRef;
use crate::authentication::token::token_interface::{TOKEN_INTERFACE, token_of, token_value};
use crate::exception::Error;

/// `VoterInterface::class`.
pub const VOTER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\VoterInterface";
/// `CacheableVoterInterface::class`.
pub const CACHEABLE_VOTER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\CacheableVoterInterface";
/// `Vote::class`.
const VOTE: &str = "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\Vote";

/// An object that implements `VoterInterface`, as a voter.
#[derive(Debug)]
pub struct VoterObject(Object);

impl VoterObject {
    /// The voter that `value` holds, when its class implements
    /// `VoterInterface`.
    #[must_use]
    pub fn of(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        let is_voter = [VOTER_INTERFACE, CACHEABLE_VOTER_INTERFACE]
            .iter()
            .any(|interface| object.instance_of(interface));
        is_voter.then(|| Self(Arc::clone(object)))
    }

    fn call(&self, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        self.0.call_method(method, arguments).unwrap_or_else(|| {
            let message = format!("Call to undefined method {}::{method}()", self.0.class());
            Err(Thrown::new("Error", message, 0))
        })
    }

    /// A method of `CacheableVoterInterface`. An error gives `true`: the
    /// vote then tells it.
    fn supports(&self, method: &str, name: &str) -> bool {
        self.call(method, &[name.into()])
            .map_or(true, |supports| supports.is_truthy())
    }
}

impl VoterInterface for VoterObject {
    fn vote(
        &self,
        token: &TokenRef,
        subject: &Value,
        attributes: &[Value],
        vote: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        let object = vote.as_deref().cloned().map(VoteObject::shared);
        let result = self.call(
            "vote",
            &[
                token_value(token),
                subject.clone(),
                PhpArray::list(attributes.iter().cloned()).into(),
                object.as_ref().map_or(Value::Null, |object| {
                    Value::Object(Arc::clone(object) as Object)
                }),
            ],
        );
        if let (Some(vote), Some(object)) = (vote, object) {
            *vote = object.lock().clone();
        }
        let result = ops::to_int(&result.map_err(Error::thrown)?);
        Ok(i32::try_from(result).unwrap_or_default())
    }

    fn as_cacheable(&self) -> Option<&dyn CacheableVoterInterface> {
        self.0
            .instance_of(CACHEABLE_VOTER_INTERFACE)
            .then_some(self as &dyn CacheableVoterInterface)
    }

    fn name(&self) -> String {
        let text = self.0.to_php_string();
        text.map_or_else(
            || self.0.class().to_owned(),
            |text| text.to_string_lossy().into_owned(),
        )
    }
}

impl CacheableVoterInterface for VoterObject {
    fn supports_attribute(&self, attribute: &str) -> bool {
        self.supports("supportsAttribute", attribute)
    }

    fn supports_type(&self, subject_type: &str) -> bool {
        self.supports("supportsType", subject_type)
    }
}

/// Calls `vote()`, `supportsAttribute()` or `supportsType()` of a voter of
/// the class `class` by its name in PHP, as an application's own voter calls
/// the voter that it decorates.
///
/// # Errors
///
/// What the voter throws, and PHP's `TypeError` for a value that is not a
/// token.
pub fn call_voter(
    class: &str,
    voter: &dyn VoterInterface,
    method: &str,
    arguments: &[Value],
) -> Result<Value, Thrown> {
    let argument = |index: usize| arguments.get(index).cloned().unwrap_or_default();
    let given = argument(0);
    if method != "vote" {
        let name = ops::to_string(&given)?.to_string_lossy().into_owned();
        let supports = voter.as_cacheable().is_none_or(|voter| {
            if method == "supportsAttribute" {
                voter.supports_attribute(&name)
            } else {
                voter.supports_type(&name)
            }
        });
        return Ok(supports.into());
    }
    let token = token_of(&given).ok_or_else(|| {
        let message = format!(
            "{class}::vote(): Argument #1 ($token) must be of type {TOKEN_INTERFACE}, {} given",
            given.debug_type()
        );
        Thrown::new("TypeError", message, 0)
    })?;
    let attributes = argument(2).as_array().cloned().unwrap_or_default();
    let attributes: Vec<Value> = attributes.values().cloned().collect();
    let vote = argument(3);
    let object = vote
        .as_object()
        .and_then(|vote| vote.downcast_ref::<VoteObject>());
    // The voter writes in a copy: the lock is free while it votes.
    let mut vote = object.map(|object| object.lock().clone());
    let result = voter.vote(&token, &argument(1), &attributes, vote.as_mut());
    if let (Some(vote), Some(object)) = (vote, object) {
        *object.lock() = vote;
    }
    result
        .map(|result| i64::from(result).into())
        .map_err(|error| error.to_thrown())
}

/// The `$vote` that such a voter gets: a `Vote`.
#[derive(Debug)]
struct VoteObject(Mutex<Vote>);

/// A `Vote` as a value, which a voter writes in.
#[must_use]
pub fn vote_value(vote: Vote) -> Value {
    Value::Object(VoteObject::shared(vote))
}

impl VoteObject {
    fn shared(vote: Vote) -> Arc<Self> {
        Arc::new(Self(Mutex::new(vote)))
    }

    fn lock(&self) -> MutexGuard<'_, Vote> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl PhpObject for VoteObject {
    fn class(&self) -> &'static str {
        VOTE
    }

    fn properties(&self) -> PhpArray {
        let vote = self.lock();
        let mut properties = PhpArray::new();
        properties.insert("voter", Value::from(vote.voter.as_str()));
        properties.insert("result", Value::Int(vote.result.into()));
        let reasons = vote.reasons.iter().map(|reason| reason.as_str().into());
        properties.insert("reasons", Value::from(PhpArray::list(reasons)));
        properties.insert("extraData", Value::from(vote.extra_data.clone()));
        properties
    }

    /// `$vote->result = ...`, `$vote->reasons = ...` and
    /// `$vote->extraData = ...`, as the voter's code writes them.
    fn set_property(&self, name: &[u8], value: Value) -> Option<Result<(), Thrown>> {
        let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
        let mut vote = self.lock();
        match name {
            b"result" => {
                vote.result = i32::try_from(ops::to_int(&value)).unwrap_or_default();
            }
            b"reasons" => {
                vote.reasons = list(&value)
                    .values()
                    .filter_map(Value::to_php_string)
                    .map(|reason| reason.to_string_lossy().into_owned())
                    .collect();
            }
            b"extraData" => vote.extra_data = list(&value),
            _ => return None,
        }
        drop(vote);
        Some(Ok(()))
    }

    fn methods(&self) -> Vec<String> {
        ["addReason", "requestReAuthentication"]
            .map(str::to_owned)
            .into()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let text = || {
            let text = ops::to_string(arguments.first().unwrap_or(&Value::Null));
            text.map(|text| text.to_string_lossy().into_owned())
        };
        let add: fn(&mut Vote, String) = match name.to_ascii_lowercase().as_str() {
            "addreason" => |vote, reason| vote.add_reason(reason),
            "requestreauthentication" => |vote, attribute| {
                vote.request_re_authentication(attribute);
            },
            _ => return None,
        };
        Some(text().map(|text| {
            add(&mut self.lock(), text);
            Value::Null
        }))
    }
}
