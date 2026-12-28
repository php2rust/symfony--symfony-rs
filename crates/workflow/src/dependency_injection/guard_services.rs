//! The run-time constructors of the guard listener's services (feature
//! `security`): `GuardExpression`, `ExpressionLanguage` and
//! `GuardListener`.
//!
//! The `validator` service is the value that the expressions see; an
//! `is_valid()` guard needs a
//! [`GuardValidatorObject`](crate::event_listener::expression_language::GuardValidatorObject).
//! `ExpressionLanguage` keeps the parsed expressions in memory only: its
//! cache pool argument is not used.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::{Error, ErrorKind, Result};
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_security_core::authentication::token::storage::token_storage::{
    TOKEN_STORAGE_INTERFACE, token_storage_of,
};
use symfony_security_core::role::role_hierarchy::role_hierarchy_of;

use super::services::{ServiceObject, add, argument, text, transition_of, type_error};
use crate::event_listener::guard_listener::Guard;
use crate::event_listener::{GuardExpression, GuardListener, expression_language};
use crate::transition::Transition;

/// `ExpressionLanguage::class`.
const EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\Workflow\\EventListener\\ExpressionLanguage";

/// `new GuardExpression($transition, $expression)`.
fn new_guard_expression(arguments: &PhpArray) -> Result<Value> {
    let given = argument(arguments, 0, "transition");
    let transition = transition_of(&given).ok_or_else(|| {
        type_error(
            &format!("{}::__construct", GuardExpression::CLASS),
            0,
            "transition",
            Transition::CLASS,
            &given,
        )
    })?;
    let expression = text(&argument(arguments, 1, "expression"));
    Ok(ServiceObject::value(
        GuardExpression::CLASS,
        &[],
        Arc::new(GuardExpression::new(transition, expression)),
    ))
}

/// `new ExpressionLanguage($cache)`.
fn new_expression_language(_: &PhpArray) -> Result<Value> {
    let language = expression_language::new().map_err(|e| {
        Error::new(
            ErrorKind::Other(e.class().name().to_owned()),
            e.message().to_string_lossy(),
        )
    })?;
    Ok(ServiceObject::value(
        EXPRESSION_LANGUAGE,
        &["Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage"],
        Arc::new(language),
    ))
}

/// One guard of the configuration.
fn guard(value: &Value) -> Guard {
    ServiceObject::<GuardExpression>::of(value).map_or_else(
        || Guard::Expression(text(value)),
        |guard| Guard::Transition((*guard).clone()),
    )
}

/// `new GuardListener($configuration, $expressionLanguage, $tokenStorage,
/// $authorizationChecker, $trustResolver, $roleHierarchy, $validator)`.
fn new_guard_listener(arguments: &PhpArray) -> Result<Value> {
    let error = |position, name, expected: &str, given: &Value| {
        type_error(
            &format!("{}::__construct", GuardListener::CLASS),
            position,
            name,
            expected,
            given,
        )
    };
    let given = argument(arguments, 0, "configuration");
    let configuration = given
        .as_array()
        .ok_or_else(|| error(0, "configuration", "array", &given))?
        .iter()
        .map(|(event, guards)| {
            let guards = match guards {
                Value::Array(guards) => guards.values().map(guard).collect(),
                one => vec![guard(one)],
            };
            (String::from_utf8_lossy(&event.bytes()).into_owned(), guards)
        })
        .collect();
    let given = argument(arguments, 1, "expressionLanguage");
    let language = ServiceObject::<ExpressionLanguage>::of(&given)
        .ok_or_else(|| error(1, "expressionLanguage", EXPRESSION_LANGUAGE, &given))?;
    let given = argument(arguments, 2, "tokenStorage");
    let token_storage = token_storage_of(&given)
        .ok_or_else(|| error(2, "tokenStorage", TOKEN_STORAGE_INTERFACE, &given))?;
    let role_hierarchy = match argument(arguments, 5, "roleHierarchy") {
        Value::Null => None,
        given => Some(role_hierarchy_of(&given).ok_or_else(|| {
            error(
                5,
                "roleHierarchy",
                "?Symfony\\Component\\Security\\Core\\Role\\RoleHierarchyInterface",
                &given,
            )
        })?),
    };
    let listener = GuardListener::new(
        configuration,
        language,
        token_storage,
        argument(arguments, 3, "authorizationChecker"),
        argument(arguments, 4, "trustResolver"),
        role_hierarchy,
        argument(arguments, 6, "validator"),
    );
    Ok(CallableObject::new(Arc::new(listener)).into_value())
}

/// Declares the classes to `registry`.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add(registry, GuardExpression::CLASS, &[], new_guard_expression);
    add(registry, EXPRESSION_LANGUAGE, &[], new_expression_language);
    add(registry, GuardListener::CLASS, &[], new_guard_listener);
}
