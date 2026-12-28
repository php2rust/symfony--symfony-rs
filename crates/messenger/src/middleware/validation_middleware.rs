//! `ValidationMiddleware`: validates the message, with the groups of its
//! last `ValidationStamp`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/ValidationMiddleware.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_validator::constraints::group_sequence::GroupSequence;
use symfony_validator::groups::{Group, Groups};
use symfony_validator::validator::ValidatorInterface;

use super::{MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::exception::{Result, ValidationFailedException, ValidatorException};
use crate::stamp::ValidationStamp;

/// `ValidationMiddleware`.
pub struct ValidationMiddleware {
    validator: Arc<dyn ValidatorInterface>,
}

impl fmt::Debug for ValidationMiddleware {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ValidationMiddleware")
            .finish_non_exhaustive()
    }
}

impl ValidationMiddleware {
    /// `new ValidationMiddleware($validator)`.
    pub fn new(validator: Arc<dyn ValidatorInterface>) -> Self {
        Self { validator }
    }
}

/// `ValidationStamp::getGroups()` (`array|GroupSequence`) as the
/// validator's `$groups` argument.
fn groups(groups: &Value) -> Option<Groups> {
    match groups {
        Value::Array(array) => Some(Groups::List(
            array
                .iter()
                .filter_map(|(_, group)| group_of(group))
                .collect(),
        )),
        other => group_of(other).map(Groups::One),
    }
}

fn group_of(group: &Value) -> Option<Group> {
    match group {
        Value::Object(object) => object
            .downcast_ref::<GroupSequence>()
            .map(|sequence| Group::Sequence(sequence.clone())),
        other => other
            .to_php_string()
            .map(|name| Group::Name(name.to_string_lossy().into_owned())),
    }
}

impl MiddlewareInterface for ValidationMiddleware {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Messenger\\Middleware\\ValidationMiddleware".to_owned()
    }

    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let message = Arc::clone(envelope.get_message());
        let groups = envelope
            .last_of::<ValidationStamp>(ValidationStamp::CLASS)
            .and_then(|stamp| groups(stamp.get_groups()));

        let violations = self
            .validator
            .validate(&Value::Object(Arc::clone(&message)), None, groups)
            .map_err(ValidatorException::throwable)?;
        if !violations.is_empty() {
            return Err(
                ValidationFailedException::new(message, violations, Some(envelope))
                    .into_throwable(),
            );
        }

        stack.next().handle(envelope, stack)
    }
}
