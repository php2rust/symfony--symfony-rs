//! Port of Symfony\Bundle\SecurityBundle\Resources\config\security_authenticator_login_link.php: the
//! service definitions `LoginLinkFactory` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/security_authenticator_login_link.php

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
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("security.authenticator.login_link"),
            Some("Symfony\\Component\\Security\\Http\\Authenticator\\LoginLinkAuthenticator"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("the login link handler instance"),
            service("security.http_utils"),
            abstract_arg("authentication success handler"),
            abstract_arg("authentication failure handler"),
            abstract_arg("options")
        ])?;
    services
        .set(
            Some("security.authenticator.abstract_login_link_handler"),
            Some("Symfony\\Component\\Security\\Http\\LoginLink\\LoginLinkHandler"),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("router"),
            abstract_arg("user provider"),
            abstract_arg("signature hasher"),
            abstract_arg("options")
        ])?;
    services
        .set(
            Some("security.authenticator.abstract_login_link_signature_hasher"),
            Some("Symfony\\Component\\Security\\Core\\Signature\\SignatureHasher"),
        )?
        .args(php_array![
            service("property_accessor"),
            abstract_arg("signature properties"),
            Value::from(Parameter::new("kernel.secret")),
            abstract_arg("expired signature storage"),
            abstract_arg("max signature uses")
        ])?
        .arg("$purpose", "login_link")?;
    services
        .set(
            Some("security.authenticator.expired_login_link_storage"),
            Some("Symfony\\Component\\Security\\Core\\Signature\\ExpiredSignatureStorage"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("cache pool service"),
            abstract_arg("expired login link storage")
        ])?;
    services
        .set(Some("security.authenticator.cache.expired_links"), None)?
        .parent("cache.app")?
        .private()?;
    services
        .set(
            Some("security.authenticator.firewall_aware_login_link_handler"),
            Some("Symfony\\Bundle\\SecurityBundle\\LoginLink\\FirewallAwareLoginLinkHandler"),
        )?
        .args(php_array![
            service("security.firewall.map"),
            tagged_locator(
                "security.authenticator.login_linker",
                Some("firewall"),
                PhpArray::new(),
                true
            ),
            service("request_stack")
        ])?;
    services.alias(
        "Symfony\\Component\\Security\\Http\\LoginLink\\LoginLinkHandlerInterface",
        "security.authenticator.firewall_aware_login_link_handler",
    )?;

    Ok(())
}
