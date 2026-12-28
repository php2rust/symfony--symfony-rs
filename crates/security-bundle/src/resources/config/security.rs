//! The service definitions of `Resources/config/security.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/security.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, closure, inline_service, param, service, service_locator,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

const ACCESS_DECISION_MANAGER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManager";
const ACCESS_DECISION_MANAGER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManagerInterface";
const AUTHENTICATED_VOTER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\AuthenticatedVoter";
const AUTHENTICATION_TRUST_RESOLVER: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\AuthenticationTrustResolver";
const AUTHENTICATION_UTILS: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationUtils";
const AUTHORIZATION_CHECKER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationChecker";
const AUTHORIZATION_CHECKER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationCheckerInterface";
const CHAIN_USER_PROVIDER: &str = "Symfony\\Component\\Security\\Core\\User\\ChainUserProvider";
const CLOSURE_VOTER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\ClosureVoter";
const CONSTANT_FUNCTION_PROVIDER: &str =
    "Symfony\\Component\\ExpressionLanguage\\ConstantFunctionProvider";
const DELEGATING_CSRF_TOKEN_MANAGER: &str =
    "Symfony\\Component\\Security\\Csrf\\DelegatingCsrfTokenManager";
const ENTITY_VALUE_RESOLVER: &str =
    "Symfony\\Bridge\\Doctrine\\ArgumentResolver\\EntityValueResolver";
const EXPRESSION_LANGUAGE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\ExpressionLanguage";
const EXPRESSION_LANGUAGE_EXPRESSION_LANGUAGE: &str =
    "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage";
const EXPRESSION_LANGUAGE_PROVIDER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\ExpressionLanguageProvider";
const EXPRESSION_VOTER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\ExpressionVoter";
const FIREWALL: &str = "Symfony\\Component\\Security\\Http\\Firewall";
const FIREWALL_CONFIG: &str = "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallConfig";
const FIREWALL_CONTEXT: &str = "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallContext";
const FIREWALL_LISTENER: &str = "Symfony\\Bundle\\SecurityBundle\\EventListener\\FirewallListener";
const FIREWALL_MAP: &str = "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallMap";
const FIREWALL_MAP_INTERFACE: &str = "Symfony\\Component\\Security\\Http\\FirewallMapInterface";
const GUEST_AUTHORIZATION_CHECKER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\GuestAuthorizationCheckerInterface";
const HTTP_UTILS: &str = "Symfony\\Component\\Security\\Http\\HttpUtils";
const IMPERSONATE_URL_GENERATOR: &str =
    "Symfony\\Component\\Security\\Http\\Impersonate\\ImpersonateUrlGenerator";
const IN_MEMORY_USER_CHECKER: &str =
    "Symfony\\Component\\Security\\Core\\User\\InMemoryUserChecker";
const IN_MEMORY_USER_PROVIDER: &str =
    "Symfony\\Component\\Security\\Core\\User\\InMemoryUserProvider";
const IS_CSRF_TOKEN_VALID: &str = "Symfony\\Component\\Security\\Http\\Attribute\\IsCsrfTokenValid";
const IS_GRANTED: &str = "Symfony\\Component\\Security\\Http\\Attribute\\IsGranted";
const IS_GRANTED_ATTRIBUTE_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\IsGrantedAttributeListener";
const LAZY_FIREWALL_CONTEXT: &str =
    "Symfony\\Bundle\\SecurityBundle\\Security\\LazyFirewallContext";
const LDAP_USER_PROVIDER: &str = "Symfony\\Component\\Ldap\\Security\\LdapUserProvider";
const LOGOUT_ROUTE_LOADER: &str = "Symfony\\Bundle\\SecurityBundle\\Routing\\LogoutRouteLoader";
const LOGOUT_URL_GENERATOR: &str = "Symfony\\Component\\Security\\Http\\Logout\\LogoutUrlGenerator";
const MISSING_USER_PROVIDER: &str = "Symfony\\Component\\Security\\Core\\User\\MissingUserProvider";
const OIDC_LOGIN_ROUTE_LOADER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Routing\\OidcLoginRouteLoader";
const OIDC_USER_PROVIDER: &str = "Symfony\\Component\\Security\\Core\\User\\OidcUserProvider";
const PROTECTED_RESOURCE_METADATA_ROUTE_LOADER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Routing\\ProtectedResourceMetadataRouteLoader";
const REDIRECT_AUTHENTICATION_ENTRY_POINT: &str =
    "Symfony\\Component\\Security\\Http\\EntryPoint\\RedirectAuthenticationEntryPoint";
