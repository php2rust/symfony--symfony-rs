//! Port of Symfony\Component\Security\Core\Tests\Authorization\Voter\ExpressionVoterTest.php.
//!
//! Upstream: symfony/security-core Tests/Authorization/Voter/ExpressionVoterTest.php

use std::sync::{Arc, Mutex};

use php_value::{PhpArray, PhpObject, Value};
use rstest::rstest;
use symfony_expression_language::expression::Expression;
use symfony_expression_language::syntax_error::Error as ExpressionError;
use symfony_security_core::authentication::token::{NullToken, TokenRef};
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::authorization::authorization_checker::{
    AuthorizationCheckerInterface, AuthorizationCheckerObject,
};
use symfony_security_core::authorization::expression_language::{Evaluate, expression_language};
use symfony_security_core::authorization::voter::VoterInterface;
use symfony_security_core::authorization::voter::expression_voter::ExpressionVoter;
use symfony_security_core::authorization::voter::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED,
};
use symfony_security_core::exception::Error;

use crate::voter_test::{ExpectOnce, get_token_with_role_names};

/// `createMock(ExpressionLanguage::class)` whose `evaluate()` returns
/// `true` (once).
#[derive(Default)]
struct MockExpressionLanguage {
    calls: Mutex<usize>,
}

impl Evaluate for MockExpressionLanguage {
    fn evaluate(&self, _: &Expression, _: &PhpArray) -> Result<Value, ExpressionError> {
        *self.calls.lock().unwrap() += 1;
        Ok(Value::Bool(true))
    }
}

/// The mocked `evaluate()`, checked to be called once.
struct EvaluatedOnce(Arc<MockExpressionLanguage>);

impl Drop for EvaluatedOnce {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert_eq!(1, *self.0.calls.lock().unwrap(), "evaluate() called once");
        }
    }
}

/// `createStub(AuthorizationCheckerInterface::class)`: `isGranted()`
/// returns `false`.
struct StubAuthorizationChecker;

impl AuthorizationCheckerInterface for StubAuthorizationChecker {
    fn is_granted(
        &self,
        _: &Value,
        _: &Value,
        _: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        Ok(false)
    }
}

/// `createStub(AuthenticationTrustResolverInterface::class)`.
#[derive(Debug)]
struct StubTrustResolver;

impl PhpObject for StubTrustResolver {
    fn class(&self) -> &'static str {
        "MockObject_AuthenticationTrustResolverInterface"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\')
            == "Symfony\\Component\\Security\\Core\\Authentication\\AuthenticationTrustResolverInterface"
    }
}

/// `createExpressionLanguage($expressionLanguageExpectsEvaluate)`.
fn create_expression_language(
    expects_evaluate: bool,
) -> (Arc<dyn Evaluate>, Option<EvaluatedOnce>) {
    if expects_evaluate {
        let mock = Arc::new(MockExpressionLanguage::default());
        let once = EvaluatedOnce(Arc::clone(&mock));
        return (mock, Some(once));
    }
    (Arc::new(expression_language(None, &[]).unwrap()), None)
}

/// `getTokenWithRoleNames($roles, $tokenExpectsGetRoles)`.
fn get_token(roles: &[&str], expects_get_roles: bool) -> (TokenRef, Option<ExpectOnce>) {
    if expects_get_roles {
        let (token, once) = get_token_with_role_names(roles);
        return (token, Some(once));
    }
    (Arc::new(NullToken), None)
}

/// `createExpression()`.
fn create_expression() -> Value {
    Expression::object(r#"is_granted("ROLE_ADMIN") or is_granted("ROLE_MANAGER")"#)
}

#[rstest]
#[case::no_attributes(&[], vec![], ACCESS_ABSTAIN, false, false)]
#[case::no_expression(&[], vec![Value::from("FOO")], ACCESS_ABSTAIN, false, false)]
#[case::false_expression(&[], vec![create_expression()], ACCESS_DENIED, true, false)]
#[case::two_expressions(
    &["ROLE_FOO"],
    vec![create_expression(), create_expression()],
    ACCESS_GRANTED,
    true,
    true
)]
#[case::true_expression(
    &["ROLE_BAR", "ROLE_FOO"],
    vec![create_expression()],
    ACCESS_GRANTED,
    true,
    true
)]
fn testVoteWithTokenThatReturnsRoleNames(
    #[case] roles: &[&str],
    #[case] attributes: Vec<Value>,
    #[case] expected: i32,
    #[case] token_expects_get_roles: bool,
    #[case] expression_language_expects_evaluate: bool,
) {
    let (expression_language, _evaluated) =
        create_expression_language(expression_language_expects_evaluate);
    let voter = ExpressionVoter::new(
        expression_language,
        Some(Value::new_object(StubTrustResolver)),
        AuthorizationCheckerObject::value(
            "MockObject_AuthorizationCheckerInterface",
            Arc::new(StubAuthorizationChecker),
        ),
        None,
    );

    let (token, _once) = get_token(roles, token_expects_get_roles);
    assert_eq!(
        expected,
        voter.vote(&token, &Value::Null, &attributes, None).unwrap()
    );
}
