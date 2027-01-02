//! The constructors of the security services a booted kernel uses on a
//! request: those of `SecurityBundle`'s service files
//! (`Resources/config/security.php`, `security_listeners.php`,
//! `security_authenticator.php`, `security_debug.php`) and of the
//! firewall services `SecurityExtension` defines. Not upstream's: PHP's
//! container runs `new $class(...$arguments)`; a Rust container calls
//! these. [`SecurityBundle`](crate::SecurityBundle)'s `build()` adds them
//! to the container's classes.
//!
//! Each service is a PHP object that holds the Rust one: a
//! [`ServiceObject`], or a `CallableObject` for an event listener or
//! subscriber. The iterables a service gets are read lazily, as PHP reads
//! them ([`lazy`]); the router is read through its own methods
//! ([`router`]).
//!
//! Upstream: none

pub mod access_token;
pub mod authentication_listeners;
pub(crate) mod authenticators;
pub mod authorization;
mod bridge;
mod by_name;
#[cfg(feature = "console")]
mod commands;
mod controllers;
mod data_collector;
pub mod expression;
pub mod lazy;
pub(crate) mod lazy_handlers;
#[cfg(feature = "ldap")]
pub mod ldap;
mod login_link;
mod login_throttling;
mod logout;
pub mod object;
#[cfg(feature = "oidc")]
pub mod oidc;
#[cfg(feature = "oidc")]
mod oidc_login;
mod remember_me;
pub mod request_matchers;
mod route_loaders;
pub mod router;
#[cfg(feature = "oidc")]
mod token_handlers;

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_event_dispatcher::dependency_injection::{
    CallableObject, callable_of, dispatcher_of, full_dispatcher_of,
};
use symfony_event_dispatcher::{EventDispatcherInterface, EventSubscriber};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::event_object;
use symfony_http_kernel::exception::{Throwable, to_thrown};
use symfony_http_kernel::expression_services::ExpressionLanguageObject;
use symfony_http_kernel::services::{ValueResolverObject, arc_of, argument};
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authentication::token::storage::{
    TokenStorage, TokenStorageInterface, UsageTrackingTokenStorage,
};
use symfony_security_core::authentication::{
    AuthenticationTrustResolver, AuthenticationTrustResolverInterface, TrustResolverObject,
};
use symfony_security_core::authorization::access_decision_manager::{
    AccessDecisionManagerInterface, Voters,
};
use symfony_security_core::authorization::strategy::{
    AccessDecisionStrategyInterface, AffirmativeStrategy, AllAbstain, ConsensusStrategy,
    PriorityStrategy, UnanimousStrategy,
};
use symfony_security_core::authorization::voter::closure_voter::CLOSURE_VOTER;
use symfony_security_core::authorization::voter::role_voter::ROLE_HIERARCHY_VOTER;
use symfony_security_core::authorization::voter::traceable_voter::TraceableVoter;
use symfony_security_core::authorization::voter::{
    AuthenticatedVoter, ClosureVoter, RoleVoter, VoterInterface, VoterObject,
};
use symfony_security_core::authorization::{
    AccessDecisionManager, AuthorizationChecker, AuthorizationCheckerInterface,
    TraceableAccessDecisionManager,
};
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_core::user::missing_user_provider::{
    MISSING_USER_PROVIDER, MissingUserProvider,
};
use symfony_security_core::user::user_provider_interface::UserProviderInterface;
use symfony_security_core::user::{ObjectUser, UserProviderObject};
use symfony_security_http::access_map::AccessMapInterface;
use symfony_security_http::application_objects::ApplicationObject;
use symfony_security_http::attribute::IsGrantedContext;
use symfony_security_http::authentication::ExposeSecurityLevel;
use symfony_security_http::authentication::authenticator_manager::{
    AuthenticatorManager, AuthenticatorManagerInterface,
};
use symfony_security_http::authenticator::debug::TraceableAuthenticatorManagerListener;
use symfony_security_http::controller::{SecurityTokenValueResolver, UserValueResolver};
use symfony_security_http::event_listener::IsGrantedAttributeListener;
use symfony_security_http::firewall::context_listener::UserProviders;
use symfony_security_http::firewall::{
    AccessListener, AuthenticatorManagerListener, ChannelListener, ContextListener,
    ExceptionListener, ExceptionListenerOptions, FirewallListenerInterface,
};
use symfony_security_http::firewall_map::FirewallExceptionListener;
use symfony_security_http::http_utils::{HttpUtils, UrlGenerator, UrlMatcher};
use symfony_security_http::logout::LogoutUrlGenerator;

pub use self::authenticators::{failure_handler_of, success_handler_of};
pub use self::lazy::{Iterable, LazyChainUserProvider, LazyUserProvider, LazyVoter};
pub use self::object::ServiceObject;
pub use self::router::Router;
use crate::debug::TraceableFirewallListener;
use crate::event_listener::firewall_listener::Map;
use crate::event_listener::{FirewallListener, VoteListener};
use crate::security::{
    FirewallConfig, FirewallConfigOptions, FirewallContext, FirewallContextInterface,
    FirewallContextLocator, FirewallMap, LazyFirewallContext,
};

const CORE: &str = "Symfony\\Component\\Security\\Core\\";
const HTTP: &str = "Symfony\\Component\\Security\\Http\\";
const BUNDLE: &str = "Symfony\\Bundle\\SecurityBundle\\";

const TOKEN_STORAGE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorage";
const USAGE_TRACKING_TOKEN_STORAGE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\UsageTrackingTokenStorage";
const TOKEN_STORAGE_INTERFACES: &[&str] = &[
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
];
const TRUST_RESOLVER: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\AuthenticationTrustResolver";
const TRUST_RESOLVER_INTERFACES: &[&str] =
    &["Symfony\\Component\\Security\\Core\\Authentication\\AuthenticationTrustResolverInterface"];
const IN_MEMORY_USER_PROVIDER: &str =
    "Symfony\\Component\\Security\\Core\\User\\InMemoryUserProvider";
const CHAIN_USER_PROVIDER: &str = "Symfony\\Component\\Security\\Core\\User\\ChainUserProvider";
const USER_PROVIDER_INTERFACES: &[&str] =
    &["Symfony\\Component\\Security\\Core\\User\\UserProviderInterface"];
const AUTHENTICATED_VOTER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\AuthenticatedVoter";
const ROLE_VOTER: &str = "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\RoleVoter";
const TRACEABLE_VOTER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\TraceableVoter";
const VOTER_INTERFACES: &[&str] = &[
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\VoterInterface",
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\CacheableVoterInterface",
];
const STRATEGY_INTERFACES: &[&str] = &[
    "Symfony\\Component\\Security\\Core\\Authorization\\Strategy\\AccessDecisionStrategyInterface",
];
const ACCESS_DECISION_MANAGER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManager";
const TRACEABLE_ACCESS_DECISION_MANAGER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\TraceableAccessDecisionManager";
const ACCESS_DECISION_MANAGER_INTERFACES: &[&str] =
    &["Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManagerInterface"];
