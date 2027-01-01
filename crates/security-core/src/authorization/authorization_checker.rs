//! Port of Symfony\Component\Security\Core\Authorization\AuthorizationChecker.php
//! and its interfaces.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/AuthorizationChecker.php Authorization/AuthorizationCheckerInterface.php Authorization/UserAuthorizationCheckerInterface.php Authorization/GuestAuthorizationCheckerInterface.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::access_decision::{
    AccessDecision, add_nested_votes, is_deciding, pop_decision, push_decision,
};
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
use crate::user::user_interface::{USER_INTERFACE, user_of};

/// `interface AuthorizationCheckerInterface`.
pub trait AuthorizationCheckerInterface: Send + Sync {
    /// `isGranted($attribute, $subject, $accessDecision)`.
    fn is_granted(
        &self,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error>;

    /// `$checker instanceof UserAuthorizationCheckerInterface`: the
    /// checker as one, when it is.
    fn as_user_checker(&self) -> Option<&dyn UserAuthorizationCheckerInterface> {
        None
    }

    /// `$checker instanceof GuestAuthorizationCheckerInterface`: the
    /// checker as one, when it is.
    fn as_guest_checker(&self) -> Option<&dyn GuestAuthorizationCheckerInterface> {
        None
    }

    /// `get_debug_type($checker)`, for the error messages.
    fn debug_type(&self) -> &str {
        AUTHORIZATION_CHECKER_INTERFACE
    }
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

/// `interface GuestAuthorizationCheckerInterface extends
/// UserAuthorizationCheckerInterface`: `isGrantedForUser()` also takes no
/// user.
pub trait GuestAuthorizationCheckerInterface: UserAuthorizationCheckerInterface {
    /// `isGrantedForUser(?UserInterface $user, $attribute, $subject,
    /// $accessDecision)`. No user is a guest: the attribute is voted on with
    /// no user and no roles.
    fn is_granted_for_user_or_guest(
        &self,
        user: Option<&UserRef>,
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
            Some(token) => token,
            None => self
                .token_storage
                .get_token()?
                .filter(|token| token.get_user().is_some())
                .unwrap_or_else(NullToken::new_ref),
        };

        // `$accessDecision ??= end($this->accessDecisionStack) ?: new
        // AccessDecision()`: a nested call's votes go to the outer decision
        let nested = access_decision.is_none() && is_deciding();
        let mut own = AccessDecision::default();
        let access_decision = access_decision.unwrap_or(&mut own);
        push_decision(access_decision);
        let decided = self.access_decision_manager.decide(
            &token,
            std::slice::from_ref(attribute),
            subject,
            Some(&mut *access_decision),
        );
        pop_decision();
        let is_granted = decided?;
        access_decision.is_granted = is_granted;
        if nested {
            add_nested_votes(std::mem::take(&mut own.votes));
        }
        Ok(is_granted)
    }

    fn as_user_checker(&self) -> Option<&dyn UserAuthorizationCheckerInterface> {
        Some(self)
    }

    fn as_guest_checker(&self) -> Option<&dyn GuestAuthorizationCheckerInterface> {
        Some(self)
    }

    fn debug_type(&self) -> &'static str {
        "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationChecker"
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
        self.is_granted_for_user_or_guest(Some(user), attribute, subject, access_decision)
    }
}

