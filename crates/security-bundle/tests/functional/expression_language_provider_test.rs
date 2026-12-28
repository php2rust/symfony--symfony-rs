//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\ExpressionLanguageProviderTest.php.
//!
//! The evaluated values are also compared with PHP's
//! (`data/functional/ExpressionLanguageProviderTest.json`).
//!
//! Upstream: symfony/security-bundle Tests/Functional/ExpressionLanguageProviderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::services::token_storage_of;
use symfony_expression_language::{ExpressionLanguage, application_constants};
use symfony_framework_bundle::test::SharedClient;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::expression_services::{ExpressionLanguageObject, FunctionProviderObject};
use symfony_security_core::authentication::token::UsernamePasswordToken;
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::user_interface::{UserRef, user_of};

use super::app::with_test_case;
use super::scenario::{Outcome, assert_recorded, run};
use super::steps::{service, with};

const CLASS: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\ExpressionLanguageProviderTest";

/// Runs `step` on the client of the `ExpressionLanguageProvider` test
/// case.
fn evaluate(name: &str, recorded: bool, step: fn(&SharedClient) -> Outcome) -> Option<Outcome> {
    with_test_case(CLASS, name, |case| {
        let outcomes = run(
            case,
            "ExpressionLanguageProvider",
            "config.yml",
            vec![with(step)],
        );
        if recorded {
            assert_recorded(CLASS, name, &outcomes);
        }
        outcomes
    })?
    .into_iter()
    .next()
}

/// A request on the stack and a token of a new user in the storage.
fn authenticate(client: &SharedClient) -> (RequestHandle, UserRef) {
    let request = Handle::new(Request::default());
    let stack = service(client, "test.request_stack");
    RequestStackObject::stack(&stack)
        .expect("a request stack")
        .push(request.clone());
    let roles = vec!["ROLE_FOO".to_owned()];
    let user: UserRef = Arc::new(
        InMemoryUser::new(Some("chalasr"), Some("the-password"), roles.clone(), true)
            .expect("a user"),
    );
    let token = UsernamePasswordToken::new(user.clone(), "main", roles)
        .expect("a token")
        .into_ref();
    token_storage_of(&service(client, "test.security.token_storage"))
        .expect("a token storage")
        .set_token(Some(token))
        .expect("setToken");
    (request, user)
}

/// `createExpressionLanguage($container)`.
fn create_expression_language(client: &SharedClient) -> ExpressionLanguage {
    let provider = service(client, "test.security.expression_language_provider");
    let provider = FunctionProviderObject::of(&provider).expect("a function provider");
    let mut language = ExpressionLanguage::new();
    language
        .register_provider(&*provider)
        .expect("registerProvider");
    language
}

/// `$user === $value`.
fn is_user(user: &UserRef, value: &Value) -> bool {
    user_of(value).is_some_and(|value| Arc::ptr_eq(user, &value))
}

#[test]
fn testTheSecurityFunctionsAreEvaluatedThroughTheServices() {
    let Some(outcome) = evaluate(
        "testTheSecurityFunctionsAreEvaluatedThroughTheServices",
        true,
        |client| {
            let (_, user) = authenticate(client);
            let language = create_expression_language(client);
            let evaluate = |expression: &str| {
                language
                    .evaluate(expression, &PhpArray::new())
                    .expect(expression)
            };
            Outcome::Bools(vec![
                is_user(&user, &evaluate("current_user()")),
                evaluate("is_granted(\"ROLE_FOO\")") == Value::Bool(true),
                evaluate("is_granted(\"ROLE_BAR\")") == Value::Bool(true),
                evaluate("is_authenticated()") == Value::Bool(true),
            ])
        },
    ) else {
        return;
    };
    assert_eq!(Outcome::Bools(vec![true, true, false, true]), outcome);
}

#[test]
fn testTheSecurityFunctionsThrowOutsideOfARequest() {
    let Some(outcome) = evaluate(
        "testTheSecurityFunctionsThrowOutsideOfARequest",
        false,
        |client| {
            let error = create_expression_language(client)
                .evaluate("current_user()", &PhpArray::new())
                .expect_err("a LogicException");
            Outcome::Texts(vec![
                error.class().name().to_owned(),
                error.message().to_string_lossy().into_owned(),
            ])
        },
    ) else {
        return;
    };
    assert_eq!(
        Outcome::Texts(vec![
            "LogicException".to_owned(),
            "The \"current_user()\" function cannot be evaluated outside of a request.".to_owned(),
        ]),
        outcome
    );
}

#[test]
fn testTheSecurityFunctionsAreAvailableInControllerExpressions() {
    let Some(outcome) = evaluate(
        "testTheSecurityFunctionsAreAvailableInControllerExpressions",
        true,
        |client| {
            let (request, user) = authenticate(client);
            let language = service(client, "test.controller.expression_language");
            let language = ExpressionLanguageObject::created(&language)
                .expect("the service")
                .expect("an expression language");
            let variables = php_array![
                "request" => RequestObject::value(request),
                "args" => PhpArray::new(),
                "this" => Value::Null,
            ];
            let evaluate =
                |expression: &str| language.evaluate(expression, &variables).expect(expression);
            Outcome::Bools(vec![
                is_user(&user, &evaluate("current_user()")),
                evaluate("current_user().getUserIdentifier()") == Value::from("chalasr"),
                evaluate("is_granted(\"ROLE_FOO\")") == Value::Bool(true),
            ])
        },
    ) else {
        return;
    };
    assert_eq!(Outcome::Bools(vec![true, true, true]), outcome);
}

#[test]
fn testConstantFunctionAllowsAnyConstant() {
    // the PHP version that this port follows
    const VERSION: &str = "8.4.27";
    application_constants::define(|constants| {
        constants.define("PHP_VERSION", Value::from(VERSION));
    });
    let Some(outcome) = evaluate("testConstantFunctionAllowsAnyConstant", true, |client| {
        let is_version = |id: &str| {
            let language = ExpressionLanguageObject::created(&service(client, id))
                .expect("the service")
                .expect("an expression language");
            let value = language.evaluate("constant(\"PHP_VERSION\")", &PhpArray::new());
            value.expect("PHP_VERSION") == Value::from(VERSION)
        };
        Outcome::Bools(vec![
            is_version("test.security.is_granted_attribute_expression_language"),
            is_version("test.security.is_csrf_token_valid_attribute_expression_language"),
        ])
    }) else {
        return;
    };
    assert_eq!(Outcome::Bools(vec![true, true]), outcome);
}
