//! Port of symfony/hashicorp-vault-key-management: a KMS client for the
//! Transit secret engine of `HashiCorp` Vault.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

mod kubernetes_auth_token_provider;
mod static_token_provider;
mod token_provider;
mod transit_kms;
mod transit_kms_factory;

pub use kubernetes_auth_token_provider::KubernetesAuthTokenProvider;
pub use static_token_provider::StaticTokenProvider;
pub use token_provider::TokenProviderInterface;
pub use transit_kms::TransitKms;
pub use transit_kms_factory::TransitKmsFactory;
