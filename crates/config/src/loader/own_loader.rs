//! A loader that an application wrote: a PHP object whose class implements
//! `LoaderInterface`, as a [`LoaderInterface`] that calls its methods. Not
//! upstream's: PHP calls the object itself.
//!
//! Upstream: none

use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{Object, Value};

use super::loader_object::LOADER_INTERFACE;
use super::{LoaderInterface, LoaderResolverInterface, LoaderResolverObject};
use crate::{Class, Error};

/// The loader of an application.
pub(super) struct OwnLoader {
    object: Object,
    /// What `supports()` threw: [`LoaderInterface::supports`] has no error,
    /// so the loader says yes and `load()` throws it.
    refused: Mutex<Option<Error>>,
}

impl OwnLoader {
    /// `$value instanceof LoaderInterface`: the loader that calls it.
    pub(super) fn of(value: &Value) -> Option<Arc<dyn LoaderInterface>> {
        let object = value.as_object()?;
        if !object.instance_of(LOADER_INTERFACE) {
            return None;
        }
        Some(Arc::new(Self {
            object: Arc::clone(object),
            refused: Mutex::new(None),
        }))
    }

    /// The object that `loader` calls, when an application wrote it.
    pub(super) fn object(loader: &Arc<dyn LoaderInterface>) -> Option<Value> {
        let own = Arc::clone(loader).into_any()?.downcast::<Self>().ok()?;
        Some(Value::Object(Arc::clone(&own.object)))
    }

    fn call(&self, method: &str, arguments: &[Value]) -> Result<Value, Error> {
        self.object
            .call_method(method, arguments)
            .unwrap_or_else(|| {
                let class = self.object.class();
                let message = format!("Call to undefined method {class}::{method}()");
                Err(Thrown::new("Error", message, 0))
            })
            .map_err(|thrown| Error::from_thrown(&thrown))
    }
}

/// `$resource, $type`.
fn arguments(resource: &Value, r#type: Option<&[u8]>) -> [Value; 2] {
    let r#type = r#type.map_or(Value::Null, |t| Value::string(t.to_vec()));
    [resource.clone(), r#type]
}

impl LoaderInterface for OwnLoader {
    fn class(&self) -> &str {
        self.object.class()
    }

    fn load(&self, resource: &Value, r#type: Option<&[u8]>) -> Result<Value, Error> {
        let refused = self
            .refused
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        match refused {
            Some(error) => Err(error),
            None => self.call("load", &arguments(resource, r#type)),
        }
    }

    fn supports(&self, resource: &Value, r#type: Option<&[u8]>) -> bool {
        let answer = self.call("supports", &arguments(resource, r#type));
        let mut refused = self.refused.lock().unwrap_or_else(PoisonError::into_inner);
        match answer {
            Ok(answer) => {
                *refused = None;
                answer.is_truthy()
            }
            Err(error) => {
                *refused = Some(error);
                true
            }
        }
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, Error> {
        let resolver = self.call("getResolver", &[])?;
        LoaderResolverObject::of(&resolver)
            .ok_or_else(|| Error::new(Class::Logic, "Cannot get a resolver if none was set."))
    }

    fn set_resolver(&self, resolver: Arc<dyn LoaderResolverInterface>) {
        // the method of `LoaderInterface` keeps the resolver and throws nothing
        let _ = self.call(
            "setResolver",
            &[LoaderResolverObject::of_resolver(resolver)],
        );
    }

    fn other_holders(&self) -> usize {
        Arc::strong_count(&self.object) - 1
    }

    fn into_any(self: Arc<Self>) -> Option<Arc<dyn Any + Send + Sync>> {
        Some(self)
    }
}
