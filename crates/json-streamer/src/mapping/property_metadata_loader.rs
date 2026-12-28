//! Port of symfony/json-streamer Mapping/PropertyMetadataLoader.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Mapping/PropertyMetadataLoader.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_compatibility_tools::value::reflection::Visibility;
use symfony_type_info::class_table;
use symfony_type_info::reflection::Subject;
use symfony_type_info::type_resolver::TypeResolverInterface;

use crate::mapping::property_metadata_loader_interface::Metadata;
use crate::mapping::{
    Context, PropertyMetadata, PropertyMetadataLoaderInterface, reflection_error,
};
use crate::{Error, Result};

/// The metadata of a class's public non-static properties, their names
/// and types.
pub struct PropertyMetadataLoader {
    type_resolver: Arc<dyn TypeResolverInterface>,
}

impl PropertyMetadataLoader {
    /// `new PropertyMetadataLoader($typeResolver)`.
    pub fn new(type_resolver: Arc<dyn TypeResolverInterface>) -> Self {
        Self { type_resolver }
    }
}

impl PropertyMetadataLoaderInterface for PropertyMetadataLoader {
    fn load(&self, class_name: &str, _options: &PhpArray, _context: &Context) -> Result<Metadata> {
        let Some(entry) = class_table::get(class_name) else {
            return Err(reflection_error(format!(
                "Class \"{class_name}\" does not exist"
            )));
        };
        let mut result = Metadata::default();
        for property in &entry.info.properties {
            if property.visibility != Visibility::Public || property.is_static() {
                continue;
            }
            let ty = self
                .type_resolver
                .resolve(&Subject::Property(property), None)
                .map_err(|e| {
                    Error::from(e).cannot_resolve(&format!(
                        "the type of \"{class_name}::${}\"",
                        property.name
                    ))
                })?;
            result.set(
                property.name.as_str(),
                PropertyMetadata::new(Some(property.name.clone()), ty, Vec::new()),
            );
        }
        Ok(result)
    }
}
