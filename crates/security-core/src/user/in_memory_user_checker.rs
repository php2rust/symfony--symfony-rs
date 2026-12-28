//! Port of Symfony\Component\Security\Core\User\InMemoryUserChecker.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core User/InMemoryUserChecker.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpObject;

use super::in_memory_user::InMemoryUser;
use super::user_checker_interface::UserCheckerInterface;
use super::user_interface::UserRef;
use crate::authentication::token::TokenRef;
use crate::exception::{Class, Error};

/// `class InMemoryUserChecker`.
#[derive(Debug, Default, Clone, Copy)]
pub struct InMemoryUserChecker;

impl UserCheckerInterface for InMemoryUserChecker {
    fn check_pre_auth(&self, user: &UserRef) -> Result<(), Error> {
        let Some(in_memory) = (&**user as &dyn PhpObject).downcast_ref::<InMemoryUser>() else {
            return Ok(());
        };

        if !in_memory.is_enabled() {
            let mut ex = Error::new(Class::Disabled, "User account is disabled.");
            ex.user = Some(Arc::clone(user));
            return Err(ex);
        }
        Ok(())
    }

    fn check_post_auth(&self, _user: &UserRef, _token: Option<&TokenRef>) -> Result<(), Error> {
        Ok(())
    }
}
