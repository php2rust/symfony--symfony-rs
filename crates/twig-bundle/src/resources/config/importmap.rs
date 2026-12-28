//! The service definitions of `Resources/config/importmap.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle Resources/config/importmap.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

const IMPORT_MAP_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\ImportMapExtension";
const IMPORT_MAP_RUNTIME: &str = "Symfony\\Bridge\\Twig\\Extension\\ImportMapRuntime";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("twig.runtime.importmap"), Some(IMPORT_MAP_RUNTIME))?
        .args(php_array![service("asset_mapper.importmap.renderer")])?
        .tag("twig.runtime", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "asset_mapper"],
        )?;
    services
        .set(Some("twig.extension.importmap"), Some(IMPORT_MAP_EXTENSION))?
        .tag("twig.extension", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "asset_mapper"],
        )?;

    Ok(())
}
