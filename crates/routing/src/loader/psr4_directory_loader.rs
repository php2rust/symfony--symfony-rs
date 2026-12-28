//! Port of Symfony\Component\Routing\Loader\Psr4DirectoryLoader.php:
//! imports, with the `attribute` type, each class a PSR-4 directory
//! holds (feature `attribute`).
//!
//! `class_exists()` and the reflection of a class read a
//! symfony-dependency-injection [`ClassRegistry`], given to the
//! constructor. The `DirectoryResource` upstream adds is not added: the
//! routes are built in memory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/Psr4DirectoryLoader.php

use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_config::file_locator::{FileLocatorInterface, Located};
use symfony_config::loader::{
    DirectoryAwareLoaderInterface, Loader, LoaderInterface, LoaderResolverInterface,
};
use symfony_dependency_injection::class_metadata::{ClassKind, ClassRegistry};

use super::attribute_directory_loader::walk;
use super::{cfg, collection_argument, string_of};
use crate::exception::{Class, Error};
use crate::route_collection::{RouteCollection, RouteCollectionObject};

/// `Psr4DirectoryLoader::class`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Loader\\Psr4DirectoryLoader";

/// `Psr4DirectoryLoader`.
pub struct Psr4DirectoryLoader {
    loader: Loader,
    locator: Arc<dyn FileLocatorInterface>,
    classes: Arc<ClassRegistry>,
    current_directory: Mutex<Option<Vec<u8>>>,
}

/// `preg_match('/^(?:[a-zA-Z_\x7f-\xff][a-zA-Z0-9_\x7f-\xff]*+\\\)++$/', $prefix)`.
fn is_psr4_prefix(prefix: &[u8]) -> bool {
    let Some(body) = prefix.strip_suffix(b"\\") else {
        return false;
    };
    body.split(|&c| c == b'\\').all(|segment| {
        segment
            .first()
            .is_some_and(|&c| c.is_ascii_alphabetic() || c == b'_' || c >= 0x7f)
            && segment
                .iter()
                .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c >= 0x7f)
    })
}

/// `trim($namespace, '\\')`.
fn trim_backslashes(s: &[u8]) -> &[u8] {
    let start = s.iter().position(|&c| c != b'\\').unwrap_or(s.len());
    let end = s.iter().rposition(|&c| c != b'\\').map_or(start, |e| e + 1);
    &s[start..end.max(start)]
}

impl Psr4DirectoryLoader {
    /// `new Psr4DirectoryLoader($locator)`, with the classes
    /// `class_exists()` knows.
    pub fn new(locator: Arc<dyn FileLocatorInterface>, classes: Arc<ClassRegistry>) -> Arc<Self> {
        Self::with_directory(locator, classes, None)
    }

