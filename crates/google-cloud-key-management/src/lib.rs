//! Port of symfony/google-cloud-key-management: a KMS client for Google
//! Cloud KMS.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
mod google_cloud_kms;
mod google_cloud_kms_factory;
mod service_account_token_provider;
mod token_provider;

pub use google_cloud_kms::GoogleCloudKms;
pub use google_cloud_kms_factory::GoogleCloudKmsFactory;
pub use service_account_token_provider::ServiceAccountTokenProvider;
pub use token_provider::TokenProviderInterface;
