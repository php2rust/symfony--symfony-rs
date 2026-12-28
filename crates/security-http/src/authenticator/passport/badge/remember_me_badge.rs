//! Port of Symfony\Component\Security\Http\Authenticator\Passport\Badge\RememberMeBadge.php:
//! asks for a remember-me cookie after a successful login.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Passport/Badge/RememberMeBadge.php

use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::PhpArray;

use super::BadgeInterface;

/// `RememberMeBadge::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\RememberMeBadge";

/// `RememberMeBadge`.
#[derive(Debug, Default)]
pub struct RememberMeBadge {
    enabled: AtomicBool,
    /// `$parameters`.
    pub parameters: PhpArray,
}

impl RememberMeBadge {
    /// `new RememberMeBadge($parameters)`.
    pub fn new(parameters: PhpArray) -> Self {
        Self {
            enabled: AtomicBool::new(false),
            parameters,
        }
    }

    /// `enable()`.
    pub fn enable(&self) -> &Self {
        self.enabled.store(true, Ordering::Relaxed);
        self
    }

    /// `disable()`.
    pub fn disable(&self) -> &Self {
        self.enabled.store(false, Ordering::Relaxed);
        self
    }

    /// `isEnabled()`.
    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }
}

impl BadgeInterface for RememberMeBadge {
    fn class(&self) -> &str {
        CLASS
    }

    /// Remember me does not need to be explicitly resolved.
    fn is_resolved(&self) -> bool {
        true
    }
}
