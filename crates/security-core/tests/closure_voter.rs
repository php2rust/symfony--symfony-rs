//! What a closure attribute throws. Not an upstream test.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::object::Closure;
use php_value::{Thrown, Value};
use symfony_security_core::authentication::token::NullToken;
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::authorization::authorization_checker::AuthorizationCheckerInterface;
use symfony_security_core::authorization::voter::VoterInterface;
use symfony_security_core::authorization::voter::closure_voter::ClosureVoter;
use symfony_security_core::exception::Error;

/// A checker that grants nothing.
struct Refuses;

impl AuthorizationCheckerInterface for Refuses {
    fn is_granted(
        &self,
        _: &Value,
        _: &Value,
        _: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        Ok(false)
    }
}

#[test]
fn what_a_closure_throws_is_passed_on() {
    let voter = ClosureVoter::new(Arc::new(Refuses), |_, _, _| Value::Null);
    let closure =
        Closure::throwing_object(|_| Err(Thrown::new("DomainException", "from the closure", 5)));

    let error = voter
        .vote(&NullToken::new_ref(), &Value::Null, &[closure], None)
        .unwrap_err();

    assert_eq!(
        Thrown::new("DomainException", "from the closure", 5),
        error.to_thrown()
    );
}