const TRACEABLE_ACCESS_DECISION_MANAGER_INTERFACES: &[&str] = &[
    "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManagerInterface",
    RESET_INTERFACE,
];
const AUTHORIZATION_CHECKER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationChecker";
const AUTHORIZATION_CHECKER_INTERFACES: &[&str] = &[
    "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationCheckerInterface",
    "Symfony\\Component\\Security\\Core\\Authorization\\UserAuthorizationCheckerInterface",
    "Symfony\\Component\\Security\\Core\\Authorization\\GuestAuthorizationCheckerInterface",
];
const ACCESS_MAP: &str = "Symfony\\Component\\Security\\Http\\AccessMap";
const ACCESS_MAP_INTERFACES: &[&str] = &["Symfony\\Component\\Security\\Http\\AccessMapInterface"];
const CHANNEL_LISTENER: &str = "Symfony\\Component\\Security\\Http\\Firewall\\ChannelListener";
const CONTEXT_LISTENER: &str = "Symfony\\Component\\Security\\Http\\Firewall\\ContextListener";
const ACCESS_LISTENER: &str = "Symfony\\Component\\Security\\Http\\Firewall\\AccessListener";
const AUTHENTICATOR_MANAGER_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\Firewall\\AuthenticatorManagerListener";
const TRACEABLE_AUTHENTICATOR_MANAGER_LISTENER: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\Debug\\TraceableAuthenticatorManagerListener";
const FIREWALL_LISTENER_INTERFACES: &[&str] = &[
    "Symfony\\Component\\Security\\Http\\Firewall\\FirewallListenerInterface",
    "Symfony\\Component\\Security\\Http\\Firewall\\AbstractListener",
];
const EXCEPTION_LISTENER: &str = "Symfony\\Component\\Security\\Http\\Firewall\\ExceptionListener";
const AUTHENTICATOR_MANAGER: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticatorManager";
const AUTHENTICATOR_MANAGER_INTERFACES: &[&str] = &[
    "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticatorManagerInterface",
    "Symfony\\Component\\Security\\Http\\Authentication\\UserAuthenticatorInterface",
];
const HTTP_UTILS: &str = "Symfony\\Component\\Security\\Http\\HttpUtils";
const LOGOUT_URL_GENERATOR: &str = "Symfony\\Component\\Security\\Http\\Logout\\LogoutUrlGenerator";
const USER_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Security\\Http\\Controller\\UserValueResolver";
const SECURITY_TOKEN_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Security\\Http\\Controller\\SecurityTokenValueResolver";
const IS_GRANTED_ATTRIBUTE_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\IsGrantedAttributeListener";
const FIREWALL_CONFIG: &str = "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallConfig";
const FIREWALL_CONTEXT: &str = "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallContext";
const LAZY_FIREWALL_CONTEXT: &str =
    "Symfony\\Bundle\\SecurityBundle\\Security\\LazyFirewallContext";
const FIREWALL_MAP: &str = "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallMap";
const FIREWALL_MAP_INTERFACES: &[&str] =
    &["Symfony\\Component\\Security\\Http\\FirewallMapInterface"];
const FIREWALL_LISTENER: &str = "Symfony\\Bundle\\SecurityBundle\\EventListener\\FirewallListener";
const TRACEABLE_FIREWALL_LISTENER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Debug\\TraceableFirewallListener";
const VOTE_LISTENER: &str = "Symfony\\Bundle\\SecurityBundle\\EventListener\\VoteListener";
const SECURITY_HELPER: &str = "Symfony\\Bundle\\SecurityBundle\\Security";
const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";

/// The classes [`register_classes`] gives a constructor, with the class
/// prefix it shares.
pub const CLASSES: [&str; 3] = [CORE, HTTP, BUNDLE];

/// A firewall context, as `FirewallMap` gets it from its locator.
type ContextObject = ServiceObject<dyn FirewallContextInterface>;

/// `TypeError` for an argument of the wrong type.
fn type_error(class: &str, position: i64, name: &str, type_name: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {type_name}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// A throwable as the container's error: its class and message.
fn container_error(e: &Throwable) -> Error {
    let thrown = to_thrown(e.as_ref());
    Error::new(
        ErrorKind::Other(thrown.class),
        thrown.message.to_string_lossy(),
    )
}

/// What PHP code that calls a service's method sees of a security error.
fn thrown(e: &symfony_security_core::Error) -> Thrown {
    e.to_thrown()
}

/// An argument that must be an object of the kind `of` reads.
fn required<T: ?Sized>(
    arguments: &PhpArray,
    class: &str,
    position: i64,
    name: &str,
    type_name: &str,
    of: impl Fn(&Value) -> Option<Arc<T>>,
) -> Result<Arc<T>> {
    let value = argument(arguments, position, name);
    of(&value).ok_or_else(|| type_error(class, position, name, type_name, &value))
}

/// An argument that may be `null`.
fn optional<T: ?Sized>(
    arguments: &PhpArray,
    class: &str,
    position: i64,
    name: &str,
    type_name: &str,
    of: impl Fn(&Value) -> Option<Arc<T>>,
) -> Result<Option<Arc<T>>> {
    let value = argument(arguments, position, name);
    if value.is_null() {
        return Ok(None);
    }
    of(&value)
        .map(Some)
        .ok_or_else(|| type_error(class, position, name, &format!("?{type_name}"), &value))
}

/// A string argument, or `None` for `null`.
fn string(arguments: &PhpArray, position: i64, name: &str) -> Option<String> {
    let value = argument(arguments, position, name);
    if value.is_null() {
        return None;
    }
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
}

/// An iterable argument.
fn iterable(arguments: &PhpArray, class: &str, position: i64, name: &str) -> Result<Iterable> {
    let value = argument(arguments, position, name);
    Iterable::of(&value).ok_or_else(|| type_error(class, position, name, "iterable", &value))
}

/// The token storage a value holds.
pub fn token_storage_of(value: &Value) -> Option<Arc<dyn TokenStorageInterface>> {
    if let Some(storage) = ServiceObject::<UsageTrackingTokenStorage>::of(value) {
        return Some(storage);
    }
    ServiceObject::<TokenStorage>::of(value)
        .map(|storage| storage as Arc<dyn TokenStorageInterface>)
}

/// The trust resolver a value holds: the ported one, or an object of an
/// application's own class.
pub fn trust_resolver_of(value: &Value) -> Option<Arc<dyn AuthenticationTrustResolverInterface>> {
    ServiceObject::<dyn AuthenticationTrustResolverInterface>::of(value)
        .or_else(|| Some(Arc::new(TrustResolverObject::of(value)?)))
}

/// The voter a value holds: one of the ported voters, or an object of an
/// application's own voter class.
pub fn voter_of(value: &Value) -> Option<Arc<dyn VoterInterface>> {
    ServiceObject::<dyn VoterInterface>::of(value)
        .or_else(|| Some(Arc::new(VoterObject::of(value)?)))
}

/// A voter of Symfony as a value of its class.
fn voter_value(class: &str, voter: Arc<dyn VoterInterface>) -> Value {
    ServiceObject::with_methods(class, VOTER_INTERFACES, voter, by_name::VOTER_METHODS)
}

/// The user provider a value holds.
pub fn user_provider_of(value: &Value) -> Option<Arc<dyn UserProviderInterface>> {
    ServiceObject::<dyn UserProviderInterface>::of(value)
        .or_else(|| Some(Arc::new(UserProviderObject::of(value)?)))
}

/// The access decision manager a value holds.
pub fn access_decision_manager_of(
    value: &Value,
) -> Option<Arc<dyn AccessDecisionManagerInterface>> {
    if let Some(manager) = ServiceObject::<TraceableAccessDecisionManager>::of(value) {
        return Some(manager);
    }
    ServiceObject::<dyn AccessDecisionManagerInterface>::of(value)
}

/// `$accessDecisionManager` (at `position`) and `$tokenStorage` of a voter
/// that checks for the token it votes on.
type TokenChecks = (
    Arc<dyn AccessDecisionManagerInterface>,
    Option<Arc<dyn TokenStorageInterface>>,
);

/// The [`TokenChecks`] arguments of the voter `class`.
fn token_checks(arguments: &PhpArray, class: &str, position: i64) -> Result<Option<TokenChecks>> {
    let manager = optional(
        arguments,
        class,
        position,
        "accessDecisionManager",
        "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManagerInterface",
        access_decision_manager_of,
    )?;
    let storage = optional(
        arguments,
        class,
        position + 1,
        "tokenStorage",
        "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface",
        token_storage_of,
    )?;
    Ok(manager.map(|manager| (manager, storage)))
}

/// The authorization checker a value holds.
pub fn authorization_checker_of(value: &Value) -> Option<Arc<dyn AuthorizationCheckerInterface>> {
    ServiceObject::<AuthorizationChecker>::of(value)
        .map(|checker| checker as Arc<dyn AuthorizationCheckerInterface>)
        .or_else(|| ServiceObject::<dyn AuthorizationCheckerInterface>::of(value))
}

/// The firewall listener a value holds: a listener service, a context
/// listener (an event listener too), a lazy firewall context or an object
/// of the application's.
pub fn listener_of(value: &Value) -> Option<Arc<dyn FirewallListenerInterface>> {
    if let Some(listener) = ServiceObject::<dyn FirewallListenerInterface>::of(value) {
        return Some(listener);
    }
    if let Some(object) = callable_of(value) {
        let any: Arc<dyn Any + Send + Sync> = object;
        if let Ok(listener) = any.downcast::<ContextListener>() {
            return Some(listener);
        }
    }
    FIREWALL_LISTENER_INTERFACES
        .iter()
        .find_map(|class| ApplicationObject::of(value, class))
        .map(|listener| listener as Arc<_>)
}

/// The firewall context a value holds.
pub fn firewall_context_of(value: &Value) -> Option<Arc<dyn FirewallContextInterface>> {
    ContextObject::of(value)
}

/// The logger argument, `null` when there is none.
fn logger(value: &Value) -> Option<Arc<dyn LoggerInterface>> {
    logger_of(value)
}

/// The event dispatcher argument.
fn dispatcher(
    arguments: &PhpArray,
    class: &str,
    position: i64,
    name: &str,
) -> Result<Arc<dyn EventDispatcherInterface>> {
    required(
        arguments,
        class,
        position,
        name,
        "Symfony\\Component\\EventDispatcher\\EventDispatcherInterface",
        full_dispatcher_of,
    )
}

/// The firewall contexts of `FirewallMap`: the locator's services.
struct Contexts(Arc<ServiceLocator>);

impl FirewallContextLocator for Contexts {
    fn get(
        &self,
        context_id: &str,
    ) -> std::result::Result<Arc<dyn FirewallContextInterface>, Throwable> {
        let value = self
            .0
            .get(context_id)
            .map_err(|e| Arc::new(e) as Throwable)?;
        firewall_context_of(&value).ok_or_else(|| {
            Arc::new(Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "{FIREWALL_MAP}::getFirewallContext(): Return value must be of type ?{BUNDLE}Security\\FirewallContext, {} returned",
                    value.debug_type()
                ),
            )) as Throwable
        })
    }
}

