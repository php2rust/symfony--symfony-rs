//! Port of Symfony\Bundle\SecurityBundle\Resources\config\security_authenticator_remember_me.php: the
//! service definitions `RememberMeFactory` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/security_authenticator_remember_me.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service, tagged_locator,
};
use symfony_dependency_injection::reference::Parameter;

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("security.rememberme.response_listener"),
            Some("Symfony\\Component\\Security\\Http\\RememberMe\\ResponseListener"),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("security.authenticator.remember_me_signature_hasher"),
            Some("Symfony\\Component\\Security\\Core\\Signature\\SignatureHasher"),
        )?
        .args(php_array![
            service("property_accessor"),
            abstract_arg("signature properties"),
            Value::from(Parameter::new("kernel.secret")),
            Value::Null,
            Value::Null
        ])?;
    services
        .set(
            Some("security.authenticator.signature_remember_me_handler"),
            Some("Symfony\\Component\\Security\\Http\\RememberMe\\SignatureRememberMeHandler"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("signature hasher"),
            abstract_arg("user provider"),
            service("request_stack"),
            abstract_arg("options"),
            service("logger").null_on_invalid()
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    services
        .set(
            Some("security.authenticator.persistent_remember_me_handler"),
            Some("Symfony\\Component\\Security\\Http\\RememberMe\\PersistentRememberMeHandler"),
        )?
        .r#abstract(true)?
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
            Some("Symfony\\Bundle\\SecurityBundle\\RememberMe\\FirewallAwareRememberMeHandler"),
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
        "Symfony\\Component\\Security\\Http\\RememberMe\\RememberMeHandlerInterface",
        "security.authenticator.firewall_aware_remember_me_handler",
    )?;
    services
        .set(
            Some("security.listener.check_remember_me_conditions"),
            Some("Symfony\\Component\\Security\\Http\\EventListener\\CheckRememberMeConditionsListener"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("options"),
            service("logger").null_on_invalid()
        ])?;
    services
        .set(
            Some("security.listener.remember_me"),
            Some("Symfony\\Component\\Security\\Http\\EventListener\\RememberMeListener"),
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
            Some("Symfony\\Component\\Security\\Http\\Authenticator\\RememberMeAuthenticator"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("remember me handler"),
            service("security.untracked_token_storage"),
            abstract_arg("options"),
            service("logger").null_on_invalid()
        ])?
        .tag("monolog.logger", php_array!["channel" => "security"])?;
    // Cache
    services
        .set(Some("cache.security_token_verifier"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?;

    Ok(())
}
