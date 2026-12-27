//! Port of Symfony\Component\Security\Http\Exception\OidcSessionEndedException.php:
//! the reason a login is deauthenticated when a back-channel logout ended
//! its OIDC provider session.
//!
//! The session is not invalidated, as it can hold the logins of other
//! firewalls. An application that wants it invalidated, as a front-channel
//! logout does by default, does it from a `TokenDeauthenticatedEvent`
//! listener.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Exception/OidcSessionEndedException.php

use symfony_security_core::Error;
use symfony_security_core::exception::Class;

use crate::login_link::exception::subclass;

/// `OidcSessionEndedException::class`.
pub const OIDC_SESSION_ENDED_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Http\\Exception\\OidcSessionEndedException";

/// `new OidcSessionEndedException($message)`.
pub fn oidc_session_ended(message: &str) -> Error {
    subclass(
        OIDC_SESSION_ENDED_EXCEPTION,
        Class::Authentication,
        &[],
        Some("The OIDC provider ended the session this login belongs to."),
        message,
        None,
    )
}
