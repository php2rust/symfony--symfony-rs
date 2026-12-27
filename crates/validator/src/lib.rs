//! Port of the symfony/validator component: constraints, their
//! validators, and the execution context that collects violations.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod attribute;
#[cfg(feature = "dependency-injection")]
pub mod bundle;
#[cfg(feature = "dependency-injection")]
pub mod cache_warmer;
#[cfg(feature = "console")]
pub mod command;
#[cfg(feature = "console")]
pub mod console_input;
#[cfg(feature = "console")]
pub mod console_question;
pub mod constraint;
pub mod constraint_validator;
pub mod constraint_validator_factory;
pub mod constraint_violation;
pub mod constraint_violation_list;
pub mod constraints;
#[cfg(feature = "dependency-injection")]
pub mod container_constraint_validator_factory;
pub mod context;
#[cfg(feature = "data-collector")]
pub mod data_collector;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod exception;
pub mod groups;
#[cfg(feature = "http-kernel")]
pub mod http_kernel;
pub mod mapping;
pub mod object_initializer_interface;
pub mod php;
pub mod test;
pub mod translations;
pub mod util;
pub mod validation;
pub mod validator;
pub mod validator_builder;
pub mod violation;

pub use constraint::{Constraint, ConstraintBase, ConstraintRef, DEFAULT_GROUP};
pub use constraint_violation::{ConstraintViolation, Message};
pub use constraint_violation_list::{ConstraintViolationList, ViolationRef};
pub use exception::{Class, Error};
pub use validator_builder::ValidatorBuilder;
