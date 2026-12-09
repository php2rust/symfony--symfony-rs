//! Port of Symfony\Component\AssetMapper\Factory\NonCachingSelfCheckingResourceChecker.php:
//! a self-checking resource checker that asks the resource every time
//! (Config's `SelfCheckingResourceChecker` keeps its answers).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Factory/NonCachingSelfCheckingResourceChecker.php

use symfony_config::config_cache::ResourceCheckerInterface;
use symfony_config::resource::ResourceInterface;

/// `final class NonCachingSelfCheckingResourceChecker`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NonCachingSelfCheckingResourceChecker;

impl ResourceCheckerInterface for NonCachingSelfCheckingResourceChecker {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\AssetMapper\\Factory\\NonCachingSelfCheckingResourceChecker"
    }

    fn supports(&self, metadata: &dyn ResourceInterface) -> bool {
        metadata.as_self_checking().is_some()
    }

    fn is_fresh(
        &self,
        resource: &dyn ResourceInterface,
        timestamp: i64,
    ) -> Result<bool, symfony_config::Error> {
        // supports() said it is self-checking
        resource
            .as_self_checking()
            .map_or(Ok(false), |resource| resource.is_fresh(timestamp))
    }
}
