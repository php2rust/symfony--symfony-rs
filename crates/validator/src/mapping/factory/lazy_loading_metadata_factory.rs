//! Port of Symfony\Component\Validator\Mapping\Factory\LazyLoadingMetadataFactory.php:
//! builds the metadata of a class on first use, with a loader, and adds
//! the constraints of its parent class and interfaces.
//!
//! The metadata is kept in a PSR-6 pool when one is given
//! ([`MetadataCache`]): stored before the constraints of the parents are
//! merged in, merged again when it is read back.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Factory/LazyLoadingMetadataFactory.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Value;
use symfony_type_info::class_table::{self, ClassKind};

use crate::constraint::ConstraintRef;
use crate::constraints::auto_mapping::{DisableAutoMapping, EnableAutoMapping};
use crate::exception::{Class, Error};
use crate::mapping::MetadataRef;
use crate::mapping::class_metadata::{
    ClassMetadata, GROUP_SEQUENCE_PROVIDER_INTERFACE, MemberId, SharedClassMetadata,
};
use crate::mapping::factory::MetadataFactoryInterface;
use crate::mapping::factory::metadata_cache::{
    ClassMetadataObject, MetadataCache, escape_class_name,
};
use crate::mapping::generic_metadata::AutoMappingStrategy;
use crate::mapping::loader::LoaderInterface;
use crate::mapping::member_metadata::MemberKind;
use crate::php::attribute;

/// `LazyLoadingMetadataFactory`.
#[derive(Default)]
pub struct LazyLoadingMetadataFactory {
    loader: Option<Arc<dyn LoaderInterface>>,
    cache: Option<Arc<dyn MetadataCache>>,
    loaded_classes: Mutex<HashMap<String, Arc<SharedClassMetadata>>>,
}

impl std::fmt::Debug for LazyLoadingMetadataFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LazyLoadingMetadataFactory")
            .field("loader", &self.loader.is_some())
            .field("cache", &self.cache.is_some())
            .finish_non_exhaustive()
    }
}

/// The class a value names: `$value::class`, or the string without a
/// leading `\`.
fn class_of(value: &Value) -> Result<String, Error> {
    match value {
        Value::Object(object) => Ok(object.class().to_owned()),
        Value::String(name) => Ok(name.to_string_lossy().trim_start_matches('\\').to_owned()),
        other => Err(Error::new(
            Class::NoSuchMetadata,
            format!(
                "Cannot create metadata for non-objects. Got: \"{}\".",
                other.debug_type()
            ),
        )),
    }
}

impl LazyLoadingMetadataFactory {
    /// `new LazyLoadingMetadataFactory($loader)`.
    pub fn new(loader: Option<Arc<dyn LoaderInterface>>) -> Self {
        Self::with_cache(loader, None)
    }

    /// `new LazyLoadingMetadataFactory($loader, $cache)`.
    pub fn with_cache(
        loader: Option<Arc<dyn LoaderInterface>>,
        cache: Option<Arc<dyn MetadataCache>>,
    ) -> Self {
        Self {
            loader,
            cache,
            loaded_classes: Mutex::new(HashMap::new()),
        }
    }

    /// `getMetadataFor($value)` as the class metadata it is.
    pub fn get_class_metadata_for(&self, value: &Value) -> Result<Arc<SharedClassMetadata>, Error> {
        let class = class_of(value)?;
        // The class of an object exists, declared in the class table or not.
        let exists = matches!(value, Value::Object(_));
        if exists && class_table::get(&class).is_none() {
            attribute::declare_class_of_object(&class);
        }
        self.load(&class, exists)
    }

    /// `getMetadataFor($class)` for a class name.
    pub fn class_metadata(&self, class: &str) -> Result<Arc<SharedClassMetadata>, Error> {
        self.load(class, false)
    }

    /// `getMetadataFor()` for the class `class`; `exists` when the class is
    /// known to exist.
    fn load(&self, class: &str, exists: bool) -> Result<Arc<SharedClassMetadata>, Error> {
        let class = class.trim_start_matches('\\');
        if let Some(loaded) = self.loaded(class) {
            return Ok(loaded);
        }

        if !exists && !class_table::class_exists(class) && !class_table::interface_exists(class) {
            return Err(Error::new(
                Class::NoSuchMetadata,
                format!("The class or interface \"{class}\" does not exist."),
            ));
        }

        let key = escape_class_name(class);
        if let Some(cache) = &self.cache
            && let Some(cached) = cache.fetch(key.as_bytes())?
        {
            let mut metadata = ClassMetadataObject::metadata_of(&cached)?;

            // Include constraints from the parent class
            self.merge_constraints(&mut metadata)?;

            return Ok(self.keep(class, metadata));
        }

        let mut metadata = ClassMetadata::new(class);

        if let Some(loader) = &self.loader {
            // Loaders that map constraints automatically need to know about
            // the strategies declared in parent classes
            let placeholders = self.inherit_auto_mapping_strategies(&mut metadata)?;

            loader.load_class_metadata(&mut metadata)?;

            metadata.remove_unused_auto_mapping_placeholders(&placeholders);
        }

        if let Some(cache) = &self.cache {
            cache.store(key.as_bytes(), ClassMetadataObject::value(metadata.clone()))?;
        }

        // Include constraints from the parent class
        self.merge_constraints(&mut metadata)?;

        Ok(self.keep(class, metadata))
    }

