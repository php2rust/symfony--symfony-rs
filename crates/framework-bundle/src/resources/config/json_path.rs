//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\json_path.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/json_path.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, tagged_locator};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("json_path.crawler"),
            Some("Symfony\\Component\\JsonPath\\JsonPathCrawler"),
        )?
        .args(php_array![tagged_locator(
            "json_path.function",
            Some("name"),
            PhpArray::new(),
            true
        ),])?;
    services.alias(
        "Symfony\\Component\\JsonPath\\JsonPathCrawlerInterface",
        "json_path.crawler",
    )?;

    Ok(())
}
