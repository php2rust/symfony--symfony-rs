//! A `Twig\Loader\ChainLoader` service: the loaders it chains, for the
//! commands that read them (`debug:twig` looks for its filesystem
//! loaders). An environment does not render with it: the
//! [`super::EnvironmentObject`] of this port builds its loader from a
//! [`super::FilesystemLoaderObject`].
//!
//! Upstream: none

use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

/// `ChainLoader::class`.
pub const CLASS: &str = "Twig\\Loader\\ChainLoader";

/// A `ChainLoader` service.
#[derive(Debug)]
pub struct ChainLoaderObject {
    loaders: Mutex<Vec<Value>>,
}

impl ChainLoaderObject {
    /// `new ChainLoader($loaders)`.
    #[must_use]
    pub const fn new(loaders: Vec<Value>) -> Self {
        Self {
            loaders: Mutex::new(loaders),
        }
    }

    /// The service a value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<std::sync::Arc<Self>> {
        super::downcast(value)
    }

    /// `getLoaders()`.
    #[must_use]
    pub fn loaders(&self) -> Vec<Value> {
        self.loaders
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `addLoader($loader)`.
    pub fn add_loader(&self, loader: Value) {
        self.loaders
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(loader);
    }
}

impl ChainLoaderObject {
    /// `getCacheKey($name)`: the key of the first loader that has the
    /// template.
    fn cache_key(&self, name: &Value) -> Result<Value, Thrown> {
        let mut exceptions: Vec<Vec<u8>> = Vec::new();
        for loader in self.loaders() {
            if !exists(&loader, name) {
                continue;
            }
            match call(&loader, "getCacheKey", name) {
                Some(Err(error)) if error.class == "Twig\\Error\\LoaderError" => {
                    let class = loader.debug_type();
                    let message = error.message.as_bytes();
                    exceptions.push([class.as_bytes(), b": ", message].concat());
                }
                Some(key) => return key,
                None => {}
            }
        }
        let name = name.to_php_string().unwrap_or_default();
        Err(super::thrown(&super::not_defined(
            name.as_bytes(),
            &exceptions,
        )))
    }
}

/// `$loader->$method($name)`.
fn call(loader: &Value, method: &str, name: &Value) -> Option<Result<Value, Thrown>> {
    match loader {
        Value::Object(loader) => loader.call_method(method, std::slice::from_ref(name)),
        _ => None,
    }
}

/// `$loader->exists($name)`.
fn exists(loader: &Value, name: &Value) -> bool {
    call(loader, "exists", name)
        .and_then(Result::ok)
        .is_some_and(|exists| exists.is_truthy())
}

impl PhpObject for ChainLoaderObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CLASS)
            || class.eq_ignore_ascii_case("Twig\\Loader\\LoaderInterface")
    }

    fn methods(&self) -> Vec<String> {
        ["getLoaders", "addLoader", "getCacheKey", "exists"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "getloaders" => Some(Ok(Value::Array(PhpArray::list(self.loaders())))),
            "addloader" => {
                self.add_loader(arguments.first().cloned().unwrap_or(Value::Null));
                Some(Ok(Value::Null))
            }
            "exists" => {
                let name = arguments.first().cloned().unwrap_or_default();
                Some(Ok(Value::Bool(
                    self.loaders().iter().any(|loader| exists(loader, &name)),
                )))
            }
            "getcachekey" => Some(self.cache_key(&arguments.first().cloned().unwrap_or_default())),
            _ => None,
        }
    }
}
