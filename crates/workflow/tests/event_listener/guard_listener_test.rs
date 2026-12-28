//! Port of Tests/EventListener/GuardListenerTest.php.
//!
//! Upstream: symfony/workflow Tests/EventListener/GuardListenerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_rustfony_workflow::event::GuardEvent;
use php2rs_rustfony_workflow::event_listener::expression_language::{
    self, GuardValidator, GuardValidatorObject,
};
use php2rs_rustfony_workflow::event_listener::{Guard, GuardExpression, GuardListener};
use php2rs_rustfony_workflow::{Marking, Transition};
use symfony_security_core::authentication::token::storage::token_storage::{
    TokenStorage, TokenStorageInterface,
};
use symfony_security_core::authentication::token::username_password_token::UsernamePasswordToken;
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::authorization::authorization_checker::{
    AuthorizationCheckerInterface, AuthorizationCheckerObject,
};
use symfony_security_core::exception::Error as SecurityError;
use symfony_security_core::role::role_hierarchy::RoleHierarchy;
use symfony_security_core::user::in_memory_user::InMemoryUser;

use crate::fixtures::Subject;

/// The mocked `AuthorizationCheckerInterface`: its answer and how many
/// times it was asked.
#[derive(Default)]
struct Checker {
    granted: bool,
    calls: AtomicUsize,
}

impl AuthorizationCheckerInterface for Checker {
    fn is_granted(
        &self,
        _attribute: &Value,
        _subject: &Value,
        _access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, SecurityError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.granted)
    }
}

/// The mocked `ValidatorInterface`: no violation or one, and how many
/// times it validated.
#[derive(Default)]
struct Validator {
    valid: bool,
    calls: AtomicUsize,
}

impl GuardValidator for Validator {
    fn violation_count(&self, _object: &Value, _groups: &Value) -> Result<usize, Thrown> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(usize::from(!self.valid))
    }
}

fn new_transition() -> Arc<Transition> {
    Arc::new(Transition::new("name", ["from"], ["to"]).unwrap())
}

/// The test case: `setUp()`'s configuration and the mocks.
struct Case {
    configuration: Vec<(String, Vec<Guard>)>,
    /// The transitions of `test_expression`'s two guard expressions.
    expression_transitions: [Arc<Transition>; 2],
    checker: Option<Arc<Checker>>,
    validator: Option<Arc<Validator>>,
    role_hierarchy: Option<Arc<RoleHierarchy>>,
}

impl Case {
    /// `setUp()`.
    fn new() -> Self {
        let expression_transitions = [new_transition(), new_transition()];
        let configuration = vec![
            (
                "test_is_granted".to_owned(),
                vec![Guard::from("is_granted(\"something\")")],
            ),
            (
                "test_is_valid".to_owned(),
                vec![Guard::from("is_valid(subject)")],
            ),
            (
                "test_expression".to_owned(),
                vec![
                    GuardExpression::new(expression_transitions[0].clone(), "!is_valid(subject)")
                        .into(),
                    GuardExpression::new(expression_transitions[1].clone(), "is_valid(subject)")
                        .into(),
                ],
            ),
        ];
        Self {
            configuration,
            expression_transitions,
            checker: None,
            validator: None,
            role_hierarchy: Some(Arc::new(RoleHierarchy::new(vec![]))),
        }
    }

    /// `configureAuthenticationChecker($isUsed, $granted)`; the expected
    /// call count is checked by [`Case::verify`].
    fn configure_authentication_checker(&mut self, granted: bool) {
        self.checker = Some(Arc::new(Checker {
            granted,
            calls: AtomicUsize::new(0),
        }));
    }

    /// `configureValidator($isUsed, $valid)`.
    fn configure_validator(&mut self, valid: bool) {
        self.validator = Some(Arc::new(Validator {
            valid,
            calls: AtomicUsize::new(0),
        }));
    }

    /// `createGuardListener()`.
    fn create_guard_listener(&self) -> GuardListener {
        let user = InMemoryUser::new(
            Some("username"),
            Some("credentials"),
            vec!["ROLE_USER".to_owned()],
            true,
        )
        .unwrap()
        .into_ref();
        let token = UsernamePasswordToken::new(user, "provider", vec!["ROLE_USER".to_owned()])
            .unwrap()
            .into_ref();
        let token_storage = Arc::new(TokenStorage::new());
        token_storage.set_token(Some(token)).unwrap();

        let checker: Arc<dyn AuthorizationCheckerInterface> = match &self.checker {
            Some(checker) => checker.clone(),
            // `$this->createStub(AuthorizationCheckerInterface::class)`
            None => Arc::new(Checker::default()),
        };
        let validator: Arc<dyn GuardValidator> = match &self.validator {
            Some(validator) => validator.clone(),
            // `(new ValidatorBuilder())->getValidator()`: none of the
            // tests that leave the mock out evaluates is_valid().
            None => Arc::new(Validator::default()),
        };
        GuardListener::new(
            self.configuration.clone(),
            Arc::new(expression_language::new().unwrap()),
            token_storage as Arc<dyn TokenStorageInterface>,
            AuthorizationCheckerObject::value("Mock_AuthorizationCheckerInterface", checker),
            // `$this->createStub(AuthenticationTrustResolverInterface::class)`:
            // no expression here uses it.
            Value::Null,
            self.role_hierarchy.clone().map(|hierarchy| hierarchy as _),
            GuardValidatorObject::value(validator),
        )
    }

