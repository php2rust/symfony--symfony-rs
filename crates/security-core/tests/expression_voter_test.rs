//! Port of Symfony\Component\Security\Core\Tests\Authorization\Voter\ExpressionVoterTest.php.
//!
//! Upstream: symfony/security-core Tests/Authorization/Voter/ExpressionVoterTest.php

use std::sync::{Arc, Mutex, OnceLock, Weak};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use php2rs_rustfony_security_core::authentication::AuthenticationTrustResolver;
use php2rs_rustfony_security_core::authentication::token::storage::{
    TokenStorage, TokenStorageInterface,
};
use php2rs_rustfony_security_core::authentication::token::{
    NullToken, RememberMeToken, TokenRef, UsernamePasswordToken,
};
use php2rs_rustfony_security_core::authorization::access_decision::AccessDecision;
use php2rs_rustfony_security_core::authorization::authorization_checker::{
    AuthorizationCheckerInterface, AuthorizationCheckerObject,
};
use php2rs_rustfony_security_core::authorization::expression_language::{
    Evaluate, expression_language,
};
use php2rs_rustfony_security_core::authorization::voter::authenticated_voter::{
    IS_AUTHENTICATED_RECENTLY, IS_AUTHENTICATED_VERY_RECENTLY,
};
use php2rs_rustfony_security_core::authorization::voter::expression_voter::ExpressionVoter;
use php2rs_rustfony_security_core::authorization::voter::voter::Voter;
use php2rs_rustfony_security_core::authorization::voter::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, Vote,
};
use php2rs_rustfony_security_core::authorization::voter::{
    AuthenticatedVoter, RoleVoter, VoterInterface,
};
use php2rs_rustfony_security_core::authorization::{
    AccessDecisionManager, AccessDecisionManagerInterface, AuthorizationChecker,
    TokenAuthorizationChecker, UserAuthorizationCheckerInterface,
};
use php2rs_rustfony_security_core::exception::Error;
use php2rs_rustfony_security_core::user::user_interface::user_value;
use rstest::rstest;
use symfony_expression_language::expression::Expression;
use symfony_expression_language::syntax_error::Error as ExpressionError;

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

/// `new UsernamePasswordToken(new InMemoryUser('john', 'password', $roles),
/// 'main', $roles)`.
fn john(token_roles: &[&str]) -> TokenRef {
    UsernamePasswordToken::new(
        crate::common::user("john", Some("password"), token_roles),
        "main",
        roles(token_roles),
    )
    .unwrap()
    .into_ref()
}

/// `final class RecencyCheckingOwnerVoter extends Voter`. Its checker is
/// the one that asks this voter.
struct RecencyCheckingOwnerVoter(Arc<OnceLock<Weak<AuthorizationChecker>>>);

impl Voter for RecencyCheckingOwnerVoter {
    fn supports(&self, attribute: &Value, _subject: &Value) -> Result<bool, Error> {
        Ok(*attribute == Value::from("CAN_DELETE"))
    }

    fn vote_on_attribute(
        &self,
        _attribute: &Value,
        subject: &Value,
        token: &TokenRef,
        _vote: Option<&mut Vote>,
    ) -> Result<bool, Error> {
        let checker = self.0.get().and_then(Weak::upgrade).unwrap();
        // $subject?->owner
        let owner = subject
            .as_object()
            .and_then(|subject| subject.property(b"owner"))
            .unwrap_or_default();
        Ok(
            checker.is_granted(&Value::from(IS_AUTHENTICATED_RECENTLY), &Value::Null, None)?
                && owner == Value::from(token.get_user_identifier()),
        )
    }
}

impl VoterInterface for RecencyCheckingOwnerVoter {
    fn vote(
        &self,
        token: &TokenRef,
        subject: &Value,
        attributes: &[Value],
        vote: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        php2rs_rustfony_security_core::authorization::voter::voter::vote(
            self, token, subject, attributes, vote,
        )
    }

    fn name(&self) -> String {
        "RecencyCheckingOwnerVoter".to_owned()
    }
}

/// `$tokenStorage->setToken($token); new AuthorizationChecker($tokenStorage,
/// new AccessDecisionManager($voters))`.
fn checker_of(token: &TokenRef, voters: Vec<Box<dyn VoterInterface>>) -> AuthorizationChecker {
    let token_storage = TokenStorage::default();
    token_storage.set_token(Some(Arc::clone(token))).unwrap();
    AuthorizationChecker::new(
        Arc::new(token_storage),
        Arc::new(AccessDecisionManager::new(voters, None)),
    )
}

/// `createNestedAuthorizationChecker($token)`.
fn create_nested_authorization_checker(token: &TokenRef) -> Arc<AuthorizationChecker> {
    let cell = Arc::default();
    let checker = Arc::new(checker_of(
        token,
        vec![
            Box::new(AuthenticatedVoter::new(Box::new(
                AuthenticationTrustResolver::new(300, 300, None),
            ))),
            Box::new(RoleVoter::default()),
            Box::new(RecencyCheckingOwnerVoter(Arc::clone(&cell))),
        ],
    ));
    cell.set(Arc::downgrade(&checker)).unwrap();
    checker
}

