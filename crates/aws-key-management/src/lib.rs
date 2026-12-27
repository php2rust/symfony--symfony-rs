//! Port of symfony/aws-key-management: a KMS client for AWS KMS.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

mod aws_kms;
mod aws_kms_factory;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;

pub use aws_kms::AwsKms;
pub use aws_kms_factory::AwsKmsFactory;