/// The security components' exceptions, as the kernel knows them.
fn register_throwables() {
    use symfony_http_kernel::exception::{ThrowableConversion, register_throwable_conversion};
    use symfony_security_core::exception::Error;
    use symfony_security_http::entry_point::{
        NOT_AN_ENTRY_POINT_EXCEPTION, NotAnEntryPointException,
    };

    register_throwable_conversion(ThrowableConversion {
        to_thrown: |e| e.downcast_ref::<Error>().map(Error::to_thrown),
        instance_of: |e, class| {
            e.downcast_ref::<Error>()
                .is_some_and(|e| e.is_a(&format!("\\{class}")))
        },
        http_status: |e| {
            let e = e.downcast_ref::<Error>()?;
            if e.is_a("AccessDeniedException") {
                Some(403)
            } else {
                e.is_authentication_exception().then_some(401)
            }
        },
    });
    register_throwable_conversion(ThrowableConversion {
        to_thrown: |e| {
            e.downcast_ref::<NotAnEntryPointException>()
                .map(|e| Thrown::new(NOT_AN_ENTRY_POINT_EXCEPTION, e.message.as_str(), 0))
        },
        instance_of: |_, class| {
            [
                NOT_AN_ENTRY_POINT_EXCEPTION,
                "RuntimeException",
                "Exception",
            ]
            .contains(&class)
        },
        http_status: |_| Some(401),
    });
}

/// The class's metadata with the constructor `constructor`.
fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// A listener service.
fn listener(class: &str, listener: Arc<dyn FirewallListenerInterface>) -> Value {
    ServiceObject::value(class, FIREWALL_LISTENER_INTERFACES, listener)
}

/// An event subscriber service.
fn subscriber(subscriber: Arc<dyn EventSubscriber>, interfaces: &'static [&'static str]) -> Value {
    CallableObject::subscriber(subscriber)
        .with_interfaces(interfaces)
        .into_value()
}

/// The token storage methods PHP code calls: the services resetter's
/// (`disableUsageTracking`, `setToken`), the context listener's session
/// tracker enabler (`enableUsageTracking`), and `getToken`.
const USAGE_TRACKING_METHODS: &[object::Method<UsageTrackingTokenStorage>] = &[
    ("enableUsageTracking", |storage, _| {
        storage.enable_usage_tracking();
        Ok(Value::Null)
    }),
    ("disableUsageTracking", |storage, _| {
        storage.disable_usage_tracking();
        Ok(Value::Null)
    }),
    ("setToken", |storage, arguments| {
        let token = arguments
            .first()
            .and_then(symfony_security_core::authentication::token::token_interface::token_of);
        storage
            .set_token(token)
            .map(|()| Value::Null)
            .map_err(|e| thrown(&e))
    }),
    ("getToken", |storage, _| {
        storage
            .get_token()
            .map(|token| {
                token.map_or(Value::Null, |token| {
                    symfony_security_core::authentication::token::token_interface::token_value(
                        &token,
                    )
                })
            })
            .map_err(|e| thrown(&e))
    }),
];

const TOKEN_STORAGE_METHODS: &[object::Method<TokenStorage>] = &[
    ("reset", |storage, _| {
        storage.reset();
        Ok(Value::Null)
    }),
    ("setToken", |storage, arguments| {
        let token = arguments
            .first()
            .and_then(symfony_security_core::authentication::token::token_interface::token_of);
        storage
            .set_token(token)
            .map(|()| Value::Null)
            .map_err(|e| thrown(&e))
    }),
    ("getToken", |storage, _| {
        storage
            .get_token()
            .map(|token| {
                token.map_or(Value::Null, |token| {
                    symfony_security_core::authentication::token::token_interface::token_value(
                        &token,
                    )
                })
            })
            .map_err(|e| thrown(&e))
    }),
];

const LOGOUT_URL_GENERATOR_METHODS: &[object::Method<LogoutUrlGenerator>] = &[
    ("reset", |generator, _| {
        generator.reset();
        Ok(Value::Null)
    }),
    ("registerListener", |generator, arguments| {
        let string = |n: usize| {
            arguments
                .get(n)
                .and_then(Value::to_php_string)
                .map(|s| s.to_string_lossy().into_owned())
        };
        let key = string(0).unwrap_or_default();
        let logout_path = string(1).unwrap_or_default();
        let csrf_token_id = string(2);
        let csrf_parameter = string(3);
        let csrf_token_manager = arguments
            .get(4)
            .and_then(symfony_security_csrf::values::token_manager_of);
        let context = string(5);
        generator.register_listener(
            &key,
            &logout_path,
            csrf_token_id.as_deref(),
            csrf_parameter.as_deref(),
            csrf_token_manager,
            context.as_deref(),
        );
        Ok(Value::Null)
    }),
];

