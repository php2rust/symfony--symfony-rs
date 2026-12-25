//! Port of Symfony\Bundle\SecurityBundle\Resources\config\security_listeners.php: the
//! service definitions `SecurityExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/security_listeners.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, param, service,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("security.channel_listener"),
            Some("Symfony\\Component\\Security\\Http\\Firewall\\ChannelListener"),
        )?
        .share(false)?
        .args(php_array![
            service("security.access_map"),
            service("logger").null_on_invalid(),
            inline_service(Some("int"))
                .factory(php_array![service("router.request_context"), "getHttpPort"])?,
            inline_service(Some("int")).factory(php_array![
                service("router.request_context"),
                "getHttpsPort"
            ])?
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services.set(
        Some("security.access_map"),
        Some("Symfony\\Component\\Security\\Http\\AccessMap"),
    )?;
    services
        .set(
            Some("security.context_listener"),
            Some("Symfony\\Component\\Security\\Http\\Firewall\\ContextListener"),
        )?
        .args(php_array![
            service("security.untracked_token_storage"),
            PhpArray::new(),
            abstract_arg("Provider Key"),
            service("logger").null_on_invalid(),
            service("event_dispatcher").null_on_invalid(),
            service("security.authentication.trust_resolver")
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services
        .set(
            Some("security.logout_listener"),
            Some("Symfony\\Component\\Security\\Http\\Firewall\\LogoutListener"),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("security.token_storage"),
            service("security.http_utils"),
            abstract_arg("event dispatcher"),
            PhpArray::new()
        ])?;
    services
        .set(
            Some("security.logout.listener.session"),
            Some("Symfony\\Component\\Security\\Http\\EventListener\\SessionLogoutListener"),
        )?
        .r#abstract(true)?;
    services
        .set(
            Some("security.logout.listener.clear_site_data"),
            Some("Symfony\\Component\\Security\\Http\\EventListener\\ClearSiteDataLogoutListener"),
        )?
        .r#abstract(true)?;
    services
        .set(
            Some("security.logout.listener.cookie_clearing"),
            Some("Symfony\\Component\\Security\\Http\\EventListener\\CookieClearingLogoutListener"),
        )?
        .r#abstract(true)?;
    services
        .set(
            Some("security.logout.listener.default"),
            Some("Symfony\\Component\\Security\\Http\\EventListener\\DefaultLogoutListener"),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("security.http_utils"),
            abstract_arg("target url")
        ])?;
    services
        .set(Some("security.authentication.listener.abstract"), None)?
        .r#abstract(true)?
        .args(php_array![
            service("security.token_storage"),
            service("security.authentication.manager"),
            service("security.authentication.session_strategy"),
            service("security.http_utils"),
            abstract_arg("Provider-shared Key"),
            service("security.authentication.success_handler"),
            service("security.authentication.failure_handler"),
            PhpArray::new(),
            service("logger").null_on_invalid(),
            service("event_dispatcher").null_on_invalid()
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services
        .set(Some("security.authentication.custom_success_handler"), Some("Symfony\\Component\\Security\\Http\\Authentication\\CustomAuthenticationSuccessHandler"))?
        .r#abstract(true)?
        .args(php_array![abstract_arg("The custom success handler service"), PhpArray::new(), abstract_arg("Provider-shared Key")])?;
    services
        .set(Some("security.authentication.success_handler"), Some("Symfony\\Component\\Security\\Http\\Authentication\\DefaultAuthenticationSuccessHandler"))?
        .r#abstract(true)?
        .args(php_array![service("security.http_utils"), PhpArray::new(), service("logger").null_on_invalid()])?;
    services
        .set(Some("security.authentication.custom_failure_handler"), Some("Symfony\\Component\\Security\\Http\\Authentication\\CustomAuthenticationFailureHandler"))?
        .r#abstract(true)?
        .args(php_array![abstract_arg("The custom failure handler service"), PhpArray::new()])?;
    services
        .set(Some("security.authentication.failure_handler"), Some("Symfony\\Component\\Security\\Http\\Authentication\\DefaultAuthenticationFailureHandler"))?
        .r#abstract(true)?
        .args(php_array![service("http_kernel"), service("security.http_utils"), PhpArray::new(), service("logger").null_on_invalid()])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services
        .set(
            Some("security.exception_listener"),
            Some("Symfony\\Component\\Security\\Http\\Firewall\\ExceptionListener"),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("security.token_storage"),
            service("security.authentication.trust_resolver"),
            service("security.http_utils"),
            abstract_arg("Provider-shared Key"),
            service("security.authentication.entry_point").null_on_invalid(),
            param("security.access.denied_url"),
            service("security.access.denied_handler").null_on_invalid(),
            service("logger").null_on_invalid(),
            Value::Bool(false)
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services
        .set(
            Some("security.authentication.switchuser_listener"),
            Some("Symfony\\Component\\Security\\Http\\Firewall\\SwitchUserListener"),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("security.token_storage"),
            abstract_arg("User Provider"),
            abstract_arg("User Checker"),
            abstract_arg("Provider Key"),
            service("security.access.decision_manager"),
            service("logger").null_on_invalid(),
            "_switch_user",
            "ROLE_ALLOWED_TO_SWITCH",
            service("event_dispatcher").null_on_invalid(),
            Value::Bool(false),
            service("router").null_on_invalid(),
            abstract_arg("Target Route")
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services
        .set(
            Some("security.access_listener"),
            Some("Symfony\\Component\\Security\\Http\\Firewall\\AccessListener"),
        )?
        .args(php_array![
            service("security.token_storage"),
            service("security.access.decision_manager"),
            service("security.access_map")
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services
        .set(
            Some("security.firewall.event_dispatcher_locator"),
            Some("Symfony\\Component\\DependencyInjection\\ServiceLocator"),
        )?
        .args(php_array![PhpArray::new()])?;

    Ok(())
}
