//! A loader resolver as a PHP object: the `routing.resolver` service a
//! container creates and calls `addLoader()` on, and the value
//! `$loader->getResolver()` gives PHP code. Not upstream's: PHP objects
//! are their own handles.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{LoaderObject, LoaderResolver, LoaderResolverInterface};

/// `Symfony\Component\Config\Loader\LoaderResolverInterface`.
pub const LOADER_RESOLVER_INTERFACE: &str =
    "Symfony\\Component\\Config\\Loader\\LoaderResolverInterface";
/// `Symfony\Component\Config\Loader\LoaderResolver`.
pub const LOADER_RESOLVER: &str = "Symfony\\Component\\Config\\Loader\\LoaderResolver";

/// A resolver in a PHP value: a `LoaderResolver` (with `addLoader()` and
/// `getLoaders()`), or another `LoaderResolverInterface`.
pub struct LoaderResolverObject {
    resolver: Arc<dyn LoaderResolverInterface>,
    loader_resolver: Option<Arc<LoaderResolver>>,
}

/// PHP's cycle collector: the last value of a resolver frees the loaders
/// that it holds, and which hold it.
impl Drop for LoaderResolverObject {
    fn drop(&mut self) {
        self.loader_resolver = None;
        let released = Arc::new(super::loader_object::Released);
        std::mem::replace(&mut self.resolver, released).collect_cycle();
    }
}

impl fmt::Debug for LoaderResolverObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LoaderResolverObject")
    }
}

impl LoaderResolverObject {
    /// A `LoaderResolver` as a PHP value.
    pub fn value(resolver: Arc<LoaderResolver>) -> Value {
        Value::new_object(Self {
            resolver: resolver.clone(),
            loader_resolver: Some(resolver),
        })
    }

    /// Another resolver as a PHP value.
    pub fn of_resolver(resolver: Arc<dyn LoaderResolverInterface>) -> Value {
        Value::new_object(Self {
            resolver,
            loader_resolver: None,
        })
    }

    /// `$value instanceof LoaderResolverInterface`: the resolver.
    pub fn of(value: &Value) -> Option<Arc<dyn LoaderResolverInterface>> {
        let Value::Object(object) = value else {
            return None;
        };
        object
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.resolver))
    }
}

impl PhpObject for LoaderResolverObject {
    fn class(&self) -> &str {
        if self.loader_resolver.is_some() {
            LOADER_RESOLVER
        } else {
            LOADER_RESOLVER_INTERFACE
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(LOADER_RESOLVER_INTERFACE)
            || (self.loader_resolver.is_some() && class.eq_ignore_ascii_case(LOADER_RESOLVER))
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = vec!["resolve"];
        if self.loader_resolver.is_some() {
            methods.extend(["addLoader", "getLoaders"]);
        }
        methods.into_iter().map(str::to_owned).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "resolve" => {
                let resource = arguments.first().cloned().unwrap_or_default();
                let r#type = arguments
                    .get(1)
                    .filter(|v| !v.is_null())
                    .and_then(Value::to_php_string);
                Ok(self
                    .resolver
                    .resolve(
                        &resource,
                        r#type
                            .as_ref()
                            .map(php2rs_compatibility_tools::value::PhpString::as_bytes),
                    )
                    .map_or(Value::Bool(false), LoaderObject::value))
            }
            "addloader" => {
                let resolver = self.loader_resolver.as_ref()?;
                let argument = arguments.first().cloned().unwrap_or_default();
                match LoaderObject::of(&argument) {
                    Some(loader) => {
                        resolver.add_loader(loader);
                        Ok(Value::Null)
                    }
                    None => Err(Thrown::new(
                        "TypeError",
                        format!(
                            "{LOADER_RESOLVER}::addLoader(): Argument #1 ($loader) must be of type Symfony\\Component\\Config\\Loader\\LoaderInterface, {} given",
                            argument.debug_type()
                        ),
                        0,
                    )),
                }
            }
            "getloaders" => {
                let resolver = self.loader_resolver.as_ref()?;
                Ok(Value::Array(PhpArray::list(
                    resolver.get_loaders().into_iter().map(LoaderObject::value),
                )))
            }
            _ => return None,
        })
    }
}
