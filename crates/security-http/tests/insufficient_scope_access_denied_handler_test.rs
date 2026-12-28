//! `Tests\Authorization\InsufficientScopeAccessDeniedHandlerTest`.
//!
//! Upstream: symfony/security-http Tests/Authorization/InsufficientScopeAccessDeniedHandlerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_token::{Challenge, SenderConstraintInterface};
use php2rs_rustfony_security_http::authorization::oauth2_scope_voter::REQUIRED_SCOPES;
use php2rs_rustfony_security_http::authorization::{
    AccessDeniedHandlerInterface, InsufficientScopeAccessDeniedHandler,
};
use rstest::rstest;
use symfony_expression_language::Expression;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authorization::AccessDecision;
use symfony_security_core::authorization::voter::voter_interface::{
    ACCESS_DENIED, ACCESS_GRANTED, Vote,
};
use symfony_security_core::exception::Class;

use crate::common::{create_request, response_header};

fn create_exception(attributes: Vec<Value>, votes: Option<Vec<Vote>>) -> Error {
    let mut exception = Error::access_denied("Access Denied.");
    if let Class::AccessDenied(denied) = &mut exception.class {
        denied.attributes = attributes;
        denied.access_decision = votes.map(|votes| AccessDecision {
            votes,
            ..AccessDecision::default()
        });
    }
    exception
}

/// An exception for the attributes, without a decision.
fn denied(attributes: &[&str]) -> Error {
    create_exception(attributes.iter().map(|a| Value::from(*a)).collect(), None)
}

fn denied_expression(expression: &str, votes: Vec<Vote>) -> Error {
    create_exception(
        vec![Value::new_object(Expression::new(expression))],
        Some(votes),
    )
}

fn create_vote(result: i32, required_scopes: &[&str], nested_votes: Vec<Vote>) -> Vote {
    let mut vote = Vote::default();
    vote.result = result;
    vote.nested_votes = nested_votes;
    if !required_scopes.is_empty() {
        let scopes: PhpArray = PhpArray::list(required_scopes.iter().map(|s| Value::from(*s)));
        vote.extra_data
            .insert(REQUIRED_SCOPES, Value::Array(scopes));
    }
    vote
}

fn handle(handler: &InsufficientScopeAccessDeniedHandler, exception: &Error) -> Option<Response> {
    let request = create_request("/test", "GET", PhpArray::new());
    handler.handle(&request, exception).unwrap()
}

/// `$response->headers->get('WWW-Authenticate')` of a handler.
fn authenticate_of(handler: &InsufficientScopeAccessDeniedHandler, exception: &Error) -> String {
    response_header(&handle(handler, exception).unwrap(), "WWW-Authenticate").unwrap()
}

fn assert_ends_with(suffix: &str, exception: &Error) {
    let header = authenticate_of(&InsufficientScopeAccessDeniedHandler::default(), exception);

    assert!(header.ends_with(suffix), "{header}");
}

fn assert_left_alone(exception: &Error) {
    assert!(handle(&InsufficientScopeAccessDeniedHandler::default(), exception).is_none());
}

#[rstest]
fn testMissingScope() {
    let handler = InsufficientScopeAccessDeniedHandler::new(Some("My API"), None, None, None);
    let response = handle(&handler, &denied(&["OAUTH2_SCOPE(profile:read)"])).unwrap();

    assert_eq!(403, response.get_status_code());
    assert_eq!(
        Some(
            "Bearer realm=\"My API\",error=\"insufficient_scope\",error_description=\"The request requires higher privileges than provided by the access token.\",scope=\"profile:read\""
                .to_owned()
        ),
        response_header(&response, "WWW-Authenticate")
    );
}

#[rstest]
fn testTheBodyIsTheErrorDescription() {
    let response = handle(
        &InsufficientScopeAccessDeniedHandler::default(),
        &denied(&["OAUTH2_SCOPE(profile:read)"]),
    )
    .unwrap();

    assert_eq!(
        "The request requires higher privileges than provided by the access token.",
        response.get_content().unwrap().to_string_lossy()
    );
    assert_eq!(
        Some("text/plain".to_owned()),
        response_header(&response, "Content-Type")
    );
}

#[rstest]
fn testTheRealmIsOptional() {
    assert_eq!(
        "Bearer error=\"insufficient_scope\",error_description=\"The request requires higher privileges than provided by the access token.\",scope=\"profile:read\"",
        authenticate_of(
            &InsufficientScopeAccessDeniedHandler::default(),
            &denied(&["OAUTH2_SCOPE(profile:read)"])
        )
    );
}