    /// `$this->loadedClasses[$class] = $metadata`.
    fn keep(&self, class: &str, metadata: ClassMetadata) -> Arc<SharedClassMetadata> {
        let shared = SharedClassMetadata::new(metadata);
        self.loaded_classes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(class.to_ascii_lowercase(), shared.clone());
        shared
    }

    fn loaded(&self, class: &str) -> Option<Arc<SharedClassMetadata>> {
        self.loaded_classes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&class.to_ascii_lowercase())
            .cloned()
    }

    fn merge_constraints(&self, metadata: &mut ClassMetadata) -> Result<(), Error> {
        let Some(entry) = class_table::get(metadata.get_class_name()) else {
            return Ok(());
        };
        if entry.kind == ClassKind::Interface {
            return Ok(());
        }

        // Include constraints from the parent class
        let parent = entry.info.parent().map(str::to_owned);
        if let Some(parent) = &parent {
            let source = self.class_metadata(parent)?;
            metadata.merge_constraints(&source.read())?;
        }

        // Include constraints from all directly implemented interfaces
        let parent_interfaces = parent
            .as_deref()
            .and_then(class_table::get)
            .map_or_else(Vec::new, |p| p.info.interfaces.clone());
        for interface in &entry.info.interfaces {
            if interface == GROUP_SEQUENCE_PROVIDER_INTERFACE {
                continue;
            }
            if parent.is_some() && parent_interfaces.contains(interface) {
                continue;
            }
            let source = self.class_metadata(interface)?;
            metadata.merge_constraints(&source.read())?;
        }
        Ok(())
    }

    fn inherit_auto_mapping_strategies(
        &self,
        metadata: &mut ClassMetadata,
    ) -> Result<Vec<(String, MemberId, AutoMappingStrategy)>, Error> {
        let Some(parent) = class_table::get_parent_class(metadata.get_class_name()) else {
            return Ok(Vec::new());
        };
        let parent_metadata = self.class_metadata(&parent)?;
        let parent_metadata = parent_metadata.read();

        let class = metadata.get_class_name().to_owned();
        let mut placeholders = Vec::new();

        for property in parent_metadata.get_constrained_properties() {
            let mut found = None;
            for member in parent_metadata.get_property_metadata(&property) {
                if *member.kind() != MemberKind::Property || member.is_private(&class)? {
                    continue;
                }
                // The first property metadata is the one declared closest
                // to the class, so it wins
                found = Some(member);
                break;
            }
            let Some(member) = found else {
                continue;
            };
            let strategy = member.get_auto_mapping_strategy();
            if strategy != AutoMappingStrategy::None {
                let marker: ConstraintRef = if strategy == AutoMappingStrategy::Disabled {
                    Arc::new(DisableAutoMapping::default())
                } else {
                    Arc::new(EnableAutoMapping::default())
                };
                metadata.add_property_constraint(&property, marker)?;
                let placeholder = metadata
                    .get_property_metadata_ids(&property)
                    .into_iter()
                    .find(|id| *metadata.member(*id).kind() == MemberKind::Property);
                if let Some(placeholder) = placeholder {
                    placeholders.push((property, placeholder, strategy));
                }
            }
        }
        Ok(placeholders)
    }
}

impl MetadataFactoryInterface for LazyLoadingMetadataFactory {
    fn get_metadata_for(&self, value: &Value) -> Result<MetadataRef, Error> {
        Ok(self.get_class_metadata_for(value)?)
    }

    fn has_metadata_for(&self, value: &Value) -> bool {
        let class = match value {
            // The class of an object exists.
            Value::Object(_) => return true,
            Value::String(name) => name.to_string_lossy().trim_start_matches('\\').to_owned(),
            _ => return false,
        };
        class_table::class_exists(&class) || class_table::interface_exists(&class)
    }
}
