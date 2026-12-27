//! Port of symfony/kmip-key-management: a KMS client for servers that
//! speak the Key Management Interoperability Protocol (KMIP).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod kmip;
mod kmip_kms;
mod kmip_kms_factory;

pub use kmip_kms::{KmipKms, safe_key_id};
pub use kmip_kms_factory::KmipKmsFactory;