#[rstest]
fn testEveryRequiredScopeIsReportedOnce() {
    assert_ends_with(
        "scope=\"openid profile:read\"",
        &denied(&[
            "OAUTH2_SCOPE(openid profile:read)",
            "ROLE_USER",
            "OAUTH2_SCOPE(openid)",
        ]),
    );
}

#[rstest]
fn testADenialNoScopeTookPartInIsLeftAlone() {
    assert_left_alone(&denied(&["ROLE_USER"]));
    assert_left_alone(&denied(&["OAUTH2_SCOPE_profile:read"]));
    assert_left_alone(&denied(&[]));
    assert_left_alone(&create_exception(
        vec![StdClass::object(PhpArray::new())],
        None,
    ));
}

#[rstest]
fn testTheReportedScopesAreTheOnesTheAttributesRequire() {
    assert_ends_with(
        "scope=\"openid profile:read\"",
        &denied(&["OAUTH2_SCOPE(openid profile:read)"]),
    );
    assert_ends_with(
        "scope=\"profile:read openid\"",
        &denied(&["OAUTH2_SCOPE(profile:read openid)"]),
    );
}

/// `$this->createStub(SenderConstraintInterface::class)`.
struct StubConstraint;

impl SenderConstraintInterface for StubConstraint {
    fn check(&self, _: &RequestHandle, _: &str, _: &PhpArray) -> Result<(), Throwable> {
        Ok(())
    }

    fn get_challenge(&self, _: Option<&Error>) -> Challenge {
        Challenge {
            scheme: "DPoP".to_owned(),
            parameters: php_array!["algs" => "ES256"],
        }
    }
}

#[rstest]
fn testTheChallengeNamesTheSchemeTheTokensOfTheFirewallArePresentedUnder() {
    let handler =
        InsufficientScopeAccessDeniedHandler::new(None, None, None, Some(Arc::new(StubConstraint)));

    assert_eq!(
        "DPoP error=\"insufficient_scope\",error_description=\"The request requires higher privileges than provided by the access token.\",scope=\"openid\"",
        authenticate_of(&handler, &denied(&["OAUTH2_SCOPE(openid)"]))
    );
}

#[rstest]
fn testTheScopesTheChecksOfADenyingExpressionMissedAreReported() {
    let exception = denied_expression(
        "is_granted('OAUTH2_SCOPE(profile:write)') or is_granted('OAUTH2_SCOPE(admin:manage)')",
        vec![create_vote(
            ACCESS_DENIED,
            &[],
            vec![
                create_vote(ACCESS_DENIED, &["profile:write"], Vec::new()),
                create_vote(ACCESS_DENIED, &["admin:manage"], Vec::new()),
            ],
        )],
    );

    assert_ends_with("scope=\"profile:write admin:manage\"", &exception);
}

#[rstest]
fn testADenyingExpressionWhoseScopesWereGrantedIsLeftAlone() {
    assert_left_alone(&denied_expression(
        "is_granted('OAUTH2_SCOPE(admin:manage)') and is_granted('ROLE_ADMIN')",
        vec![create_vote(
            ACCESS_DENIED,
            &[],
            vec![
                create_vote(ACCESS_GRANTED, &[], Vec::new()),
                create_vote(ACCESS_DENIED, &[], Vec::new()),
            ],
        )],
    ));
}

#[rstest]
fn testTheChecksOfAGrantingVoteAreLeftAlone() {
    assert_left_alone(&denied_expression(
        "is_granted('OAUTH2_SCOPE(profile:write)') or is_granted('OAUTH2_SCOPE(openid)')",
        vec![
            create_vote(
                ACCESS_GRANTED,
                &[],
                vec![
                    create_vote(ACCESS_DENIED, &["profile:write"], Vec::new()),
                    create_vote(ACCESS_GRANTED, &[], Vec::new()),
                ],
            ),
            create_vote(ACCESS_DENIED, &[], Vec::new()),
        ],
    ));
}

#[rstest]
fn testTheScopesTheDeniedAttributesRequireWinOverTheVotes() {
    let exception = create_exception(
        vec![
            Value::from("OAUTH2_SCOPE(profile:read)"),
            Value::from("OAUTH2_SCOPE(openid)"),
        ],
        Some(vec![
            create_vote(ACCESS_GRANTED, &[], Vec::new()),
            create_vote(ACCESS_DENIED, &["openid"], Vec::new()),
        ]),
    );

    assert_ends_with("scope=\"profile:read openid\"", &exception);
}
