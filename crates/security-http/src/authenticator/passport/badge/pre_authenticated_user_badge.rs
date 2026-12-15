//! Port of Symfony\Component\Security\Http\Authenticator\Passport\Badge\PreAuthenticatedUserBadge.php:
//! marks a passport whose user was authenticated before (by a proxy or a
//! client certificate), so the user checker's pre-auth check is skipped.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Passport/Badge/PreAuthenticatedUserBadge.php

use super::BadgeInterface;

/// `PreAuthenticatedUserBadge::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\PreAuthenticatedUserBadge";

/// `class PreAuthenticatedUserBadge implements BadgeInterface`.
#[derive(Debug, Default)]
pub struct PreAuthenticatedUserBadge;

impl BadgeInterface for PreAuthenticatedUserBadge {
    fn class(&self) -> &str {
        CLASS
    }

    fn is_resolved(&self) -> bool {
        true
    }
}
