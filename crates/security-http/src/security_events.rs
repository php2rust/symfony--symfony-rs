//! Port of Symfony\Component\Security\Http\SecurityEvents.php: the names
//! of the security-http events.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http SecurityEvents.php

/// `SecurityEvents::INTERACTIVE_LOGIN`: after a user logged in actively.
pub const INTERACTIVE_LOGIN: &str = "security.interactive_login";

/// `SecurityEvents::SWITCH_USER`: before a switch to another user and
/// before the exit from a switched user.
pub const SWITCH_USER: &str = "security.switch_user";

/// `SecurityEvents::ALIASES`: event classes and the names
/// `RegisterListenersPass` gives them.
pub const ALIASES: [(&str, &str); 2] = [
    (
        "Symfony\\Component\\Security\\Http\\Event\\InteractiveLoginEvent",
        INTERACTIVE_LOGIN,
    ),
    (
        "Symfony\\Component\\Security\\Http\\Event\\SwitchUserEvent",
        SWITCH_USER,
    ),
];