const TRACEABLE_ACCESS_DECISION_MANAGER_METHODS: &[object::Method<
    TraceableAccessDecisionManager,
>] = &[
    ("decide", |manager, arguments| {
        by_name::decide(manager, arguments)
    }),
    ("reset", |manager, _| {
        manager.reset();
        Ok(Value::Null)
    }),
];

const TRACEABLE_AUTHENTICATOR_MANAGER_LISTENER_METHODS: &[object::Method<
    dyn FirewallListenerInterface,
>] = &[("reset", |listener, _| {
    if let Some(listener) = listener.downcast_ref::<TraceableAuthenticatorManagerListener>() {
        listener.reset();
    }
    Ok(Value::Null)
})];

/// `$sessionTrackerEnabler`: a callable `[$service, $method]`.
fn session_tracker_enabler(
    value: &Value,
) -> Option<symfony_security_http::firewall::context_listener::SessionTrackerEnabler> {
    let Value::Array(callable) = value else {
        return None;
    };
    let mut parts = callable.values();
    let object = parts.next()?.clone();
    let method = parts
        .next()?
        .to_php_string()?
        .to_string_lossy()
        .into_owned();
    Some(Arc::new(move || {
        if let Some(object) = object.as_object() {
            let _ = object.call_method(&method, &[]);
        }
    }))
}

/// Registers the constructors of the security services.
#[expect(
    clippy::too_many_lines,
    reason = "one constructor per class, as the service files list them"
)]
pub fn register_classes(registry: &mut ClassRegistry) {
    authenticators::register_classes(registry);
    access_token::register_classes(registry);
    data_collector::register_classes(registry);
    logout::register_classes(registry);
    authentication_listeners::register_classes(registry);
    remember_me::register_classes(registry);
    login_link::register_classes(registry);
    login_throttling::register_classes(registry);
    #[cfg(feature = "ldap")]
    ldap::register_classes(registry);
    // A login failure stores its exception in the session.
    symfony_http_foundation::session::storage::mock_file_session_storage::register_classes(
        session_classes,
    );
    request_matchers::register_classes(registry);
    expression::register_classes(registry);
    register_throwables();
    // A listener of an application gets the security events as PHP values.
    symfony_security_http::event::event_object::register();
    // A token takes a user of an application's own class.
    ObjectUser::register();
    // security-core
    add(registry, TOKEN_STORAGE, |_| {
        Ok(ServiceObject::with_methods(
            TOKEN_STORAGE,
            TOKEN_STORAGE_INTERFACES,
            Arc::new(TokenStorage::new()),
            TOKEN_STORAGE_METHODS,
        ))
    });
    add(registry, USAGE_TRACKING_TOKEN_STORAGE, |arguments| {
        let storage = required(
            arguments,
            USAGE_TRACKING_TOKEN_STORAGE,
            0,
            "storage",
            "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface",
            token_storage_of,
        )?;
        let container = required(
            arguments,
            USAGE_TRACKING_TOKEN_STORAGE,
            1,
            "container",
            "Psr\\Container\\ContainerInterface",
            arc_of::<ServiceLocator>,
        )?;
        let locator = move || -> Option<RequestStack> {
            let stack = container.get("request_stack").ok()?;
            RequestStackObject::stack(&stack)
        };
        Ok(ServiceObject::with_methods(
            USAGE_TRACKING_TOKEN_STORAGE,
            TOKEN_STORAGE_INTERFACES,
            Arc::new(UsageTrackingTokenStorage::with_locator(
                storage,
                Arc::new(locator),
            )),
            USAGE_TRACKING_METHODS,
        ))
    });
    add(registry, TRUST_RESOLVER, |arguments| {
        let lifetime = |position, name, default| match argument(arguments, position, name) {
            Value::Null => default,
            lifetime => php2rs_compatibility_tools::value::ops::to_int(&lifetime),
        };
        let clock = clock(arguments, TRUST_RESOLVER, 2, "clock")?;
        let resolver = AuthenticationTrustResolver::new(
            lifetime(0, "recentAuthenticationLifetime", 2 * 3600),
            lifetime(1, "veryRecentAuthenticationLifetime", 5 * 60),
            clock,
        );
        Ok(ServiceObject::with_methods(
            TRUST_RESOLVER,
            TRUST_RESOLVER_INTERFACES,
            Arc::new(resolver) as Arc<dyn AuthenticationTrustResolverInterface>,
            by_name::TRUST_RESOLVER_METHODS,
        ))
    });
    add(registry, IN_MEMORY_USER_PROVIDER, |arguments| {
        let users = argument(arguments, 0, "users");
        let users = users.as_array().cloned().unwrap_or_default();
        let provider = InMemoryUserProvider::new(&users)
            .map_err(|e| Error::new(ErrorKind::Other(e.class.name()), e.message))?;
        Ok(ServiceObject::with_methods(
            IN_MEMORY_USER_PROVIDER,
            USER_PROVIDER_INTERFACES,
            Arc::new(provider) as Arc<dyn UserProviderInterface>,
            by_name::USER_PROVIDER_METHODS,
        ))
    });
    add(registry, CHAIN_USER_PROVIDER, |arguments| {
        let providers = iterable(arguments, CHAIN_USER_PROVIDER, 0, "providers")?;
        let provider = LazyChainUserProvider::new(providers);
        Ok(ServiceObject::with_methods(
            CHAIN_USER_PROVIDER,
            USER_PROVIDER_INTERFACES,
            Arc::new(provider) as Arc<dyn UserProviderInterface>,
            by_name::USER_PROVIDER_METHODS,
        ))
    });
    add(registry, MISSING_USER_PROVIDER, |arguments| {
        let firewall = string(arguments, 0, "firewall").unwrap_or_default();
        let provider = MissingUserProvider::new(&firewall)
            .map_err(|e| Error::new(ErrorKind::Other(e.class.name()), e.message))?;
        Ok(ServiceObject::with_methods(
            MISSING_USER_PROVIDER,
            USER_PROVIDER_INTERFACES,
            Arc::new(provider) as Arc<dyn UserProviderInterface>,
            by_name::USER_PROVIDER_METHODS,
        ))
    });
    add(registry, AUTHENTICATED_VOTER, |arguments| {
        let resolver = required(
            arguments,
            AUTHENTICATED_VOTER,
            0,
            "authenticationTrustResolver",
            "Symfony\\Component\\Security\\Core\\Authentication\\AuthenticationTrustResolverInterface",
            trust_resolver_of,
        )?;
        Ok(voter_value(
            AUTHENTICATED_VOTER,
            Arc::new(AuthenticatedVoter::new(Box::new(SharedTrustResolver(
                resolver,
            )))) as Arc<dyn VoterInterface>,
        ))
    });
    add(registry, CLOSURE_VOTER, |arguments| {
        let checker = required(
            arguments,
            CLOSURE_VOTER,
            0,
            "authorizationChecker",
            "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationCheckerInterface",
            authorization_checker_of,
        )?;
        let mut voter = ClosureVoter::new(checker, IsGrantedContext::object);
        if let Some((manager, storage)) = token_checks(arguments, CLOSURE_VOTER, 1)? {
            voter = voter.deciding_for_the_token(manager, storage);
        }
        Ok(voter_value(
            CLOSURE_VOTER,
            Arc::new(voter) as Arc<dyn VoterInterface>,
        ))
    });
    add(registry, ROLE_VOTER, |arguments| {
        let prefix = string(arguments, 0, "prefix").unwrap_or_else(|| "ROLE_".to_owned());
        Ok(voter_value(
            ROLE_VOTER,
            Arc::new(RoleVoter::new(&prefix)) as Arc<dyn VoterInterface>,
        ))
    });
    // `new RoleHierarchyVoter($roleHierarchy, $prefix = 'ROLE_')`.
    add(registry, ROLE_HIERARCHY_VOTER, |arguments| {
        let hierarchy = required(
            arguments,
            ROLE_HIERARCHY_VOTER,
            0,
            "roleHierarchy",
            expression::ROLE_HIERARCHY_INTERFACE,
            expression::role_hierarchy_of,
        )?;
        let prefix = string(arguments, 1, "prefix").unwrap_or_else(|| "ROLE_".to_owned());
        Ok(voter_value(
            ROLE_HIERARCHY_VOTER,
            Arc::new(RoleVoter::with_hierarchy(
                Box::new(expression::SharedHierarchy(hierarchy)),
                &prefix,
            )) as Arc<dyn VoterInterface>,
        ))
    });
    add(registry, TRACEABLE_VOTER, |arguments| {
        let voter = required(
            arguments,
            TRACEABLE_VOTER,
            0,
            "voter",
            "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\VoterInterface",
            voter_of,
        )?;
        let dispatcher = required(
            arguments,
            TRACEABLE_VOTER,
            1,
            "eventDispatcher",
            "Symfony\\Contracts\\EventDispatcher\\EventDispatcherInterface",
            dispatcher_of,
        )?;
        Ok(voter_value(
            TRACEABLE_VOTER,
            Arc::new(TraceableVoter::new(voter, dispatcher)) as Arc<dyn VoterInterface>,
        ))
    });
    for (class, make) in STRATEGIES {
        add(registry, class, move |arguments| {
            let all_abstain = if argument(arguments, 0, "allowIfAllAbstainDecisions").is_truthy() {
                AllAbstain::Allow
            } else {
                AllAbstain::Deny
            };
            let second = argument(arguments, 1, "allowIfEqualGrantedDeniedDecisions");
            let strategy = make(all_abstain, second.is_null() || second.is_truthy());
            Ok(ServiceObject::value(class, STRATEGY_INTERFACES, strategy))
        });
    }
    add(registry, ACCESS_DECISION_MANAGER, |arguments| {
        let voters = iterable(arguments, ACCESS_DECISION_MANAGER, 0, "voters")?;
        let strategy = optional(
            arguments,
            ACCESS_DECISION_MANAGER,
            1,
            "strategy",
            "Symfony\\Component\\Security\\Core\\Authorization\\Strategy\\AccessDecisionStrategyInterface",
            ServiceObject::<dyn AccessDecisionStrategyInterface>::of,
        )?;
        let strategy: Option<Box<dyn AccessDecisionStrategyInterface>> =
            strategy.map(|strategy| Box::new(SharedStrategy(strategy)) as _);
        Ok(ServiceObject::with_methods(
            ACCESS_DECISION_MANAGER,
            ACCESS_DECISION_MANAGER_INTERFACES,
            Arc::new(AccessDecisionManager::with_voters(
                // The iterable is iterated at each decision, as PHP's
                // foreach does.
                Voters::Iterable(Box::new(move || {
                    LazyVoter::all(&voters)
                        .map_err(|e| symfony_security_core::Error::php(&e.class(), e.message()))
                })),
                strategy,
            )) as Arc<dyn AccessDecisionManagerInterface>,
            by_name::ACCESS_DECISION_MANAGER_METHODS,
        ))
    });
    add(registry, TRACEABLE_ACCESS_DECISION_MANAGER, |arguments| {
        let manager = required(
            arguments,
            TRACEABLE_ACCESS_DECISION_MANAGER,
            0,
            "manager",
            "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManagerInterface",
            access_decision_manager_of,
        )?;
        Ok(ServiceObject::with_methods(
            TRACEABLE_ACCESS_DECISION_MANAGER,
            TRACEABLE_ACCESS_DECISION_MANAGER_INTERFACES,
            Arc::new(TraceableAccessDecisionManager::new(manager)),
            TRACEABLE_ACCESS_DECISION_MANAGER_METHODS,
        ))
    });
    add(registry, AUTHORIZATION_CHECKER, |arguments| {
        let token_storage = token_storage_argument(arguments, AUTHORIZATION_CHECKER, 0)?;
        let manager = required(
            arguments,
            AUTHORIZATION_CHECKER,
            1,
            "accessDecisionManager",
            "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManagerInterface",
            access_decision_manager_of,
        )?;
        Ok(ServiceObject::with_methods(
            AUTHORIZATION_CHECKER,
            AUTHORIZATION_CHECKER_INTERFACES,
            Arc::new(AuthorizationChecker::new(token_storage, manager)),
            by_name::CHECKER_METHODS,
        ))
    });

    authorization::register_classes(registry);
    route_loaders::register_classes(registry);
    controllers::register_classes(registry);
    #[cfg(feature = "console")]
    commands::register_classes(registry);
    #[cfg(feature = "oidc")]
    {
        oidc_login::register_classes(registry);
        token_handlers::register_classes(registry);
    }
    register_http_classes(registry);
    register_bundle_classes(registry);
    bridge::register_classes(registry);
    symfony_security_core::authentication::token::storage::token_storage::register_token_storage_of(
        token_storage_of,
    );
    symfony_security_core::authorization::authorization_checker::register_authorization_checker_of(
        authorization_checker_of,
    );
    symfony_security_core::role::role_hierarchy::register_role_hierarchy_of(
        expression::role_hierarchy_of,
    );
}

