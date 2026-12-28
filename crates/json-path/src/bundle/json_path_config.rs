//! The service definitions of `Resources/config/json_path.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-path Resources/config/json_path.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, tagged_locator};

const JSON_PATH_CRAWLER: &str = "Symfony\\Component\\JsonPath\\JsonPathCrawler";
const JSON_PATH_CRAWLER_INTERFACE: &str = "Symfony\\Component\\JsonPath\\JsonPathCrawlerInterface";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("json_path.crawler"), Some(JSON_PATH_CRAWLER))?
        .args(php_array![tagged_locator(
            "json_path.function",
            Some("name"),
            PhpArray::new(),
            true
        )])?;
    services.alias(JSON_PATH_CRAWLER_INTERFACE, "json_path.crawler")?;

    Ok(())
}
