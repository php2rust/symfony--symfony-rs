//! The methods of the trust resolver, the access decision manager, the authorization
//! checker, the role hierarchy, the user providers and checkers, the `Security` helper,
//! the firewall map, `HttpUtils` and a firewall's configuration, which an application's
//! PHP-style code calls by name.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Thrown, Value, ops};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response_object::ResponseObject;
use symfony_http_kernel::exception::{Throwable, to_thrown};
use symfony_security_core::authentication::AuthenticationTrustResolverInterface;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authentication::token::token_interface::{
    TOKEN_INTERFACE, token_of, token_value,
};
use symfony_security_core::authorization::access_decision_manager::MultipleAttributes;
use symfony_security_core::authorization::authorization_checker::call_checker;
use symfony_security_core::authorization::voter::VoterInterface;
use symfony_security_core::authorization::voter::voter_object::call_voter;
use symfony_security_core::authorization::{AccessDecisionManagerInterface, AuthorizationChecker};
use symfony_security_core::role::RoleHierarchyInterface;
use symfony_security_core::user::UserRef;
use symfony_security_core::user::user_checker_interface::UserCheckerInterface;
use symfony_security_core::user::user_interface::{USER_INTERFACE, user_of, user_value};
use symfony_security_core::user::user_provider_interface::UserProviderInterface;
use symfony_security_http::http_utils::HttpUtils;

use super::authentication_listeners::USER_CHECKER_INTERFACE;
use super::object::{Method, ServiceObject};
use super::{
    AUTHORIZATION_CHECKER, FIREWALL_CONFIG, FIREWALL_MAP, HTTP_UTILS, SECURITY_HELPER,
    TRUST_RESOLVER,
};
use crate::Security;
use crate::security::{FirewallConfig, FirewallMap};

/// `AuthenticationTrustResolver`.
pub(super) const TRUST_RESOLVER_METHODS: &[Method<dyn AuthenticationTrustResolverInterface>] = &[
    ("isAuthenticated", |resolver, arguments| {
        let token = token("isAuthenticated", arguments)?;
        Ok(resolver.is_authenticated(token.as_ref()).into())
    }),
    ("isRememberMe", |resolver, arguments| {
        let token = token("isRememberMe", arguments)?;
        Ok(resolver.is_remember_me(token.as_ref()).into())
    }),
    ("isFullFledged", |resolver, arguments| {
        let token = token("isFullFledged", arguments)?;
        Ok(resolver.is_full_fledged(token.as_ref()).into())
    }),
    ("isAuthenticatedRecently", |resolver, arguments| {
        let token = token("isAuthenticatedRecently", arguments)?;
        let recently = resolver.is_authenticated_recently(token.as_ref());
        Ok(recently.unwrap_or_default().into())
    }),
    ("isAuthenticatedVeryRecently", |resolver, arguments| {
        let token = token("isAuthenticatedVeryRecently", arguments)?;
        let recently = resolver.is_authenticated_very_recently(token.as_ref());
        Ok(recently.unwrap_or_default().into())
    }),
];

/// `AccessDecisionManagerInterface`.
pub(super) const ACCESS_DECISION_MANAGER_METHODS: &[Method<dyn AccessDecisionManagerInterface>] =
    &[("decide", |manager, arguments| decide(manager, arguments))];

/// `$manager->decide($token, $attributes, $object, $accessDecision,
/// $allowMultipleAttributes)`. The manager does not fill in the decision.
pub(super) fn decide(
    manager: &dyn AccessDecisionManagerInterface,
    arguments: &[Value],
) -> Result<Value, Thrown> {
    let method = "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManager::decide";
    let token = arguments.first().and_then(token_of);
    let token =
        token.ok_or_else(|| wrong_type(method, (0, "token", TOKEN_INTERFACE), arguments))?;
    let attributes = arguments.get(1).and_then(Value::as_array);
    let attributes =
        attributes.ok_or_else(|| wrong_type(method, (1, "attributes", "array"), arguments))?;
    let attributes: Vec<Value> = attributes.values().cloned().collect();
    let object = arguments.get(2).unwrap_or(&Value::Null);
    let allow = match arguments.get(4) {
        Some(allow) if allow.is_truthy() => MultipleAttributes::Allow,
        _ => MultipleAttributes::Refuse,
    };
    let granted = manager.decide_allowing(&token, &attributes, object, None, allow);
    granted.map(Value::Bool).map_err(|error| error.to_thrown())
}

/// `RoleHierarchyInterface`.
pub(super) const ROLE_HIERARCHY_METHODS: &[Method<dyn RoleHierarchyInterface>] =
    &[("getReachableRoleNames", |hierarchy, arguments| {
        let roles = arguments.first().and_then(Value::as_array);
        let roles: Vec<String> = roles
            .into_iter()
            .flat_map(PhpArray::values)
            .map(string)
            .collect();
        let names = hierarchy.get_reachable_role_names(&roles);
        Ok(PhpArray::list(names.into_iter().map(Value::from)).into())
    })];

