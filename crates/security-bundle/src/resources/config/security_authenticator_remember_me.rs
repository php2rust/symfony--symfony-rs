//! The service definitions of `Resources/config/security_authenticator_remember_me.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/security_authenticator_remember_me.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service, tagged_locator,
};
use symfony_dependency_injection::{Parameter, Result};

const CHECK_REMEMBER_ME_CONDITIONS_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\CheckRememberMeConditionsListener";
const FIREWALL_AWARE_REMEMBER_ME_HANDLER: &str =
    "Symfony\\Bundle\\SecurityBundle\\RememberMe\\FirewallAwareRememberMeHandler";
const PERSISTENT_REMEMBER_ME_HANDLER: &str =
    "Symfony\\Component\\Security\\Http\\RememberMe\\PersistentRememberMeHandler";
const REMEMBER_ME_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\RememberMeAuthenticator";
const REMEMBER_ME_HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\RememberMe\\RememberMeHandlerInterface";
const REMEMBER_ME_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\RememberMeListener";
const RESPONSE_LISTENER: &str = "Symfony\\Component\\Security\\Http\\RememberMe\\ResponseListener";
const SIGNATURE_HASHER: &str = "Symfony\\Component\\Security\\Core\\Signature\\SignatureHasher";
const SIGNATURE_REMEMBER_ME_HANDLER: &str =
    "Symfony\\Component\\Security\\Http\\RememberMe\\SignatureRememberMeHandler";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("security.rememberme.response_listener"),
            Some(RESPONSE_LISTENER),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("security.authenticator.remember_me_signature_hasher"),
            Some(SIGNATURE_HASHER),
        )?
        .args(php_array![
            service("property_accessor"),
            abstract_arg("signature properties"),
            Value::from(Parameter::new("kernel.secret")),
            Value::Null,
            Value::Null,
            service("clock").null_on_invalid()
        ])?;
    services
        .set(
            Some("security.authenticator.signature_remember_me_handler"),
            Some(SIGNATURE_REMEMBER_ME_HANDLER),
        )?
        .r#abstract(true)?
        .lazy(true)?
        .args(php_array![
            abstract_arg("signature hasher"),
            abstract_arg("user provider"),
            service("request_stack"),
            abstract_arg("options"),
            service("logger").null_on_invalid(),
            service("clock").null_on_invalid()
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services
        .set(
            Some("security.authenticator.persistent_remember_me_handler"),
            Some(PERSISTENT_REMEMBER_ME_HANDLER),
        )?
        .r#abstract(true)?
        .lazy(true)?
        .args(php_array![
            abstract_arg("token provider"),
            abstract_arg("user provider"),
            service("request_stack"),
            abstract_arg("options"),
            service("logger").null_on_invalid(),
            abstract_arg("token verifier"),
            abstract_arg("signature properties"),
            service("property_accessor").null_on_invalid(),
            abstract_arg("realm")
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services
        .set(
            Some("security.authenticator.firewall_aware_remember_me_handler"),
            Some(FIREWALL_AWARE_REMEMBER_ME_HANDLER),
        )?
        .args(php_array![
            service("security.firewall.map"),
            tagged_locator(
                "security.remember_me_handler",
                Some("firewall"),
                PhpArray::new(),
                true
            ),
            service("request_stack")
        ])?;
    services.alias(
        REMEMBER_ME_HANDLER_INTERFACE,
        "security.authenticator.firewall_aware_remember_me_handler",
    )?;
    services
        .set(
            Some("security.listener.check_remember_me_conditions"),
            Some(CHECK_REMEMBER_ME_CONDITIONS_LISTENER),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("options"),
            service("logger").null_on_invalid()
        ])?;
    services
        .set(
            Some("security.listener.remember_me"),
            Some(REMEMBER_ME_LISTENER),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("remember me handler"),
            service("logger").null_on_invalid()
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services
        .set(
            Some("security.authenticator.remember_me"),
            Some(REMEMBER_ME_AUTHENTICATOR),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("remember me handler"),
            service("security.untracked_token_storage"),
            abstract_arg("options"),
            service("logger").null_on_invalid()
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services
        .set(Some("cache.security_token_verifier"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?;

    Ok(())
}
