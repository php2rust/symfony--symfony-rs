//! Port of Symfony\Component\KeyManagement\Bridge\GoogleCloudKms\TokenProviderInterface.php:
//! an `OAuth2` access token for the scope of Cloud KMS.
//!
//! [`ServiceAccountTokenProvider`](crate::ServiceAccountTokenProvider)
//! does the case of a service account with a key file. For the metadata
//! server of Google Cloud or another flow, implement the trait.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/google-cloud-key-management TokenProviderInterface.php

pub use symfony_key_management::http::TokenProviderInterface;
