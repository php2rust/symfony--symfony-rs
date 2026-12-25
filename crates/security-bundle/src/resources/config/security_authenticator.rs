//! Port of Symfony\Bundle\SecurityBundle\Resources\config\security_authenticator.php: the
//! service definitions `SecurityExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/security_authenticator.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("security.authenticator.manager"),
            Some("Symfony\\Component\\Security\\Http\\Authentication\\AuthenticatorManager"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("authenticators"),
            service("security.token_storage"),
            service("event_dispatcher"),
            abstract_arg("provider key"),
            service("logger").null_on_invalid(),
            param(".security.authentication.expose_security_errors"),
            abstract_arg("required badges")
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services
        .set(
            Some("security.authenticator.managers_locator"),
            Some("Symfony\\Component\\DependencyInjection\\ServiceLocator"),
        )?
        .args(php_array![PhpArray::new()])?;
    services
        .set(
            Some("security.user_authenticator"),
            Some("Symfony\\Bundle\\SecurityBundle\\Security\\UserAuthenticator"),
        )?
        .args(php_array![
            service("security.firewall.map"),
            service("security.authenticator.managers_locator"),
            service("request_stack")
        ])?;
    services.alias(
        "Symfony\\Component\\Security\\Http\\Authentication\\UserAuthenticatorInterface",
        "security.user_authenticator",
    )?;
    services
        .set(
            Some("security.firewall.authenticator"),
            Some("Symfony\\Component\\Security\\Http\\Firewall\\AuthenticatorManagerListener"),
        )?
        .r#abstract(true)?
        .args(php_array![abstract_arg("authenticator manager")])?;
    services
        .set(
            Some("security.listener.check_authenticator_credentials"),
            Some("Symfony\\Component\\Security\\Http\\EventListener\\CheckCredentialsListener"),
        )?
        .args(php_array![service("security.password_hasher_factory")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(Some("security.listener.user_provider"), Some("Symfony\\Component\\Security\\Http\\EventListener\\UserProviderListener"))?
        .args(php_array![service("security.user_providers")])?
        .tag("kernel.event_listener", php_array!["event" => "Symfony\\Component\\Security\\Http\\Event\\CheckPassportEvent", "priority" => Value::Int(1024), "method" => "checkPassport"])?;
    services
        .set(
            Some("security.listener.user_provider.abstract"),
            Some("Symfony\\Component\\Security\\Http\\EventListener\\UserProviderListener"),
        )?
        .r#abstract(true)?
        .args(php_array![abstract_arg("user provider")])?;
    services
        .set(
            Some("security.listener.password_migrating"),
            Some("Symfony\\Component\\Security\\Http\\EventListener\\PasswordMigratingListener"),
        )?
        .args(php_array![service("security.password_hasher_factory")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("security.listener.user_checker"),
            Some("Symfony\\Component\\Security\\Http\\EventListener\\UserCheckerListener"),
        )?
        .r#abstract(true)?
        .args(php_array![abstract_arg("user checker")])?;
    services
        .set(
            Some("security.listener.session"),
            Some("Symfony\\Component\\Security\\Http\\EventListener\\SessionStrategyListener"),
        )?
        .r#abstract(true)?
        .args(php_array![service(
            "security.authentication.session_strategy"
        )])?;
    services
        .set(
            Some("security.listener.login_throttling"),
            Some("Symfony\\Component\\Security\\Http\\EventListener\\LoginThrottlingListener"),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("request_stack"),
            abstract_arg("request rate limiter"),
            true
        ])?;
    services
        .set(
            Some("security.authenticator.http_basic"),
            Some("Symfony\\Component\\Security\\Http\\Authenticator\\HttpBasicAuthenticator"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("realm name"),
            abstract_arg("user provider"),
            service("logger").null_on_invalid()
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services
        .set(
            Some("security.authenticator.form_login"),
            Some("Symfony\\Component\\Security\\Http\\Authenticator\\FormLoginAuthenticator"),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("security.http_utils"),
            abstract_arg("user provider"),
            abstract_arg("authentication success handler"),
            abstract_arg("authentication failure handler"),
            abstract_arg("options")
        ])?;
    services
        .set(
            Some("security.authenticator.json_login"),
            Some("Symfony\\Component\\Security\\Http\\Authenticator\\JsonLoginAuthenticator"),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("security.http_utils"),
            abstract_arg("user provider"),
            abstract_arg("authentication success handler"),
            abstract_arg("authentication failure handler"),
            abstract_arg("options"),
            service("property_accessor").null_on_invalid()
        ])?
        .call(
            "setTranslator",
            php_array![service("translator").ignore_on_invalid()],
            false,
        )?;
    services
        .set(
            Some("security.authenticator.x509"),
            Some("Symfony\\Component\\Security\\Http\\Authenticator\\X509Authenticator"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("user provider"),
            service("security.token_storage"),
            abstract_arg("firewall name"),
            abstract_arg("user key"),
            abstract_arg("credentials key"),
            service("logger").null_on_invalid(),
            abstract_arg("credentials user identifier")
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services
        .set(
            Some("security.authenticator.remote_user"),
            Some("Symfony\\Component\\Security\\Http\\Authenticator\\RemoteUserAuthenticator"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("user provider"),
            service("security.token_storage"),
            abstract_arg("firewall name"),
            abstract_arg("user key"),
            service("logger").null_on_invalid()
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;

    Ok(())
}
