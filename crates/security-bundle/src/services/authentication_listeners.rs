//! The constructors of the services the authenticator manager's events
//! reach (`security_authenticator.php`, `security.php` and the services
//! `SecurityExtension` and `RegisterCsrfFeaturesPass` make of them): the
//! `CheckPassportEvent`, `LoginSuccessEvent` and `AuthenticationTokenCreatedEvent`
//! listeners, the user checkers and the session authentication
//! strategy.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_http_kernel::services::argument;
use symfony_password_hasher::PasswordHasherFactoryInterface;
use symfony_security_core::Error as SecurityError;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::user::UserRef;
use symfony_security_core::user::chain_user_checker::ChainUserChecker;
use symfony_security_core::user::in_memory_user_checker::InMemoryUserChecker;
use symfony_security_core::user::user_checker_interface::UserCheckerInterface;
use symfony_security_csrf::values::token_manager_of;
use symfony_security_http::event_listener::{
    CheckCredentialsListener, CsrfProtectionListener, PasswordMigratingListener,
    SessionStrategyListener, UserCheckerListener, UserProviderListener, check_credentials_listener,
    csrf_protection_listener, password_migrating_listener, session_strategy_listener,
    user_checker_listener, user_provider_listener,
};
use symfony_security_http::session::{
    SessionAuthenticationStrategy, SessionAuthenticationStrategyInterface,
};

use super::logout::clearable_storage_of;
use super::object::ServiceObject;
use super::{add, iterable, required, string, subscriber, user_provider_of};

/// `PasswordHasherFactoryInterface::class`.
const PASSWORD_HASHER_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\PasswordHasherFactoryInterface";

/// `UserCheckerInterface::class`.
const USER_CHECKER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\UserCheckerInterface";

/// The interfaces of a user checker service.
const USER_CHECKER_INTERFACES: &[&str] = &[USER_CHECKER_INTERFACE];

/// `InMemoryUserChecker::class`.
const IN_MEMORY_USER_CHECKER: &str =
    "Symfony\\Component\\Security\\Core\\User\\InMemoryUserChecker";

/// `ChainUserChecker::class`.
const CHAIN_USER_CHECKER: &str = "Symfony\\Component\\Security\\Core\\User\\ChainUserChecker";

/// `SessionAuthenticationStrategy::class`.
const SESSION_AUTHENTICATION_STRATEGY: &str =
    "Symfony\\Component\\Security\\Http\\Session\\SessionAuthenticationStrategy";

/// `SessionAuthenticationStrategyInterface::class`.
const SESSION_AUTHENTICATION_STRATEGY_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Session\\SessionAuthenticationStrategyInterface";

/// A user checker service in the box `ChainUserChecker` takes.
struct Shared(Arc<dyn UserCheckerInterface>);

impl UserCheckerInterface for Shared {
    fn check_pre_auth(&self, user: &UserRef) -> Result<(), SecurityError> {
        self.0.check_pre_auth(user)
    }

    fn check_post_auth(
        &self,
        user: &UserRef,
        token: Option<&TokenRef>,
    ) -> Result<(), SecurityError> {
        self.0.check_post_auth(user, token)
    }
}

/// The user checker a value holds.
fn user_checker_of(value: &Value) -> Option<Arc<dyn UserCheckerInterface>> {
    ServiceObject::<dyn UserCheckerInterface>::of(value)
}

/// A user checker service.
fn user_checker_value(class: &str, checker: Arc<dyn UserCheckerInterface>) -> Value {
    ServiceObject::value(class, USER_CHECKER_INTERFACES, checker)
}

/// The password hasher factory argument.
fn hasher_factory(
    arguments: &PhpArray,
    class: &str,
) -> symfony_dependency_injection::Result<Arc<dyn PasswordHasherFactoryInterface>> {
    required(
        arguments,
        class,
        0,
        "hasherFactory",
        PASSWORD_HASHER_FACTORY_INTERFACE,
        ServiceObject::<dyn PasswordHasherFactoryInterface>::of,
    )
}

/// Declares to `registry` the constructors of these services.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add(registry, user_provider_listener::CLASS, |arguments| {
        let provider = required(
            arguments,
            user_provider_listener::CLASS,
            0,
            "userProvider",
            "Symfony\\Component\\Security\\Core\\User\\UserProviderInterface",
            user_provider_of,
        )?;
        Ok(CallableObject::new(Arc::new(UserProviderListener::new(provider))).into_value())
    });
    add(registry, check_credentials_listener::CLASS, |arguments| {
        let factory = hasher_factory(arguments, check_credentials_listener::CLASS)?;
        Ok(subscriber(
            Arc::new(CheckCredentialsListener::new(factory)),
            &[],
        ))
    });
    add(registry, password_migrating_listener::CLASS, |arguments| {
        let factory = hasher_factory(arguments, password_migrating_listener::CLASS)?;
        Ok(subscriber(
            Arc::new(PasswordMigratingListener::new(factory)),
            &[],
        ))
    });
    add(registry, user_checker_listener::CLASS, |arguments| {
        let checker = required(
            arguments,
            user_checker_listener::CLASS,
            0,
            "userChecker",
            USER_CHECKER_INTERFACE,
            user_checker_of,
        )?;
        Ok(subscriber(Arc::new(UserCheckerListener::new(checker)), &[]))
    });
    add(registry, session_strategy_listener::CLASS, |arguments| {
        let strategy = required(
            arguments,
            session_strategy_listener::CLASS,
            0,
            "sessionAuthenticationStrategy",
            SESSION_AUTHENTICATION_STRATEGY_INTERFACE,
            ServiceObject::<dyn SessionAuthenticationStrategyInterface>::of,
        )?;
        Ok(subscriber(
            Arc::new(SessionStrategyListener::new(strategy)),
            &[],
        ))
    });
    add(registry, csrf_protection_listener::CLASS, |arguments| {
        let manager = required(
            arguments,
            csrf_protection_listener::CLASS,
            0,
            "csrfTokenManager",
            "Symfony\\Component\\Security\\Csrf\\CsrfTokenManagerInterface",
            token_manager_of,
        )?;
        Ok(subscriber(
            Arc::new(CsrfProtectionListener::new(manager)),
            &[],
        ))
    });
    add(registry, IN_MEMORY_USER_CHECKER, |_| {
        Ok(user_checker_value(
            IN_MEMORY_USER_CHECKER,
            Arc::new(InMemoryUserChecker),
        ))
    });
    add(registry, CHAIN_USER_CHECKER, |arguments| {
        let checkers = iterable(arguments, CHAIN_USER_CHECKER, 0, "checkers")?
            .values()?
            .iter()
            .filter_map(user_checker_of)
            .map(|checker| Box::new(Shared(checker)) as Box<dyn UserCheckerInterface>)
            .collect();
        Ok(user_checker_value(
            CHAIN_USER_CHECKER,
            Arc::new(ChainUserChecker::new(checkers)),
        ))
    });
    add(registry, SESSION_AUTHENTICATION_STRATEGY, |arguments| {
        let strategy = string(arguments, 0, "strategy").unwrap_or_default();
        let storage = clearable_storage_of(&argument(arguments, 1, "csrfTokenStorage"));
        let strategy: Arc<dyn SessionAuthenticationStrategyInterface> =
            Arc::new(SessionAuthenticationStrategy::new(strategy, storage));
        Ok(ServiceObject::value(
            SESSION_AUTHENTICATION_STRATEGY,
            &[SESSION_AUTHENTICATION_STRATEGY_INTERFACE],
            strategy,
        ))
    });
}
