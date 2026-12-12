//! Port of Symfony\Bundle\SecurityBundle\Resources\config\templating_twig.php: the
//! service definitions `SecurityExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/templating_twig.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("twig.extension.logout_url"),
            Some("Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension"),
        )?
        .args(php_array![service("security.logout_url_generator")])?
        .tag("twig.extension", PhpArray::new())?;
    services
        .set(
            Some("twig.extension.security"),
            Some("Symfony\\Bridge\\Twig\\Extension\\SecurityExtension"),
        )?
        .args(php_array![
            service("security.authorization_checker").ignore_on_invalid(),
            service("security.impersonate_url_generator").ignore_on_invalid()
        ])?
        .tag("twig.extension", PhpArray::new())?;

    Ok(())
}
