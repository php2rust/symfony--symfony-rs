//! Port of Symfony\Component\Security\Core\Tests\Authorization\ExpressionLanguageProviderTest.php.
//!
//! Upstream: symfony/security-core Tests/Authorization/ExpressionLanguageProviderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_core::authentication::token::storage::{
    TokenStorage, TokenStorageInterface,
};
use php2rs_rustfony_security_core::authentication::token::token_interface::token_value;
use php2rs_rustfony_security_core::authentication::token::{TokenRef, UsernamePasswordToken};
use php2rs_rustfony_security_core::authorization::access_decision::AccessDecision;
use php2rs_rustfony_security_core::authorization::authorization_checker::{
    AuthorizationCheckerInterface, AuthorizationCheckerObject,
};
use php2rs_rustfony_security_core::authorization::expression_language::ExpressionLanguageProvider;
use php2rs_rustfony_security_core::exception::Error;
use php2rs_rustfony_security_core::user::UserRef;
use php2rs_rustfony_security_core::user::user_interface::user_of;
use rstest::rstest;
use symfony_expression_language::ExpressionLanguage;
use symfony_expression_language::syntax_error::Error as ExpressionError;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestStack;

use crate::common::{same, user};

/// `createAuthorizationChecker($isGranted)`: a stub.
pub(crate) struct StubChecker(pub bool);

impl AuthorizationCheckerInterface for StubChecker {
    fn is_granted(
        &self,
        _: &Value,
        _: &Value,
        _: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        Ok(self.0)
    }
}

fn checker(is_granted: bool) -> Arc<dyn AuthorizationCheckerInterface> {
    Arc::new(StubChecker(is_granted))
}

/// `new ExpressionLanguage(null, [$provider])`: the base class.
fn language(provider: &ExpressionLanguageProvider) -> ExpressionLanguage {
    ExpressionLanguage::with(None, &[provider]).unwrap()
}

/// `createExpressionLanguage($authorizationChecker, $tokenStorage)`.
fn create(
    authorization_checker: Option<Arc<dyn AuthorizationCheckerInterface>>,
    token_storage: Option<Arc<dyn TokenStorageInterface>>,
) -> ExpressionLanguage {
    language(&ExpressionLanguageProvider::new(
        authorization_checker,
        token_storage,
    ))
}

fn in_memory(username: &str) -> UserRef {
    user(username, Some("password"), &[])
}

fn token(user: &UserRef) -> TokenRef {
    UsernamePasswordToken::new(Arc::clone(user), "firewall-name", Vec::new())
        .unwrap()
        .into_ref()
}

/// `createTokenStorage($user)`.
fn storage(user: &UserRef) -> Arc<dyn TokenStorageInterface> {
    let storage = TokenStorage::new();
    storage.set_token(Some(token(user))).unwrap();
    Arc::new(storage)
}

/// `new TokenStorage()`.
fn empty_storage() -> Arc<dyn TokenStorageInterface> {
    Arc::new(TokenStorage::new())
}

fn evaluate(language: &ExpressionLanguage, expression: &str) -> Result<Value, ExpressionError> {
    language.evaluate(expression, &PhpArray::new())
}

fn assert_same_user(expected: &UserRef, actual: &Value) {
    assert!(same(expected, &user_of(actual).unwrap()));
}

#[test]
fn testCurrentUserFallsBackToTheTokenStorage() {
    let user = in_memory("username");

    let current = evaluate(&create(None, Some(storage(&user))), "current_user()").unwrap();
    assert_same_user(&user, &current);
}

#[test]
fn testCurrentUserIsNullWithoutAuthenticatedUser() {
    for language in [create(None, Some(empty_storage())), create(None, None)] {
        assert_eq!(Value::Null, evaluate(&language, "current_user()").unwrap());
    }
}

#[test]
fn testCurrentUserPrefersTheTokenVariable() {
    let user = in_memory("username");
    let language = create(None, Some(storage(&in_memory("authenticated"))));

    let variables = php_array! { "token" => token_value(&token(&user)) };
    let current = language.evaluate("current_user()", &variables).unwrap();
    assert_same_user(&user, &current);
}

/// A null "token" variable means nobody is authenticated, as when
/// `isGrantedForUser()` checks guest permissions. Falling back to the token
/// storage would answer for somebody else.
#[test]
fn testCurrentUserDoesNotFallBackOnANullTokenVariable() {
    let language = create(None, Some(storage(&in_memory("username"))));

    let variables = php_array! { "token" => Value::Null };
    assert_eq!(
        Value::Null,
        language.evaluate("current_user()", &variables).unwrap()
    );
}

