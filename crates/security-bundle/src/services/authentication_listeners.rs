//! The constructors of the services the authenticator manager's events
//! reach (`security_authenticator.php`, `security.php` and the services
//! `SecurityExtension` and `RegisterCsrfFeaturesPass` make of them): the
//! `CheckPassportEvent`, `LoginSuccessEvent` and `AuthenticationTokenCreatedEvent`
//! listeners, the user checkers and the session authentication
//! strategy.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_event_dispatcher::dependency_injection::{CallableObject, full_dispatcher_of};
use symfony_http_kernel::event::ExpressionEvaluator;
use symfony_http_kernel::expression_services::ExpressionLanguageObject;
use symfony_http_kernel::services::argument;
use symfony_password_hasher::PasswordHasherFactoryInterface;
use symfony_security_core::Error as SecurityError;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::user::chain_user_checker::ChainUserChecker;
use symfony_security_core::user::in_memory_user_checker::InMemoryUserChecker;
use symfony_security_core::user::user_checker_interface::UserCheckerInterface;
use symfony_security_core::user::{UserCheckerObject, UserRef};
use symfony_security_csrf::values::token_manager_of;
use symfony_security_http::event_listener::is_csrf_token_valid_attribute_listener::IS_CSRF_TOKEN_VALID_ATTRIBUTE_LISTENER;
use symfony_security_http::event_listener::{
    CheckCredentialsListener, CsrfProtectionListener, IsCsrfTokenValidAttributeListener,
    PasswordMigratingListener, SessionStrategyListener, UserCheckerListener, UserProviderListener,
    authentication_proofs_listener, check_credentials_listener, csrf_protection_listener,
    password_migrating_listener, refreshed_user_checker_listener, session_strategy_listener,
    user_checker_listener, user_not_found_password_check_listener, user_provider_listener,
};
use symfony_security_http::firewall::switch_user_listener::SwitchUserListener;
use symfony_security_http::http_utils::{HttpUtils, UrlGenerator};
use symfony_security_http::session::{
    SessionAuthenticationStrategy, SessionAuthenticationStrategyInterface,
};

use super::logout::clearable_storage_of;
use super::object::ServiceObject;
use super::{
    access_decision_manager_of, add, clock, container_error, iterable, listener, logger, optional,
    required, router, string, subscriber, token_storage_argument, user_provider_of,
};

/// `PasswordHasherFactoryInterface::class`.
const PASSWORD_HASHER_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\PasswordHasherFactoryInterface";

/// `UserCheckerInterface::class`.
pub(super) const USER_CHECKER_INTERFACE: &str =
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
pub fn user_checker_of(value: &Value) -> Option<Arc<dyn UserCheckerInterface>> {
    ServiceObject::<dyn UserCheckerInterface>::of(value)
        .or_else(|| Some(Arc::new(UserCheckerObject::of(value)?)))
}