/// `UserProviderInterface`.
pub(super) const USER_PROVIDER_METHODS: &[Method<dyn UserProviderInterface>] = &[
    ("loadUserByIdentifier", |provider, arguments| {
        let identifier = arguments.first().map(string).unwrap_or_default();
        let user = provider.load_user_by_identifier(&identifier);
        user.map(|user| user_value(&user))
            .map_err(|error| error.to_thrown())
    }),
    ("refreshUser", |provider, arguments| {
        let user = user(&format!("{}::refreshUser", provider.class()), arguments)?;
        let user = provider.refresh_user(&user);
        user.map(|user| user_value(&user))
            .map_err(|error| error.to_thrown())
    }),
    ("supportsClass", |provider, arguments| {
        let class = arguments.first().map(string).unwrap_or_default();
        Ok(provider.supports_class(&class).into())
    }),
];

/// `UserCheckerInterface`.
pub(super) const USER_CHECKER_METHODS: &[Method<dyn UserCheckerInterface>] = &[
    ("checkPreAuth", |checker, arguments| {
        let user = user(
            &format!("{USER_CHECKER_INTERFACE}::checkPreAuth"),
            arguments,
        )?;
        let checked = checker.check_pre_auth(&user);
        checked
            .map(|()| Value::Null)
            .map_err(|error| error.to_thrown())
    }),
    ("checkPostAuth", |checker, arguments| {
        let user = user(
            &format!("{USER_CHECKER_INTERFACE}::checkPostAuth"),
            arguments,
        )?;
        let token = arguments.get(1).and_then(token_of);
        let checked = checker.check_post_auth(&user, token.as_ref());
        checked
            .map(|()| Value::Null)
            .map_err(|error| error.to_thrown())
    }),
];

/// The argument `$user` of `$method($user)`.
fn user(method: &str, arguments: &[Value]) -> Result<UserRef, Thrown> {
    let user = arguments.first().and_then(user_of);
    user.ok_or_else(|| wrong_type(method, (0, "user", USER_INTERFACE), arguments))
}

fn string(value: &Value) -> String {
    let text = value.to_php_string().unwrap_or_default();
    text.to_string_lossy().into_owned()
}

/// PHP's error for an argument of another type.
fn wrong_type(
    method: &str,
    (position, parameter, expected): (usize, &str, &str),
    arguments: &[Value],
) -> Thrown {
    let given = arguments.get(position).unwrap_or(&Value::Null).debug_type();
    let position = position + 1;
    let message = format!(
        "{method}(): Argument #{position} (${parameter}) must be of type {expected}, {given} given"
    );
    Thrown::new("TypeError", message, 0)
}

/// The token that a method of the trust resolver gets.
fn token(method: &str, arguments: &[Value]) -> Result<Option<TokenRef>, Thrown> {
    let given = match arguments.first() {
        None | Some(Value::Null) => return Ok(None),
        Some(given) => given,
    };
    token_of(given).map(Some).ok_or_else(|| {
        let message = format!(
            "{TRUST_RESOLVER}::{method}(): Argument #1 ($token) must be of type ?{TOKEN_INTERFACE}, {} given",
            given.debug_type()
        );
        Thrown::new("TypeError", message, 0)
    })
}

/// A voter of Symfony.
pub(super) const VOTER_METHODS: &[Method<dyn VoterInterface>] = &[
    ("vote", |voter, arguments| {
        call_voter(&voter.name(), voter, "vote", arguments)
    }),
    ("supportsAttribute", |voter, arguments| {
        call_voter(&voter.name(), voter, "supportsAttribute", arguments)
    }),
    ("supportsType", |voter, arguments| {
        call_voter(&voter.name(), voter, "supportsType", arguments)
    }),
];

/// `AuthorizationChecker`.
pub(super) const CHECKER_METHODS: &[Method<AuthorizationChecker>] = &[
    ("isGranted", |checker, arguments| {
        call_checker(AUTHORIZATION_CHECKER, checker, "isGranted", arguments)
    }),
    ("isGrantedForUser", |checker, arguments| {
        call_checker(
            AUTHORIZATION_CHECKER,
            checker,
            "isGrantedForUser",
            arguments,
        )
    }),
];

/// `Security`.
pub(super) const SECURITY_METHODS: &[Method<Security>] = &[
    ("isGranted", |security, arguments| {
        call_checker(SECURITY_HELPER, security, "isGranted", arguments)
    }),
    ("isGrantedForUser", |security, arguments| {
        call_checker(SECURITY_HELPER, security, "isGrantedForUser", arguments)
    }),
    ("getUser", |security, _| {
        nullable(security.get_user(), |user| user_value(&user))
    }),
    ("getToken", |security, _| {
        nullable(security.get_token(), |token| token_value(&token))
    }),
    ("getFirewallConfig", |security, arguments| {
        let request = request(SECURITY_HELPER, arguments)?;
        nullable(security.get_firewall_config(&request), config_value)
    }),
];

/// `FirewallMap`.
pub(super) const FIREWALL_MAP_METHODS: &[Method<FirewallMap>] =
    &[("getFirewallConfig", |map, arguments| {
        let request = request(FIREWALL_MAP, arguments)?;
        nullable(map.get_firewall_config(&request), config_value)
    })];

