//! A loader as a PHP object: the value PHP code is handed where upstream
//! passes `$this` or a `LoaderInterface` (a route loader service's
//! `loadRoutes(LoaderInterface $loader)`, `ObjectLoader`'s call). Not
//! upstream's: PHP objects are their own handles.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{LoaderInterface, LoaderResolverInterface};
use crate::Error;

/// `Symfony\Component\Config\Loader\LoaderInterface`.
pub const LOADER_INTERFACE: &str = "Symfony\\Component\\Config\\Loader\\LoaderInterface";
/// `Symfony\Component\Config\Loader\Loader`.
const LOADER: &str = "Symfony\\Component\\Config\\Loader\\Loader";
/// `Symfony\Component\Config\Loader\FileLoader`.
const FILE_LOADER: &str = "Symfony\\Component\\Config\\Loader\\FileLoader";

/// A loader in a PHP value.
pub struct LoaderObject(Arc<dyn LoaderInterface>);

/// PHP's cycle collector: the last value of a loader frees the resolver
/// that holds the loader, and which the loader holds.
impl Drop for LoaderObject {
    fn drop(&mut self) {
        let loader = std::mem::replace(&mut self.0, Arc::new(Released));
        let resolver = loader.get_resolver();
        drop(loader);
        if let Ok(resolver) = resolver {
            resolver.collect_cycle();
        }
    }
}

/// What a dropped value holds in place of its loader or resolver.
pub(super) struct Released;

impl Released {
    fn error() -> Error {
        Error::new(crate::Class::Logic, "The loader is released.")
    }
}

impl LoaderInterface for Released {
    fn class(&self) -> &str {
        LOADER_INTERFACE
    }

    fn load(&self, _resource: &Value, _type: Option<&[u8]>) -> Result<Value, Error> {
        Err(Self::error())
    }

    fn supports(&self, _resource: &Value, _type: Option<&[u8]>) -> bool {
        false
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, Error> {
        Err(Self::error())
    }

    fn set_resolver(&self, _resolver: Arc<dyn LoaderResolverInterface>) {}
}

impl LoaderResolverInterface for Released {
    fn resolve(&self, _: &Value, _: Option<&[u8]>) -> Option<Arc<dyn LoaderInterface>> {
        None
    }
}

impl fmt::Debug for LoaderObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LoaderObject({})", self.0.class())
    }
}

impl LoaderObject {
    /// The loader as a PHP value.
    pub fn value(loader: Arc<dyn LoaderInterface>) -> Value {
        Value::Object(Arc::new(Self(loader)))
    }

    /// `$value instanceof LoaderInterface`: the loader.
    pub fn of(value: &Value) -> Option<Arc<dyn LoaderInterface>> {
        let Value::Object(object) = value else {
            return None;
        };
        object
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.0))
    }

    /// The loader.
    pub fn loader(&self) -> &Arc<dyn LoaderInterface> {
        &self.0
    }
}

fn thrown(error: &Error) -> Thrown {
    Thrown::new(
        error.class().name(),
        String::from_utf8_lossy(error.get_message()).into_owned(),
        error.get_code(),
    )
}

/// A `?string $type` argument.
fn type_argument(value: Option<&Value>) -> Option<Vec<u8>> {
    value
        .filter(|v| !v.is_null())
        .and_then(Value::to_php_string)
        .map(|s| s.as_bytes().to_vec())
}

impl PhpObject for LoaderObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.0.class())
            || class.eq_ignore_ascii_case(LOADER_INTERFACE)
            || class.eq_ignore_ascii_case(LOADER)
            || (self.0.as_file_loader().is_some() && class.eq_ignore_ascii_case(FILE_LOADER))
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = vec!["load", "supports", "getResolver", "setResolver"];
        if self.0.as_file_loader().is_some() {
            methods.extend(["import", "setCurrentDir"]);
        }
        methods.into_iter().map(str::to_owned).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let resource = arguments.first().cloned().unwrap_or_default();
        let r#type = type_argument(arguments.get(1));
        Some(match name.to_ascii_lowercase().as_str() {
            "load" => self
                .0
                .load(&resource, r#type.as_deref())
                .map_err(|e| thrown(&e)),
            "supports" => Ok(Value::Bool(self.0.supports(&resource, r#type.as_deref()))),
            "import" => {
                let file_loader = self.0.as_file_loader()?;
                let ignore_errors = arguments.get(2).is_some_and(Value::is_truthy);
                let source = type_argument(arguments.get(3));
                let exclude = arguments.get(4).cloned().unwrap_or_default();
                file_loader
                    .import(
                        &resource,
                        r#type.as_deref(),
                        ignore_errors,
                        source.as_deref(),
                        &exclude,
                    )
                    .map_err(|e| thrown(&e))
            }
            "getresolver" => self
                .0
                .get_resolver()
                .map(super::LoaderResolverObject::of_resolver)
                .map_err(|e| thrown(&e)),
            "setresolver" => match super::LoaderResolverObject::of(&resource) {
                Some(resolver) => {
                    self.0.set_resolver(resolver);
                    Ok(Value::Null)
                }
                None => Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{}::setResolver(): Argument #1 ($resolver) must be of type Symfony\\Component\\Config\\Loader\\LoaderResolverInterface, {} given",
                        self.0.class(),
                        resource.debug_type()
                    ),
                    0,
                )),
            },
            "setcurrentdir" => {
                let file_loader = self.0.as_file_loader()?;
                let dir = type_argument(Some(&resource)).unwrap_or_default();
                file_loader.set_current_dir(&dir);
                Ok(Value::Null)
            }
            _ => return None,
        })
    }
}
