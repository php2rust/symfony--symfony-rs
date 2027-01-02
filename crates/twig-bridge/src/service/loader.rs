//! The loader services as Twig's [`Loader`]s, and a [`Loader`] as the
//! methods of a PHP object: a loader of an application's own class can
//! decorate the loader of the container, and a chain can hold it.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "twig shares its loaders (Rc) inside one thread"
)]

use std::rc::Rc;

use php2rs_compatibility_tools::value::{Object, PhpString, Thrown, Value, ops};
use twig::Source;
use twig::loader::{ChainLoader, CompiledEntry, Loader};

use super::array_loader_object::ArrayLoaderObject;
use super::chain_loader_object::ChainLoaderObject;
use super::filesystem_loader_object::{FilesystemLoaderObject, ServiceFiles};
use super::source_object::SourceObject;

/// `Twig\Loader\LoaderInterface`.
pub const LOADER_INTERFACE: &str = "Twig\\Loader\\LoaderInterface";

/// The methods of `LoaderInterface`.
pub(super) const METHODS: [&str; 4] = ["getSourceContext", "getCacheKey", "isFresh", "exists"];

/// A loader of an application's own class.
struct OwnLoader(Object);

impl OwnLoader {
    fn call(&self, method: &str, arguments: &[Value]) -> Result<Value, twig::Error> {
        let missing = || {
            let message = format!("Call to undefined method {}::{method}()", self.0.class());
            Err(Thrown::new("Error", message, 0))
        };
        let called = self.0.call_method(method, arguments);
        called.unwrap_or_else(missing).map_err(twig::Error::from)
    }
}

/// `$name` of a template.
fn template(name: &[u8]) -> Value {
    PhpString::from(name).into()
}

impl Loader for OwnLoader {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn get_source_context(&self, name: &[u8]) -> Result<Source, twig::Error> {
        let given = self.call("getSourceContext", &[template(name)])?;
        SourceObject::source(&given).ok_or_else(|| {
            let message = format!(
                "{}::getSourceContext(): Return value must be of type Twig\\Source, {} returned",
                self.0.class(),
                given.debug_type()
            );
            Thrown::new("TypeError", message, 0).into()
        })
    }

    fn get_cache_key(&self, name: &[u8]) -> Result<Vec<u8>, twig::Error> {
        let key = self.call("getCacheKey", &[template(name)])?;
        Ok(key.to_php_string().unwrap_or_default().as_bytes().to_vec())
    }

    fn is_fresh(&self, name: &[u8], time: i64) -> Result<bool, twig::Error> {
        let is_fresh = self.call("isFresh", &[template(name), time.into()])?;
        Ok(is_fresh.is_truthy())
    }

    fn exists(&self, name: &[u8]) -> bool {
        self.call("exists", &[template(name)])
            .is_ok_and(|exists| exists.is_truthy())
    }
}

/// The loader that the service `value` is; `None` when it is no loader.
///
/// # Errors
///
/// When a path of a `FilesystemLoader` is no longer a directory.
pub fn loader_of(value: &Value) -> Result<Option<Rc<dyn Loader>>, twig::Error> {
    if let Some(loader) = FilesystemLoaderObject::of(value) {
        return Ok(Some(Rc::new(ServiceFiles(loader))));
    }
    if let Some(loader) = ArrayLoaderObject::of(value) {
        return Ok(Some(loader.loader()));
    }
    if let Some(chain) = ChainLoaderObject::of(value) {
        return self::chain(&chain.loaders()).map(Some);
    }
    let own = value.as_object().filter(|object| {
        object.instance_of(LOADER_INTERFACE) || object.methods().iter().any(|m| m == METHODS[0])
    });
    Ok(own.map(|object| {
        let loader: Rc<dyn Loader> = Rc::new(OwnLoader(Object::clone(object)));
        loader
    }))
}

/// A chain of the loaders that are services.
pub(super) fn chain(loaders: &[Value]) -> Result<Rc<dyn Loader>, twig::Error> {
    let loaders: Result<Vec<_>, _> = loaders.iter().map(loader_of).collect();
    Ok(Rc::new(ChainLoader::new(loaders?.into_iter().flatten())))
}

/// The compiled templates of the array loaders in `value`.
pub(super) fn array_templates(value: &Value) -> Vec<CompiledEntry> {
    if let Some(loader) = ArrayLoaderObject::of(value) {
        return loader.template_loader().templates.to_vec();
    }
    let chain = ChainLoaderObject::of(value).map(|chain| chain.loaders());
    chain.iter().flatten().flat_map(array_templates).collect()
}

/// `$loader->$method(...$arguments)` of a method of `LoaderInterface`;
/// `None` for another method.
pub(super) fn call(
    loader: &dyn Loader,
    method: &str,
    arguments: &[Value],
) -> Option<Result<Value, twig::Error>> {
    let name = arguments.first().and_then(Value::to_php_string);
    let name = name.unwrap_or_default();
    let name = name.as_bytes();
    Some(match method.to_ascii_lowercase().as_str() {
        "getsourcecontext" => loader
            .get_source_context(name)
            .map(|source| SourceObject::value(&source)),
        "getcachekey" => loader
            .get_cache_key(name)
            .map(|key| PhpString::from(key).into()),
        "isfresh" => {
            let time = arguments.get(1).map_or(0, ops::to_int);
            loader.is_fresh(name, time).map(Value::from)
        }
        "exists" => Ok(loader.exists(name).into()),
        _ => return None,
    })
}