/// `FirewallConfig`.
pub(super) const FIREWALL_CONFIG_METHODS: &[Method<FirewallConfig>] = &[
    ("getName", |config, _| Ok(config.get_name().into())),
    ("getRequestMatcher", |config, _| {
        Ok(text(config.get_request_matcher()))
    }),
    ("isSecurityEnabled", |config, _| {
        Ok(config.is_security_enabled().into())
    }),
    ("isStateless", |config, _| Ok(config.is_stateless().into())),
    ("getProvider", |config, _| Ok(text(config.get_provider()))),
    ("getContext", |config, _| Ok(text(config.get_context()))),
    ("getEntryPoint", |config, _| {
        Ok(text(config.get_entry_point()))
    }),
    ("getUserChecker", |config, _| {
        Ok(config.get_user_checker().into())
    }),
    ("getAccessDeniedHandler", |config, _| {
        Ok(text(config.get_access_denied_handler()))
    }),
    ("getAccessDeniedUrl", |config, _| {
        Ok(text(config.get_access_denied_url()))
    }),
    ("getAuthenticators", |config, _| {
        let names = config.get_authenticators().iter();
        Ok(PhpArray::list(names.map(|name| name.as_str().into())).into())
    }),
    ("getSwitchUser", |config, _| {
        Ok(array(config.get_switch_user()))
    }),
    ("getLogout", |config, _| Ok(array(config.get_logout()))),
];

/// `HttpUtils`.
pub(super) const HTTP_UTILS_METHODS: &[Method<HttpUtils>] = &[
    ("createRedirectResponse", |utils, arguments| {
        let (request, path) = request_and_path("createRedirectResponse", arguments)?;
        let status = arguments.get(2).map_or(302, ops::to_int);
        let response =
            request.with_mut(|request| utils.create_redirect_response(request, &path, status));
        let response = response.map_err(|error| to_thrown(&error))?;
        Ok(ResponseObject::value(Handle::new(response.into())))
    }),
    ("createRequest", |utils, arguments| {
        let (request, path) = request_and_path("createRequest", arguments)?;
        let made = request.with_mut(|request| utils.create_request(request, &path));
        let made = made.map_err(|error| to_thrown(&error))?;
        Ok(RequestObject::value(Handle::new(made)))
    }),
    ("checkRequestPath", |utils, arguments| {
        let (request, path) = request_and_path("checkRequestPath", arguments)?;
        let is_there = request.with_mut(|request| utils.check_request_path(request, &path));
        is_there.map(Value::Bool).map_err(|error| to_thrown(&error))
    }),
    ("generateUri", |utils, arguments| {
        let (request, path) = request_and_path("generateUri", arguments)?;
        let uri = request.with_mut(|request| utils.generate_uri(request, &path));
        uri.map(Value::String).map_err(|error| to_thrown(&error))
    }),
];

/// The `Request $request, string $path` arguments of a method of
/// `HttpUtils`.
fn request_and_path(method: &str, arguments: &[Value]) -> Result<(RequestHandle, Vec<u8>), Thrown> {
    let wrong = |position: usize, name: &str, wanted: &str| {
        let given = arguments
            .get(position)
            .map_or_else(|| "null".into(), Value::debug_type);
        let number = position + 1;
        let message = format!(
            "{HTTP_UTILS}::{method}(): Argument #{number} (${name}) must be of type {wanted}, {given} given"
        );
        Thrown::new("TypeError", message, 0)
    };
    let request = arguments.first().and_then(RequestObject::handle);
    let request = request
        .ok_or_else(|| wrong(0, "request", "Symfony\\Component\\HttpFoundation\\Request"))?;
    match arguments.get(1) {
        Some(Value::String(path)) => Ok((request, path.as_bytes().to_vec())),
        _ => Err(wrong(1, "path", "string")),
    }
}

/// The configuration of a firewall as a value.
fn config_value(config: Arc<FirewallConfig>) -> Value {
    ServiceObject::with_methods(FIREWALL_CONFIG, &[], config, FIREWALL_CONFIG_METHODS)
}

fn text(text: Option<&str>) -> Value {
    text.map_or(Value::Null, Value::from)
}

fn array(array: Option<&PhpArray>) -> Value {
    array.cloned().map_or(Value::Null, Value::from)
}

/// What a method gives, or `null`.
fn nullable<T>(
    result: Result<Option<T>, Throwable>,
    value: impl FnOnce(T) -> Value,
) -> Result<Value, Thrown> {
    result
        .map(|found| found.map_or(Value::Null, value))
        .map_err(|error| to_thrown(&error))
}

/// The `Request $request` argument of `getFirewallConfig()`.
fn request(class: &str, arguments: &[Value]) -> Result<RequestHandle, Thrown> {
    let given = arguments.first().unwrap_or(&Value::Null);
    RequestObject::handle(given).ok_or_else(|| {
        let message = format!(
            "{class}::getFirewallConfig(): Argument #1 ($request) must be of type Symfony\\Component\\HttpFoundation\\Request, {} given",
            given.debug_type()
        );
        Thrown::new("TypeError", message, 0)
    })
}
