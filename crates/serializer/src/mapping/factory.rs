//! Port of Symfony\Component\Serializer\Mapping\Factory\ClassMetadataFactory.php:
//! loads a class's metadata with a loader and merges the metadata of its
//! parent class and interfaces.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Mapping/Factory/ClassMetadataFactoryInterface.php Mapping/Factory/ClassMetadataFactory.php Mapping/Factory/ClassResolverTrait.php Mapping/Factory/CacheClassMetadataFactory.php Mapping/Factory/SharedClassMetadataFactory.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::url::rawurlencode;
use php2rs_compatibility_tools::value::{Thrown, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::exception::Error;
use crate::mapping::ClassMetadata;
use crate::mapping::loader::LoaderInterface;
use crate::mapping::objects::ClassMetadataObject;
use crate::mapping::serialization::class_metadata_of;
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

/// A cache pool as `CacheClassMetadataFactory` uses it: `getItem()`,
/// `isHit()`, `get()`, `set()` and `save()`.
pub trait MetadataCache: Send + Sync {
    /// The value stored under `key`, `None` on a miss.
    ///
    /// # Errors
    ///
    /// What the pool throws (an invalid key).
    fn fetch(&self, key: &[u8]) -> Result<Option<Value>>;

    /// Stores `value` under `key`: whether the pool saved it.
    ///
    /// # Errors
    ///
    /// What the pool throws (an invalid key).
    fn store(&self, key: &[u8], value: Value) -> Result<bool>;
}

fn pool_error(error: &psr_cache::Throwable) -> Error {
    Error::php(Thrown::new(
        "Psr\\Cache\\InvalidArgumentException",
        error.to_string(),
        0,
    ))
}

impl<P: CacheItemPoolInterface + 'static> MetadataCache for P {
    fn fetch(&self, key: &[u8]) -> Result<Option<Value>> {
        let item = self.get_item(key).map_err(|e| pool_error(&e))?;
        Ok(item.is_hit().then(|| item.get()))
    }

    fn store(&self, key: &[u8], value: Value) -> Result<bool> {
        let mut item = self.get_item(key).map_err(|e| pool_error(&e))?;
        item.set(value);
        Ok(self.save(&item))
    }
}

/// `CacheClassMetadataFactory`: caches the metadata of a decorated
/// factory in a PSR-6 pool.
pub struct CacheClassMetadataFactory {
    decorated: Arc<dyn ClassMetadataFactoryInterface>,
    cache_item_pool: Arc<dyn MetadataCache>,
    loaded_classes: RwLock<HashMap<String, Arc<ClassMetadata>>>,
}

impl fmt::Debug for CacheClassMetadataFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CacheClassMetadataFactory")
            .finish_non_exhaustive()
    }
}

impl CacheClassMetadataFactory {
    /// `new CacheClassMetadataFactory($decorated, $cacheItemPool)`.
    pub fn new(
        decorated: Arc<dyn ClassMetadataFactoryInterface>,
        cache_item_pool: Arc<dyn MetadataCache>,
    ) -> Self {
        Self {
            decorated,
            cache_item_pool,
            loaded_classes: RwLock::new(HashMap::new()),
        }
    }
}

impl ClassMetadataFactoryInterface for CacheClassMetadataFactory {
    fn get_metadata_for(&self, value: ClassOrObject<'_>) -> Result<Arc<ClassMetadata>> {
        let class = get_class(value)?;
        if let Some(metadata) = self
            .loaded_classes
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&class)
        {
            return Ok(metadata.clone());
        }

        let key = rawurlencode(class.replace('\\', "_").as_bytes());
        let metadata = if let Some(cached) = self.cache_item_pool.fetch(&key)? {
            Arc::new(class_metadata_of(&cached)?)
        } else {
            let metadata = self.decorated.get_metadata_for(value)?;
            self.cache_item_pool
                .store(&key, ClassMetadataObject::value((*metadata).clone()))?;
            metadata
        };
        self.loaded_classes
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(class, metadata.clone());
        Ok(metadata)
    }

    fn has_metadata_for(&self, value: ClassOrObject<'_>) -> bool {
        self.decorated.has_metadata_for(value)
    }
}

/// The metadata of the classes loaded with one key.
type LoadedClasses = HashMap<String, Arc<ClassMetadata>>;

/// `SharedClassMetadataFactory::$loaded`: key => class => metadata.
static LOADED: LazyLock<RwLock<HashMap<String, LoadedClasses>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// `SharedClassMetadataFactory`: keeps the metadata returned by the
/// decorated factory in memory for all the instances created with the
/// same key.
pub struct SharedClassMetadataFactory {
    decorated: Arc<dyn ClassMetadataFactoryInterface>,
    key: String,
}

impl fmt::Debug for SharedClassMetadataFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SharedClassMetadataFactory")
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

impl SharedClassMetadataFactory {
    /// `new SharedClassMetadataFactory($decorated, $key)`.
    pub fn new(decorated: Arc<dyn ClassMetadataFactoryInterface>, key: impl Into<String>) -> Self {
        Self {
            decorated,
            key: key.into(),
        }
    }
}

impl ClassMetadataFactoryInterface for SharedClassMetadataFactory {
    fn get_metadata_for(&self, value: ClassOrObject<'_>) -> Result<Arc<ClassMetadata>> {
        let class = value.class();
        let loaded = LOADED
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&self.key)
            .and_then(|classes| classes.get(class).cloned());
        if let Some(metadata) = loaded {
            return Ok(metadata);
        }
        let metadata = self.decorated.get_metadata_for(value)?;
        LOADED
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(self.key.clone())
            .or_default()
            .insert(class.to_owned(), metadata.clone());
        Ok(metadata)
    }

    fn has_metadata_for(&self, value: ClassOrObject<'_>) -> bool {
        self.decorated.has_metadata_for(value)
    }
}
