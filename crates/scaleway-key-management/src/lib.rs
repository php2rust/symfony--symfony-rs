//! Port of symfony/scaleway-key-management: a KMS client for Scaleway Key
//! Manager.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
mod scaleway_kms;
mod scaleway_kms_factory;

pub use scaleway_kms::ScalewayKms;
pub use scaleway_kms_factory::ScalewayKmsFactory;
