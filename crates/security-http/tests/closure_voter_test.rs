//! Tests/Authorization/Voter/ClosureVoterTest.php (symfony/security-core):
//! here, beside `IsGrantedContext`, which the voter gives each closure.
//!
//! Upstream: symfony/security-core Tests/Authorization/Voter/ClosureVoterTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::object::Closure;
use php2rs_rustfony_security_http::attribute::IsGrantedContext;
use php2rs_rustfony_security_http::attribute::is_granted_context::IS_GRANTED_CONTEXT;
use rstest::{fixture, rstest};
use symfony_security_core::authentication::AuthenticationTrustResolver;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::{NullToken, TokenRef, UsernamePasswordToken};
use symfony_security_core::authorization::voter::authenticated_voter::IS_AUTHENTICATED_RECENTLY;
use symfony_security_core::authorization::voter::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, Vote, VoterInterface,
};
use symfony_security_core::authorization::voter::{AuthenticatedVoter, ClosureVoter, RoleVoter};
use symfony_security_core::authorization::{
    AccessDecisionManager, AccessDecisionManagerInterface, AuthorizationChecker,
};
use symfony_security_core::exception::Error;
use symfony_security_core::user::InMemoryUser;

use crate::common::MockAuthorizationChecker;

/// `setUp()`: `new ClosureVoter($this->createStub(AuthorizationCheckerInterface::class))`.
#[fixture]
fn voter() -> ClosureVoter {
    ClosureVoter::new(
        MockAuthorizationChecker::returning(false),
        IsGrantedContext::object,
    )
}

fn token(roles: &[&str]) -> TokenRef {
    let user = InMemoryUser::new(Some("john"), Some("password"), Vec::new(), true)
        .unwrap()
        .into_ref();
    UsernamePasswordToken::new(
        user,
        "main",
        roles.iter().map(|r| (*r).to_owned()).collect(),
    )
    .unwrap()
    .into_ref()
}

#[rstest]
fn testEmptyAttributeAbstains(voter: ClosureVoter) {
    let token: TokenRef = NullToken::new_ref();

    assert_eq!(
        ACCESS_ABSTAIN,
        voter.vote(&token, &Value::Null, &[], None).unwrap()
    );
}

#[rstest]
fn testClosureReturningFalseDeniesAccess(voter: ClosureVoter) {
    let token = token(&[]);

    assert_eq!(
        ACCESS_DENIED,
        voter
            .vote(
                &token,
                &Value::Null,
                &[Closure::object(|_| Value::Bool(false))],
                None
            )
            .unwrap()
    );
}

#[rstest]
fn testClosureReturningTrueGrantsAccess(voter: ClosureVoter) {
    let token = token(&[]);

    assert_eq!(
        ACCESS_GRANTED,
        voter
            .vote(
                &token,
                &Value::Null,
                &[Closure::object(|_| Value::Bool(true))],
                None
            )
            .unwrap()
    );
}

#[rstest]
fn testArgumentsContent(voter: ClosureVoter) {
    let token = token(&["MY_ROLE", "ANOTHER_ROLE"]);

    let outer_subject = php2rs_compatibility_tools::value::object::StdClass::object(
        php2rs_compatibility_tools::value::PhpArray::new(),
    );
    let seen: Arc<Mutex<Vec<Value>>> = Arc::default();
    let record = Arc::clone(&seen);

    voter
        .vote(
            &token,
            &outer_subject,
            &[Closure::object(move |arguments| {
                record.lock().unwrap().extend(arguments.iter().cloned());
                Value::Bool(true)
            })],
            None,
        )
        .unwrap();

    let seen = seen.lock().unwrap();
    // function (IsGrantedContext $context, \stdClass $subject)
    assert_eq!(
        Some(IS_GRANTED_CONTEXT),
        seen[0].as_object().map(|o| o.class())
    );
    assert!(seen[1].identical(&outer_subject));
}

/// `new ClosureVoter(new AuthorizationChecker($tokenStorage, new
/// AccessDecisionManager($voters)))`, with the token in the storage.
fn nested_voter(token: &TokenRef, voters: Vec<Box<dyn VoterInterface>>) -> ClosureVoter {
    let token_storage = TokenStorage::default();
    token_storage.set_token(Some(Arc::clone(token))).unwrap();
    let checker = AuthorizationChecker::new(
        Arc::new(token_storage),
        Arc::new(AccessDecisionManager::new(voters, None)),
    );
    ClosureVoter::new(Arc::new(checker), IsGrantedContext::object)
}

