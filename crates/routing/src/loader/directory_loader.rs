//! Port of Symfony\Component\Routing\Loader\DirectoryLoader.php: imports
//! every entry of a directory, recursively.
//!
//! `scandir()` lists the entries sorted by their bytes, as PHP's default
//! order does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/DirectoryLoader.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::Value;
use symfony_config::file_locator::FileLocatorInterface;
use symfony_config::loader::{FileLoader, LoaderInterface, LoaderResolverInterface};
use symfony_config::resource::DirectoryResource;
use symfony_config::{Class as ConfigClass, Error as ConfigError, Located};

use super::{collection_argument, string_of};
use crate::route_collection::{RouteCollection, RouteCollectionObject};

/// `DirectoryLoader::class`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Loader\\DirectoryLoader";

/// `DirectoryLoader`.
pub struct DirectoryLoader {
    file: FileLoader,
}

/// `scandir($path)`: the entry names with `.` and `..`, sorted.
fn scandir(path: &[u8]) -> Result<Vec<Vec<u8>>, ConfigError> {
    let shown = String::from_utf8_lossy(path);
    let failed = || {
        ConfigError::new(
            ConfigClass::TypeError,
            format!(
                "foreach() argument must be of type array|object, bool given (scandir({shown}) failed)"
            ),
        )
    };
    let dir = php2rs_compatibility_tools::value::path::to_path(path).ok_or_else(failed)?;
    let entries = std::fs::read_dir(dir).map_err(|_| failed())?;
    let mut names = vec![b".".to_vec(), b"..".to_vec()];
    for entry in entries {
        let entry = entry.map_err(|_| failed())?;
        names.push(php2rs_compatibility_tools::value::path::from_os_str(
            &entry.file_name(),
        ));
    }
    names.sort();
    Ok(names)
}

impl DirectoryLoader {
    /// `new DirectoryLoader($locator, $env)`.
    pub fn new(locator: Arc<dyn FileLocatorInterface>, env: Option<&str>) -> Arc<Self> {
        Arc::new_cyclic(|this: &Weak<Self>| {
            let this: Weak<dyn LoaderInterface> = this.clone();
            Self {
                file: FileLoader::new(locator, env.map(str::as_bytes), this),
            }
        })
    }

    /// `load($file)`: the routes of every entry of the directory.
    ///
    /// # Errors
    ///
    /// The directory is not found, or an import fails.
    pub fn load_collection(&self, file: &Value) -> Result<Arc<RouteCollectionObject>, ConfigError> {
        let name = string_of(
            file,
            "Symfony\\Component\\Config\\FileLocatorInterface::locate",
            1,
            "name",
        )?;
        let path = match self.file.get_locator().locate(&name, None, true)? {
            Located::Path(p) => p,
            Located::Paths(mut p) => p.remove(0),
        };

        let mut collection = RouteCollection::new();
        collection.add_resource(Arc::new(DirectoryResource::new(&path, None)?));

        for dir in scandir(&path)? {
            if dir.first() != Some(&b'.') {
                self.file.set_current_dir(&path);
                let mut sub_path = [path.as_slice(), b"/", &dir].concat();
                let sub_type: Option<&[u8]> =
                    if php2rs_compatibility_tools::value::path::to_path(&sub_path)
                        .is_some_and(|p| p.is_dir())
                    {
                        sub_path.push(b'/');
                        Some(b"directory")
                    } else {
                        None
                    };

                let sub_collection = self.file.import(
                    &Value::string(sub_path),
                    sub_type,
                    false,
                    Some(&path),
                    &Value::Null,
                )?;
                let sub_collection = collection_argument(
                    &sub_collection,
                    "Symfony\\Component\\Routing\\RouteCollection::addCollection",
                    1,
                    "collection",
                )?;
                let routes = sub_collection.lock().clone();
                collection.add_collection(routes);
            }
        }

        Ok(RouteCollectionObject::new(collection))
    }
}

impl LoaderInterface for DirectoryLoader {
    fn class(&self) -> &str {
        CLASS
    }

    fn load(&self, resource: &Value, _type: Option<&[u8]>) -> Result<Value, ConfigError> {
        self.load_collection(resource).map(|c| c.to_value())
    }

    fn supports(&self, _resource: &Value, r#type: Option<&[u8]>) -> bool {
        // only when type is forced to directory, not to conflict with AttributeLoader
        r#type == Some(b"directory")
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
