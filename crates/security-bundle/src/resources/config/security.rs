//! Port of Symfony\Bundle\SecurityBundle\Resources\config\security.php: the
//! service definitions `SecurityExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/security.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, service_locator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    container
        .parameters()
        .set("security.role_hierarchy.roles", PhpArray::new())?;
    let services = container.services()?;
    services
        .set(
            Some("security.authorization_checker"),
            Some("Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationChecker"),
        )?
        .args(php_array![
            service("security.token_storage"),
            service("security.access.decision_manager")
        ])?;
    services.alias(
        "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationCheckerInterface",
        "security.authorization_checker",
    )?;
    services.alias(
        "Symfony\\Component\\Security\\Core\\Authorization\\UserAuthorizationCheckerInterface",
        "security.authorization_checker",
    )?;
    services
        .set(Some("security.token_storage"), Some("Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\UsageTrackingTokenStorage"))?
        .args(php_array![service("security.untracked_token_storage"), service_locator(php_array!["request_stack" => service("request_stack")])?])?
        .tag("kernel.reset", php_array!["method" => "?disableUsageTracking"])?;
    services.alias(
        "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface",
        "security.token_storage",
    )?;
    services
        .set(
            Some("security.untracked_token_storage"),
            Some(
                "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorage",
            ),
        )?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(Some("security.helper"), Some("Symfony\\Bundle\\SecurityBundle\\Security"))?
        .args(php_array![service_locator(php_array!["security.token_storage" => service("security.token_storage"), "security.authorization_checker" => service("security.authorization_checker"), "security.user_authorization_checker" => service("security.authorization_checker"), "security.authenticator.managers_locator" => service("security.authenticator.managers_locator").ignore_on_invalid(), "request_stack" => service("request_stack"), "security.firewall.map" => service("security.firewall.map"), "security.user_checker_locator" => service("security.user_checker_locator"), "security.firewall.event_dispatcher_locator" => service("security.firewall.event_dispatcher_locator"), "security.csrf.token_manager" => service("security.csrf.token_manager").ignore_on_invalid(), "security.firewall_config_locator" => service("security.firewall_config_locator").ignore_on_invalid()])?, abstract_arg("authenticators")])?;
    services.alias(
        "Symfony\\Bundle\\SecurityBundle\\Security",
        "security.helper",
    )?;
    services
        .set(Some("security.user_value_resolver"), Some("Symfony\\Component\\Security\\Http\\Controller\\UserValueResolver"))?
        .args(php_array![service("security.token_storage")])?
        .tag("controller.argument_value_resolver", php_array!["priority" => Value::Int(120), "name" => "Symfony\\Component\\Security\\Http\\Controller\\UserValueResolver"])?;
    services
        .set(Some("security.security_token_value_resolver"), Some("Symfony\\Component\\Security\\Http\\Controller\\SecurityTokenValueResolver"))?
        .args(php_array![service("security.token_storage")])?
        .tag("controller.argument_value_resolver", php_array!["priority" => Value::Int(120), "name" => "Symfony\\Component\\Security\\Http\\Controller\\SecurityTokenValueResolver"])?;
    services.set(
        Some("security.authentication.trust_resolver"),
        Some("Symfony\\Component\\Security\\Core\\Authentication\\AuthenticationTrustResolver"),
    )?;
    services
        .set(
            Some("security.authentication.session_strategy"),
            Some("Symfony\\Component\\Security\\Http\\Session\\SessionAuthenticationStrategy"),
        )?
        .args(php_array![
            param("security.authentication.session_strategy.strategy"),
            service("security.csrf.token_storage").ignore_on_invalid()
        ])?;
    services.alias(
        "Symfony\\Component\\Security\\Http\\Session\\SessionAuthenticationStrategyInterface",
        "security.authentication.session_strategy",
    )?;
    services
        .set(
            Some("security.authentication.session_strategy_noop"),
            Some("Symfony\\Component\\Security\\Http\\Session\\SessionAuthenticationStrategy"),
        )?
        .args(php_array!["none"])?;
    services.set(
        Some("security.user_checker"),
        Some("Symfony\\Component\\Security\\Core\\User\\InMemoryUserChecker"),
    )?;
    services
        .set(
            Some("security.user_checker_locator"),
            Some("Symfony\\Component\\DependencyInjection\\ServiceLocator"),
        )?
        .args(php_array![PhpArray::new()])?;
    services
        .set(
            Some("security.expression_language"),
            Some("Symfony\\Component\\Security\\Core\\Authorization\\ExpressionLanguage"),
        )?
        .args(php_array![
            service("cache.security_expression_language").null_on_invalid()
        ])?;
    services
        .set(
            Some("security.authentication_utils"),
            Some("Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationUtils"),
        )?
        .args(php_array![service("request_stack")])?;
    services.alias(
        "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationUtils",
        "security.authentication_utils",
    )?;
    services
        .set(
            Some("security.access.decision_manager"),
            Some("Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManager"),
        )?
        .args(php_array![PhpArray::new()])?;
    services.alias(
        "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManagerInterface",
        "security.access.decision_manager",
    )?;
    services
        .set(
            Some("security.role_hierarchy"),
            Some("Symfony\\Component\\Security\\Core\\Role\\RoleHierarchy"),
        )?
        .args(php_array![param("security.role_hierarchy.roles")])?;
    services.alias(
        "Symfony\\Component\\Security\\Core\\Role\\RoleHierarchyInterface",
        "security.role_hierarchy",
    )?;
    services
        .set(
            Some("security.access.simple_role_voter"),
            Some("Symfony\\Component\\Security\\Core\\Authorization\\Voter\\RoleVoter"),
        )?
        .tag("security.voter", php_array!["priority" => Value::Int(245)])?;
    services
        .set(
            Some("security.access.authenticated_voter"),
            Some("Symfony\\Component\\Security\\Core\\Authorization\\Voter\\AuthenticatedVoter"),
        )?
        .args(php_array![service(
            "security.authentication.trust_resolver"
        )])?
        .tag("security.voter", php_array!["priority" => Value::Int(250)])?;
    services
        .set(
            Some("security.access.role_hierarchy_voter"),
            Some("Symfony\\Component\\Security\\Core\\Authorization\\Voter\\RoleHierarchyVoter"),
        )?
        .args(php_array![service("security.role_hierarchy")])?
        .tag("security.voter", php_array!["priority" => Value::Int(245)])?;
    services
        .set(
            Some("security.access.expression_voter"),
            Some("Symfony\\Component\\Security\\Core\\Authorization\\Voter\\ExpressionVoter"),
        )?
        .args(php_array![
            service("security.expression_language"),
            service("security.authentication.trust_resolver"),
            service("security.authorization_checker"),
            service("security.role_hierarchy").null_on_invalid(),
            service("security.access.decision_manager"),
            service("security.token_storage")
        ])?
        .tag("security.voter", php_array!["priority" => Value::Int(245)])?;
    services
        .set(
            Some("security.access.closure_voter"),
            Some("Symfony\\Component\\Security\\Core\\Authorization\\Voter\\ClosureVoter"),
        )?
        .args(php_array![
            service("security.authorization_checker"),
            service("security.access.decision_manager"),
            service("security.token_storage")
        ])?
        .tag("security.voter", php_array!["priority" => Value::Int(245)])?;
    services
        .set(
            Some("security.impersonate_url_generator"),
            Some("Symfony\\Component\\Security\\Http\\Impersonate\\ImpersonateUrlGenerator"),
        )?
        .args(php_array![
            service("request_stack"),
            service("security.firewall.map"),
            service("security.token_storage")
        ])?;
    services
        .set(
            Some("security.firewall"),
            Some("Symfony\\Bundle\\SecurityBundle\\EventListener\\FirewallListener"),
        )?
        .args(php_array![
            service("security.firewall.map"),
            service("event_dispatcher"),
            service("security.logout_url_generator")
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services.alias(
        "Symfony\\Component\\Security\\Http\\Firewall",
        "security.firewall",
    )?;
    services
        .set(
            Some("security.firewall.map"),
            Some("Symfony\\Bundle\\SecurityBundle\\Security\\FirewallMap"),
        )?
        .args(php_array![
            abstract_arg("Firewall context locator"),
            abstract_arg("Request matchers")
        ])?;
    services.alias(
        "Symfony\\Component\\Security\\Http\\FirewallMapInterface",
        "security.firewall.map",
    )?;
    services
        .set(
            Some("security.firewall.context"),
            Some("Symfony\\Bundle\\SecurityBundle\\Security\\FirewallContext"),
        )?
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
            Some("Symfony\\Bundle\\SecurityBundle\\Security\\LazyFirewallContext"),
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
        .set(
            Some("security.firewall.config"),
            Some("Symfony\\Bundle\\SecurityBundle\\Security\\FirewallConfig"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("name"),
            abstract_arg("user_checker"),
            abstract_arg("request_matcher"),
            Value::Bool(false),
            Value::Bool(false),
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
            Some("Symfony\\Component\\Security\\Http\\Logout\\LogoutUrlGenerator"),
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
        .set(
            Some("security.route_loader.logout"),
            Some("Symfony\\Bundle\\SecurityBundle\\Routing\\LogoutRouteLoader"),
        )?
        .args(php_array!["%security.logout_uris%", "security.logout_uris"])?
        .tag("routing.route_loader", PhpArray::new())?;
    services
        .set(
            Some("security.user.provider.missing"),
            Some("Symfony\\Component\\Security\\Core\\User\\MissingUserProvider"),
        )?
        .r#abstract(true)?
        .args(php_array![abstract_arg("firewall")])?;
    services
        .set(
            Some("security.user.provider.in_memory"),
            Some("Symfony\\Component\\Security\\Core\\User\\InMemoryUserProvider"),
        )?
        .r#abstract(true)?;
    services
        .set(
            Some("security.user.provider.ldap"),
            Some("Symfony\\Component\\Ldap\\Security\\LdapUserProvider"),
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
            Some("Symfony\\Component\\Security\\Core\\User\\ChainUserProvider"),
        )?
        .r#abstract(true)?;
    services
        .set(
            Some("security.http_utils"),
            Some("Symfony\\Component\\Security\\Http\\HttpUtils"),
        )?
        .args(php_array![
            service("router").null_on_invalid(),
            service("router").null_on_invalid()
        ])?;
    services.alias(
        "Symfony\\Component\\Security\\Http\\HttpUtils",
        "security.http_utils",
    )?;
    services
        .set(
            Some("security.validator.user_password"),
            Some(
                "Symfony\\Component\\Security\\Core\\Validator\\Constraints\\UserPasswordValidator",
            ),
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
        .tag("cache.pool", PhpArray::new())?;
    services
        .set(
            Some("security.cache_warmer.expression"),
            Some("Symfony\\Bundle\\SecurityBundle\\CacheWarmer\\ExpressionCacheWarmer"),
        )?
        .args(php_array![
            PhpArray::new(),
            service("security.expression_language")
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?;
    services
        .set(
            Some("controller.is_granted_attribute_listener"),
            Some("Symfony\\Component\\Security\\Http\\EventListener\\IsGrantedAttributeListener"),
        )?
        .args(php_array![
            service("security.authorization_checker"),
            service("security.is_granted_attribute_expression_language").null_on_invalid()
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("security.is_granted_attribute_expression_language"),
            Some("Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage"),
        )?
        .lazy(true)?
        .args(php_array![
            service("cache.security_is_granted_attribute_expression_language").null_on_invalid()
        ])?;
    services
        .set(
            Some("cache.security_is_granted_attribute_expression_language"),
            None,
        )?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?;
    services
        .set(
            Some("security.is_csrf_token_valid_attribute_expression_language"),
            Some("Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage"),
        )?
        .lazy(true)?
        .args(php_array![
            service("cache.security_is_csrf_token_valid_attribute_expression_language")
                .null_on_invalid()
        ])?;
    services
        .set(
            Some("cache.security_is_csrf_token_valid_attribute_expression_language"),
            None,
        )?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?;

    Ok(())
}