    /// The `expects($this->once())` / `expects($this->never())` checks:
    /// how many times the checker and the validator were called.
    fn calls(&self) -> (usize, usize) {
        (
            self.checker
                .as_ref()
                .map_or(0, |c| c.calls.load(Ordering::SeqCst)),
            self.validator
                .as_ref()
                .map_or(0, |v| v.calls.load(Ordering::SeqCst)),
        )
    }
}

/// `createEvent($transition)`.
fn create_event(transition: Option<Arc<Transition>>) -> GuardEvent {
    let subject = Subject::new();
    let transition = transition.unwrap_or_else(new_transition);
    GuardEvent::new(subject.object(), Marking::new(), transition, None)
}

#[test]
fn testWithNotSupportedEvent() {
    let mut case = Case::new();
    let mut event = create_event(None);
    case.configure_authentication_checker(true);
    case.configure_validator(true);

    case.create_guard_listener()
        .on_transition(&mut event, "not supported")
        .unwrap();

    assert_eq!((event.is_blocked(), case.calls()), (false, (0, 0)));
}

#[test]
fn testWithSecuritySupportedEventAndReject() {
    let mut case = Case::new();
    let mut event = create_event(None);
    case.configure_authentication_checker(false);

    case.create_guard_listener()
        .on_transition(&mut event, "test_is_granted")
        .unwrap();

    assert_eq!((event.is_blocked(), case.calls()), (true, (1, 0)));
}

#[test]
fn testWithSecuritySupportedEventAndAccept() {
    let mut case = Case::new();
    let mut event = create_event(None);
    case.configure_authentication_checker(true);

    case.create_guard_listener()
        .on_transition(&mut event, "test_is_granted")
        .unwrap();

    assert_eq!((event.is_blocked(), case.calls()), (false, (1, 0)));
}

#[test]
fn testWithValidatorSupportedEventAndReject() {
    let mut case = Case::new();
    let mut event = create_event(None);
    case.configure_validator(false);

    case.create_guard_listener()
        .on_transition(&mut event, "test_is_valid")
        .unwrap();

    assert_eq!((event.is_blocked(), case.calls()), (true, (0, 1)));
}

#[test]
fn testWithValidatorSupportedEventAndAccept() {
    let mut case = Case::new();
    let mut event = create_event(None);
    case.configure_validator(true);

    case.create_guard_listener()
        .on_transition(&mut event, "test_is_valid")
        .unwrap();

    assert_eq!((event.is_blocked(), case.calls()), (false, (0, 1)));
}

#[test]
fn testWithGuardExpressionWithNotSupportedTransition() {
    let mut case = Case::new();
    let mut event = create_event(None);
    case.configure_validator(true);

    case.create_guard_listener()
        .on_transition(&mut event, "test_expression")
        .unwrap();

    assert_eq!((event.is_blocked(), case.calls()), (false, (0, 0)));
}

#[test]
fn testWithGuardExpressionWithSupportedTransition() {
    let mut case = Case::new();
    let mut event = create_event(Some(case.expression_transitions[1].clone()));
    case.configure_validator(true);

    case.create_guard_listener()
        .on_transition(&mut event, "test_expression")
        .unwrap();

    assert_eq!((event.is_blocked(), case.calls()), (false, (0, 1)));
}

#[test]
fn testGuardExpressionBlocks() {
    let mut case = Case::new();
    let mut event = create_event(Some(case.expression_transitions[1].clone()));
    case.configure_validator(false);

    case.create_guard_listener()
        .on_transition(&mut event, "test_expression")
        .unwrap();

    assert_eq!((event.is_blocked(), case.calls()), (true, (0, 1)));
}

#[test]
fn testRoleNamesWithoutRoleHierarchy() {
    let mut event = create_event(None);
    let mut case = Case::new();
    case.configuration = vec![(
        "test_role_names".to_owned(),
        vec![Guard::from("\"ROLE_USER\" in role_names")],
    )];
    case.role_hierarchy = None;

    case.create_guard_listener()
        .on_transition(&mut event, "test_role_names")
        .unwrap();

    assert!(!event.is_blocked());
}
