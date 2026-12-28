//! Port of Symfony\Bundle\TwigBundle\Resources\config\console.php: the service
//! definitions `TwigExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle Resources/config/console.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, tagged_iterator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("twig.command.debug"),
            Some("Symfony\\Bridge\\Twig\\Command\\DebugCommand"),
        )?
        .args(php_array![
            service("twig"),
            param("kernel.project_dir"),
            param("kernel.bundles_metadata"),
            param("twig.default_path"),
            service("debug.file_link_formatter").null_on_invalid(),
            tagged_iterator("twig.loader", None, PhpArray::new(), true),
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("twig.command.lint"),
            Some("Symfony\\Bundle\\TwigBundle\\Command\\LintCommand"),
        )?
        .args(php_array![
            service("twig"),
            abstract_arg("File name pattern")
        ])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}
