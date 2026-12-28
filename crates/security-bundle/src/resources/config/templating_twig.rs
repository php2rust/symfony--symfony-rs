//! The service definitions of `Resources/config/templating_twig.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/templating_twig.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

const LOGOUT_URL_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension";
const SECURITY_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("twig.extension.logout_url"),
            Some(LOGOUT_URL_EXTENSION),
        )?
        .args(php_array![
            service("security.logout_url_generator"),
            php_array!["data-controller" => "csrf-protection"]
        ])?
        .tag("twig.extension", PhpArray::new())?;
    services
        .set(Some("twig.extension.security"), Some(SECURITY_EXTENSION))?
        .args(php_array![
            service("security.authorization_checker").ignore_on_invalid(),
            service("security.impersonate_url_generator").ignore_on_invalid(),
            php_array!["data-controller" => "csrf-protection"]
        ])?
        .tag("twig.extension", PhpArray::new())?;

    Ok(())
}
