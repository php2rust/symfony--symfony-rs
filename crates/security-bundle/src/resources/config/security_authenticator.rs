//! The service definitions of `Resources/config/security_authenticator.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/security_authenticator.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service,
};

const AUTHENTICATION_PROOFS_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\AuthenticationProofsListener";
const AUTHENTICATOR_MANAGER: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticatorManager";
const AUTHENTICATOR_MANAGER_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\Firewall\\AuthenticatorManagerListener";
const CHECK_CREDENTIALS_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\CheckCredentialsListener";
const CHECK_PASSPORT_EVENT: &str = "Symfony\\Component\\Security\\Http\\Event\\CheckPassportEvent";
const FORM_LOGIN_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\FormLoginAuthenticator";
const HTTP_BASIC_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\HttpBasicAuthenticator";
const JSON_LOGIN_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\JsonLoginAuthenticator";
const LOGIN_THROTTLING_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\LoginThrottlingListener";
const PASSWORD_MIGRATING_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\PasswordMigratingListener";
const REFRESHED_USER_CHECKER_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\RefreshedUserCheckerListener";
const REMOTE_USER_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\RemoteUserAuthenticator";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";
const SESSION_STRATEGY_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\SessionStrategyListener";
const USER_AUTHENTICATOR: &str = "Symfony\\Bundle\\SecurityBundle\\Security\\UserAuthenticator";
const USER_AUTHENTICATOR_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\UserAuthenticatorInterface";
const USER_CHECKER_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\UserCheckerListener";
const USER_NOT_FOUND_PASSWORD_CHECK_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\UserNotFoundPasswordCheckListener";
const USER_PROVIDER_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\UserProviderListener";
const X509_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\X509Authenticator";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("security.authenticator.manager"),
            Some(AUTHENTICATOR_MANAGER),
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
            Some(SERVICE_LOCATOR),
        )?
        .args(php_array![PhpArray::new()])?;
    services
        .set(
            Some("security.user_authenticator"),
            Some(USER_AUTHENTICATOR),
        )?
        .args(php_array![
            service("security.firewall.map"),
            service("security.authenticator.managers_locator"),
            service("request_stack")
        ])?;
    services.alias(USER_AUTHENTICATOR_INTERFACE, "security.user_authenticator")?;
    services
        .set(
            Some("security.firewall.authenticator"),
            Some(AUTHENTICATOR_MANAGER_LISTENER),
        )?
        .r#abstract(true)?
        .args(php_array![abstract_arg("authenticator manager")])?;
    services
        .set(
            Some("security.listener.check_authenticator_credentials"),
            Some(CHECK_CREDENTIALS_LISTENER),
        )?
        .args(php_array![service("security.password_hasher_factory")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services.set(Some("security.listener.user_provider"), Some(USER_PROVIDER_LISTENER))?.args(php_array![service("security.user_providers")])?.tag("kernel.event_listener", php_array!["event" => CHECK_PASSPORT_EVENT, "priority" => 1024, "method" => "checkPassport"])?;
    services
        .set(
            Some("security.listener.user_provider.abstract"),
            Some(USER_PROVIDER_LISTENER),
        )?
        .r#abstract(true)?
        .args(php_array![abstract_arg("user provider")])?;
    services
        .set(
            Some("security.listener.password_migrating"),
            Some(PASSWORD_MIGRATING_LISTENER),
        )?
        .args(php_array![service("security.password_hasher_factory")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("security.listener.user_checker"),
            Some(USER_CHECKER_LISTENER),
        )?
        .r#abstract(true)?
        .args(php_array![abstract_arg("user checker"), Value::Null, false])?;
    services
        .set(
            Some("security.listener.user_not_found_password_check"),
            Some(USER_NOT_FOUND_PASSWORD_CHECK_LISTENER),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("security.password_hasher_factory"),
            abstract_arg("user class"),
            false
        ])?;
    services
        .set(
            Some("security.listener.user_checker_on_refresh"),
            Some(REFRESHED_USER_CHECKER_LISTENER),
        )?
        .r#abstract(true)?
        .args(php_array![abstract_arg("user checker")])?;
    services
        .set(
            Some("security.listener.authentication_proofs"),
            Some(AUTHENTICATION_PROOFS_LISTENER),
        )?
        .r#abstract(true)?
        .args(php_array![service("clock").null_on_invalid()])?;
    services
        .set(
            Some("security.listener.session"),
            Some(SESSION_STRATEGY_LISTENER),
        )?
        .r#abstract(true)?
        .args(php_array![service(
            "security.authentication.session_strategy"
        )])?;
    services
        .set(
            Some("security.listener.login_throttling"),
            Some(LOGIN_THROTTLING_LISTENER),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("request_stack"),
            abstract_arg("request rate limiter"),
            Value::Null,
            true
        ])?;
    services
        .set(
            Some("security.authenticator.http_basic"),
            Some(HTTP_BASIC_AUTHENTICATOR),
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
            Some(FORM_LOGIN_AUTHENTICATOR),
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
            Some(JSON_LOGIN_AUTHENTICATOR),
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
            Some(X509_AUTHENTICATOR),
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
            Some(REMOTE_USER_AUTHENTICATOR),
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
