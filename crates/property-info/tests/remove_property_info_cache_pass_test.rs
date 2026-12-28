//! Port of RemovePropertyInfoCachePassTest.php.
//!
//! Upstream: symfony/property-info Tests/DependencyInjection/RemovePropertyInfoCachePassTest.php

use php2rs_rustfony_property_info::dependency_injection::RemovePropertyInfoCachePass;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

const SERVICES: [&str; 4] = [
    "cache.property_info",
    "property_info.cache",
    "property_info.cache.adapter",
    "property_info.cache_warmer",
];

fn create_container() -> Result<ContainerBuilder> {
    let mut container = ContainerBuilder::new();
    container.set_definition("cache.property_info", Definition::child("cache.system"))?;
    for (id, class) in [
        (
            "property_info.cache",
            "Symfony\\Component\\PropertyInfo\\PropertyInfoCacheExtractor",
        ),
        (
            "property_info.cache.adapter",
            "Symfony\\Component\\Cache\\Adapter\\PhpArrayAdapter",
        ),
        (
            "property_info.cache_warmer",
            "Symfony\\Component\\PropertyInfo\\CacheWarmer\\PropertyInfoCacheWarmer",
        ),
    ] {
        container.register(id, Some(class))?;
    }
    Ok(container)
}

#[test]
fn testTheCachingExtractorIsKeptWhenTheSystemPoolIsAvailable() -> Result<()> {
    let mut container = create_container()?;
    container.register("cache.system", None)?;

    RemovePropertyInfoCachePass::new().process(&mut container)?;

    for id in SERVICES {
        assert!(container.has_definition(id), "{id}");
    }
    Ok(())
}

#[test]
fn testTheCachingExtractorIsRemovedWhenTheSystemPoolIsMissing() -> Result<()> {
    let mut container = create_container()?;

    RemovePropertyInfoCachePass::new().process(&mut container)?;

    for id in SERVICES {
        assert!(!container.has_definition(id), "{id}");
    }
    Ok(())
}