const ROLE_HIERARCHY: &str = "Symfony\\Component\\Security\\Core\\Role\\RoleHierarchy";
const ROLE_HIERARCHY_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Role\\RoleHierarchyInterface";
const ROLE_HIERARCHY_VOTER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\RoleHierarchyVoter";
const ROLE_VOTER: &str = "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\RoleVoter";
const SECURITY: &str = "Symfony\\Bundle\\SecurityBundle\\Security";
const SECURITY_ROUTE_LOADER: &str = "Symfony\\Bundle\\SecurityBundle\\Routing\\SecurityRouteLoader";
const SECURITY_TOKEN_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Security\\Http\\Controller\\SecurityTokenValueResolver";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";
const SESSION_AUTHENTICATION_STRATEGY: &str =
    "Symfony\\Component\\Security\\Http\\Session\\SessionAuthenticationStrategy";
const SESSION_AUTHENTICATION_STRATEGY_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Session\\SessionAuthenticationStrategyInterface";
const TOKEN_STORAGE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorage";
const TOKEN_STORAGE_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface";
const USAGE_TRACKING_TOKEN_STORAGE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\UsageTrackingTokenStorage";
const USER_AUTHORIZATION_CHECKER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\UserAuthorizationCheckerInterface";
const USER_PASSWORD_VALIDATOR: &str =
    "Symfony\\Component\\Security\\Core\\Validator\\Constraints\\UserPasswordValidator";
