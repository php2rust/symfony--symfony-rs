//! Port of Symfony\Component\Routing\Loader\AttributeDirectoryLoader.php:
//! loads the routes of the attributes of the classes the PHP files of a
//! directory declare (feature `attribute`).
//!
//! The `GlobResource` upstream adds is not added: the routes are built
//! in memory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/AttributeDirectoryLoader.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::Value;
use symfony_config::Error as ConfigError;
use symfony_config::file_locator::{FileLocatorInterface, Located};
use symfony_config::loader::{FileLoader, LoaderInterface, LoaderResolverInterface};

use super::attribute_class_loader::{AttributeClassLoader, AttributeClassLoaderSubclass};
use super::attribute_file_loader::{self, class_routes, find_class_in};
use super::php_file_loader::no_type;
use super::{cfg, string_of};
use crate::route_collection::{RouteCollection, RouteCollectionObject};

/// `AttributeDirectoryLoader::class`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Loader\\AttributeDirectoryLoader";

/// The entries of `dir`, as a `FilesystemIterator` (`SKIP_DOTS |
/// FOLLOW_SYMLINKS`) filtered on names not starting with `.` gives them,
/// each as its pathname and whether it is a directory, sorted by pathname.
pub(crate) fn entries(dir: &[u8]) -> Vec<(Vec<u8>, bool)> {
    let Some(entries) = php2rs_compatibility_tools::value::path::to_path(dir)
        .and_then(|path| std::fs::read_dir(path).ok())
    else {
        return Vec::new();
    };
    let mut found: Vec<(Vec<u8>, bool)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = php2rs_compatibility_tools::value::path::from_path(std::path::Path::new(
                &entry.file_name(),
            ));
            // FOLLOW_SYMLINKS: a link to a directory is one.
            (!name.starts_with(b".")).then(|| {
                let is_dir = std::fs::metadata(entry.path()).is_ok_and(|m| m.is_dir());
                ([dir, b"/", &name].concat(), is_dir)
            })
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

/// The files under `dir`, recursively, as a `RecursiveIteratorIterator`
/// (`LEAVES_ONLY`) over such an iterator gives them, sorted by pathname.
fn files(dir: &[u8]) -> Vec<Vec<u8>> {
    let mut found = Vec::new();
    let mut dirs = vec![dir.to_vec()];
    while let Some(dir) = dirs.pop() {
        for (pathname, is_dir) in entries(&dir) {
            if is_dir {
                dirs.push(pathname);
            } else {
                found.push(pathname);
            }
        }
    }
    found.sort();
    found
}

/// `AttributeDirectoryLoader` (an `AttributeFileLoader`).
pub struct AttributeDirectoryLoader<S: AttributeClassLoaderSubclass + 'static> {
    file: FileLoader,
    loader: Arc<AttributeClassLoader<S>>,
    files: Arc<attribute_file_loader::AttributeFileLoader<S>>,
}

impl<S: AttributeClassLoaderSubclass + 'static> AttributeDirectoryLoader<S> {
    /// `new AttributeDirectoryLoader($locator, $loader)`.
    pub fn new(
        locator: Arc<dyn FileLocatorInterface>,
        loader: Arc<AttributeClassLoader<S>>,
    ) -> Arc<Self> {
        let files = attribute_file_loader::AttributeFileLoader::new(
            Arc::clone(&locator),
            Arc::clone(&loader),
        );
        Arc::new_cyclic(|this: &Weak<Self>| {
            let this: Weak<dyn LoaderInterface> = this.clone();
            Self {
                file: FileLoader::new(locator, None, this),
                loader,
                files,
            }
        })
    }

    /// The class loader.
    pub fn class_loader(&self) -> &Arc<AttributeClassLoader<S>> {
        &self.loader
    }

    /// `load($path, $type)`: the routes of the classes of the directory's
    /// PHP files (a file is loaded as `AttributeFileLoader` loads it).
    ///
    /// # Errors
    ///
    /// The path is not found; a file holds no PHP code; the class
    /// loader's errors.
    pub fn load_path(
        &self,
        path: &Value,
        r#type: Option<&[u8]>,
    ) -> Result<Option<RouteCollection>, ConfigError> {
        let name = string_of(
            path,
            "Symfony\\Component\\Config\\FileLocatorInterface::locate",
            1,
            "name",
        )?;
        let dir = match self.file.get_locator().locate(&name, None, true)? {
            Located::Path(p) => p,
            Located::Paths(mut p) => p.remove(0),
        };
        if !php2rs_compatibility_tools::value::path::to_path(&dir).is_some_and(|p| p.is_dir()) {
            return if self.files.supports(path, r#type) {
                self.files.load_file(path, r#type)
            } else {
                Ok(Some(RouteCollection::new()))
            };
        }

        let mut collection = RouteCollection::new();
        for file in files(&dir) {
            let is_file = php2rs_compatibility_tools::value::path::to_path(&file)
                .is_some_and(|p| p.is_file());
            if !is_file || !file.ends_with(b".php") {
                continue;
            }
            if let Some(class) = find_class_in(&file).map_err(cfg)?
                && let Some(loaded) = class_routes(&self.loader, &class, r#type)?
            {
                collection.add_collection(loaded);
            }
        }
        Ok(Some(collection))
    }
}

impl<S: AttributeClassLoaderSubclass + 'static> LoaderInterface for AttributeDirectoryLoader<S> {
    fn class(&self) -> &str {
        CLASS
    }

    fn load(&self, resource: &Value, r#type: Option<&[u8]>) -> Result<Value, ConfigError> {
        Ok(self
            .load_path(resource, r#type)?
            .map_or(Value::Null, |c| RouteCollectionObject::new(c).to_value()))
    }

    fn supports(&self, resource: &Value, r#type: Option<&[u8]>) -> bool {
        let Value::String(resource) = resource else {
            return false;
        };
        if r#type == Some(b"attribute") {
            return true;
        }
        if !no_type(r#type) {
            return false;
        }
        match self
            .file
            .get_locator()
            .locate(resource.as_bytes(), None, true)
        {
            Ok(Located::Path(p)) => {
                php2rs_compatibility_tools::value::path::to_path(&p).is_some_and(|p| p.is_dir())
            }
            Ok(Located::Paths(p)) => p
                .first()
                .and_then(|p| php2rs_compatibility_tools::value::path::to_path(p))
                .is_some_and(|p| p.is_dir()),
            Err(_) => false,
        }
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, ConfigError> {
        self.file.loader().get_resolver()
    }

    fn set_resolver(&self, resolver: Arc<dyn LoaderResolverInterface>) {
        self.file.loader().set_resolver(resolver);
    }

    fn as_file_loader(&self) -> Option<&FileLoader> {
        Some(&self.file)
    }
}
