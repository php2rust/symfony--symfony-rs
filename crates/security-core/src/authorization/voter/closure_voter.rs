//! Port of Symfony\Component\Security\Core\Authorization\Voter\ClosureVoter.php:
//! this voter allows using a closure as the attribute being voted on.
//!
//! A closure attribute is a `\Closure` object ([`php2rs_compatibility_tools::value::object::Closure`]).
//! PHP names a closure in the vote's reasons by reflection
//! (`(new \ReflectionFunction($attribute))->name`, such as
//! `{closure:App\Controller::admin():23}`). A Rust closure has no such
//! name: a program declares it with [`set_closure_name`], as reflection
//! metadata; a closure without one is named `{closure}`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/Voter/ClosureVoter.php

use std::sync::{Arc, LazyLock, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{PhpObject, Value};

use super::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, CacheableVoterInterface, Vote, VoterInterface,
    add_reason,
};
use crate::authentication::token::TokenRef;
use crate::authentication::token::storage::TokenStorageInterface;
use crate::authorization::nested_authorization_checker::NestedAuthorizationChecker;
use crate::authorization::token_authorization_checker::TokenChecks;
use crate::authorization::{AccessDecisionManagerInterface, AuthorizationCheckerInterface};
use crate::exception::Error;
use crate::user::UserRef;

/// `ClosureVoter::class`.
pub const CLOSURE_VOTER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\ClosureVoter";

/// The name of a closure that has no declared name.
const CLOSURE_NAME: &str = "{closure}";

/// A closure object, while it lives, and its declared name.
type ClosureName = (Weak<dyn PhpObject>, String);

/// The declared reflection names of closure objects.
static CLOSURE_NAMES: LazyLock<Mutex<Vec<ClosureName>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// Declares the name reflection gives the closure object `closure`
/// (`ReflectionFunction::$name`), used in the vote's reasons. A value
/// that is not an object is ignored.
pub fn set_closure_name(closure: &Value, name: impl Into<String>) {
    let Some(object) = closure.as_object() else {
        return;
    };
    let mut names = CLOSURE_NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    names.retain(|(weak, _)| weak.strong_count() > 0);
    let weak = Arc::downgrade(object);
    names.retain(|(other, _)| !Weak::ptr_eq(other, &weak));
    names.push((weak, name.into()));
}

/// `(new \ReflectionFunction($attribute))->name`.
fn closure_name(closure: &Value) -> String {
    let Some(object) = closure.as_object() else {
        return CLOSURE_NAME.to_owned();
    };
    let weak = Arc::downgrade(object);
    CLOSURE_NAMES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|(other, _)| Weak::ptr_eq(other, &weak))
        .map_or_else(|| CLOSURE_NAME.to_owned(), |(_, name)| name.clone())
}

/// `new IsGrantedContext($token, $token->getUser(),
/// $this->authorizationChecker)`: the class lives in symfony/security-http,
/// which gives this function.
pub type ContextFactory =
    fn(&TokenRef, Option<UserRef>, Arc<dyn AuthorizationCheckerInterface>) -> Value;

/// `final class ClosureVoter implements CacheableVoterInterface`.
pub struct ClosureVoter {
    authorization_checker: Arc<dyn AuthorizationCheckerInterface>,
    context: ContextFactory,
    token_checks: Option<TokenChecks>,
}

impl ClosureVoter {
    /// `new ClosureVoter($authorizationChecker)`; `context` makes the
    /// `IsGrantedContext` each closure gets.
    pub fn new(
        authorization_checker: Arc<dyn AuthorizationCheckerInterface>,
        context: ContextFactory,
    ) -> Self {
        Self {
            authorization_checker,
            context,
            token_checks: None,
        }
    }

    /// `new ClosureVoter(..., $accessDecisionManager, $tokenStorage)`: the
    /// checks a closure makes decide for the token that is voted on.
    /// Without a token storage every check asks the manager.
    #[must_use]
    pub fn deciding_for_the_token(
        mut self,
        access_decision_manager: Arc<dyn AccessDecisionManagerInterface>,
        token_storage: Option<Arc<dyn TokenStorageInterface>>,
    ) -> Self {
        self.token_checks = Some(TokenChecks {
            manager: access_decision_manager,
            storage: token_storage,
        });
        self
    }
}

impl VoterInterface for ClosureVoter {
    fn vote(
        &self,
        token: &TokenRef,
        subject: &Value,
        attributes: &[Value],
        mut vote: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        let mut failing_closures: Vec<String> = Vec::new();
        let mut result = ACCESS_ABSTAIN;
        let mut re_authentication_attribute = None;
        for attribute in attributes {
            let Some(closure) = attribute
                .as_object()
                .and_then(|object| object.downcast_ref::<Closure>())
            else {
                continue;
            };

            result = ACCESS_DENIED;
            let checker = Arc::clone(&self.authorization_checker);
            let checker = Arc::new(NestedAuthorizationChecker::new(match &self.token_checks {
                Some(token_checks) => token_checks.checker(token, checker),
                None => checker,
            }));
            let context = (self.context)(
                token,
                token.get_user(),
                Arc::clone(&checker) as Arc<dyn AuthorizationCheckerInterface>,
            );
            let granted = closure
                .call(&[context, subject.clone()])
                .map(|granted| granted.is_truthy());
            if let Some(vote) = &mut vote {
                checker.report(vote, granted.as_ref().ok().copied());
            }
            if granted? {
                add_reason(
                    &mut vote,
                    format!("Closure {} returned true.", closure_name(attribute)),
                );

                return Ok(ACCESS_GRANTED);
            }

            failing_closures.push(closure_name(attribute));
            if re_authentication_attribute.is_none() {
                re_authentication_attribute = checker.re_authentication_attribute();
            }
        }

        if !failing_closures.is_empty() {
            add_reason(
                &mut vote,
                format!(
                    "Closure{} {} returned false.",
                    if 1 < failing_closures.len() { "s" } else { "" },
                    failing_closures.join(", ")
                ),
            );
        }

        if let (Some(vote), Some(attribute)) = (vote, re_authentication_attribute) {
            vote.request_re_authentication(attribute);
        }

        Ok(result)
    }

    fn as_cacheable(&self) -> Option<&dyn CacheableVoterInterface> {
        Some(self)
    }

    fn name(&self) -> String {
        CLOSURE_VOTER.to_owned()
    }
}

impl CacheableVoterInterface for ClosureVoter {
    fn supports_attribute(&self, _attribute: &str) -> bool {
        false
    }

    fn supports_type(&self, _subject_type: &str) -> bool {
        true
    }
}
