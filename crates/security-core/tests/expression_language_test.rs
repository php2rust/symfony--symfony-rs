//! Port of Symfony\Component\Security\Core\Tests\Authorization\ExpressionLanguageTest.php.
//!
//! Upstream: symfony/security-core Tests/Authorization/ExpressionLanguageTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use rstest::rstest;
use symfony_security_core::authentication::AuthenticationTrustResolver;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::token_interface::token_value;
use symfony_security_core::authentication::token::{
    RememberMeToken, TokenRef, UsernamePasswordToken,
};
use symfony_security_core::authorization::access_decision_manager::AccessDecisionManager;
use symfony_security_core::authorization::authorization_checker::{
    AuthorizationChecker, AuthorizationCheckerObject,
};
use symfony_security_core::authorization::expression_language::expression_language;
use symfony_security_core::authorization::voter::{AuthenticatedVoter, RoleVoter};

use crate::common::{roles, user};

/// The tokens of `provider()`.
#[derive(Debug, Clone, Copy)]
enum Token {
    /// `$noToken = null`.
    None,
    /// `new RememberMeToken($user, 'firewall-name')`.
    RememberMe,
    /// `new UsernamePasswordToken($user, 'firewall-name', $roles)`.
    UsernamePassword,
}

impl Token {
    fn token(self) -> Option<TokenRef> {
        let roles = roles(&["ROLE_USER", "ROLE_ADMIN"]);
        let user = user("username", Some("password"), &["ROLE_USER", "ROLE_ADMIN"]);
        match self {
            Self::None => None,
            Self::RememberMe => Some(
                RememberMeToken::new(user, "firewall-name")
                    .unwrap()
                    .into_ref(),
            ),
            Self::UsernamePassword => Some(
                UsernamePasswordToken::new(user, "firewall-name", roles)
                    .unwrap()
                    .into_ref(),
            ),
        }
    }
}

#[rstest]
#[case::no_token_is_authenticated(Token::None, "is_authenticated()", false)]
#[case::no_token_is_fully_authenticated(Token::None, "is_fully_authenticated()", false)]
#[case::no_token_is_remember_me(Token::None, "is_remember_me()", false)]
#[case::remember_me_is_authenticated(Token::RememberMe, "is_authenticated()", true)]
#[case::remember_me_is_fully_authenticated(Token::RememberMe, "is_fully_authenticated()", false)]
#[case::remember_me_is_remember_me(Token::RememberMe, "is_remember_me()", true)]
#[case::remember_me_is_granted_foo(Token::RememberMe, "is_granted('ROLE_FOO')", false)]
#[case::remember_me_is_granted_user(Token::RememberMe, "is_granted('ROLE_USER')", true)]
#[case::username_password_is_authenticated(Token::UsernamePassword, "is_authenticated()", true)]
#[case::username_password_is_fully_authenticated(
    Token::UsernamePassword,
    "is_fully_authenticated()",
    true
)]
#[case::username_password_is_remember_me(Token::UsernamePassword, "is_remember_me()", false)]
#[case::username_password_is_granted_foo(Token::UsernamePassword, "is_granted('ROLE_FOO')", false)]
#[case::username_password_is_granted_user(Token::UsernamePassword, "is_granted('ROLE_USER')", true)]
fn testIsAuthenticated(#[case] token: Token, #[case] expression: &str, #[case] result: bool) {
    let token = token.token();
    let expression_language = expression_language(None, &[]).unwrap();
    let trust_resolver = AuthenticationTrustResolver;
    let token_storage = Arc::new(TokenStorage::new());
    token_storage.set_token(token.clone()).unwrap();
    let access_decision_manager = AccessDecisionManager::new(
        vec![
            Box::new(RoleVoter::default()),
            Box::new(AuthenticatedVoter::new(Box::new(trust_resolver))),
        ],
        None,
    );
    let auth_checker = AuthorizationChecker::new(
        token_storage as Arc<dyn TokenStorageInterface>,
        Arc::new(access_decision_manager),
    );

    let mut context = PhpArray::new();
    context.insert(
        "auth_checker",
        AuthorizationCheckerObject::value(
            "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationChecker",
            Arc::new(auth_checker),
        ),
    );
    context.insert("token", token.as_ref().map_or(Value::Null, token_value));

    // assertEquals(): loose comparison with the bool.
    assert_eq!(
        result,
        expression_language
            .evaluate(expression, &context)
            .unwrap()
            .is_truthy()
    );
}
