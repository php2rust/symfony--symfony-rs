//! Port of Symfony\Component\Security\Core\Authorization\AuthorizationChecker.php
//! and its interfaces.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/AuthorizationChecker.php Authorization/AuthorizationCheckerInterface.php Authorization/UserAuthorizationCheckerInterface.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{PhpArray, Value};

use super::access_decision::AccessDecision;
use super::access_decision_manager::AccessDecisionManagerInterface;
use crate::authentication::token::abstract_token::{
    ABSTRACT_TOKEN, AbstractToken, AbstractTokenSubclass,
};
use crate::authentication::token::macros::token_php_object;
use crate::authentication::token::storage::TokenStorageInterface;
use crate::authentication::token::token_interface::OFFLINE_TOKEN_INTERFACE;
use crate::authentication::token::{NullToken, TokenRef};
use crate::exception::Error;
use crate::user::UserRef;

/// `interface AuthorizationCheckerInterface`.
pub trait AuthorizationCheckerInterface: Send + Sync {
    /// `isGranted($attribute, $subject, $accessDecision)`.
    fn is_granted(
        &self,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error>;
}

/// `interface UserAuthorizationCheckerInterface`.
pub trait UserAuthorizationCheckerInterface: Send + Sync {
    /// `isGrantedForUser($user, $attribute, $subject, $accessDecision)`.
    fn is_granted_for_user(
        &self,
        user: &UserRef,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error>;
}

/// `new class($user->getRoles()) extends AbstractToken implements
/// OfflineTokenInterface {}`.
#[derive(Debug)]
pub struct OfflineToken {
    base: AbstractToken,
}

impl OfflineToken {
    /// `new class($roles) extends AbstractToken implements
    /// OfflineTokenInterface {}`, shared.
    pub fn new_ref(roles: Vec<String>, user: Option<UserRef>) -> TokenRef {
        let token = Self {
            base: AbstractToken::new(roles),
        };
        if let Some(user) = user {
            token.base.set_user(user);
        }
        Arc::new(token)
    }
}

/// The anonymous class's name.
const OFFLINE_TOKEN: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\AbstractToken@anonymous";

impl AbstractTokenSubclass for OfflineToken {
    fn abstract_token(&self) -> &AbstractToken {
        &self.base
    }

    fn serialize_data(&self) -> PhpArray {
        self.base.serialize_data()
    }
}

token_php_object!(
    OfflineToken,
    OFFLINE_TOKEN,
    [ABSTRACT_TOKEN, OFFLINE_TOKEN_INTERFACE],
    false
);

/// `class AuthorizationChecker`.
pub struct AuthorizationChecker {
    token_stack: Mutex<Vec<TokenRef>>,
    token_storage: Arc<dyn TokenStorageInterface>,
    access_decision_manager: Arc<dyn AccessDecisionManagerInterface>,
}

impl AuthorizationChecker {
    /// `new AuthorizationChecker($tokenStorage, $accessDecisionManager)`.
    pub fn new(
        token_storage: Arc<dyn TokenStorageInterface>,
        access_decision_manager: Arc<dyn AccessDecisionManagerInterface>,
    ) -> Self {
        Self {
            token_stack: Mutex::new(Vec::new()),
            token_storage,
            access_decision_manager,
        }
    }
}

impl AuthorizationCheckerInterface for AuthorizationChecker {
    fn is_granted(
        &self,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        let stacked = self
            .token_stack
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .last()
            .cloned();
        let token = match stacked {
            Some(token) => Some(token),
            None => self.token_storage.get_token()?,
        };
        let token = token
            .filter(|token| token.get_user().is_some())
            .unwrap_or_else(NullToken::new_ref);

        let mut own = AccessDecision::default();
        let access_decision = access_decision.unwrap_or(&mut own);
        let is_granted = self.access_decision_manager.decide(
            &token,
            std::slice::from_ref(attribute),
            subject,
            Some(access_decision),
        )?;
        access_decision.is_granted = is_granted;
        Ok(is_granted)
    }
}

impl UserAuthorizationCheckerInterface for AuthorizationChecker {
    fn is_granted_for_user(
        &self,
        user: &UserRef,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        let token = OfflineToken::new_ref(user.get_roles(), Some(Arc::clone(user)));
        self.token_stack
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(token);

        let result = self.is_granted(attribute, subject, access_decision);
        self.token_stack
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop();
        result
    }
}
