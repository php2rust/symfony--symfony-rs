//! Tests/Authorization/Voter/ClosureVoterTest.php (symfony/security-core):
//! here, beside `IsGrantedContext`, which the voter gives each closure.
//!
//! Upstream: symfony/security-core Tests/Authorization/Voter/ClosureVoterTest.php

use std::sync::{Arc, Mutex};

use php_value::Value;
use php_value::object::Closure;
use rstest::{fixture, rstest};
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::{NullToken, TokenRef, UsernamePasswordToken};
use symfony_security_core::authorization::voter::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, VoterInterface,
};
use symfony_security_core::authorization::voter::{ClosureVoter, RoleVoter};
use symfony_security_core::authorization::{
    AccessDecisionManager, AccessDecisionManagerInterface, AuthorizationChecker,
};
use symfony_security_core::user::InMemoryUser;
use symfony_security_http::attribute::IsGrantedContext;
use symfony_security_http::attribute::is_granted_context::IS_GRANTED_CONTEXT;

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

    let outer_subject = php_value::object::StdClass::object(php_value::PhpArray::new());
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
