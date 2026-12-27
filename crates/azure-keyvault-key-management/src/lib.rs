//! Port of symfony/azure-keyvault-key-management: a KMS client for Azure
//! Key Vault and Managed HSM.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

mod azure_key_vault;
mod azure_key_vault_factory;
mod client_credentials_token_provider;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
mod token_provider;

pub use azure_key_vault::AzureKeyVault;
pub use azure_key_vault_factory::AzureKeyVaultFactory;
pub use client_credentials_token_provider::ClientCredentialsTokenProvider;
pub use token_provider::TokenProviderInterface;
