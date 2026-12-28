//! Port of Symfony\Component\Routing\Loader\ObjectLoader.php: calls a
//! method of an object (a service) that returns the routes.
//!
//! The abstract class's `getObject()` and `supports()` are the
//! [`ObjectLoaderSubclass`] trait. The object is handed the loader as a
//! PHP value ([`LoaderObject`]) and the environment. Upstream tracks the
//! files of the object's class and its parents
//! (`ReflectionClass::getFileName()`); a Rust object has no PHP file, so
//! the subclass names them ([`ObjectLoaderSubclass::class_files`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/ObjectLoader.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::value::Thrown;
use symfony_config::loader::{Loader, LoaderInterface, LoaderObject, LoaderResolverInterface};
use symfony_config::resource::FileResource;
use symfony_config::{Class as ConfigClass, Error as ConfigError};

use super::{invalid_argument, logic, php_exception, string_of, type_error};
use crate::route_collection::RouteCollectionObject;

/// What a concrete `ObjectLoader` declares.
pub trait ObjectLoaderSubclass: Send + Sync {
    /// `static::class`.
    fn class(&self) -> &str;

    /// `supports($resource, $type)`.
    fn supports(&self, resource: &Value, r#type: Option<&[u8]>) -> bool;

    /// `getObject($id)`: the object the method will be called on to load
    /// routes; for example a service id. Upstream declares `object` as
    /// the return type: another value is a `TypeError`.
    ///
    /// # Errors
    ///
    /// What looking the object up throws.
    fn get_object(&self, id: &[u8]) -> Result<Value, ConfigError>;

    /// The PHP files of the object's class and of its parents, which
    /// `addClassResource()` tracks. None by default.
    fn class_files(&self, _object: &Value) -> Vec<Vec<u8>> {
        Vec::new()
    }
}

/// `ObjectLoader` with its subclass.
pub struct ObjectLoader<S: ObjectLoaderSubclass> {
    loader: Loader,
    subclass: S,
}

/// A PHP exception or error from a call into PHP code, as a Config
/// error.
pub(crate) fn from_thrown(thrown: &Thrown) -> ConfigError {
    let message = thrown.message.as_bytes().to_vec();
    match thrown.class.as_str() {
        "InvalidArgumentException" => invalid_argument(message),
        "TypeError" => type_error(message),
        "Error" => ConfigError::new(ConfigClass::Error, message),
        "RuntimeException" => ConfigError::new(ConfigClass::Runtime, message),
        class => ConfigError::new(
            ConfigClass::Other {
                class: class.to_owned(),
                exception: !class.ends_with("Error"),
            },
            message,
        ),
    }
}

/// `preg_match('/^[^\:]+(?:::(?:[^\:]+))?$/', $resource)`.
fn valid_resource(resource: &[u8]) -> bool {
    let (id, method) = match resource.windows(2).position(|w| w == b"::") {
        Some(i) => (&resource[..i], Some(&resource[i + 2..])),
        None => (resource, None),
    };
    let part = |p: &[u8]| !p.is_empty() && !p.contains(&b':');
    part(id) && method.is_none_or(part)
}

impl<S: ObjectLoaderSubclass + 'static> ObjectLoader<S> {
    /// `new static($env)`, with the subclass's own state.
    pub fn new(subclass: S, env: Option<&str>) -> Arc<Self> {
        Arc::new_cyclic(|this: &Weak<Self>| {
            let this: Weak<dyn LoaderInterface> = this.clone();
            Self {
                loader: Loader::new(env.map(str::as_bytes), this),
                subclass,
            }
        })
    }

    /// The subclass.
    pub fn subclass(&self) -> &S {
        &self.subclass
    }

    /// `load($resource, $type)`: calls the object method that will load
    /// the routes.
    ///
    /// # Errors
    ///
    /// A resource not of the form `object_id::method` (or `object_id`),
    /// an object without that method, or a method that does not return
    /// a `RouteCollection`.
    pub fn load_collection(
        &self,
        resource: &Value,
        r#type: Option<&[u8]>,
    ) -> Result<Arc<RouteCollectionObject>, ConfigError> {
        let resource = string_of(resource, "preg_match", 2, "subject")?;
        if !valid_resource(&resource) {
            let shown_type = match r#type {
                Some(t) => format!("\"{}\"", String::from_utf8_lossy(t)),
                None => "object".to_owned(),
            };
            return Err(invalid_argument(format!(
                "Invalid resource \"{}\" passed to the {shown_type} route loader: use the format \"object_id::method\" or \"object_id\" if your object class has an \"__invoke\" method.",
                String::from_utf8_lossy(&resource)
            )));
        }

        let (id, method) = match resource.windows(2).position(|w| w == b"::") {
            Some(i) => (
                &resource[..i],
                String::from_utf8_lossy(&resource[i + 2..]).into_owned(),
            ),
            None => (resource.as_slice(), "__invoke".to_owned()),
        };

        let loader_object = self.subclass.get_object(id)?;
        let Value::Object(object) = &loader_object else {
            return Err(type_error(format!(
                "{}::getObject(): Return value must be of type object, {} returned",
                self.subclass.class(),
                loader_object.debug_type()
            )));
        };

        let methods = object.methods();
        let callable = methods
            .iter()
            .any(|m| m.eq_ignore_ascii_case(&method) || m.eq_ignore_ascii_case("__call"));
        let not_found = || {
            php_exception(
                "BadMethodCallException",
                format!(
                    "Method \"{method}\" not found on \"{}\" when importing routing resource \"{}\".",
                    loader_object.debug_type(),
                    String::from_utf8_lossy(&resource)
                ),
            )
        };
        if !callable {
            return Err(not_found());
        }

        let this = self.loader.this()?;
        let env = self
            .loader
            .env()
            .map_or(Value::Null, |e| Value::string(e.to_vec()));
        let route_collection = object
            .call_method(&method, &[LoaderObject::value(this), env])
            .ok_or_else(not_found)?
            .map_err(|thrown| from_thrown(&thrown))?;

        let Some(collection) = RouteCollectionObject::of(&route_collection) else {
            return Err(logic(format!(
                "The \"{}::{method}()\" method must return a RouteCollection: \"{}\" returned.",
                loader_object.debug_type(),
                route_collection.debug_type()
            )));
        };

        // make the object file tracked so that if it changes, the cache rebuilds
        self.add_class_resource(&loader_object, &collection)?;

        Ok(collection)
    }

    /// `addClassResource($class, $collection)`.
    fn add_class_resource(
        &self,
        object: &Value,
        collection: &RouteCollectionObject,
    ) -> Result<(), ConfigError> {
        for file in self.subclass.class_files(object) {
            if php2rs_compatibility_tools::value::path::to_path(&file).is_some_and(|p| p.is_file())
            {
                collection
                    .lock()
                    .add_resource(Arc::new(FileResource::new(&file)?));
            }
        }
        Ok(())
    }
}

impl<S: ObjectLoaderSubclass + 'static> LoaderInterface for ObjectLoader<S> {
    fn class(&self) -> &str {
        self.subclass.class()
    }

    fn load(&self, resource: &Value, r#type: Option<&[u8]>) -> Result<Value, ConfigError> {
        self.load_collection(resource, r#type).map(|c| c.to_value())
    }

    fn supports(&self, resource: &Value, r#type: Option<&[u8]>) -> bool {
        self.subclass.supports(resource, r#type)
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, ConfigError> {
        self.loader.get_resolver()
    }

    fn set_resolver(&self, resolver: Arc<dyn LoaderResolverInterface>) {
        self.loader.set_resolver(resolver);
    }
}
