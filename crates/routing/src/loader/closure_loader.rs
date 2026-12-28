//! Port of Symfony\Component\Routing\Loader\ClosureLoader.php: loads the
//! routes a closure returns.
//!
//! A PHP `\Closure` resource is a [`RouteClosure`] here: a Rust closure
//! in a PHP object of class `Closure`, called with the environment.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/ClosureLoader.php

use std::fmt;
use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::loader::{Loader, LoaderInterface, LoaderResolverInterface};
use symfony_config::{Class as ConfigClass, Error as ConfigError};

use super::php_file_loader::no_type;
use crate::route_collection::RouteCollectionObject;

/// `ClosureLoader::class`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Loader\\ClosureLoader";

type Callback = dyn Fn(Option<&str>) -> Result<Value, ConfigError> + Send + Sync;

/// A `\Closure` resource: `function (?string $env)`.
#[derive(Clone)]
pub struct RouteClosure(Arc<Callback>);

impl RouteClosure {
    pub fn new(
        callback: impl Fn(Option<&str>) -> Result<Value, ConfigError> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(callback))
    }

    /// The closure as a PHP value.
    pub fn to_value(&self) -> Value {
        Value::Object(Arc::new(self.clone()))
    }
}

impl fmt::Debug for RouteClosure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Closure")
    }
}

impl PhpObject for RouteClosure {
    #[expect(clippy::unnecessary_literal_bound, reason = "the trait's signature")]
    fn class(&self) -> &str {
        "Closure"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

fn closure_of(value: &Value) -> Option<&RouteClosure> {
    match value {
        Value::Object(object) => object.downcast_ref::<RouteClosure>(),
        _ => None,
    }
}

/// `ClosureLoader`.
pub struct ClosureLoader {
    loader: Loader,
}

impl ClosureLoader {
    /// `new ClosureLoader($env)`.
    pub fn new(env: Option<&str>) -> Arc<Self> {
        Arc::new_cyclic(|this: &Weak<Self>| {
            let this: Weak<dyn LoaderInterface> = this.clone();
            Self {
                loader: Loader::new(env.map(str::as_bytes), this),
            }
        })
    }

    /// `load($closure)`: what the closure returns.
    ///
    /// # Errors
    ///
    /// A resource that is not a closure, what the closure throws, or a
    /// value that is not a `RouteCollection` (the method's return type).
    pub fn load_collection(
        &self,
        closure: &Value,
    ) -> Result<Arc<RouteCollectionObject>, ConfigError> {
        let Some(callback) = closure_of(closure) else {
            return Err(ConfigError::new(
                ConfigClass::Error,
                format!("Value of type {} is not callable", closure.debug_type()),
            ));
        };
        let env = self
            .loader
            .env()
            .map(|e| String::from_utf8_lossy(e).into_owned());
        let returned = (callback.0)(env.as_deref())?;
        RouteCollectionObject::of(&returned).ok_or_else(|| {
            ConfigError::new(
                ConfigClass::TypeError,
                format!(
                    "{CLASS}::load(): Return value must be of type Symfony\\Component\\Routing\\RouteCollection, {} returned",
                    returned.debug_type()
                ),
            )
        })
    }
}

impl LoaderInterface for ClosureLoader {
    fn class(&self) -> &str {
        CLASS
    }

    fn load(&self, resource: &Value, _type: Option<&[u8]>) -> Result<Value, ConfigError> {
        self.load_collection(resource).map(|c| c.to_value())
    }

    fn supports(&self, resource: &Value, r#type: Option<&[u8]>) -> bool {
        closure_of(resource).is_some() && (no_type(r#type) || r#type == Some(b"closure"))
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, ConfigError> {
        self.loader.get_resolver()
    }

    fn set_resolver(&self, resolver: Arc<dyn LoaderResolverInterface>) {
        self.loader.set_resolver(resolver);
    }
}
