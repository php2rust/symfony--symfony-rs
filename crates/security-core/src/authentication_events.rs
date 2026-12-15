//! Port of Symfony\Component\Security\Core\AuthenticationEvents.php: the
//! names of the authentication events.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core AuthenticationEvents.php

/// `AuthenticationEvents::AUTHENTICATION_SUCCESS`: after a user is
/// authenticated by one provider.
pub const AUTHENTICATION_SUCCESS: &str = "security.authentication.success";

/// `AuthenticationEvents::ALIASES`: event classes and the names
/// `RegisterListenersPass` gives them.
pub const ALIASES: [(&str, &str); 1] = [(
    "Symfony\\Component\\Security\\Core\\Event\\AuthenticationSuccessEvent",
    AUTHENTICATION_SUCCESS,
)];
