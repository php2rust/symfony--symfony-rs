//! Port of Symfony\Component\Security\Core\User\ChainUserChecker.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core User/ChainUserChecker.php

use super::user_checker_interface::UserCheckerInterface;
use super::user_interface::UserRef;
use crate::authentication::token::TokenRef;
use crate::exception::Error;

/// `final class ChainUserChecker`.
pub struct ChainUserChecker {
    checkers: Vec<Box<dyn UserCheckerInterface>>,
}

impl ChainUserChecker {
    /// `new ChainUserChecker($checkers)`.
    pub fn new(checkers: Vec<Box<dyn UserCheckerInterface>>) -> Self {
        Self { checkers }
    }
}

impl UserCheckerInterface for ChainUserChecker {
    fn check_pre_auth(&self, user: &UserRef) -> Result<(), Error> {
        for checker in &self.checkers {
            checker.check_pre_auth(user)?;
        }
        Ok(())
    }

    fn check_post_auth(&self, user: &UserRef, token: Option<&TokenRef>) -> Result<(), Error> {
        for checker in &self.checkers {
            checker.check_post_auth(user, token)?;
        }
        Ok(())
    }
}
