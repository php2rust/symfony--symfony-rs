//! The violation mapper of the validator extension
//! (`Extension/Validator/ViolationMapper`), with
//! `ViolationMapperInterface`.
//!
//! Upstream: symfony/form Extension/Validator/ViolationMapper/ViolationMapperInterface.php

pub mod mapping_rule;
pub mod relative_path;
#[expect(clippy::module_inception, reason = "upstream's ViolationMapper.php")]
pub mod violation_mapper;
pub mod violation_path;

pub use mapping_rule::MappingRule;
pub use relative_path::RelativePath;
use symfony_validator::constraint_violation_list::ViolationRef;
pub use violation_mapper::ViolationMapper;
pub use violation_path::{ViolationPath, ViolationPathIterator};

use crate::exception::Error;
use crate::form_interface::FormRef;

/// `ViolationMapperInterface`.
pub trait ViolationMapperInterface: Send + Sync {
    /// `mapViolation($violation, $form, $allowNonSynchronized)`: adds the
    /// violation as an error to the form it belongs to in the tree of
    /// `form`.
    ///
    /// # Errors
    ///
    /// `ErrorMappingException` for an `error_mapping` rule whose target
    /// does not exist, and what reading the forms throws.
    fn map_violation(
        &self,
        violation: &ViolationRef,
        form: &FormRef,
        allow_non_synchronized: bool,
    ) -> Result<(), Error>;
}