#[test]
fn testIsGrantedFallsBackToTheAuthorizationChecker() {
    let language = create(Some(checker(true)), None);

    assert_eq!(
        Value::Bool(true),
        evaluate(&language, "is_granted(\"ROLE_ADMIN\")").unwrap()
    );
}

#[test]
fn testIsGrantedPrefersTheAuthCheckerVariable() {
    let language = create(Some(checker(true)), None);

    let auth_checker = AuthorizationCheckerObject::value(
        "MockObject_AuthorizationCheckerInterface",
        Arc::new(StubChecker(false)),
    );
    assert_eq!(
        Value::Bool(false),
        language
            .evaluate(
                "is_granted(\"ROLE_ADMIN\")",
                &php_array! { "auth_checker" => auth_checker }
            )
            .unwrap()
    );
}

#[test]
fn testIsFullyAuthenticatedFallsBackToTheServices() {
    for (storage, expected) in [
        (storage(&in_memory("username")), true),
        (empty_storage(), false),
    ] {
        assert_eq!(
            Value::Bool(expected),
            evaluate(
                &create(Some(checker(true)), Some(storage)),
                "is_fully_authenticated()"
            )
            .unwrap()
        );
    }
}

/// `expectException(\LogicException::class)` and
/// `expectExceptionMessage($message)`.
fn assert_logic_exception<T: std::fmt::Debug>(result: Result<T, ExpressionError>, message: &str) {
    let e = result.unwrap_err();
    assert_eq!("LogicException", e.class().name());
    let text = e.message().to_string_lossy();
    assert!(text.contains(message), "{text}");
}

#[test]
fn testEvaluatingWithoutAuthorizationCheckerThrows() {
    assert_logic_exception(
        evaluate(
            &create(None, Some(empty_storage())),
            "is_granted(\"ROLE_ADMIN\")",
        ),
        "The \"is_granted()\" function cannot be evaluated without an \"auth_checker\" variable",
    );
}

#[test]
fn testEvaluatingOutsideOfARequestThrows() {
    let provider =
        ExpressionLanguageProvider::new(Some(checker(true)), Some(storage(&in_memory("username"))))
            .with_request_stack(RequestStack::default());

    assert_logic_exception(
        evaluate(&language(&provider), "current_user()"),
        "The \"current_user()\" function cannot be evaluated outside of a request.",
    );
}

#[test]
fn testEvaluatingInsideARequest() {
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(Request::new(Parameters::default()).unwrap()));
    let user = in_memory("username");

    let provider = ExpressionLanguageProvider::new(Some(checker(true)), Some(storage(&user)))
        .with_request_stack(request_stack);
    let language = language(&provider);

    assert_same_user(&user, &evaluate(&language, "current_user()").unwrap());
    assert_eq!(
        Value::Bool(true),
        evaluate(&language, "is_granted(\"ROLE_ADMIN\")").unwrap()
    );
}

#[test]
fn testTheRequestStackIsIgnoredWhenTheVariablesAreProvided() {
    let user = in_memory("username");
    let provider = ExpressionLanguageProvider::new(Some(checker(false)), Some(empty_storage()))
        .with_request_stack(RequestStack::default());

    let variables = php_array! { "token" => token_value(&token(&user)) };
    let current = language(&provider)
        .evaluate("current_user()", &variables)
        .unwrap();
    assert_same_user(&user, &current);
}

#[rstest]
#[case("current_user()", "($token ? $token->getUser() : null)")]
#[case("is_authenticated()", "$auth_checker->isGranted(\"IS_AUTHENTICATED\")")]
#[case(
    "is_granted(\"ROLE_ADMIN\")",
    "$auth_checker->isGranted(\"ROLE_ADMIN\", null)"
)]
#[case(
    "is_remember_me()",
    "($token && $auth_checker->isGranted(\"IS_REMEMBERED\"))"
)]
#[case(
    "not is_fully_authenticated()",
    "(!($token && $auth_checker->isGranted(\"IS_AUTHENTICATED_FULLY\")))"
)]
fn testExpressionsAreCompiledWithoutServices(#[case] expression: &str, #[case] compiled: &str) {
    assert_eq!(
        compiled,
        create(None, None)
            .compile(expression, &PhpArray::new())
            .unwrap()
            .to_string_lossy()
    );
}

#[test]
fn testCompilingWithServicesThrows() {
    assert_logic_exception(
        create(None, Some(empty_storage())).compile("current_user()", &PhpArray::new()),
        "The \"current_user()\" function cannot be compiled, it can only be evaluated.",
    );
}