/// The `$tokenStorage` argument at `position`.
fn token_storage_argument(
    arguments: &PhpArray,
    class: &str,
    position: i64,
) -> Result<Arc<dyn TokenStorageInterface>> {
    required(
        arguments,
        class,
        position,
        "tokenStorage",
        "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface",
        token_storage_of,
    )
}

/// A strategy class and how it is made from its arguments.
type StrategyFactory = fn(AllAbstain, bool) -> Arc<dyn AccessDecisionStrategyInterface>;

const STRATEGIES: [(&str, StrategyFactory); 4] = [
    (
        "Symfony\\Component\\Security\\Core\\Authorization\\Strategy\\AffirmativeStrategy",
        |all_abstain, _| Arc::new(AffirmativeStrategy::new(all_abstain)),
    ),
    (
        "Symfony\\Component\\Security\\Core\\Authorization\\Strategy\\ConsensusStrategy",
        |all_abstain, equal| Arc::new(ConsensusStrategy::new(all_abstain, equal)),
    ),
    (
        "Symfony\\Component\\Security\\Core\\Authorization\\Strategy\\PriorityStrategy",
        |all_abstain, _| Arc::new(PriorityStrategy::new(all_abstain)),
    ),
    (
        "Symfony\\Component\\Security\\Core\\Authorization\\Strategy\\UnanimousStrategy",
        |all_abstain, _| Arc::new(UnanimousStrategy::new(all_abstain)),
    ),
];

/// A shared strategy as the manager's own.
struct SharedStrategy(Arc<dyn AccessDecisionStrategyInterface>);

impl AccessDecisionStrategyInterface for SharedStrategy {
    fn decide(
        &self,
        results: &mut symfony_security_core::authorization::strategy::Results<'_>,
    ) -> std::result::Result<bool, symfony_security_core::Error> {
        self.0.decide(results)
    }

    fn name(&self) -> String {
        self.0.name()
    }
}

/// A shared trust resolver as the voter's own.
struct SharedTrustResolver(Arc<dyn AuthenticationTrustResolverInterface>);

impl AuthenticationTrustResolverInterface for SharedTrustResolver {
    fn is_authenticated(&self, token: Option<&TokenRef>) -> bool {
        self.0.is_authenticated(token)
    }

    fn is_remember_me(&self, token: Option<&TokenRef>) -> bool {
        self.0.is_remember_me(token)
    }

