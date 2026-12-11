//! The validator extension (`Extension/Validator`): validation of
//! submitted forms with symfony/validator.
//!
//! Upstream: none

pub mod constraints;
pub mod event_listener;
pub mod types;
pub mod validator_extension;
pub mod validator_type_guesser;
pub mod violation_mapper;