    fn with_directory(
        locator: Arc<dyn FileLocatorInterface>,
        classes: Arc<ClassRegistry>,
        current_directory: Option<Vec<u8>>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|this: &Weak<Self>| {
            let this: Weak<dyn LoaderInterface> = this.clone();
            Self {
                loader: Loader::new(None, this),
                locator,
                classes,
                current_directory: Mutex::new(current_directory),
            }
        })
    }

    /// `load($resource, $type)`.
    ///
    /// # Errors
    ///
    /// The path is not found; upstream's `InvalidArgumentException` for
    /// a namespace that is not a PSR-4 prefix; the imports' errors.
    pub fn load_resource(&self, resource: &Value) -> Result<RouteCollection, ConfigError> {
        let get = |key: &str| match resource {
            Value::Array(a) => a.get(&Key::from(key)).cloned(),
            _ => None,
        };
        let excluded = match get("_excluded") {
            Some(Value::Array(excluded)) => excluded,
            _ => PhpArray::new(),
        };
        let path = string_of(
            &get("path").unwrap_or_default(),
            "Symfony\\Component\\Config\\FileLocatorInterface::locate",
            1,
            "name",
        )?;
        let current = self
            .current_directory
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let path = match self.locator.locate(&path, current.as_deref(), true)? {
            Located::Path(p) => p,
            Located::Paths(mut p) => p.remove(0),
        };
        if !php2rs_compatibility_tools::value::path::to_path(&path).is_some_and(|p| p.is_dir()) {
            return Ok(RouteCollection::new());
        }

        let namespace = string_of(&get("namespace").unwrap_or_default(), "trim", 1, "string")?;
        let prefix = trim_backslashes(&namespace);
        if !is_psr4_prefix(&[prefix, b"\\"].concat()) {
            return Err(cfg(Error::new(
                Class::InvalidArgument,
                format!(
                    "Namespace \"{}\" is not a valid PSR-4 prefix.",
                    String::from_utf8_lossy(&namespace)
                ),
            )));
        }

        self.load_from_directory(&path, prefix, &excluded)
    }

    /// `loadFromDirectory($directory, $psr4Prefix, $excluded)`.
    fn load_from_directory(
        &self,
        directory: &[u8],
        psr4_prefix: &[u8],
        excluded: &PhpArray,
    ) -> Result<RouteCollection, ConfigError> {
        let mut collection = RouteCollection::new();
        for (pathname, is_dir) in walk(directory, true) {
            let normalized: Vec<u8> = pathname
                .iter()
                .map(|&c| if c == b'\\' { b'/' } else { c })
                .collect();
            let end = normalized
                .iter()
                .rposition(|&c| c != b'/')
                .map_or(0, |e| e + 1);
            if excluded
                .get(&Key::from_bytes(&normalized[..end]))
                .is_some_and(|v| !matches!(v, Value::Null))
            {
                continue;
            }

            let filename = php2rs_compatibility_tools::value::path::basename(&pathname).to_vec();
            if is_dir {
                let prefix = [psr4_prefix, b"\\", &filename].concat();
                collection.add_collection(self.load_from_directory(&pathname, &prefix, excluded)?);
                continue;
            }
            if php2rs_compatibility_tools::value::path::pathinfo_extension(&pathname) != b"php" {
                continue;
            }
            // getBasename('.php').
            let basename = php2rs_compatibility_tools::value::path::basename(&pathname);
            let basename = basename.strip_suffix(b".php").unwrap_or(basename);
            let class_name = [psr4_prefix, b"\\", basename].concat();
            let class_name = String::from_utf8_lossy(&class_name).into_owned();
            let exists = self
                .classes
                .class(&class_name)
                .is_some_and(|c| matches!(c.kind, ClassKind::Class | ClassKind::Enum));
            if !exists {
                continue;
            }
            let abstract_class = self
                .classes
                .reflect(&class_name)
                .map_err(|message| cfg(Error::new(Class::PhpError, message)))?
                .is_some_and(|c| c.is_abstract);
            if abstract_class {
                continue;
            }

            let imported = self
                .loader
                .import(&Value::string(class_name), Some(b"attribute"))?;
            let imported = collection_argument(
                &imported,
                "Symfony\\Component\\Routing\\RouteCollection::addCollection",
                1,
                "collection",
            )?;
            collection.add_collection(imported.lock().clone());
        }
        Ok(collection)
    }
}

impl LoaderInterface for Psr4DirectoryLoader {
    fn class(&self) -> &str {
        CLASS
    }

    fn load(&self, resource: &Value, _type: Option<&[u8]>) -> Result<Value, ConfigError> {
        self.load_resource(resource)
            .map(|c| RouteCollectionObject::new(c).to_value())
    }

    fn supports(&self, resource: &Value, r#type: Option<&[u8]>) -> bool {
        let set = |a: &PhpArray, key: &str| {
            a.get(&Key::from(key))
                .is_some_and(|v| !matches!(v, Value::Null))
        };
        r#type == Some(b"attribute")
            && matches!(resource, Value::Array(a) if set(a, "path") && set(a, "namespace"))
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, ConfigError> {
        self.loader.get_resolver()
    }

    fn set_resolver(&self, resolver: Arc<dyn LoaderResolverInterface>) {
        self.loader.set_resolver(resolver);
    }

    fn as_directory_aware(&self) -> Option<&dyn DirectoryAwareLoaderInterface> {
        Some(self)
    }
}

impl DirectoryAwareLoaderInterface for Psr4DirectoryLoader {
    /// `forDirectory($currentDirectory)`: a clone reading paths from
    /// that directory (with the same resolver).
    fn for_directory(&self, current_directory: &[u8]) -> Arc<dyn LoaderInterface> {
        let clone = Self::with_directory(
            Arc::clone(&self.locator),
            Arc::clone(&self.classes),
            Some(current_directory.to_vec()),
        );
        if let Some(resolver) = self.loader.resolver() {
            clone.set_resolver(resolver);
        }
        clone
    }
}
