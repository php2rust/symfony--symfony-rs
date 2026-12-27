//! Port of Symfony\Component\KeyManagement\Bridge\HashiCorpVault\TokenProviderInterface.php:
//! a Vault token for the Transit engine.
//!
//! [`StaticTokenProvider`](crate::StaticTokenProvider) holds a token that
//! the application has, [`KubernetesAuthTokenProvider`](crate::KubernetesAuthTokenProvider)
//! logs in with the token of the pod's service account. For another
//! authentication method, implement the trait.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/hashicorp-vault-key-management TokenProviderInterface.php

pub use symfony_key_management::http::TokenProviderInterface;
