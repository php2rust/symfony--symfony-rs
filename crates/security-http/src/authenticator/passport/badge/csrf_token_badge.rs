//! Port of Symfony\Component\Security\Http\Authenticator\Passport\Badge\CsrfTokenBadge.php:
//! the CSRF token of a login form, which `CsrfProtectionListener` checks.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Passport/Badge/CsrfTokenBadge.php

use std::sync::atomic::{AtomicBool, Ordering};

use super::BadgeInterface;

/// `CsrfTokenBadge::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\CsrfTokenBadge";

/// `CsrfTokenBadge`.
#[derive(Debug)]
pub struct CsrfTokenBadge {
    resolved: AtomicBool,
    csrf_token_id: String,
    csrf_token: Option<String>,
}

impl CsrfTokenBadge {
    /// `new CsrfTokenBadge($csrfTokenId, $csrfToken)`.
    pub fn new(csrf_token_id: impl Into<String>, csrf_token: Option<String>) -> Self {
        Self {
            resolved: AtomicBool::new(false),
            csrf_token_id: csrf_token_id.into(),
            csrf_token,
        }
    }

    /// `getCsrfTokenId()`.
    pub fn get_csrf_token_id(&self) -> &str {
        &self.csrf_token_id
    }

    /// `getCsrfToken()`.
    pub fn get_csrf_token(&self) -> Option<&str> {
        self.csrf_token.as_deref()
    }

    /// `markResolved()`: the token was checked.
    pub fn mark_resolved(&self) {
        self.resolved.store(true, Ordering::Relaxed);
    }
}

impl BadgeInterface for CsrfTokenBadge {
    fn class(&self) -> &str {
        CLASS
    }

    fn is_resolved(&self) -> bool {
        self.resolved.load(Ordering::Relaxed)
    }
}
