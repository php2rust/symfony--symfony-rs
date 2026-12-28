//! Port of Tests/Authorization/AuthorizationCheckerTest.php.
//!
//! Upstream: symfony/security-core Tests/Authorization/AuthorizationCheckerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_security_core::authentication::token::UsernamePasswordToken;
use php2rs_rustfony_security_core::authentication::token::null_token::NULL_TOKEN;
use php2rs_rustfony_security_core::authentication::token::storage::{
    TokenStorage, TokenStorageInterface,
};
use php2rs_rustfony_security_core::authentication::token::token_interface::{
    OFFLINE_TOKEN_INTERFACE, is_instance_of,
};
use php2rs_rustfony_security_core::authorization::authorization_checker::{
    GuestAuthorizationCheckerInterface, OfflineToken,
};
use php2rs_rustfony_security_core::authorization::{
    AuthorizationChecker, AuthorizationCheckerInterface, UserAuthorizationCheckerInterface,
};
use rstest::rstest;

use crate::common::{roles, same, user};
use crate::mocks::{Call, MockAccessDecisionManager};

/// `setUp()`: the checker, its token storage and the mocked manager's
/// calls.
fn set_up(
    decide: bool,
) -> (
    AuthorizationChecker,
    Arc<TokenStorage>,
    Arc<Mutex<Vec<Call>>>,
) {
    let manager = MockAccessDecisionManager {
        decide,
        ..MockAccessDecisionManager::default()
    };
    let calls = Arc::clone(&manager.calls);
    let token_storage = Arc::new(TokenStorage::new());
    let checker = AuthorizationChecker::new(
        Arc::clone(&token_storage) as Arc<dyn TokenStorageInterface>,
        Arc::new(manager),
    );
    (checker, token_storage, calls)
}

/// `new \stdClass()`.
fn std_class() -> Value {
    Value::new_object(php2rs_compatibility_tools::value::object::StdClass::default())
}

#[test]
fn testVoteWithoutAuthenticationToken() {
    let (authorization_checker, _, calls) = set_up(false);

    authorization_checker
        .is_granted(&Value::from("ROLE_FOO"), &Value::Null, None)
        .unwrap();

    let calls = calls.lock().unwrap();
    assert_eq!(1, calls.len());
    assert_eq!(NULL_TOKEN, calls[0].token.as_ref().unwrap().class());
}

#[test]
fn testVoteWithStoredOfflineTokenWithoutUser() {
    let (authorization_checker, token_storage, calls) = set_up(false);
    token_storage
        .set_token(Some(OfflineToken::new_ref(Vec::new(), None)))
        .unwrap();

    assert!(
        !authorization_checker
            .is_granted(&Value::from("ROLE_FOO"), &Value::Null, None)
            .unwrap()
    );
    let calls = calls.lock().unwrap();
    assert_eq!(1, calls.len());
    assert_eq!(NULL_TOKEN, calls[0].token.as_ref().unwrap().class());
}

#[rstest]
#[case::granted(true)]
#[case::denied(false)]
fn testIsGranted(#[case] decide: bool) {
    let (authorization_checker, token_storage, calls) = set_up(decide);
    let token = UsernamePasswordToken::new(
        user("username", Some("password"), &["ROLE_USER"]),
        "provider",
        roles(&["ROLE_USER"]),
    )
    .unwrap()
    .into_ref();

    token_storage.set_token(Some(token)).unwrap();
    assert_eq!(
        decide,
        authorization_checker
            .is_granted(&Value::from("ROLE_FOO"), &Value::Null, None)
            .unwrap()
    );
    assert_eq!(1, calls.lock().unwrap().len());
}

#[test]
fn testIsGrantedWithObjectAttribute() {
    let (authorization_checker, token_storage, calls) = set_up(true);
    let attribute = std_class();

    let token = UsernamePasswordToken::new(
        user("username", Some("password"), &["ROLE_USER"]),
        "provider",
        roles(&["ROLE_USER"]),
    )
    .unwrap()
    .into_ref();

    token_storage.set_token(Some(Arc::clone(&token))).unwrap();
    assert!(
        authorization_checker
            .is_granted(&attribute, &Value::Null, None)
            .unwrap()
    );
    let calls = calls.lock().unwrap();
    assert_eq!(1, calls.len());
    assert!(same(&token, calls[0].token.as_ref().unwrap()));
    assert!(calls[0].attributes[0].identical(&attribute));
}

#[rstest]
#[case::denied(false, &["ROLE_USER"])]
#[case::granted(true, &["ROLE_USER", "ROLE_FOO"])]
fn testIsGrantedForUser(#[case] decide: bool, #[case] user_roles: &[&str]) {
    let (authorization_checker, _, calls) = set_up(decide);
    let user = user("username", Some("password"), user_roles);

    assert_eq!(
        decide,
        authorization_checker
            .is_granted_for_user(&user, &Value::from("ROLE_FOO"), &Value::Null, None)
            .unwrap()
    );
    let calls = calls.lock().unwrap();
    assert_eq!(1, calls.len());
    let token = calls[0].token.as_ref().unwrap();
    assert!(is_instance_of(&**token, OFFLINE_TOKEN_INTERFACE));
    assert!(same(&user, &token.get_user().unwrap()));
    assert_eq!(vec![Value::from("ROLE_FOO")], calls[0].attributes);
}

#[rstest]
#[case::denied(false)]
#[case::granted(true)]
fn testIsGrantedForGuest(#[case] decide: bool) {
    let (authorization_checker, _, calls) = set_up(decide);

    assert_eq!(
        decide,
        authorization_checker
            .is_granted_for_user_or_guest(None, &Value::from("ROLE_FOO"), &Value::Null, None)
            .unwrap()
    );
    let calls = calls.lock().unwrap();
    assert_eq!(1, calls.len());
    let token = calls[0].token.as_ref().unwrap();
    assert!(is_instance_of(&**token, OFFLINE_TOKEN_INTERFACE));
    assert!(token.get_user().is_none());
    assert_eq!(0, token.get_role_names().len());
    assert_eq!(vec![Value::from("ROLE_FOO")], calls[0].attributes);
}

#[test]
fn testIsGrantedForUserWithObjectAttribute() {
    let (authorization_checker, _, calls) = set_up(true);
    let attribute = std_class();

    let user = user("username", Some("password"), &["ROLE_USER"]);

    assert!(
        authorization_checker
            .is_granted_for_user(&user, &attribute, &Value::Null, None)
            .unwrap()
    );
    let calls = calls.lock().unwrap();
    assert!(is_instance_of(
        &**calls[0].token.as_ref().unwrap(),
        OFFLINE_TOKEN_INTERFACE
    ));
    assert!(calls[0].attributes[0].identical(&attribute));
}