impl GuestAuthorizationCheckerInterface for AuthorizationChecker {
    fn is_granted_for_user_or_guest(
        &self,
        user: Option<&UserRef>,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        let token = OfflineToken::new_ref(
            user.map_or_else(Vec::new, |user| user.get_roles()),
            user.cloned(),
        );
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

/// `AuthorizationCheckerInterface::class`.
pub const AUTHORIZATION_CHECKER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationCheckerInterface";

/// `UserAuthorizationCheckerInterface::class`.
pub const USER_AUTHORIZATION_CHECKER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\UserAuthorizationCheckerInterface";

/// `GuestAuthorizationCheckerInterface::class`.
pub const GUEST_AUTHORIZATION_CHECKER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\GuestAuthorizationCheckerInterface";

/// Any authorization checker as a PHP object (`$checker instanceof
/// AuthorizationCheckerInterface`), for code that keeps services as PHP
/// values (a container, a controller's service locator).
pub struct AuthorizationCheckerObject {
    class: String,
    checker: Arc<dyn AuthorizationCheckerInterface>,
}

impl std::fmt::Debug for AuthorizationCheckerObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthorizationCheckerObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl AuthorizationCheckerObject {
    /// `checker` as an object of `class`.
    #[must_use]
    pub fn value(
        class: impl Into<String>,
        checker: Arc<dyn AuthorizationCheckerInterface>,
    ) -> Value {
        Value::new_object(Self {
            class: class.into(),
            checker,
        })
    }
}

impl php2rs_compatibility_tools::value::PhpObject for AuthorizationCheckerObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(AUTHORIZATION_CHECKER_INTERFACE)
            || class.eq_ignore_ascii_case(&self.class)
            || (self.checker.as_user_checker().is_some()
                && class.eq_ignore_ascii_case(USER_AUTHORIZATION_CHECKER_INTERFACE))
            || (self.checker.as_guest_checker().is_some()
                && class.eq_ignore_ascii_case(GUEST_AUTHORIZATION_CHECKER_INTERFACE))
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = vec!["isGranted".to_owned()];
        if self.checker.as_user_checker().is_some() {
            methods.push("isGrantedForUser".to_owned());
        }
        methods
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let known = self.methods();
        let method = known
            .iter()
            .find(|known| known.eq_ignore_ascii_case(name))?;
        Some(call_checker(&self.class, &*self.checker, method, arguments))
    }
}

/// `isGranted($attribute, $subject)` and `isGrantedForUser($user,
/// $attribute, $subject)` of `checker`, an object of `class`, as PHP code
/// calls them.
///
/// # Errors
///
/// What the voters throw, and PHP's `TypeError` for a value that is not a
/// user.
pub fn call_checker(
    class: &str,
    checker: &dyn AuthorizationCheckerInterface,
    method: &str,
    arguments: &[Value],
) -> Result<Value, Thrown> {
    let argument = |index: usize| arguments.get(index).cloned().unwrap_or_default();
    let result = if method == "isGranted" {
        checker.is_granted(&argument(0), &argument(1), None)
    } else {
        let given = argument(0);
        let user = user_of(&given);
        let (attribute, subject) = (argument(1), argument(2));
        match (checker.as_guest_checker(), checker.as_user_checker(), &user) {
            (Some(checker), _, user) if user.is_some() || given.is_null() => {
                checker.is_granted_for_user_or_guest(user.as_ref(), &attribute, &subject, None)
            }
            (None, Some(checker), Some(user)) => {
                checker.is_granted_for_user(user, &attribute, &subject, None)
            }
            (guest, ..) => {
                let nullable = if guest.is_some() { "?" } else { "" };
                let message = format!(
                    "{class}::isGrantedForUser(): Argument #1 ($user) must be of type {nullable}{USER_INTERFACE}, {} given",
                    given.debug_type()
                );
                return Err(Thrown::new("TypeError", message, 0));
            }
        }
    };
    result.map(Value::Bool).map_err(|error| error.to_thrown())
}

/// What reads the authorization checker a PHP value holds: the code that
/// makes checker services registers it ([`register_authorization_checker_of`]).
pub type AuthorizationCheckerOf = fn(&Value) -> Option<Arc<dyn AuthorizationCheckerInterface>>;

static AUTHORIZATION_CHECKER_OF: std::sync::RwLock<Vec<AuthorizationCheckerOf>> =
    std::sync::RwLock::new(Vec::new());

/// Registers `of`, which [`authorization_checker_of`] asks.
pub fn register_authorization_checker_of(of: AuthorizationCheckerOf) {
    let mut readers = AUTHORIZATION_CHECKER_OF
        .write()
        .unwrap_or_else(PoisonError::into_inner);
    if !readers.iter().any(|r| std::ptr::fn_addr_eq(*r, of)) {
        readers.push(of);
    }
}

/// The authorization checker a PHP value holds: an
/// [`AuthorizationCheckerObject`], or what a registered reader gives.
pub fn authorization_checker_of(value: &Value) -> Option<Arc<dyn AuthorizationCheckerInterface>> {
    if let Some(object) = value
        .as_object()
        .and_then(|object| object.downcast_ref::<AuthorizationCheckerObject>())
    {
        return Some(Arc::clone(&object.checker));
    }
    AUTHORIZATION_CHECKER_OF
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find_map(|of| of(value))
}
