//! The service definitions of `Resources/config/security_authenticator_login_link.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/security_authenticator_login_link.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service, tagged_locator,
};
use symfony_dependency_injection::{Parameter, Result};

const EXPIRED_SIGNATURE_STORAGE: &str =
    "Symfony\\Component\\Security\\Core\\Signature\\ExpiredSignatureStorage";
const FIREWALL_AWARE_LOGIN_LINK_HANDLER: &str =
    "Symfony\\Bundle\\SecurityBundle\\LoginLink\\FirewallAwareLoginLinkHandler";
const LOGIN_LINK_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\LoginLinkAuthenticator";
const LOGIN_LINK_HANDLER: &str = "Symfony\\Component\\Security\\Http\\LoginLink\\LoginLinkHandler";
const LOGIN_LINK_HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\LoginLink\\LoginLinkHandlerInterface";
const SIGNATURE_HASHER: &str = "Symfony\\Component\\Security\\Core\\Signature\\SignatureHasher";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("security.authenticator.login_link"),
            Some(LOGIN_LINK_AUTHENTICATOR),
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
            Some(LOGIN_LINK_HANDLER),
        )?
        .r#abstract(true)?
        .lazy(true)?
        .args(php_array![
            service("router"),
            abstract_arg("user provider"),
            abstract_arg("signature hasher"),
            abstract_arg("options"),
            service("clock").null_on_invalid()
        ])?;
    services
        .set(
            Some("security.authenticator.abstract_login_link_signature_hasher"),
            Some(SIGNATURE_HASHER),
        )?
        .args(php_array![
            service("property_accessor"),
            abstract_arg("signature properties"),
            Value::from(Parameter::new("kernel.secret")),
            abstract_arg("expired signature storage"),
            abstract_arg("max signature uses"),
            service("clock").null_on_invalid()
        ])?
        .arg("$purpose", "login_link")?;
    services
        .set(
            Some("security.authenticator.expired_login_link_storage"),
            Some(EXPIRED_SIGNATURE_STORAGE),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("cache pool service"),
            abstract_arg("expired login link storage")
        ])?;
    services
        .set(Some("security.authenticator.cache.expired_links"), None)?
        .parent("cache.app")?
        .private()?
        .tag("kernel.test_state", php_array!["method" => "clear"])?;
    services
        .set(
            Some("security.authenticator.firewall_aware_login_link_handler"),
            Some(FIREWALL_AWARE_LOGIN_LINK_HANDLER),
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
        LOGIN_LINK_HANDLER_INTERFACE,
        "security.authenticator.firewall_aware_login_link_handler",
    )?;

    Ok(())
}
