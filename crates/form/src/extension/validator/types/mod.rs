//! The type extensions of the validator extension
//! (`Extension/Validator/Type`).
//!
//! Upstream: none

pub mod base_validator_extension;
pub mod bounds_type_validator_extension;
pub mod form_type_validator_extension;
pub mod repeated_type_validator_extension;
pub mod submit_type_validator_extension;
pub mod upload_validator_extension;

pub use bounds_type_validator_extension::BoundsTypeValidatorExtension;
pub use form_type_validator_extension::FormTypeValidatorExtension;
pub use repeated_type_validator_extension::RepeatedTypeValidatorExtension;
pub use submit_type_validator_extension::SubmitTypeValidatorExtension;
pub use upload_validator_extension::UploadValidatorExtension;
