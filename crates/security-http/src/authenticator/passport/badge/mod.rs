//! Port of Symfony\Component\Security\Http\Authenticator\Passport\Badge\BadgeInterface.php:
//! the badges a passport carries. A badge is resolved once a listener
//! checked it; a passport whose badges are not all resolved does not
//! authenticate.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Passport/Badge/BadgeInterface.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

pub mod authentication_method_badge;
pub mod csrf_token_badge;
pub mod password_upgrade_badge;
pub mod pre_authenticated_user_badge;
pub mod remember_me_badge;
pub mod user_badge;

pub use authentication_method_badge::AuthenticationMethodBadge;
pub use csrf_token_badge::CsrfTokenBadge;
pub use password_upgrade_badge::PasswordUpgradeBadge;
pub use pre_authenticated_user_badge::PreAuthenticatedUserBadge;
pub use remember_me_badge::RememberMeBadge;
pub use user_badge::UserBadge;

/// `interface BadgeInterface`. A badge that a listener changes (marks
/// resolved, erases a secret) does so through `&self`: the passport and
/// its listeners share the badge object.
pub trait BadgeInterface: Any + Send + Sync + fmt::Debug {
    /// `$badge::class`.
    fn class(&self) -> &str;

    /// `isResolved()`: whether the badge was checked.
    fn is_resolved(&self) -> bool;
}

/// A badge, shared.
pub type BadgeRef = Arc<dyn BadgeInterface>;

/// The badge as the type `T`, when it is one.
pub fn downcast<T: BadgeInterface>(badge: &BadgeRef) -> Option<Arc<T>> {
    let any: Arc<dyn Any + Send + Sync> = badge.clone();
    any.downcast::<T>().ok()
}