    fn is_full_fledged(&self, token: Option<&TokenRef>) -> bool {
        self.0.is_full_fledged(token)
    }

    fn is_authenticated_recently(&self, token: Option<&TokenRef>) -> Option<bool> {
        self.0.is_authenticated_recently(token)
    }

    fn is_authenticated_very_recently(&self, token: Option<&TokenRef>) -> Option<bool> {
        self.0.is_authenticated_very_recently(token)
    }

    fn debug_type(&self) -> &str {
        self.0.debug_type()
    }
}

/// The clock argument, `null` when there is none.
fn clock(
    arguments: &PhpArray,
    class: &str,
    position: i64,
    name: &str,
) -> Result<Option<Arc<dyn symfony_clock::PsrClockInterface>>> {
    optional(
        arguments,
        class,
        position,
        name,
        "Psr\\Clock\\ClockInterface",
        |value| {
            symfony_clock::object::clock_of(value)
                .map(|clock| clock as Arc<dyn symfony_clock::PsrClockInterface>)
        },
    )
}

/// The access map a value holds.
fn access_map_of(value: &Value) -> Option<Arc<dyn AccessMapInterface>> {
    request_matchers::access_map_of(value)
}

/// The router argument, `null` when there is none.
fn router(arguments: &PhpArray, position: i64, name: &str) -> Option<Arc<Router>> {
    let value = argument(arguments, position, name);
    (!value.is_null()).then(|| Arc::new(Router(value)))
}

/// An `int` argument.
fn int(arguments: &PhpArray, position: i64, name: &str, default: i64) -> i64 {
    let value = argument(arguments, position, name);
    if value.is_null() {
        default
    } else {
        php2rs_compatibility_tools::value::ops::to_int(&value)
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "one constructor per class, as the service files list them"
)]
fn register_http_classes(registry: &mut ClassRegistry) {
    add(registry, ACCESS_MAP, |_| {
        Ok(request_matchers::access_map(
            ACCESS_MAP,
            ACCESS_MAP_INTERFACES,
        ))
    });
    add(registry, CHANNEL_LISTENER, |arguments| {
        let map = required(
            arguments,
            CHANNEL_LISTENER,
            0,
            "map",
            "Symfony\\Component\\Security\\Http\\AccessMapInterface",
            access_map_of,
        )?;
        Ok(listener(
            CHANNEL_LISTENER,
            Arc::new(ChannelListener::new(
                map,
                logger(&argument(arguments, 1, "logger")),
                int(arguments, 2, "httpPort", 80),
                int(arguments, 3, "httpsPort", 443),
            )),
        ))
    });
    add(registry, CONTEXT_LISTENER, |arguments| {
        let token_storage = token_storage_argument(arguments, CONTEXT_LISTENER, 0)?;
        let providers = iterable(arguments, CONTEXT_LISTENER, 1, "userProviders")?;
        let context_key = string(arguments, 2, "contextKey").unwrap_or_default();
        let dispatcher = optional(
            arguments,
            CONTEXT_LISTENER,
            4,
            "dispatcher",
            "Symfony\\Contracts\\EventDispatcher\\EventDispatcherInterface",
            full_dispatcher_of,
        )?;
        let trust_resolver = optional(
            arguments,
            CONTEXT_LISTENER,
            5,
            "trustResolver",
            "Symfony\\Component\\Security\\Core\\Authentication\\AuthenticationTrustResolverInterface",
            trust_resolver_of,
        )?;
        let listener = ContextListener::new(
            token_storage,
            // The iterable is iterated at each use, as PHP's foreach does.
            UserProviders::Iterable(Arc::new(move || {
                LazyUserProvider::all(&providers).map_err(|e| Arc::new(e) as Throwable)
            })),
            &context_key,
            logger(&argument(arguments, 3, "logger")),
            dispatcher,
            trust_resolver,
            session_tracker_enabler(&argument(arguments, 6, "sessionTrackerEnabler")),
        )
        .map_err(|e| container_error(&e))?;
        Ok(CallableObject::new(listener)
            .with_interfaces(FIREWALL_LISTENER_INTERFACES)
            .into_value())
    });
    add(registry, ACCESS_LISTENER, |arguments| {
        let token_storage = token_storage_argument(arguments, ACCESS_LISTENER, 0)?;
        let manager = required(
            arguments,
            ACCESS_LISTENER,
            1,
            "accessDecisionManager",
            "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManagerInterface",
            access_decision_manager_of,
        )?;
        let map = required(
            arguments,
            ACCESS_LISTENER,
            2,
            "map",
            "Symfony\\Component\\Security\\Http\\AccessMapInterface",
            access_map_of,
        )?;
        let exception_on_no_token = argument(arguments, 3, "exceptionOnNoToken").is_truthy();
        let listener = AccessListener::new(token_storage, manager, map, exception_on_no_token)
            .map_err(|e| container_error(&e))?;
        Ok(self::listener(ACCESS_LISTENER, Arc::new(listener)))
    });
    add(registry, AUTHENTICATOR_MANAGER, |arguments| {
        let authenticators =
            iterable(arguments, AUTHENTICATOR_MANAGER, 0, "authenticators")?.values()?;
        let token_storage = token_storage_argument(arguments, AUTHENTICATOR_MANAGER, 1)?;
        let dispatcher = dispatcher(arguments, AUTHENTICATOR_MANAGER, 2, "eventDispatcher")?;
        let firewall_name = string(arguments, 3, "firewallName").unwrap_or_default();
        let expose = argument(arguments, 5, "exposeSecurityErrors");
        let expose = if expose.is_null() {
            ExposeSecurityLevel::None
        } else {
            ExposeSecurityLevel::from_value(&expose).ok_or_else(|| {
                type_error(
                    AUTHENTICATOR_MANAGER,
                    5,
                    "exposeSecurityErrors",
                    "Symfony\\Component\\Security\\Http\\Authentication\\ExposeSecurityLevel|bool",
                    &expose,
                )
            })?
        };
        let required_badges = match argument(arguments, 6, "requiredBadges") {
            Value::Array(badges) => badges
                .values()
                .filter_map(Value::to_php_string)
                .map(|badge| badge.to_string_lossy().into_owned())
                .collect(),
            _ => Vec::new(),
        };
        Ok(ServiceObject::value(
            AUTHENTICATOR_MANAGER,
            AUTHENTICATOR_MANAGER_INTERFACES,
            Arc::new(AuthenticatorManager::new(
                authenticators,
                token_storage,
                dispatcher,
                firewall_name,
                logger(&argument(arguments, 4, "logger")),
                expose,
                required_badges,
            )) as Arc<dyn AuthenticatorManagerInterface>,
        ))
    });
    add(registry, AUTHENTICATOR_MANAGER_LISTENER, |arguments| {
        let manager = required(
            arguments,
            AUTHENTICATOR_MANAGER_LISTENER,
            0,
            "authenticationManager",
            "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticatorManager",
            ServiceObject::<dyn AuthenticatorManagerInterface>::of,
        )?;
        Ok(listener(
            AUTHENTICATOR_MANAGER_LISTENER,
            Arc::new(AuthenticatorManagerListener::new(manager)),
        ))
    });
    add(
        registry,
        TRACEABLE_AUTHENTICATOR_MANAGER_LISTENER,
        |arguments| {
            let inner = required(
                arguments,
                TRACEABLE_AUTHENTICATOR_MANAGER_LISTENER,
                0,
                "authenticationManagerListener",
                "Symfony\\Component\\Security\\Http\\Firewall\\AuthenticatorManagerListener",
                |value| {
                    let listener = ServiceObject::<dyn FirewallListenerInterface>::of(value)?;
                    symfony_security_http::firewall::firewall_listener_interface::downcast::<
                        AuthenticatorManagerListener,
                    >(&listener)
                },
            )?;
            Ok(ServiceObject::with_methods(
                TRACEABLE_AUTHENTICATOR_MANAGER_LISTENER,
                &[
                    "Symfony\\Component\\Security\\Http\\Firewall\\FirewallListenerInterface",
                    "Symfony\\Component\\Security\\Http\\Firewall\\AbstractListener",
                    RESET_INTERFACE,
                ],
                Arc::new(TraceableAuthenticatorManagerListener::new(inner))
                    as Arc<dyn FirewallListenerInterface>,
                TRACEABLE_AUTHENTICATOR_MANAGER_LISTENER_METHODS,
            ))
        },
    );
    add(registry, HTTP_UTILS, |arguments| {
        let generator = router(arguments, 0, "urlGenerator");
        let matcher = router(arguments, 1, "urlMatcher");
        Ok(ServiceObject::with_methods(
            HTTP_UTILS,
            &[],
            Arc::new(HttpUtils::new(
                generator.map(|router| router as Arc<dyn UrlGenerator>),
                matcher.map(|router| router as Arc<dyn UrlMatcher>),
                string(arguments, 2, "domainRegexp").as_deref(),
                string(arguments, 3, "secureDomainRegexp").as_deref(),
            )),
            by_name::HTTP_UTILS_METHODS,
        ))
    });
    add(registry, EXCEPTION_LISTENER, |arguments| {
        let token_storage = token_storage_argument(arguments, EXCEPTION_LISTENER, 0)?;
        let trust_resolver = required(
            arguments,
            EXCEPTION_LISTENER,
            1,
            "trustResolver",
            "Symfony\\Component\\Security\\Core\\Authentication\\AuthenticationTrustResolverInterface",
            trust_resolver_of,
        )?;
        let http_utils = required(
            arguments,
            EXCEPTION_LISTENER,
            2,
            "httpUtils",
            "Symfony\\Component\\Security\\Http\\HttpUtils",
            ServiceObject::<HttpUtils>::of,
        )?;
        let firewall_name = string(arguments, 3, "firewallName").unwrap_or_default();
        let entry_point = optional(
            arguments,
            EXCEPTION_LISTENER,
            4,
            "authenticationEntryPoint",
            "Symfony\\Component\\Security\\Http\\EntryPoint\\AuthenticationEntryPointInterface",
            authenticators::entry_point_of,
        )?;
        let access_denied_handler = optional(
            arguments,
            EXCEPTION_LISTENER,
            6,
            "accessDeniedHandler",
            authorization::ACCESS_DENIED_HANDLER_INTERFACE,
            authorization::access_denied_handler_of,
        )?;
        let re_authentication_entry_point = optional(
            arguments,
            EXCEPTION_LISTENER,
            9,
            "reAuthenticationEntryPoint",
            "Symfony\\Component\\Security\\Http\\EntryPoint\\ReAuthenticationEntryPointInterface",
            authorization::re_authentication_entry_point_of,
        )?;
        let listener = ExceptionListener::new(
            token_storage,
            trust_resolver,
            http_utils,
            firewall_name,
            ExceptionListenerOptions {
                authentication_entry_point: entry_point,
                error_page: string(arguments, 5, "errorPage"),
                access_denied_handler,
                logger: logger(&argument(arguments, 7, "logger")),
                stateless: argument(arguments, 8, "stateless").is_truthy(),
                re_authentication_entry_point,
            },
        );
        Ok(ServiceObject::value(
            EXCEPTION_LISTENER,
            &[],
            listener as Arc<dyn FirewallExceptionListener>,
        ))
    });
    add(registry, LOGOUT_URL_GENERATOR, |arguments| {
        let request_stack = RequestStackObject::stack(&argument(arguments, 0, "requestStack"));
        let router = router(arguments, 1, "router").map(|router| router as Arc<dyn UrlGenerator>);
        let token_storage = optional(
            arguments,
            LOGOUT_URL_GENERATOR,
            2,
            "tokenStorage",
            "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface",
            token_storage_of,
        )?;
        Ok(ServiceObject::with_methods(
            LOGOUT_URL_GENERATOR,
            &[RESET_INTERFACE],
            Arc::new(LogoutUrlGenerator::new(
                request_stack,
                router,
                token_storage,
            )),
            LOGOUT_URL_GENERATOR_METHODS,
        ))
    });
    add(registry, USER_VALUE_RESOLVER, |arguments| {
        let token_storage = token_storage_argument(arguments, USER_VALUE_RESOLVER, 0)?;
        Ok(ValueResolverObject::value(UserValueResolver::new(
            token_storage,
        )))
    });
    add(registry, SECURITY_TOKEN_VALUE_RESOLVER, |arguments| {
        let token_storage = token_storage_argument(arguments, SECURITY_TOKEN_VALUE_RESOLVER, 0)?;
        Ok(ValueResolverObject::value(SecurityTokenValueResolver::new(
            token_storage,
        )))
    });
    add(registry, IS_GRANTED_ATTRIBUTE_LISTENER, |arguments| {
        let checker = required(
            arguments,
            IS_GRANTED_ATTRIBUTE_LISTENER,
            0,
            "authChecker",
            "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationCheckerInterface",
            authorization_checker_of,
        )?;
        let mut listener = IsGrantedAttributeListener::new(checker);
        if let Some(language) =
            ExpressionLanguageObject::created(&argument(arguments, 1, "expressionLanguage"))?
        {
            listener = listener.with_expression_language(language);
        }
        let payload = argument(arguments, 2, "mapRequestPayload");
        if let Some(closure) = Closure::from_value(&payload).cloned() {
            listener = listener.with_map_request_payload(Arc::new(move |event| {
                event_object::call(&closure, event)
            }));
        }
        Ok(subscriber(Arc::new(listener), &[]))
    });
}

