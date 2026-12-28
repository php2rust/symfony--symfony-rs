//! Port of Symfony\Bundle\TwigBundle\Resources\config\form.php: the service
//! definitions `TwigExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle Resources/config/form.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, param, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("twig.extension.form"),
            Some("Symfony\\Bridge\\Twig\\Extension\\FormExtension"),
        )?
        .args(php_array![service("translator").null_on_invalid()])?;
    services
        .set(
            Some("twig.form.engine"),
            Some("Symfony\\Bridge\\Twig\\Form\\TwigRendererEngine"),
        )?
        .args(php_array![param("twig.form.resources"), service("twig")])?
        .tag("kernel.reset", php_array!["method" => "?reset"])?;
    services
        .set(
            Some("twig.form.renderer"),
            Some("Symfony\\Component\\Form\\FormRenderer"),
        )?
        .args(php_array![
            service("twig.form.engine"),
            service("security.csrf.token_manager").null_on_invalid(),
        ])?
        .tag("twig.runtime", PhpArray::new())?;

    Ok(())
}
