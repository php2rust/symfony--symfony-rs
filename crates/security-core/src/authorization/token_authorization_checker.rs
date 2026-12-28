//! Port of Symfony\Component\Security\Core\Authorization\TokenAuthorizationChecker.php:
//! decides for the given token, whatever the token storage holds.
//!
//! The checks of the token the authorization checker decides for still go
//! through it, so that its decorators apply.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/TokenAuthorizationChecker.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use super::access_decision::AccessDecision;
use super::access_decision_manager::AccessDecisionManagerInterface;
use super::authorization_checker::{
    AuthorizationCheckerInterface, GuestAuthorizationCheckerInterface,
    UserAuthorizationCheckerInterface,
};
use crate::authentication::token::TokenRef;
use crate::authentication::token::null_token::NULL_TOKEN;
use crate::authentication::token::storage::TokenStorageInterface;
use crate::authentication::token::token_interface::is_instance_of;
use crate::exception::Error;
use crate::user::UserRef;

/// `TokenAuthorizationChecker::class`.
pub const TOKEN_AUTHORIZATION_CHECKER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\TokenAuthorizationChecker";

/// `$accessDecisionManager` and `$tokenStorage` of a voter: what its
/// nested checks need to decide for the token that is voted on.
#[derive(Clone)]
pub(crate) struct TokenChecks {
    pub manager: Arc<dyn AccessDecisionManagerInterface>,
    pub storage: Option<Arc<dyn TokenStorageInterface>>,
}

impl TokenChecks {
    /// `new TokenAuthorizationChecker($token, $this->accessDecisionManager,
    /// $authorizationChecker, $this->tokenStorage)`.
    pub fn checker(
        &self,
        token: &TokenRef,
        authorization_checker: Arc<dyn AuthorizationCheckerInterface>,
    ) -> Arc<dyn AuthorizationCheckerInterface> {
        Arc::new(TokenAuthorizationChecker::new(
            Arc::clone(token),
            Arc::clone(&self.manager),
            authorization_checker,
            self.storage.clone(),
        ))
    }
}

/// `final class TokenAuthorizationChecker implements
/// AuthorizationCheckerInterface, GuestAuthorizationCheckerInterface`.
pub struct TokenAuthorizationChecker {
    token: TokenRef,
    access_decision_manager: Arc<dyn AccessDecisionManagerInterface>,
    authorization_checker: Arc<dyn AuthorizationCheckerInterface>,
    token_storage: Option<Arc<dyn TokenStorageInterface>>,
}

impl TokenAuthorizationChecker {
    /// `new TokenAuthorizationChecker($token, $accessDecisionManager,
    /// $authorizationChecker, $tokenStorage)`.
    pub fn new(
        token: TokenRef,
        access_decision_manager: Arc<dyn AccessDecisionManagerInterface>,
        authorization_checker: Arc<dyn AuthorizationCheckerInterface>,
        token_storage: Option<Arc<dyn TokenStorageInterface>>,
    ) -> Self {
        Self {
            token,
            access_decision_manager,
            authorization_checker,
            token_storage,
        }
    }

    /// Whether the authorization checker decides for this token too.
    fn is_current_token(&self, storage: &dyn TokenStorageInterface) -> Result<bool, Error> {
        let current = storage.get_token()?;
        if current
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(current, &self.token))
        {
            return Ok(true);
        }

        // the authorization checker decides for a NullToken when the
        // storage holds no token with a user
        Ok(is_instance_of(&*self.token, NULL_TOKEN)
            && current.is_none_or(|current| current.get_user().is_none()))
    }
}

impl AuthorizationCheckerInterface for TokenAuthorizationChecker {
    fn is_granted(
        &self,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        if let Some(storage) = &self.token_storage
            && self.is_current_token(&**storage)?
        {
            return self
                .authorization_checker
                .is_granted(attribute, subject, access_decision);
        }

        self.access_decision_manager.decide(
            &self.token,
            std::slice::from_ref(attribute),
            subject,
            access_decision,
        )
    }

    fn as_user_checker(&self) -> Option<&dyn UserAuthorizationCheckerInterface> {
        Some(self)
    }

    fn as_guest_checker(&self) -> Option<&dyn GuestAuthorizationCheckerInterface> {
        Some(self)
    }

    fn debug_type(&self) -> &'static str {
        TOKEN_AUTHORIZATION_CHECKER
    }
}

impl UserAuthorizationCheckerInterface for TokenAuthorizationChecker {
    fn is_granted_for_user(
        &self,
        user: &UserRef,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        self.is_granted_for_user_or_guest(Some(user), attribute, subject, access_decision)
    }
}

impl GuestAuthorizationCheckerInterface for TokenAuthorizationChecker {
    fn is_granted_for_user_or_guest(
        &self,
        user: Option<&UserRef>,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        guest_checker(&*self.authorization_checker)?.is_granted_for_user_or_guest(
            user,
            attribute,
            subject,
            access_decision,
        )
    }
}

/// `$this->authorizationChecker`, that must be a
/// `GuestAuthorizationCheckerInterface`.
pub(crate) fn guest_checker(
    checker: &dyn AuthorizationCheckerInterface,
) -> Result<&dyn GuestAuthorizationCheckerInterface, Error> {
    checker.as_guest_checker().ok_or_else(|| {
        Error::php(
            "LogicException",
            format!(
                "\"{}\" cannot check the access of another user.",
                checker.debug_type()
            ),
        )
    })
}
