//! Port of Symfony\Component\Security\Http\Attribute\IsGrantedContext.php:
//! what a closure of `#[IsGranted]` (or of the `ClosureVoter`) gets.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Attribute/IsGrantedContext.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authentication::token::token_interface::token_value;
use symfony_security_core::authorization::AuthorizationCheckerInterface;
use symfony_security_core::authorization::voter::authenticated_voter::{
    IS_AUTHENTICATED, IS_AUTHENTICATED_FULLY, IS_AUTHENTICATED_RECENTLY,
    IS_AUTHENTICATED_VERY_RECENTLY, IS_IMPERSONATOR,
};
use symfony_security_core::exception::Error;
use symfony_security_core::user::UserRef;
use symfony_security_core::user::user_interface::user_value;

/// `IsGrantedContext::class`.
pub const IS_GRANTED_CONTEXT: &str =
    "Symfony\\Component\\Security\\Http\\Attribute\\IsGrantedContext";

/// `class IsGrantedContext implements AuthorizationCheckerInterface`.
pub struct IsGrantedContext {
    /// `$token`.
    pub token: TokenRef,
    /// `$user`.
    pub user: Option<UserRef>,
    authorization_checker: Arc<dyn AuthorizationCheckerInterface>,
}

impl IsGrantedContext {
    /// `new IsGrantedContext($token, $user, $authorizationChecker)`.
    pub fn new(
        token: TokenRef,
        user: Option<UserRef>,
        authorization_checker: Arc<dyn AuthorizationCheckerInterface>,
    ) -> Self {
        Self {
            token,
            user,
            authorization_checker,
        }
    }

    /// The context as a PHP object: the `ClosureVoter`'s
    /// `ContextFactory`.
    pub fn object(
        token: &TokenRef,
        user: Option<UserRef>,
        authorization_checker: Arc<dyn AuthorizationCheckerInterface>,
    ) -> Value {
        Value::new_object(Self::new(Arc::clone(token), user, authorization_checker))
    }

    /// `isGranted($attribute, $subject)`.
    ///
    /// # Errors
    ///
    /// The authorization checker's.
    pub fn is_granted(&self, attribute: &Value, subject: &Value) -> Result<bool, Error> {
        self.authorization_checker
            .is_granted(attribute, subject, None)
    }

    /// `isAuthenticated()`.
    ///
    /// # Errors
    ///
    /// The authorization checker's.
    pub fn is_authenticated(&self) -> Result<bool, Error> {
        self.is_granted(&Value::from(IS_AUTHENTICATED), &Value::Null)
    }

    /// `isAuthenticatedFully()`.
    ///
    /// # Errors
    ///
    /// The authorization checker's.
    pub fn is_authenticated_fully(&self) -> Result<bool, Error> {
        self.is_granted(&Value::from(IS_AUTHENTICATED_FULLY), &Value::Null)
    }

    /// `isAuthenticatedRecently()`.
    ///
    /// # Errors
    ///
    /// The authorization checker's.
    pub fn is_authenticated_recently(&self) -> Result<bool, Error> {
        self.is_granted(&Value::from(IS_AUTHENTICATED_RECENTLY), &Value::Null)
    }

    /// `isAuthenticatedVeryRecently()`.
    ///
    /// # Errors
    ///
    /// The authorization checker's.
    pub fn is_authenticated_very_recently(&self) -> Result<bool, Error> {
        self.is_granted(&Value::from(IS_AUTHENTICATED_VERY_RECENTLY), &Value::Null)
    }

    /// `isImpersonator()`.
    ///
    /// # Errors
    ///
    /// The authorization checker's.
    pub fn is_impersonator(&self) -> Result<bool, Error> {
        self.is_granted(&Value::from(IS_IMPERSONATOR), &Value::Null)
    }
}

impl AuthorizationCheckerInterface for IsGrantedContext {
    fn is_granted(
        &self,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut symfony_security_core::authorization::AccessDecision>,
    ) -> Result<bool, Error> {
        self.authorization_checker
            .is_granted(attribute, subject, access_decision)
    }
}

impl fmt::Debug for IsGrantedContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IsGrantedContext")
            .field("token", &self.token.class())
            .finish_non_exhaustive()
    }
}

impl php2rs_compatibility_tools::value::PhpObject for IsGrantedContext {
    fn class(&self) -> &str {
        IS_GRANTED_CONTEXT
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("token", token_value(&self.token));
        properties.insert("user", self.user.as_ref().map_or(Value::Null, user_value));
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case(
            "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationCheckerInterface",
        )
    }

    fn methods(&self) -> Vec<String> {
        [
            "isGranted",
            "isAuthenticated",
            "isAuthenticatedFully",
            "isAuthenticatedRecently",
            "isAuthenticatedVeryRecently",
            "isImpersonator",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let result = match name.to_ascii_lowercase().as_str() {
            "isgranted" => Self::is_granted(
                self,
                arguments.first().unwrap_or(&Value::Null),
                arguments.get(1).unwrap_or(&Value::Null),
            ),
            "isauthenticated" => self.is_authenticated(),
            "isauthenticatedfully" => self.is_authenticated_fully(),
            "isauthenticatedrecently" => self.is_authenticated_recently(),
            "isauthenticatedveryrecently" => self.is_authenticated_very_recently(),
            "isimpersonator" => self.is_impersonator(),
            _ => return None,
        };
        Some(result.map(Value::Bool).map_err(|e| e.to_thrown()))
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        match name {
            b"token" => Some(token_value(&self.token)),
            b"user" => Some(self.user.as_ref().map_or(Value::Null, user_value)),
            _ => None,
        }
    }
}
