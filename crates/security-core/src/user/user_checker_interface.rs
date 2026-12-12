//! Port of Symfony\Component\Security\Core\User\UserCheckerInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core User/UserCheckerInterface.php

use super::user_interface::UserRef;
use crate::authentication::token::TokenRef;
use crate::exception::Error;

/// `interface UserCheckerInterface`.
pub trait UserCheckerInterface: Send + Sync {
    /// `checkPreAuth($user)`.
    fn check_pre_auth(&self, user: &UserRef) -> Result<(), Error>;

    /// `checkPostAuth($user, $token)`.
    fn check_post_auth(&self, user: &UserRef, token: Option<&TokenRef>) -> Result<(), Error>;
}