const USER_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Security\\Http\\Controller\\UserValueResolver";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    container
        .parameters()
        .set("security.role_hierarchy.roles", PhpArray::new())?
        .set("security.oidc_login.callback_uris", PhpArray::new())?
        .set("security.oidc_login.start_paths", PhpArray::new())?
        .set(
            "security.oidc_login.backchannel_logout_paths",
            PhpArray::new(),
        )?;
    services
        .set(
            Some("security.authorization_checker"),
            Some(AUTHORIZATION_CHECKER),
        )?
        .args(php_array![
            service("security.token_storage"),
            service("security.access.decision_manager")
        ])?;
    services.alias(
        AUTHORIZATION_CHECKER_INTERFACE,
        "security.authorization_checker",
    )?;
    services.alias(
        USER_AUTHORIZATION_CHECKER_INTERFACE,
        "security.authorization_checker",
    )?;
    services.alias(
        GUEST_AUTHORIZATION_CHECKER_INTERFACE,
        "security.authorization_checker",
    )?;
    services
        .set(
            Some("security.token_storage"),
            Some(USAGE_TRACKING_TOKEN_STORAGE),
        )?
        .args(php_array![
            service("security.untracked_token_storage"),
            service_locator(php_array!["request_stack" => service("request_stack")])?
        ])?
        .tag(
            "kernel.reset",
            php_array!["method" => "?disableUsageTracking"],
        )?;
    services.alias(TOKEN_STORAGE_INTERFACE, "security.token_storage")?;
    services
        .set(
            Some("security.untracked_token_storage"),
            Some(TOKEN_STORAGE),
        )?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services.set(Some("security.helper"), Some(SECURITY))?.args(php_array![service_locator(php_array!["security.token_storage" => service("security.token_storage"), "security.authorization_checker" => service("security.authorization_checker"), "security.user_authorization_checker" => service("security.authorization_checker"), "security.authenticator.managers_locator" => service("security.authenticator.managers_locator").ignore_on_invalid(), "request_stack" => service("request_stack"), "security.firewall.map" => service("security.firewall.map"), "security.user_checker_locator" => service("security.user_checker_locator"), "security.firewall.event_dispatcher_locator" => service("security.firewall.event_dispatcher_locator"), "security.csrf.token_manager" => service("security.csrf.token_manager").ignore_on_invalid(), "security.firewall_config_locator" => service("security.firewall_config_locator").ignore_on_invalid()])?, abstract_arg("authenticators")])?;
    services.alias(SECURITY, "security.helper")?;
    services.set(Some("security.user_value_resolver"), Some(USER_VALUE_RESOLVER))?.args(php_array![service("security.token_storage")])?.tag("controller.argument_value_resolver", php_array!["priority" => 120, "before" => ENTITY_VALUE_RESOLVER, "name" => USER_VALUE_RESOLVER])?;
    services
        .set(
            Some("security.security_token_value_resolver"),
            Some(SECURITY_TOKEN_VALUE_RESOLVER),
        )?
        .args(php_array![service("security.token_storage")])?
        .tag(
            "controller.argument_value_resolver",
            php_array!["priority" => 120, "name" => SECURITY_TOKEN_VALUE_RESOLVER],
        )?;
    services
        .set(
            Some("security.authentication.trust_resolver"),
            Some(AUTHENTICATION_TRUST_RESOLVER),
        )?
        .args(php_array![
            param("security.recent_authentication_lifetime"),
            param("security.very_recent_authentication_lifetime"),
            service("clock").null_on_invalid()
        ])?;
    services
        .set(
            Some("security.authentication.session_strategy"),
            Some(SESSION_AUTHENTICATION_STRATEGY),
        )?
        .args(php_array![
            param("security.authentication.session_strategy.strategy"),
            service("security.csrf.token_storage").ignore_on_invalid()
        ])?;
    services.alias(
        SESSION_AUTHENTICATION_STRATEGY_INTERFACE,
        "security.authentication.session_strategy",
    )?;
    services
        .set(
            Some("security.authentication.session_strategy_noop"),
            Some(SESSION_AUTHENTICATION_STRATEGY),
        )?
        .args(php_array!["none"])?;
    services.set(Some("security.user_checker"), Some(IN_MEMORY_USER_CHECKER))?;
    services
        .set(Some("security.user_checker_locator"), Some(SERVICE_LOCATOR))?
        .args(php_array![PhpArray::new()])?;
    services
        .set(
            Some("security.delegating_csrf_token_manager"),
            Some(DELEGATING_CSRF_TOKEN_MANAGER),
        )?
        .decorate(
            Some("security.csrf.token_manager"),
            None,
            -10,
            InvalidBehavior::Exception,
        )?
        .tag(
            "container.decoration_order",
            php_array!["around" => "security.csrf.same_origin_token_manager"],
        )?
        .args(php_array![
            service(".inner"),
            service("security.csrf_token_manager_locator")
        ])?;
    services
        .set(
            Some("security.csrf_token_manager_locator"),
            Some(SERVICE_LOCATOR),
        )?
        .args(php_array![PhpArray::new()])?;
    services
        .set(
            Some("security.expression_language"),
            Some(EXPRESSION_LANGUAGE),
        )?
        .lazy(true)?
        .args(php_array![
            service("cache.security_expression_language").null_on_invalid()
        ])?;
    services
        .set(
            Some("security.expression_language_provider"),
            Some(EXPRESSION_LANGUAGE_PROVIDER),
        )?
        .args(php_array![
            service("security.authorization_checker"),
            service("security.token_storage"),
            service("request_stack")
        ])?;
    services
        .set(
            Some("security.authentication_utils"),
            Some(AUTHENTICATION_UTILS),
        )?
        .args(php_array![service("request_stack")])?;
    services.alias(AUTHENTICATION_UTILS, "security.authentication_utils")?;
    services
        .set(
            Some("security.access.decision_manager"),
            Some(ACCESS_DECISION_MANAGER),
        )?
        .args(php_array![PhpArray::new()])?;
    services.alias(
        ACCESS_DECISION_MANAGER_INTERFACE,
        "security.access.decision_manager",
    )?;
    services
        .set(Some("security.role_hierarchy"), Some(ROLE_HIERARCHY))?
        .args(php_array![param("security.role_hierarchy.roles")])?;
    services.alias(ROLE_HIERARCHY_INTERFACE, "security.role_hierarchy")?;
    services
        .set(Some("security.access.simple_role_voter"), Some(ROLE_VOTER))?
        .tag("security.voter", php_array!["priority" => 245])?;
    services
        .set(
            Some("security.access.authenticated_voter"),
            Some(AUTHENTICATED_VOTER),
        )?
        .args(php_array![service(
            "security.authentication.trust_resolver"
        )])?
        .tag("security.voter", php_array!["priority" => 250])?;
    services
        .set(
            Some("security.access.role_hierarchy_voter"),
            Some(ROLE_HIERARCHY_VOTER),
        )?
        .args(php_array![service("security.role_hierarchy")])?
        .tag("security.voter", php_array!["priority" => 245])?;
    services
        .set(
            Some("security.access.expression_voter"),
            Some(EXPRESSION_VOTER),
        )?
        .args(php_array![
            service("security.expression_language"),
            service("security.authentication.trust_resolver"),
            service("security.authorization_checker"),
            service("security.role_hierarchy").null_on_invalid(),
            service("security.access.decision_manager"),
            service("security.token_storage")
        ])?
        .tag("security.voter", php_array!["priority" => 245])?;
    services
        .set(Some("security.access.closure_voter"), Some(CLOSURE_VOTER))?
        .args(php_array![
            service("security.authorization_checker"),
            service("security.access.decision_manager"),
            service("security.token_storage")
        ])?
        .tag("security.voter", php_array!["priority" => 245])?;
    services
        .set(
            Some("security.impersonate_url_generator"),
            Some(IMPERSONATE_URL_GENERATOR),
        )?
        .args(php_array![
            service("request_stack"),
            service("security.firewall.map"),
            service("security.token_storage"),
            service("router").null_on_invalid(),
            service("security.csrf.token_manager").null_on_invalid()
        ])?;
    services
        .set(Some("security.firewall"), Some(FIREWALL_LISTENER))?
        .args(php_array![
            service("security.firewall.map"),
            service("security.logout_url_generator")
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services.alias(FIREWALL, "security.firewall")?.deprecate(
        "symfony/security-bundle",
        "8.2",
        concat!(
            "The \"%alias_id%\" alias is deprecated, the firewall listens ",
            "to kernel events and is not meant to be injected."
        ),
    )?;
    services
        .set(Some("security.firewall.map"), Some(FIREWALL_MAP))?
        .args(php_array![
            abstract_arg("Firewall context locator"),
            abstract_arg("Request matchers")
        ])?;
    services.alias(FIREWALL_MAP_INTERFACE, "security.firewall.map")?;
    services
        .set(Some("security.firewall.context"), Some(FIREWALL_CONTEXT))?
        .r#abstract(true)?
        .args(php_array![
            PhpArray::new(),
            service("security.exception_listener"),
            abstract_arg("LogoutListener"),
            abstract_arg("FirewallConfig")
        ])?;
    services
        .set(
            Some("security.firewall.lazy_context"),
            Some(LAZY_FIREWALL_CONTEXT),
        )?
        .r#abstract(true)?
        .args(php_array![
            PhpArray::new(),
            service("security.exception_listener"),
            abstract_arg("LogoutListener"),
            abstract_arg("FirewallConfig"),
            service("security.untracked_token_storage")
        ])?;
    services
        .set(Some("security.firewall.config"), Some(FIREWALL_CONFIG))?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("name"),
            abstract_arg("user_checker"),
            abstract_arg("request_matcher"),
            false,
            false,
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            PhpArray::new(),
            Value::Null,
            Value::Null
        ])?;
    services
        .set(
            Some("security.logout_url_generator"),
            Some(LOGOUT_URL_GENERATOR),
        )?
        .args(php_array![
            service("request_stack").null_on_invalid(),
            service("router").null_on_invalid(),
            service("security.token_storage").null_on_invalid()
        ])?
        .tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_invalid" => "ignore"],
        )?;
    services
        .set(Some("security.route_loader"), Some(SECURITY_ROUTE_LOADER))?
        .args(php_array![php_array![
            inline_service(Some(LOGOUT_ROUTE_LOADER))
                .args(php_array!["%security.logout_uris%", "security.logout_uris"])?,
            inline_service(Some(OIDC_LOGIN_ROUTE_LOADER)).args(php_array![
                "%security.oidc_login.callback_uris%",
                "security.oidc_login.callback_uris",
                "%security.oidc_login.start_paths%",
                "security.oidc_login.start_paths",
                "%security.oidc_login.backchannel_logout_paths%",
                "security.oidc_login.backchannel_logout_paths"
            ])?,
            inline_service(Some(PROTECTED_RESOURCE_METADATA_ROUTE_LOADER)).args(php_array![
                "%security.access_token.resource_metadata_paths%",
                "security.access_token.resource_metadata_paths"
            ])?
        ]])?
        .tag("routing.route_loader", PhpArray::new())?;
    services
        .set(
            Some("security.route_loader.logout"),
            Some(LOGOUT_ROUTE_LOADER),
        )?
        .args(php_array!["%security.logout_uris%", "security.logout_uris"])?
        .tag("routing.route_loader", PhpArray::new())?
        .deprecate(
            "symfony/security-bundle",
            "8.2",
            concat!(
                "The \"%service_id%\" service is deprecated, use ",
                "\"security.route_loader\" instead."
            ),
        )?;
    services
        .set(
            Some("security.user.provider.missing"),
            Some(MISSING_USER_PROVIDER),
        )?
        .r#abstract(true)?
        .args(php_array![abstract_arg("firewall")])?;
    services
        .set(
            Some("security.user.provider.in_memory"),
            Some(IN_MEMORY_USER_PROVIDER),
        )?
        .r#abstract(true)?;
    services
        .set(
            Some("security.user.provider.oidc"),
            Some(OIDC_USER_PROVIDER),
        )?
        .r#abstract(true)?;
    services
        .set(
            Some("security.user.provider.ldap"),
            Some(LDAP_USER_PROVIDER),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("security.ldap.ldap"),
            abstract_arg("base dn"),
            abstract_arg("search dn"),
            abstract_arg("search password"),
            abstract_arg("default_roles"),
            abstract_arg("uid key"),
            abstract_arg("filter"),
            abstract_arg("password_attribute"),
            abstract_arg("extra_fields (email etc)")
        ])?;
    services
        .set(
            Some("security.user.provider.chain"),
            Some(CHAIN_USER_PROVIDER),
        )?
        .r#abstract(true)?;
    services
        .set(Some("security.http_utils"), Some(HTTP_UTILS))?
        .args(php_array![
            service("router").null_on_invalid(),
            service("router").null_on_invalid()
        ])?;
    services.alias(HTTP_UTILS, "security.http_utils")?;
    services
        .set(
            Some("security.authentication.redirect_entry_point"),
            Some(REDIRECT_AUTHENTICATION_ENTRY_POINT),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("security.http_utils"),
            abstract_arg("path")
        ])?;
    services
        .set(
            Some("security.validator.user_password"),
            Some(USER_PASSWORD_VALIDATOR),
        )?
        .args(php_array![
            service("security.token_storage"),
            service("security.password_hasher_factory")
        ])?
        .tag(
            "validator.constraint_validator",
            php_array!["alias" => "security.validator.user_password"],
        )?;
    services
        .set(Some("cache.security_expression_language"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?;
    services
        .set(
            Some("controller.is_granted_attribute_listener"),
            Some(IS_GRANTED_ATTRIBUTE_LISTENER),
        )?
        .args(php_array![
            service("security.authorization_checker"),
            service("security.is_granted_attribute_expression_language").null_on_invalid(),
            closure(php_array![
                service("argument_resolver.request_payload"),
                "onKernelControllerArguments"
            ])?
            .lazy(true)?
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services.set(Some("security.is_granted_attribute_expression_language"), Some(EXPRESSION_LANGUAGE_EXPRESSION_LANGUAGE))?.lazy(true)?.args(php_array![service("cache.security_is_granted_attribute_expression_language").null_on_invalid(), php_array![inline_service(Some(CONSTANT_FUNCTION_PROVIDER)).args(php_array![php_array!["*", "*::*"]])?]])?.tag("expression_language.compiled", php_array!["attributes" => php_array![IS_GRANTED => php_array!["subject"]], "variables" => php_array!["request", "args", "this"]])?;
    services
        .set(
            Some("cache.security_is_granted_attribute_expression_language"),
            None,
        )?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?;
    services.set(Some("security.is_csrf_token_valid_attribute_expression_language"), Some(EXPRESSION_LANGUAGE_EXPRESSION_LANGUAGE))?.lazy(true)?.args(php_array![service("cache.security_is_csrf_token_valid_attribute_expression_language").null_on_invalid(), php_array![inline_service(Some(CONSTANT_FUNCTION_PROVIDER)).args(php_array![php_array!["*", "*::*"]])?]])?.tag("expression_language.compiled", php_array!["attributes" => php_array![IS_CSRF_TOKEN_VALID => php_array!["id"]], "variables" => php_array!["request", "args", "this"]])?;
    services
        .set(
            Some("cache.security_is_csrf_token_valid_attribute_expression_language"),
            None,
        )?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?;

    Ok(())
}