/// `new ExpressionVoter(new ExpressionLanguage(), new
/// AuthenticationTrustResolver(300), $checker)`.
fn nested_voter(checker: Arc<dyn AuthorizationCheckerInterface>) -> ExpressionVoter {
    ExpressionVoter::new(
        Arc::new(expression_language(None, &[]).unwrap()),
        Some(Value::new_object(StubTrustResolver)),
        AuthorizationCheckerObject::value("AuthorizationChecker", checker),
        None,
    )
}

#[rstest]
#[case::role_and_recency_stale_admin(
    &["ROLE_ADMIN"],
    "is_granted('ROLE_ADMIN') and is_recently_authenticated()",
    Some(IS_AUTHENTICATED_RECENTLY)
)]
#[case::role_and_recency_not_an_admin(
    &["ROLE_USER"],
    "is_granted('ROLE_ADMIN') and is_recently_authenticated()",
    None
)]
#[case::role_or_recency(
    &["ROLE_USER"],
    "is_granted('ROLE_ADMIN') or is_granted('IS_AUTHENTICATED_VERY_RECENTLY')",
    Some(IS_AUTHENTICATED_VERY_RECENTLY)
)]
#[case::role_only(&["ROLE_USER"], "is_granted('ROLE_ADMIN')", None)]
#[case::voter_checking_recency_before_denying(&["ROLE_USER"], "is_granted('CAN_DELETE')", None)]
fn testADeniedExpressionRequestsTheReAuthenticationOfTheCheckItFailedOn(
    #[case] roles: &[&str],
    #[case] expression: &str,
    #[case] requested_attribute: Option<&str>,
) {
    let token = john(roles);
    let voter = nested_voter(create_nested_authorization_checker(&token));

    let mut vote = Vote::default();
    let attributes = [Expression::object(expression)];
    assert_eq!(
        ACCESS_DENIED,
        voter
            .vote(&token, &Value::Null, &attributes, Some(&mut vote))
            .unwrap()
    );
    assert_eq!(requested_attribute, vote.re_authentication_attribute());
}

#[test]
fn testADeniedExpressionKeepsTheReasonsOfItsChecks() {
    let token = john(&["ROLE_ADMIN"]);
    let voter = nested_voter(create_nested_authorization_checker(&token));

    let mut vote = Vote::default();
    let attributes = [Expression::object(
        "is_granted('ROLE_ADMIN') and is_recently_authenticated()",
    )];
    voter
        .vote(&token, &Value::Null, &attributes, Some(&mut vote))
        .unwrap();

    assert_eq!(
        [
            "The user is not authenticated recently enough.",
            "Expression (is_granted('ROLE_ADMIN') and is_recently_authenticated()) is false."
        ],
        vote.reasons[..]
    );
}

#[rstest]
#[case::denied(
    "is_granted('ROLE_ADMIN') or is_granted('ROLE_MANAGER')",
    ACCESS_DENIED,
    &[
        (ACCESS_DENIED, "The user doesn't have ROLE_ADMIN."),
        (ACCESS_DENIED, "The user doesn't have ROLE_MANAGER."),
    ]
)]
#[case::granted(
    "is_granted('ROLE_ADMIN') or is_granted('ROLE_USER')",
    ACCESS_GRANTED,
    &[
        (ACCESS_DENIED, "The user doesn't have ROLE_ADMIN."),
        (ACCESS_GRANTED, "The user has ROLE_USER."),
    ]
)]
fn testAnExpressionKeepsTheVotesOfItsChecks(
    #[case] expression: &str,
    #[case] expected_result: i32,
    #[case] expected_nested_votes: &[(i32, &str)],
) {
    let token = john(&["ROLE_USER"]);
    let voter = nested_voter(Arc::new(checker_of(
        &token,
        vec![Box::new(RoleVoter::default())],
    )));

    let mut vote = Vote::default();
    let attributes = [Expression::object(expression)];
    assert_eq!(
        expected_result,
        voter
            .vote(&token, &Value::Null, &attributes, Some(&mut vote))
            .unwrap()
    );
    let nested_votes: Vec<(i32, Vec<&str>)> = vote
        .nested_votes
        .iter()
        .map(|vote| {
            (
                vote.result,
                vote.reasons.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    let expected: Vec<(i32, Vec<&str>)> = expected_nested_votes
        .iter()
        .map(|(result, reason)| (*result, vec![*reason]))
        .collect();
    assert_eq!(expected, nested_votes);
}

#[test]
fn testAnExpressionCanStillCheckAnotherUser() {
    let token = john(&["ROLE_USER"]);
    let voter = nested_voter(create_nested_authorization_checker(&token));

    let jane = user_value(&crate::common::user(
        "jane",
        Some("password"),
        &["ROLE_ADMIN"],
    ));
    let attributes = [Expression::object(
        "auth_checker.isGrantedForUser(subject, 'ROLE_ADMIN')",
    )];
    assert_eq!(
        ACCESS_GRANTED,
        voter.vote(&token, &jane, &attributes, None).unwrap()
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
                AuthenticationTrustResolver::default(),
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
