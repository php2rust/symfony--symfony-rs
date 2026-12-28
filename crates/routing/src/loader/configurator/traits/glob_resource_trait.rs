//! Port of Symfony\Component\Routing\Loader\Configurator\Traits\GlobResourceTrait.php:
//! the resource of an import's glob, so that a new file that matches it
//! is found.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/Configurator/Traits/GlobResourceTrait.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::Error;
use symfony_config::loader::FileLoader;
use symfony_config::loader::file_loader::GlobResult;

use crate::route_collection::RouteCollection;

/// `trackGlobResource($resource, $collection)`.
///
/// # Errors
///
/// The directory of the glob cannot be read.
pub fn track_glob_resource(
    loader: &FileLoader,
    resource: &Value,
    collection: &mut RouteCollection,
) -> Result<(), Error> {
    let Value::String(resource) = resource else {
        return Ok(());
    };
    let resource = resource.as_bytes();
    if !resource.iter().any(|b| b"*?{[".contains(b)) || resource.contains(&b'\n') {
        return Ok(());
    }

    let (_, tracked) = loader.glob(resource, false, true, false, PhpArray::new())?;
    match tracked {
        GlobResult::Glob(resource) => collection.add_resource(Arc::new(resource)),
        GlobResult::Existence(resources) => {
            for resource in resources {
                collection.add_resource(Arc::new(resource));
            }
        }
    }
    Ok(())
}
