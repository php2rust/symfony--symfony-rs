//! Symfony\Bridge\Doctrine\Validator\Constraints.
//!
//! Upstream: none

pub mod unique_entity;
pub mod unique_entity_validator;

pub use unique_entity::UniqueEntity;
pub use unique_entity_validator::UniqueEntityValidator;
