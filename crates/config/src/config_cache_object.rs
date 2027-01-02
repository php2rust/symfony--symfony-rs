//! `new ConfigCache($file, $debug)` as a PHP object, for PHP code that
//! keeps its own cache files. Not upstream's: PHP objects are their own
//! handles.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::config_cache::{
    CONFIG_CACHE_CLASS, ConfigCache, ConfigCacheInterface, RESOURCE_CHECKER_CONFIG_CACHE_CLASS,
    argument_type,
};
use crate::resource::{ResourceInterface, ResourceObject};
use crate::{Class, Error};

/// `Symfony\Component\Config\ConfigCacheInterface`.
pub const CONFIG_CACHE_INTERFACE: &str = "Symfony\\Component\\Config\\ConfigCacheInterface";

/// A cache in a PHP value.
pub struct ConfigCacheObject(Mutex<ConfigCache>);

impl fmt::Debug for ConfigCacheObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ConfigCacheObject({:?})", self.0)
    }
}

impl ConfigCacheObject {
    /// The cache as a PHP value.
    pub fn value(cache: ConfigCache) -> Value {
        Value::new_object(Self(Mutex::new(cache)))
    }

    /// `new ConfigCache($file, $debug, $metaFile, $skippedResourceTypes)`.
    pub fn construct(arguments: &[Value]) -> Value {
        let text = |index: usize| {
            let value = arguments.get(index).filter(|value| !value.is_null());
            value.and_then(Value::to_php_string)
        };
        let file = text(0).unwrap_or_default();
        let debug = arguments.get(1).is_some_and(Value::is_truthy);
        let meta_file = text(2);
        let skipped = arguments.get(3).and_then(Value::as_array).map(|types| {
            let types = types.values().filter_map(Value::to_php_string);
            types.map(|name| name.to_string()).collect::<Vec<_>>()
        });
        let skipped = skipped
            .as_ref()
            .map(|types| types.iter().map(String::as_str).collect::<Vec<_>>());
        Self::value(ConfigCache::new(
            file.as_bytes(),
            debug,
            meta_file.as_ref().map(PhpString::as_bytes),
            skipped.as_deref(),
        ))
    }
}

/// The resources of `write($content, $metadata)`; `None` for null.
fn resources(metadata: &Value) -> Result<Option<Vec<Arc<dyn ResourceInterface>>>, Error> {
    let Value::Array(metadata) = metadata else {
        return Ok(None);
    };
    let resources = metadata.values().map(|resource| {
        ResourceObject::of(resource).ok_or_else(|| {
            let given = argument_type(resource);
            let message =
                format!("A resource of a cache must be one of the component, {given} given");
            Error::new(Class::TypeError, message)
        })
    });
    resources.collect::<Result<_, _>>().map(Some)
}

impl PhpObject for ConfigCacheObject {
    fn class(&self) -> &'static str {
        CONFIG_CACHE_CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            CONFIG_CACHE_CLASS,
            RESOURCE_CHECKER_CONFIG_CACHE_CLASS,
            CONFIG_CACHE_INTERFACE,
        ]
        .iter()
        .any(|known| class.trim_start_matches('\\').eq_ignore_ascii_case(known))
    }

    fn methods(&self) -> Vec<String> {
        ["getPath", "isFresh", "write"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let mut cache = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let result = match name.to_ascii_lowercase().as_str() {
            "getpath" => Ok(Value::String(cache.get_path().into())),
            "isfresh" => cache.is_fresh().map(Value::from),
            "write" => {
                let content = arguments.first().and_then(Value::to_php_string);
                let content = content.unwrap_or_default();
                resources(arguments.get(1).unwrap_or(&Value::Null))
                    .and_then(|resources| cache.write(content.as_bytes(), resources.as_deref()))
                    .map(|()| Value::Null)
            }
            _ => return None,
        };
        Some(result.map_err(|error| error.to_thrown()))
    }
}
