//! A loader as a PHP object value, as a container holds it (the
//! `translation.loader.*` services that the `FrameworkBundle` translator gets
//! from its container).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use super::LoaderInterface;
use crate::exception::{Class, Error};
use crate::message_catalogue::MessageCatalogue;
use crate::message_catalogue_object::MessageCatalogueObject;

/// The class `instanceof` answers for.
const LOADER_INTERFACE: &str = "Symfony\\Component\\Translation\\Loader\\LoaderInterface";

/// A [`LoaderInterface`] held as a PHP object.
pub struct LoaderObject {
    class: String,
    loader: Arc<dyn LoaderInterface>,
}

impl std::fmt::Debug for LoaderObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoaderObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl LoaderObject {
    /// The loader as a value of class `class`.
    pub fn value(class: &str, loader: Arc<dyn LoaderInterface>) -> Value {
        Value::Object(Arc::new(Self {
            class: class.to_owned(),
            loader,
        }))
    }

    /// The loader a value holds, or one that calls `load()` on any other
    /// `LoaderInterface` object (an application's loader).
    pub fn of(value: &Value) -> Option<Arc<dyn LoaderInterface>> {
        let Value::Object(object) = value else {
            return None;
        };
        let any: Arc<dyn std::any::Any + Send + Sync> = Object::clone(object);
        if let Ok(loader) = any.downcast::<Self>() {
            return Some(Arc::clone(&loader.loader));
        }
        object
            .instance_of(LOADER_INTERFACE)
            .then(|| Arc::new(CallingLoader(Object::clone(object))) as Arc<dyn LoaderInterface>)
    }
}

impl PhpObject for LoaderObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class) || class.eq_ignore_ascii_case(LOADER_INTERFACE)
    }

    fn methods(&self) -> Vec<String> {
        vec!["load".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("load").then(|| {
            let text = |i: usize, default: &str| match arguments.get(i) {
                Some(value) => value.to_php_string().unwrap_or_default(),
                None => default.into(),
            };
            self.loader
                .load_value(
                    arguments.first().unwrap_or(&Value::Null),
                    text(1, "").as_bytes(),
                    text(2, "messages").as_bytes(),
                )
                .map(MessageCatalogueObject::value)
                .map_err(|e| Thrown::new(e.class().name(), e.get_message(), e.get_code()))
        })
    }
}

/// A loader that is another PHP object, called by name.
struct CallingLoader(Object);

impl LoaderInterface for CallingLoader {
    fn load(
        &self,
        resource: &[u8],
        locale: &[u8],
        domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        self.load_value(&Value::String(resource.into()), locale, domain)
    }

    fn load_value(
        &self,
        resource: &Value,
        locale: &[u8],
        domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        let arguments = [
            resource.clone(),
            Value::String(locale.into()),
            Value::String(domain.into()),
        ];
        let class = self.0.class();
        let given = self
            .0
            .call_method("load", &arguments)
            .ok_or_else(|| {
                Error::new(
                    Class::PhpError,
                    format!("Call to undefined method {class}::load()"),
                )
            })?
            .map_err(|thrown| Error::from_thrown(&thrown))?;
        MessageCatalogueObject::of(&given).ok_or_else(|| {
            Error::new(
                Class::TypeError,
                format!(
                    "{class}::load(): Return value must be of type Symfony\\Component\\Translation\\MessageCatalogue, {} returned",
                    given.debug_type()
                ),
            )
        })
    }
}