/// `static fn (IsGrantedContext $context): bool => $check($context)`.
fn closure(check: fn(&IsGrantedContext) -> Result<bool, Error>) -> Value {
    Closure::object(move |arguments| {
        let context = arguments[0].as_object().unwrap();
        Value::Bool(check(context.downcast_ref::<IsGrantedContext>().unwrap()).unwrap())
    })
}

fn has_role(context: &IsGrantedContext, role: &str) -> Result<bool, Error> {
    context.is_granted(&Value::from(role), &Value::Null)
}

#[rstest]
#[case::stale_admin("ROLE_ADMIN", Some(IS_AUTHENTICATED_RECENTLY))]
#[case::not_an_admin("ROLE_USER", None)]
fn testADeniedClosureRequestsTheReAuthenticationOfTheCheckItFailedOn(
    #[case] role: &str,
    #[case] requested_attribute: Option<&str>,
) {
    let token = token(&[role]);
    let voter = nested_voter(
        &token,
        vec![
            Box::new(AuthenticatedVoter::new(Box::new(
                AuthenticationTrustResolver::new(300, 300, None),
            ))),
            Box::new(RoleVoter::default()),
        ],
    );
    let closure = closure(|context| {
        Ok(has_role(context, "ROLE_ADMIN")? && context.is_authenticated_recently()?)
    });

    let mut vote = Vote::default();
    assert_eq!(
        ACCESS_DENIED,
        voter
            .vote(&token, &Value::Null, &[closure], Some(&mut vote))
            .unwrap()
    );
    assert_eq!(requested_attribute, vote.re_authentication_attribute());
}

#[test]
fn testAClosureKeepsTheVotesOfItsChecks() {
    let token = token(&["ROLE_USER"]);
    let voter = nested_voter(&token, vec![Box::new(RoleVoter::default())]);
    let closure = closure(|context| {
        Ok(has_role(context, "ROLE_ADMIN")? || has_role(context, "ROLE_MANAGER")?)
    });

    let mut vote = Vote::default();
    assert_eq!(
        ACCESS_DENIED,
        voter
            .vote(&token, &Value::Null, &[closure], Some(&mut vote))
            .unwrap()
    );
    let nested_votes: Vec<(i32, &[String])> = vote
        .nested_votes
        .iter()
        .map(|vote| (vote.result, &vote.reasons[..]))
        .collect();
    assert_eq!(
        vec![
            (
                ACCESS_DENIED,
                &["The user doesn't have ROLE_ADMIN.".to_owned()][..]
            ),
            (
                ACCESS_DENIED,
                &["The user doesn't have ROLE_MANAGER.".to_owned()][..]
            ),
        ],
        nested_votes
    );
}

#[test]
fn testChecksDecideForTheVotedToken() {
    let token_storage: Arc<dyn TokenStorageInterface> = Arc::new(TokenStorage::default());
    let manager: Arc<dyn AccessDecisionManagerInterface> = Arc::new(AccessDecisionManager::new(
        vec![Box::new(RoleVoter::default())],
        None,
    ));
    let checker = AuthorizationChecker::new(Arc::clone(&token_storage), Arc::clone(&manager));
    let voter = ClosureVoter::new(Arc::new(checker), IsGrantedContext::object)
        .deciding_for_the_token(manager, Some(Arc::clone(&token_storage)));

    let admin = token(&["ROLE_ADMIN"]);
    let user = token(&["ROLE_USER"]);
    let vote = |token: &TokenRef| {
        // static fn (IsGrantedContext $context) => $context->isGranted('ROLE_ADMIN')
        let is_admin = Closure::object(|arguments| {
            let context = arguments[0].as_object().unwrap();
            let context = context.downcast_ref::<IsGrantedContext>().unwrap();
            let is_granted = context.is_granted(&Value::from("ROLE_ADMIN"), &Value::Null);
            Value::Bool(is_granted.unwrap())
        });
        voter.vote(token, &Value::Null, &[is_admin], None).unwrap()
    };

    assert_eq!(ACCESS_GRANTED, vote(&admin));

    token_storage.set_token(Some(Arc::clone(&admin))).unwrap();

    assert_eq!(ACCESS_GRANTED, vote(&admin));
    assert_eq!(ACCESS_DENIED, vote(&user));
}
