//! Port of Symfony\Component\DependencyInjection\Config\ContainerParametersResourceChecker.php:
//! a `ContainerParametersResource` is fresh while the container has each
//! of its parameters with an identical value.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Config/ContainerParametersResourceChecker.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Key;
use symfony_config::config_cache::ResourceCheckerInterface;
use symfony_config::resource::ResourceInterface;

use super::ContainerParametersResource;
use crate::container_interface::ContainerInterface;

/// `Symfony\Component\DependencyInjection\Config\ContainerParametersResourceChecker`.
pub const CLASS: &str =
    "Symfony\\Component\\DependencyInjection\\Config\\ContainerParametersResourceChecker";

/// `ContainerParametersResourceChecker`.
pub struct ContainerParametersResourceChecker {
    container: Arc<dyn ContainerInterface>,
}

impl std::fmt::Debug for ContainerParametersResourceChecker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContainerParametersResourceChecker")
            .finish_non_exhaustive()
    }
}

impl ContainerParametersResourceChecker {
    /// `new ContainerParametersResourceChecker($container)`.
    pub fn new(container: Arc<dyn ContainerInterface>) -> Self {
        Self { container }
    }
}

impl ResourceCheckerInterface for ContainerParametersResourceChecker {
    fn class(&self) -> &str {
        CLASS
    }

    fn supports(&self, metadata: &dyn ResourceInterface) -> bool {
        metadata
            .as_any()
            .is_some_and(<dyn std::any::Any>::is::<ContainerParametersResource>)
    }

    fn is_fresh(
        &self,
        resource: &dyn ResourceInterface,
        _timestamp: i64,
    ) -> Result<bool, symfony_config::Error> {
        let Some(resource) = resource
            .as_any()
            .and_then(|any| any.downcast_ref::<ContainerParametersResource>())
        else {
            return Ok(true);
        };
        for (key, value) in resource.get_parameters().iter() {
            let key = match key {
                Key::Int(i) => i.to_string(),
                Key::Str(s) => s.to_string_lossy().into_owned(),
            };
            if !self.container.has_parameter(&key) {
                return Ok(false);
            }
            match self.container.get_parameter(&key) {
                Ok(parameter) if parameter.identical(value) => {}
                _ => return Ok(false),
            }
        }
        Ok(true)
    }
}
