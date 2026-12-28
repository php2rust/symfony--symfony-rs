//! Port of Symfony\Component\Security\Http\OAuth2\ClientAuthentication\SelfSignedTlsClientAuth.php:
//! authenticates the client with a certificate that it signed itself (RFC
//! 8705, Section 2.2).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http OAuth2/ClientAuthentication/SelfSignedTlsClientAuth.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_security_core::Error;

use super::{ClientAuthenticationInterface, abstract_tls_client_auth};

/// `final class SelfSignedTlsClientAuth extends AbstractTlsClientAuth`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SelfSignedTlsClientAuth;

impl ClientAuthenticationInterface for SelfSignedTlsClientAuth {
    fn authenticate(
        &self,
        _client_id: &str,
        _token_endpoint: &str,
        options: PhpArray,
    ) -> Result<PhpArray, Error> {
        Ok(abstract_tls_client_auth::authenticate(options))
    }

    fn get_method(&self) -> &'static str {
        "self_signed_tls_client_auth"
    }
}
