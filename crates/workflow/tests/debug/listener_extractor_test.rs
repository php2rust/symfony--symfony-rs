//! Port of Tests/Debug/ListenerExtractorTest.php.
//!
//! `[self::class, 'noop']` (a static method) is the method listener on an
//! object of the test class: both have the title `Class::noop()`.
//!
//! Upstream: symfony/workflow Tests/Debug/ListenerExtractorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, php_array};
use php2rs_rustfony_workflow::debug::ListenerExtractor;
use php2rs_rustfony_workflow::event_listener::expression_language::{
    self, GuardValidator, GuardValidatorObject,
};
use php2rs_rustfony_workflow::event_listener::{Guard, GuardListener};
use php2rs_rustfony_workflow::{Workflow, WorkflowInterface};
use symfony_event_dispatcher::{
    Callable, Closure, EventDispatcher, EventDispatcherInterface, EventObject, Listener, Throwable,
};
use symfony_security_core::authentication::token::storage::token_storage::{
    TokenStorage, TokenStorageInterface,
};
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::authorization::authorization_checker::{
    AuthorizationCheckerInterface, AuthorizationCheckerObject,
};
use symfony_security_core::exception::Error as SecurityError;
use symfony_security_core::role::role_hierarchy::RoleHierarchy;

use crate::workflow_builder::{
    create_complex_workflow_definition, create_simple_workflow_definition,
};

/// `$this` of the test: an object of the test class with `noop()`.
pub struct TestCase(pub &'static str);

impl Callable for TestCase {
    fn class(&self) -> &'static str {
        self.0
    }

    fn call(
        &self,
        _method: &str,
        _event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        Ok(())
    }
}

/// `$this->createStub(AuthorizationCheckerInterface::class)`.
struct Checker;

impl AuthorizationCheckerInterface for Checker {
    fn is_granted(
        &self,
        _attribute: &Value,
        _subject: &Value,
        _access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, SecurityError> {
        Ok(false)
    }
}

/// `(new ValidatorBuilder())->getValidator()`: never called here.
struct Validator;

impl GuardValidator for Validator {
    fn violation_count(&self, _object: &Value, _groups: &Value) -> Result<usize, Thrown> {
        Ok(0)
    }
}

/// The two workflows and the dispatcher of the test, with its listeners
/// on `workflow.workflow2.leave.a` and the guard listener.
pub fn set_up(test_class: &'static str) -> (Arc<Workflow>, Arc<Workflow>, Arc<EventDispatcher>) {
    let workflow1 = Workflow::new(
        Arc::new(create_complex_workflow_definition()),
        None,
        None,
        "workflow1",
        None,
    )
    .unwrap();
    let workflow2 = Workflow::new(
        Arc::new(create_simple_workflow_definition()),
        None,
        None,
        "workflow2",
        None,
    )
    .unwrap();
    let dispatcher = Arc::new(EventDispatcher::new());
    let this: Arc<dyn Callable> = Arc::new(TestCase(test_class));
    let event = "workflow.workflow2.leave.a";
    for listener in [
        Listener::closure(|_, _, _| Ok(())),
        Listener::method(
            &(Arc::new(TestCase(test_class)) as Arc<dyn Callable>),
            "noop",
        ),
        Listener::method(&this, "noop"),
        Listener::Closure(Closure::from_method(this.clone(), "noop")),
        Listener::function("var_dump", |_, _, _| Ok(())),
    ] {
        dispatcher.add_listener(event, listener, 0).unwrap();
    }
    let guard_listener: Arc<dyn Callable> = Arc::new(GuardListener::new(
        vec![(
            "workflow.workflow2.guard.t1".to_owned(),
            vec![Guard::from("my_expression")],
        )],
        Arc::new(expression_language::new().unwrap()),
        Arc::new(TokenStorage::new()) as Arc<dyn TokenStorageInterface>,
        AuthorizationCheckerObject::value("Mock_AuthorizationCheckerInterface", Arc::new(Checker)),
        Value::Null,
        Some(Arc::new(RoleHierarchy::new(vec![]))),
        GuardValidatorObject::value(Arc::new(Validator)),
    ));
    dispatcher
        .add_listener(
            "workflow.workflow2.guard.t1",
            Listener::method(&guard_listener, "onTransition"),
            0,
        )
        .unwrap();
    (workflow1, workflow2, dispatcher)
}

/// `$array[$key]`.
pub fn at(value: &Value, key: impl Into<Key>) -> Value {
    match value {
        Value::Array(array) => array.get(&key.into()).cloned().unwrap_or_default(),
        _ => Value::Null,
    }
}

/// `$descriptions[$i]['title']` as text.
pub fn title(descriptions: &Value, i: i64) -> String {
    at(&at(descriptions, i), "title")
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

#[test]
fn test() {
    const CLASS: &str = "Symfony\\Component\\Workflow\\Tests\\Debug\\ListenerExtractorTest";
    let (workflow1, workflow2, dispatcher) = set_up(CLASS);

    let extractor = ListenerExtractor::new(Some(dispatcher));

    let workflow1 = extractor
        .extract_listeners(workflow1.get_name(), workflow1.get_definition())
        .unwrap();

    assert_eq!(PhpArray::new(), workflow1);

    let workflow2 = Value::Array(
        extractor
            .extract_listeners(workflow2.get_name(), workflow2.get_definition())
            .unwrap(),
    );
    let descriptions = at(&at(&workflow2, "place__a"), "workflow.workflow2.leave.a");
    let guard = at(
        &at(
            &at(&workflow2, "transition__0"),
            "workflow.workflow2.guard.t1",
        ),
        0,
    );
    let noop = format!("{CLASS}::noop()");
    assert_eq!(
        (
            title(&descriptions, 0).contains("Closure"),
            (1..=4).map(|i| title(&descriptions, i)).collect::<Vec<_>>(),
            at(&descriptions, 5),
            at(&guard, "title"),
            at(&guard, "guardExpressions"),
        ),
        (
            true,
            vec![noop.clone(), noop.clone(), noop, "var_dump()".to_owned()],
            Value::Null,
            Value::from(
                "Symfony\\Component\\Workflow\\EventListener\\GuardListener::onTransition()"
            ),
            Value::Array(php_array!["my_expression"]),
        )
    );
}
