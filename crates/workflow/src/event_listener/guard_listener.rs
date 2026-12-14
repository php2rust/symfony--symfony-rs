//! Port of Symfony\Component\Workflow\EventListener\GuardListener.php:
//! blocks a transition whose guard expression is false.
//!
//! The configuration is upstream's array: for an event name, one
//! expression or a list of expressions and [`GuardExpression`]s.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow EventListener/GuardListener.php

use std::sync::Arc;

use php_value::{Object, PhpArray, Thrown, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, Throwable, UndefinedMethod,
};
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_security_core::authentication::token::storage::token_storage::TokenStorageInterface;
use symfony_security_core::authentication::token::token_interface::token_value;
use symfony_security_core::role::RoleHierarchyInterface;

use crate::event::GuardEvent;
use crate::event_listener::GuardExpression;
use crate::exception::{Error, Result};
use crate::transition_blocker::TransitionBlocker;

/// One guard of an event's configuration.
#[derive(Debug, Clone)]
pub enum Guard {
    /// An expression for every transition of the event.
    Expression(String),
    /// An expression for one transition.
    Transition(GuardExpression),
}

impl From<&str> for Guard {
    fn from(expression: &str) -> Self {
        Self::Expression(expression.to_owned())
    }
}

impl From<GuardExpression> for Guard {
    fn from(guard: GuardExpression) -> Self {
        Self::Transition(guard)
    }
}

pub struct GuardListener {
    configuration: Vec<(String, Vec<Guard>)>,
    expression_language: Arc<ExpressionLanguage>,
    token_storage: Arc<dyn TokenStorageInterface>,
    authorization_checker: Value,
    trust_resolver: Value,
    role_hierarchy: Option<Arc<dyn RoleHierarchyInterface>>,
    validator: Value,
}

impl std::fmt::Debug for GuardListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuardListener")
            .field("configuration", &self.configuration)
            .finish_non_exhaustive()
    }
}

impl GuardListener {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\EventListener\\GuardListener";

    /// `new GuardListener($configuration, $expressionLanguage,
    /// $tokenStorage, $authorizationChecker, $trustResolver,
    /// $roleHierarchy, $validator)`. The authorization checker, the trust
    /// resolver and the validator are the PHP values the expressions see
    /// (`auth_checker`, `trust_resolver`, `validator`).
    pub fn new(
        configuration: Vec<(String, Vec<Guard>)>,
        expression_language: Arc<ExpressionLanguage>,
        token_storage: Arc<dyn TokenStorageInterface>,
        authorization_checker: Value,
        trust_resolver: Value,
        role_hierarchy: Option<Arc<dyn RoleHierarchyInterface>>,
        validator: Value,
    ) -> Self {
        Self {
            configuration,
            expression_language,
            token_storage,
            authorization_checker,
            trust_resolver,
            role_hierarchy,
            validator,
        }
    }

    /// `onTransition($event, $eventName)`.
    ///
    /// # Errors
    ///
    /// What an expression or the token storage throws.
    pub fn on_transition(&self, event: &mut GuardEvent, event_name: &str) -> Result<()> {
        let Some((_, event_configuration)) = self
            .configuration
            .iter()
            .find(|(name, _)| name == event_name)
        else {
            return Ok(());
        };

        for guard in event_configuration {
            match guard {
                Guard::Transition(guard) => {
                    if !Arc::ptr_eq(guard.get_transition(), event.transition()) {
                        continue;
                    }
                    self.validate_guard_expression(event, guard.get_expression())?;
                }
                Guard::Expression(expression) => {
                    self.validate_guard_expression(event, expression)?;
                }
            }
        }
        Ok(())
    }

    /// `validateGuardExpression($event, $expression)`.
    fn validate_guard_expression(&self, event: &mut GuardEvent, expression: &str) -> Result<()> {
        let variables = self.get_variables(event)?;
        let result = self
            .expression_language
            .evaluate(expression, &variables)
            .map_err(|e| {
                Error::thrown(Thrown::new(
                    e.class().name(),
                    e.message().to_string_lossy().into_owned(),
                    0,
                ))
            })?;
        if !result.is_truthy() {
            let blocker =
                TransitionBlocker::create_blocked_by_expression_guard_listener(expression);
            event.add_transition_blocker(blocker);
        }
        Ok(())
    }

    /// `getVariables($event)`: code should be in sync with security-core's
    /// `ExpressionVoter`.
    fn get_variables(&self, event: &GuardEvent) -> Result<PhpArray> {
        let token = self
            .token_storage
            .get_token()
            .map_err(|e| Error::thrown(e.to_thrown()))?;

        let mut variables = PhpArray::new();
        variables.insert("subject", Value::Object(event.get_subject().clone()));
        // needed for the is_granted expression function
        variables.insert("auth_checker", self.authorization_checker.clone());
        // needed for the is_* expression function
        variables.insert("trust_resolver", self.trust_resolver.clone());
        // needed for the is_valid expression function
        variables.insert("validator", self.validator.clone());

        let Some(token) = token else {
            variables.insert("token", Value::Null);
            variables.insert("user", Value::Null);
            variables.insert("role_names", Value::Array(PhpArray::new()));
            return Ok(variables);
        };

        let Some(role_hierarchy) = &self.role_hierarchy else {
            return Err(Error::thrown(Thrown::new(
                "Error",
                "Call to a member function getReachableRoleNames() on null",
                0,
            )));
        };
        let role_names = role_hierarchy.get_reachable_role_names(&token.get_role_names());
        variables.insert("token", token_value(&token));
        variables.insert(
            "user",
            token
                .get_user()
                .map_or(Value::Null, |user| Value::Object(user as Object)),
        );
        variables.insert(
            "role_names",
            Value::Array(PhpArray::list(role_names.into_iter().map(Value::from))),
        );
        Ok(variables)
    }
}

impl GuardListener {
    /// The `configuration` property (`ListenerExtractor` reads it by
    /// reflection).
    pub(crate) fn configuration(&self) -> &[(String, Vec<Guard>)] {
        &self.configuration
    }
}

/// `[$guardListener, 'onTransition']` as an event listener.
impl Callable for GuardListener {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> std::result::Result<(), Throwable> {
        if !method.eq_ignore_ascii_case("onTransition") {
            return Err(UndefinedMethod::error(Self::CLASS, method));
        }
        let class = event.class().to_owned();
        let Some(event) = event.downcast_mut::<GuardEvent>() else {
            return Err(format!(
                "{}::onTransition(): Argument #1 ($event) must be of type Symfony\\Component\\Workflow\\Event\\GuardEvent, {class} given",
                Self::CLASS,
            )
            .into());
        };
        self.on_transition(event, event_name)
            .map_err(|e| Box::new(e) as Throwable)
    }
}