/// A `?string` argument as `FirewallConfig` takes it.
fn config_string(arguments: &PhpArray, position: i64, name: &str) -> Option<String> {
    string(arguments, position, name)
}

#[expect(
    clippy::too_many_lines,
    reason = "one constructor per class, as the service files list them"
)]
fn register_bundle_classes(registry: &mut ClassRegistry) {
    add(registry, SECURITY_HELPER, |arguments| {
        let container = required(
            arguments,
            SECURITY_HELPER,
            0,
            "container",
            "Psr\\Container\\ContainerInterface",
            arc_of::<ServiceLocator>,
        )?;
        let mut authenticators = Vec::new();
        if let Value::Array(by_firewall) = argument(arguments, 1, "authenticators") {
            for (firewall, locator) in by_firewall.iter() {
                // `isset($this->authenticators[$firewallName])` is false for
                // `null`.
                if locator.is_null() {
                    continue;
                }
                let locator = arc_of::<ServiceLocator>(locator).ok_or_else(|| {
                    type_error(
                        SECURITY_HELPER,
                        1,
                        "authenticators",
                        "array<Symfony\\Contracts\\Service\\ServiceProviderInterface>",
                        locator,
                    )
                })?;
                let firewall = match firewall {
                    php2rs_compatibility_tools::value::Key::Int(i) => i.to_string(),
                    php2rs_compatibility_tools::value::Key::Str(s) => {
                        s.to_string_lossy().into_owned()
                    }
                };
                authenticators.push((firewall, locator));
            }
        }
        Ok(ServiceObject::with_methods(
            SECURITY_HELPER,
            AUTHORIZATION_CHECKER_INTERFACES,
            Arc::new(crate::Security::new(container, authenticators)),
            by_name::SECURITY_METHODS,
        ))
    });
    add(registry, FIREWALL_CONFIG, |arguments| {
        let name = string(arguments, 0, "name").unwrap_or_default();
        let user_checker = string(arguments, 1, "userChecker").unwrap_or_default();
        let security_enabled = argument(arguments, 3, "securityEnabled");
        let array = |position: i64, name: &str| match argument(arguments, position, name) {
            Value::Array(array) => Some(array),
            _ => None,
        };
        let options = FirewallConfigOptions {
            request_matcher: config_string(arguments, 2, "requestMatcher"),
            security_enabled: security_enabled.is_null() || security_enabled.is_truthy(),
            stateless: argument(arguments, 4, "stateless").is_truthy(),
            provider: config_string(arguments, 5, "provider"),
            context: config_string(arguments, 6, "context"),
            entry_point: config_string(arguments, 7, "entryPoint"),
            access_denied_handler: config_string(arguments, 8, "accessDeniedHandler"),
            access_denied_url: config_string(arguments, 9, "accessDeniedUrl"),
            authenticators: array(10, "authenticators").map_or_else(Vec::new, |a| {
                a.values()
                    .filter_map(Value::to_php_string)
                    .map(|v| v.to_string_lossy().into_owned())
                    .collect()
            }),
            switch_user: array(11, "switchUser"),
            logout: array(12, "logout"),
        };
        Ok(ServiceObject::with_methods(
            FIREWALL_CONFIG,
            &[],
            Arc::new(FirewallConfig::new(name, user_checker, options)),
            by_name::FIREWALL_CONFIG_METHODS,
        ))
    });
    for class in [FIREWALL_CONTEXT, LAZY_FIREWALL_CONTEXT] {
        add(registry, class, move |arguments| {
            let listeners = iterable(arguments, class, 0, "listeners")?;
            let exception_listener = optional(
                arguments,
                class,
                1,
                "exceptionListener",
                "Symfony\\Component\\Security\\Http\\Firewall\\ExceptionListener",
                ServiceObject::<dyn FirewallExceptionListener>::of,
            )?;
            let logout = optional(
                arguments,
                class,
                2,
                "logoutListener",
                "Symfony\\Component\\Security\\Http\\Firewall\\LogoutListener",
                listener_of,
            )?;
            let config = optional(
                arguments,
                class,
                3,
                "config",
                "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallConfig",
                ServiceObject::<FirewallConfig>::of,
            )?;
            let factory = lazy::listener_factory(listeners);
            let context: Arc<dyn FirewallContextInterface> = if class == LAZY_FIREWALL_CONTEXT {
                let token_storage = required(
                    arguments,
                    class,
                    4,
                    "tokenStorage",
                    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorage",
                    ServiceObject::<TokenStorage>::of,
                )?;
                LazyFirewallContext::lazy(
                    factory,
                    exception_listener,
                    logout,
                    config,
                    token_storage,
                )
            } else {
                Arc::new(FirewallContext::lazy(
                    factory,
                    exception_listener,
                    logout,
                    config,
                ))
            };
            Ok(ContextObject::value(class, &[], context))
        });
    }
    add(registry, FIREWALL_MAP, |arguments| {
        let container = required(
            arguments,
            FIREWALL_MAP,
            0,
            "container",
            "Psr\\Container\\ContainerInterface",
            arc_of::<ServiceLocator>,
        )?;
        let map = iterable(arguments, FIREWALL_MAP, 1, "map")?;
        let Iterable::Generator(generator) = map else {
            return Err(Error::new(
                ErrorKind::Other("LogicException".to_owned()),
                format!("{FIREWALL_MAP}: the map must be the container's iterator."),
            ));
        };
        // The iterator is iterated at each use, as PHP's foreach does.
        let entries = move || {
            let mut entries = Vec::new();
            for element in generator.get_iterator() {
                let (key, matcher) = element.map_err(|e| Arc::new(e) as Throwable)?;
                let matcher = if matcher.is_null() {
                    None
                } else {
                    Some(
                        request_matchers::request_matcher_of(&matcher).ok_or_else(|| {
                            Arc::new(type_error(
                                FIREWALL_MAP,
                                1,
                                "map",
                                "?Symfony\\Component\\HttpFoundation\\RequestMatcherInterface",
                                &matcher,
                            )) as Throwable
                        })?,
                    )
                };
                let key = key.to_php_string().unwrap_or_default();
                entries.push((key.to_string_lossy().into_owned(), matcher));
            }
            Ok(entries)
        };
        Ok(ServiceObject::with_methods(
            FIREWALL_MAP,
            FIREWALL_MAP_INTERFACES,
            Arc::new(FirewallMap::lazy(
                Arc::new(Contexts(container)),
                Arc::new(entries),
            )),
            by_name::FIREWALL_MAP_METHODS,
        ))
    });
    for class in [FIREWALL_LISTENER, TRACEABLE_FIREWALL_LISTENER] {
        add(registry, class, move |arguments| {
            let map = required(
                arguments,
                class,
                0,
                "map",
                "Symfony\\Component\\Security\\Http\\FirewallMapInterface",
                ServiceObject::<FirewallMap>::of,
            )?;
            // The signature of Symfony 8.1 has the event dispatcher here.
            let given_dispatcher =
                full_dispatcher_of(&argument(arguments, 1, "logoutUrlGenerator")).filter(|_| {
                    ServiceObject::<LogoutUrlGenerator>::of(&argument(arguments, 2, "")).is_some()
                });
            let generator = required(
                arguments,
                class,
                if given_dispatcher.is_some() { 2 } else { 1 },
                "logoutUrlGenerator",
                "Symfony\\Component\\Security\\Http\\Logout\\LogoutUrlGenerator",
                ServiceObject::<LogoutUrlGenerator>::of,
            )?;
            if class == TRACEABLE_FIREWALL_LISTENER {
                let listener = Arc::new(match given_dispatcher {
                    Some(dispatcher) => TraceableFirewallListener::with_dispatcher(
                        Map::Bundle(map),
                        dispatcher,
                        generator,
                    ),
                    None => TraceableFirewallListener::new(Map::Bundle(map), generator),
                });
                let methods = Arc::clone(&listener);
                Ok(CallableObject::subscriber(listener)
                    .with_interfaces(&[RESET_INTERFACE])
                    .with_methods(&["reset"], move |_, _| {
                        methods.reset();
                        Some(Ok(Value::Null))
                    })
                    .into_value())
            } else {
                let listener = Arc::new(match given_dispatcher {
                    Some(dispatcher) => {
                        FirewallListener::with_dispatcher(Map::Bundle(map), dispatcher, generator)
                    }
                    None => FirewallListener::new(Map::Bundle(map), generator),
                });
                let methods = Arc::clone(&listener);
                Ok(CallableObject::subscriber(listener)
                    .with_interfaces(&[RESET_INTERFACE])
                    .with_methods(&["reset"], move |_, _| {
                        methods.reset();
                        Some(Ok(Value::Null))
                    })
                    .into_value())
            }
        });
    }
    add(registry, VOTE_LISTENER, |arguments| {
        let manager = required(
            arguments,
            VOTE_LISTENER,
            0,
            "traceableAccessDecisionManager",
            "Symfony\\Component\\Security\\Core\\Authorization\\TraceableAccessDecisionManager",
            ServiceObject::<TraceableAccessDecisionManager>::of,
        )?;
        Ok(subscriber(Arc::new(VoteListener::new(manager)), &[]))
    });
}

/// Adds the security classes to the table a session is unserialized
/// with.
fn session_classes(classes: &mut php2rs_compatibility_tools::value::serialize::Classes) {
    symfony_security_http::php::allow_classes(classes);
}
