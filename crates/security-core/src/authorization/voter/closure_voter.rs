//! Port of Symfony\Component\Security\Core\Authorization\Voter\ClosureVoter.php:
//! this voter allows using a closure as the attribute being voted on.
//!
//! A closure attribute is a `\Closure` object ([`php_value::object::Closure`]).
//! PHP names a closure in the vote's reasons by reflection
//! (`{closure:...}`); a Rust closure has no such name, so its reasons use
//! `{closure}`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/Voter/ClosureVoter.php

use std::sync::Arc;

use php_value::Value;
use php_value::object::Closure;

use super::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, CacheableVoterInterface, Vote, VoterInterface,
    add_reason,
};
use crate::authentication::token::TokenRef;
use crate::authorization::AuthorizationCheckerInterface;
use crate::exception::Error;
use crate::user::UserRef;

/// `ClosureVoter::class`.
pub const CLOSURE_VOTER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\ClosureVoter";

/// The name a closure has in the vote's reasons.
const CLOSURE_NAME: &str = "{closure}";

/// `new IsGrantedContext($token, $token->getUser(),
/// $this->authorizationChecker)`: the class lives in symfony/security-http,
/// which gives this function.
pub type ContextFactory =
    fn(&TokenRef, Option<UserRef>, Arc<dyn AuthorizationCheckerInterface>) -> Value;

/// `final class ClosureVoter implements CacheableVoterInterface`.
pub struct ClosureVoter {
    authorization_checker: Arc<dyn AuthorizationCheckerInterface>,
    context: ContextFactory,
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
        }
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
        let context = (self.context)(
            token,
            token.get_user(),
            Arc::clone(&self.authorization_checker),
        );
        let mut failing_closures: Vec<&str> = Vec::new();
        let mut result = ACCESS_ABSTAIN;
        for attribute in attributes {
            let Some(closure) = attribute
                .as_object()
                .and_then(|object| object.downcast_ref::<Closure>())
            else {
                continue;
            };

            result = ACCESS_DENIED;
            if closure
                .call(&[context.clone(), subject.clone()])
                .is_truthy()
            {
                add_reason(&mut vote, format!("Closure {CLOSURE_NAME} returned true."));

                return Ok(ACCESS_GRANTED);
            }

            failing_closures.push(CLOSURE_NAME);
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
