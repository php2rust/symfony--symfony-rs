//! Port of Symfony\Component\Security\Http\OAuth2\ClientAuthentication\AbstractTlsClientAuth.php:
//! authenticates the client with the certificate that it presents in the TLS
//! handshake (RFC 8705, Section 2).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http OAuth2/ClientAuthentication/AbstractTlsClientAuth.php

use php2rs_compatibility_tools::value::PhpArray;

/// `authenticate($clientId, $tokenEndpoint, $options)`: nothing is added to
/// the request. The provider reads the certificate from the handshake, and
/// the `client_id` names the registration it is checked against.
pub(super) const fn authenticate(options: PhpArray) -> PhpArray {
    options
}
