//! Port of Symfony\Component\Security\Core\Tests\Authorization\Voter\ExpressionVoterTest.php.
//!
//! Upstream: symfony/security-core Tests/Authorization/Voter/ExpressionVoterTest.php

use std::sync::{Arc, Mutex};

use php_value::{PhpArray, PhpObject, Value};
use rstest::rstest;
use symfony_expression_language::expression::Expression;
use symfony_expression_language::syntax_error::Error as ExpressionError;
use symfony_security_core::authentication::AuthenticationTrustResolver;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::{NullToken, RememberMeToken, TokenRef};
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::authorization::authorization_checker::{
    AuthorizationCheckerInterface, AuthorizationCheckerObject,
};
use symfony_security_core::authorization::expression_language::{Evaluate, expression_language};
use symfony_security_core::authorization::voter::expression_voter::ExpressionVoter;
use symfony_security_core::authorization::voter::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED,
};
use symfony_security_core::authorization::voter::{AuthenticatedVoter, RoleVoter, VoterInterface};
use symfony_security_core::authorization::{
    AccessDecisionManager, AccessDecisionManagerInterface, AuthorizationChecker,
    TokenAuthorizationChecker, UserAuthorizationCheckerInterface,
};
use symfony_security_core::exception::Error;

use crate::common::{ConcreteToken, roles, user_token};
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

fn vote_on(voter: &ExpressionVoter, token: &TokenRef, expression: &str) -> i32 {
    let attributes = [Expression::object(expression)];
    voter.vote(token, &Value::Null, &attributes, None).unwrap()
}

/// `new ExpressionVoter(new ExpressionLanguage(), new
/// AuthenticationTrustResolver(), $checker, null, $manager, $storage)`.
fn checking_voter(
    checker: Arc<dyn AuthorizationCheckerInterface>,
    manager: Arc<dyn AccessDecisionManagerInterface>,
    storage: Option<Arc<dyn TokenStorageInterface>>,
) -> ExpressionVoter {
    ExpressionVoter::new(
        Arc::new(expression_language(None, &[]).unwrap()),
        Some(Value::new_object(StubTrustResolver)),
        AuthorizationCheckerObject::value("AuthorizationChecker", checker),
        None,
    )
    .deciding_for_the_token(manager, storage)
}

#[test]
fn testChecksDecideForTheVotedToken() {
    let token_storage = Arc::new(TokenStorage::default());
    let manager = Arc::new(AccessDecisionManager::new(
        vec![
            Box::new(RoleVoter::default()),
            Box::new(AuthenticatedVoter::new(Box::new(
                AuthenticationTrustResolver,
            ))),
        ],
        None,
    ));
    let checker = AuthorizationChecker::new(
        Arc::clone(&token_storage) as Arc<dyn TokenStorageInterface>,
        Arc::clone(&manager) as Arc<dyn AccessDecisionManagerInterface>,
    );
    let voter = checking_voter(Arc::new(checker), manager, None);

    let admin = user_token("admin", &["ROLE_ADMIN"]);
    let user = user_token("user", &["ROLE_USER"]);
    let remembered_user =
        RememberMeToken::new(crate::common::user("user", None, &["ROLE_USER"]), "main")
            .unwrap()
            .into_ref();
    let is_admin = r#"is_granted("ROLE_ADMIN")"#;

    assert_eq!(ACCESS_GRANTED, vote_on(&voter, &admin, is_admin));

    token_storage.set_token(Some(Arc::clone(&admin))).unwrap();

    assert_eq!(ACCESS_DENIED, vote_on(&voter, &user, is_admin));
    assert_eq!(
        ACCESS_DENIED,
        vote_on(&voter, &remembered_user, "is_fully_authenticated()")
    );
    assert_eq!(
        ACCESS_GRANTED,
        vote_on(&voter, &remembered_user, "is_remember_me()")
    );
}

/// A decorator that records the attributes it is asked about.
struct RecordingChecker {
    checker: AuthorizationChecker,
    checks: Arc<Mutex<Vec<String>>>,
}

impl AuthorizationCheckerInterface for RecordingChecker {
    fn is_granted(
        &self,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        let name = attribute.to_php_string().unwrap();
        self.checks
            .lock()
            .unwrap()
            .push(name.to_string_lossy().into_owned());
        self.checker.is_granted(attribute, subject, access_decision)
    }
}

#[test]
fn testChecksOfTheLoggedInTokenGoThroughTheAuthorizationChecker() {
    let token_storage = Arc::new(TokenStorage::default());
    let storage = || Arc::clone(&token_storage) as Arc<dyn TokenStorageInterface>;
    let manager: Arc<dyn AccessDecisionManagerInterface> = Arc::new(AccessDecisionManager::new(
        vec![Box::new(RoleVoter::default())],
        None,
    ));
    let checks = Arc::new(Mutex::new(Vec::new()));
    let checker = RecordingChecker {
        checker: AuthorizationChecker::new(storage(), Arc::clone(&manager)),
        checks: Arc::clone(&checks),
    };
    let voter = checking_voter(Arc::new(checker), manager, Some(storage()));

    let admin = user_token("admin", &["ROLE_ADMIN"]);
    let user = user_token("user", &["ROLE_USER"]);
    let token_without_user = ConcreteToken::new(roles(&["ROLE_ADMIN"])).into_ref();
    let is_admin = r#"is_granted("ROLE_ADMIN")"#;

    assert_eq!(
        ACCESS_DENIED,
        vote_on(&voter, &NullToken::new_ref(), r#"is_granted("ROLE_USER")"#)
    );

    token_storage.set_token(Some(Arc::clone(&admin))).unwrap();

    assert_eq!(ACCESS_GRANTED, vote_on(&voter, &admin, is_admin));
    assert_eq!(ACCESS_DENIED, vote_on(&voter, &user, is_admin));

    token_storage
        .set_token(Some(Arc::clone(&token_without_user)))
        .unwrap();

    assert_eq!(
        ACCESS_DENIED,
        vote_on(&voter, &token_without_user, is_admin)
    );
    assert_eq!(
        ["ROLE_USER", "ROLE_ADMIN", "ROLE_ADMIN"],
        checks.lock().unwrap()[..]
    );
}

/// `isGrantedForUser()` needs a checker that can check another user.
#[test]
fn the_check_of_another_user_needs_a_user_authorization_checker() {
    let manager: Arc<dyn AccessDecisionManagerInterface> = Arc::new(AccessDecisionManager::new(
        vec![Box::new(RoleVoter::default())],
        None,
    ));
    let user = crate::common::user("user", None, &["ROLE_USER"]);
    let check = |checker: Arc<dyn AuthorizationCheckerInterface>| {
        TokenAuthorizationChecker::new(NullToken::new_ref(), Arc::clone(&manager), checker, None)
            .is_granted_for_user(&user, &Value::from("ROLE_USER"), &Value::Null, None)
    };

    let checker =
        AuthorizationChecker::new(Arc::new(TokenStorage::default()), Arc::clone(&manager));
    assert!(check(Arc::new(checker)).unwrap());

    let e = check(Arc::new(StubAuthorizationChecker)).unwrap_err();
    assert!(e.is_a("LogicException"));
    assert!(
        e.message
            .ends_with("\" cannot check the access of another user."),
        "{}",
        e.message
    );
}
