//! Port of Symfony\Component\KeyManagement\Bridge\AzureKeyVault\TokenProviderInterface.php:
//! a bearer token for the REST API of Azure Key Vault.
//!
//! [`ClientCredentialsTokenProvider`](crate::ClientCredentialsTokenProvider)
//! does the usual case between servers. For a managed identity, a workload
//! identity or another flow, implement the trait. The audience depends on
//! the Azure cloud, and on whether the host is a vault or a Managed HSM.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/azure-keyvault-key-management TokenProviderInterface.php

pub use symfony_key_management::http::TokenProviderInterface;
