//! Port of Symfony\Component\Security\Core\Tests\Authorization\ExpressionLanguageTest.php.
//!
//! Upstream: symfony/security-core Tests/Authorization/ExpressionLanguageTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_security_core::authentication::token::storage::{
    TokenStorage, TokenStorageInterface,
};
use php2rs_rustfony_security_core::authentication::token::token_interface::token_value;
use php2rs_rustfony_security_core::authentication::token::{
    RememberMeToken, TokenRef, UsernamePasswordToken,
};
use php2rs_rustfony_security_core::authentication::{
    AuthenticationTrustResolver, authentication_method,
};
use php2rs_rustfony_security_core::authorization::access_decision_manager::AccessDecisionManager;
use php2rs_rustfony_security_core::authorization::authorization_checker::{
    AuthorizationChecker, AuthorizationCheckerObject,
};
use php2rs_rustfony_security_core::authorization::expression_language::expression_language;
use php2rs_rustfony_security_core::authorization::voter::{AuthenticatedVoter, RoleVoter};
use rstest::rstest;
use symfony_expression_language::application_constants;

use crate::common::{proofs, roles, user};

/// The tokens of `provider()`.
#[derive(Debug, Clone, Copy)]
enum Token {
    /// `$noToken = null`.
    None,
    /// `new RememberMeToken($user, 'firewall-name')`.
    RememberMe,
    /// `new UsernamePasswordToken($user, 'firewall-name', $roles)`.
    UsernamePassword,
    /// `$recentlyAuthenticatedToken`.
    RecentlyAuthenticated,
    /// `$staleRememberMeToken`.
    StaleRememberMe,
}

impl Token {
    fn token(self) -> Option<TokenRef> {
        let roles = roles(&["ROLE_USER", "ROLE_ADMIN"]);
        let user = user("username", Some("password"), &["ROLE_USER", "ROLE_ADMIN"]);
        let now = php2rs_compatibility_tools::value::clock::time();
        let token = match self {
            Self::None => return None,
            Self::RememberMe | Self::StaleRememberMe => RememberMeToken::new(user, "firewall-name")
                .unwrap()
                .into_ref(),
            Self::UsernamePassword | Self::RecentlyAuthenticated => {
                UsernamePasswordToken::new(user, "firewall-name", roles)
                    .unwrap()
                    .into_ref()
            }
        };
        if matches!(self, Self::RecentlyAuthenticated | Self::StaleRememberMe) {
            proofs(&token, &[(authentication_method::UNSPECIFIED, now)]);
        }
        Some(token)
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
#[case(Token::None, "is_recently_authenticated()", false)]
#[case(Token::None, "is_very_recently_authenticated()", false)]
#[case(Token::RememberMe, "is_recently_authenticated()", false)]
#[case(Token::StaleRememberMe, "is_recently_authenticated()", false)]
#[case(Token::StaleRememberMe, "is_very_recently_authenticated()", false)]
#[case(Token::UsernamePassword, "is_recently_authenticated()", false)]
#[case(Token::UsernamePassword, "is_very_recently_authenticated()", false)]
#[case(Token::RecentlyAuthenticated, "is_recently_authenticated()", true)]
#[case(Token::RecentlyAuthenticated, "is_fully_authenticated()", true)]
#[case(Token::RecentlyAuthenticated, "is_very_recently_authenticated()", true)]
#[case(Token::None, "not is_fully_authenticated()", true)]
#[case(Token::RememberMe, "not is_fully_authenticated()", true)]
#[case(
    Token::RememberMe,
    "not (is_granted('ROLE_FOO') or not is_fully_authenticated())",
    false
)]
#[case(
    Token::UsernamePassword,
    "not (is_granted('ROLE_FOO') or not is_fully_authenticated())",
    true
)]
#[case(Token::RememberMe, "not is_remember_me()", false)]
#[case(Token::UsernamePassword, "not is_remember_me()", true)]
#[case(Token::RememberMe, "true !== is_remember_me()", false)]
#[case(Token::UsernamePassword, "true !== is_remember_me()", true)]
#[case(Token::UsernamePassword, "not is_recently_authenticated()", true)]
#[case(Token::UsernamePassword, "not is_very_recently_authenticated()", true)]
fn testIsAuthenticated(#[case] token: Token, #[case] expression: &str, #[case] result: bool) {
    let token = token.token();
    let expression_language = expression_language(None, &[]).unwrap();
    let trust_resolver = AuthenticationTrustResolver::default();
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

/// PHP's constants are in the table of
/// `symfony_expression_language::application_constants`, where an
/// application adds its own.
#[test]
fn testConstantFunctionAllowsAnyConstant() {
    let version = Value::from("8.4.27");
    application_constants::define(|constants| {
        constants.define("PHP_VERSION", version.clone());
    });

    assert_eq!(
        version,
        expression_language(None, &[])
            .unwrap()
            .evaluate("constant(\"PHP_VERSION\")", &PhpArray::new())
            .unwrap()
    );
}
