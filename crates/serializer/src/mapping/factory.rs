//! Port of Symfony\Component\Serializer\Mapping\Factory\ClassMetadataFactory.php:
//! loads a class's metadata with a loader and merges the metadata of its
//! parent class and interfaces.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Mapping/Factory/ClassMetadataFactoryInterface.php Mapping/Factory/ClassMetadataFactory.php Mapping/Factory/ClassResolverTrait.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, PoisonError, RwLock};

use crate::exception::Error;
use crate::mapping::ClassMetadata;
use crate::mapping::loader::LoaderInterface;
use crate::{ClassOrObject, Result, php};

/// `ClassMetadataFactoryInterface`.
pub trait ClassMetadataFactoryInterface: Send + Sync {
    /// `getMetadataFor($value)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a class that does not exist, and
    /// what the loaders throw.
    fn get_metadata_for(&self, value: ClassOrObject<'_>) -> Result<Arc<ClassMetadata>>;

    /// `hasMetadataFor($value)`.
    fn has_metadata_for(&self, value: ClassOrObject<'_>) -> bool;
}

/// `ClassResolverTrait::getClass($value)`.
///
/// # Errors
///
/// `InvalidArgumentException` for a class or interface that does not
/// exist.
pub fn get_class(value: ClassOrObject<'_>) -> Result<String> {
    match value {
        ClassOrObject::Class(class) => {
            if !php::class_exists(class) && !php::interface_exists(class) {
                return Err(Error::invalid_argument(format!(
                    "The class or interface \"{class}\" does not exist."
                )));
            }
            Ok(class.trim_start_matches('\\').to_owned())
        }
        ClassOrObject::Object(object) => Ok(object.class().to_owned()),
    }
}

/// `ClassMetadataFactory`.
pub struct ClassMetadataFactory {
    loader: Arc<dyn LoaderInterface>,
    loaded_classes: RwLock<HashMap<String, Arc<ClassMetadata>>>,
}

impl fmt::Debug for ClassMetadataFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClassMetadataFactory")
            .finish_non_exhaustive()
    }
}

impl ClassMetadataFactory {
    /// `new ClassMetadataFactory($loader)`.
    pub fn new(loader: Arc<dyn LoaderInterface>) -> Self {
        Self {
            loader,
            loaded_classes: RwLock::new(HashMap::new()),
        }
    }
}

impl ClassMetadataFactoryInterface for ClassMetadataFactory {
    fn get_metadata_for(&self, value: ClassOrObject<'_>) -> Result<Arc<ClassMetadata>> {
        let class = get_class(value)?;
        if let Some(loaded) = self
            .loaded_classes
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&class)
        {
            return Ok(loaded.clone());
        }
        let mut class_metadata = ClassMetadata::new(&class, None);
        if let ClassOrObject::Object(object) = value
            && let Some(info) = object.class_info()
        {
            class_metadata = class_metadata.with_reflection_class(info.clone());
        }
        self.loader.load_class_metadata(&mut class_metadata)?;
        let reflection_class = class_metadata.get_reflection_class();
        if let Some(info) = reflection_class {
            // Include metadata from the parent class
            if let Some(parent) = info.parent() {
                let parent = self.get_metadata_for(ClassOrObject::Class(parent))?;
                class_metadata.merge(&parent);
            }
            // Include metadata from all implemented interfaces
            for interface in &info.interfaces {
                if php::interface_exists(interface) {
                    let interface = self.get_metadata_for(ClassOrObject::Class(interface))?;
                    class_metadata.merge(&interface);
                }
            }
        }
        let class_metadata = Arc::new(class_metadata);
        self.loaded_classes
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(class, class_metadata.clone());
        Ok(class_metadata)
    }

    fn has_metadata_for(&self, value: ClassOrObject<'_>) -> bool {
        match value {
            ClassOrObject::Object(_) => true,
            ClassOrObject::Class(class) => php::class_exists(class) || php::interface_exists(class),
        }
    }
}