/// A user checker service.
fn user_checker_value(class: &str, checker: Arc<dyn UserCheckerInterface>) -> Value {
    ServiceObject::with_methods(
        class,
        USER_CHECKER_INTERFACES,
        checker,
        super::by_name::USER_CHECKER_METHODS,
    )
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

/// `SwitchUserListener::class`.
const SWITCH_USER_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\Firewall\\SwitchUserListener";

/// `new SwitchUserListener(...)` (`security.authentication.switchuser_listener`).
fn switch_user_listener(arguments: &PhpArray) -> symfony_dependency_injection::Result<Value> {
    let class = SWITCH_USER_LISTENER;
    let token_storage = token_storage_argument(arguments, class, 0)?;
    let provider = required(
        arguments,
        class,
        1,
        "provider",
        "Symfony\\Component\\Security\\Core\\User\\UserProviderInterface",
        user_provider_of,
    )?;
    let checker = required(
        arguments,
        class,
        2,
        "userChecker",
        USER_CHECKER_INTERFACE,
        user_checker_of,
    )?;
    let firewall_name = string(arguments, 3, "firewallName").unwrap_or_default();
    let manager = required(
        arguments,
        class,
        4,
        "accessDecisionManager",
        "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManagerInterface",
        access_decision_manager_of,
    )?;
    let dispatcher = optional(
        arguments,
        class,
        8,
        "dispatcher",
        "Symfony\\Contracts\\EventDispatcher\\EventDispatcherInterface",
        full_dispatcher_of,
    )?;
    let url_generator =
        router(arguments, 10, "urlGenerator").map(|router| router as Arc<dyn UrlGenerator>);
    let target_route = string(arguments, 11, "targetRoute");
    let http_utils = optional(
        arguments,
        class,
        12,
        "httpUtils",
        "Symfony\\Component\\Security\\Http\\HttpUtils",
        ServiceObject::<HttpUtils>::of,
    )?;
    let csrf_token_manager = optional(
        arguments,
        class,
        14,
        "csrfTokenManager",
        "Symfony\\Component\\Security\\Csrf\\CsrfTokenManagerInterface",
        token_manager_of,
    )?;
    let switch_user =
        SwitchUserListener::new(token_storage, provider, checker, &firewall_name, manager)
            .map_err(|e| container_error(&e))?
            .with_logger(logger(&argument(arguments, 5, "logger")))
            .with_username_parameter(
                &string(arguments, 6, "usernameParameter")
                    .unwrap_or_else(|| "_switch_user".to_owned()),
            )
            .with_role(
                &string(arguments, 7, "role")
                    .unwrap_or_else(|| "ROLE_ALLOWED_TO_SWITCH".to_owned()),
            )
            .with_dispatcher(dispatcher)
            .with_stateless(argument(arguments, 9, "stateless").is_truthy())
            .with_target_route(url_generator, target_route.as_deref())
            .with_path(http_utils, string(arguments, 13, "path").as_deref())
            .map_err(|e| container_error(&e))?
            .with_csrf(
                csrf_token_manager,
                &string(arguments, 15, "csrfParameter").unwrap_or_else(|| "_csrf_token".to_owned()),
                &string(arguments, 16, "csrfTokenId").unwrap_or_else(|| "switch_user".to_owned()),
            );
    Ok(listener(class, Arc::new(switch_user)))
}

/// `new IsCsrfTokenValidAttributeListener($csrfTokenManager,
/// $expressionLanguage)`: without the second argument it makes its own
/// `ExpressionLanguage`, as PHP does.
fn is_csrf_token_valid_attribute_listener(
    arguments: &PhpArray,
) -> symfony_dependency_injection::Result<Value> {
    let manager = required(
        arguments,
        IS_CSRF_TOKEN_VALID_ATTRIBUTE_LISTENER,
        0,
        "csrfTokenManager",
        "Symfony\\Component\\Security\\Csrf\\CsrfTokenManagerInterface",
        token_manager_of,
    )?;
    let listener = IsCsrfTokenValidAttributeListener::new(
        manager,
        ExpressionLanguageObject::created(&argument(arguments, 1, "expressionLanguage"))?
            .map(|language| language as Arc<dyn ExpressionEvaluator>),
    );
    Ok(subscriber(Arc::new(listener), &[]))
}

/// Declares to `registry` the constructors of these services.
#[expect(
    clippy::too_many_lines,
    reason = "one table of the services and their constructor arguments"
)]
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add(registry, SWITCH_USER_LISTENER, switch_user_listener);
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
        let factory = optional(
            arguments,
            user_checker_listener::CLASS,
            1,
            "hasherFactory",
            PASSWORD_HASHER_FACTORY_INTERFACE,
            ServiceObject::<dyn PasswordHasherFactoryInterface>::of,
        )?;
        let hash_ldap_passwords = argument(arguments, 2, "hashLdapPasswords").is_truthy();
        Ok(subscriber(
            Arc::new(UserCheckerListener::new(
                checker,
                factory,
                hash_ldap_passwords,
            )),
            &[],
        ))
    });
    // `new RefreshedUserCheckerListener($userChecker)`.
    add(
        registry,
        refreshed_user_checker_listener::CLASS,
        |arguments| {
            let checker = required(
                arguments,
                refreshed_user_checker_listener::CLASS,
                0,
                "userChecker",
                USER_CHECKER_INTERFACE,
                user_checker_of,
            )?;
            Ok(CallableObject::new(Arc::new(
                refreshed_user_checker_listener::RefreshedUserCheckerListener::new(checker),
            ))
            .into_value())
        },
    );
    // `new UserNotFoundPasswordCheckListener($hasherFactory, $userClass,
    // $hashLdapPasswords = false)`.
    add(
        registry,
        user_not_found_password_check_listener::CLASS,
        |arguments| {
            let factory = hasher_factory(arguments, user_not_found_password_check_listener::CLASS)?;
            Ok(subscriber(
                Arc::new(
                    user_not_found_password_check_listener::UserNotFoundPasswordCheckListener::new(
                        factory,
                        string(arguments, 1, "userClass").unwrap_or_default(),
                        argument(arguments, 2, "hashLdapPasswords").is_truthy(),
                    ),
                ),
                &[],
            ))
        },
    );
    // `new AuthenticationProofsListener($clock = null)`.
    add(
        registry,
        authentication_proofs_listener::CLASS,
        |arguments| {
            let clock = clock(arguments, authentication_proofs_listener::CLASS, 0, "clock")?;
            Ok(subscriber(
                Arc::new(authentication_proofs_listener::AuthenticationProofsListener::new(clock)),
                &[],
            ))
        },
    );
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
    add(
        registry,
        IS_CSRF_TOKEN_VALID_ATTRIBUTE_LISTENER,
        is_csrf_token_valid_attribute_listener,
    );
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
