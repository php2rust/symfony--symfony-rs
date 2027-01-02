//! A resource as a PHP object, for PHP code that makes resources with
//! `new` and gives them to a [`ConfigCache`](crate::ConfigCache).
//! Not upstream's: PHP objects are their own handles.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::ops::to_int;
use php2rs_compatibility_tools::value::serialize::declare_class;
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use super::file_resource::{CLASS as FILE_RESOURCE_CLASS, FileResource};
use super::{ResourceInterface, SELF_CHECKING_RESOURCE_INTERFACE};
use crate::config_cache::RESOURCE_INTERFACE;

/// A resource in a PHP value.
pub struct ResourceObject(Arc<dyn ResourceInterface>);

impl fmt::Debug for ResourceObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ResourceObject({:?})", self.0)
    }
}

impl ResourceObject {
    /// The resource as a PHP value.
    pub fn value(resource: Arc<dyn ResourceInterface>) -> Value {
        Value::new_object(Self(resource))
    }

    /// `$value instanceof ResourceInterface`: the resource.
    pub fn of(value: &Value) -> Option<Arc<dyn ResourceInterface>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.0))
    }

    /// `new FileResource($resource)`.
    pub fn file(resource: &Value) -> Result<Value, Thrown> {
        let resource = resource.to_php_string().unwrap_or_default();
        let resource = FileResource::new(resource.as_bytes()).map_err(|error| error.to_thrown())?;
        Ok(Self::value(Arc::new(resource)))
    }

    /// Lets `unserialize()` make the file resources that a program stored.
    pub fn declare() {
        declare_class(
            FILE_RESOURCE_CLASS,
            Arc::new(|properties| {
                let resource = FileResource::from_serialized(&properties)
                    .map_err(|error| error.to_thrown())?;
                Ok(Arc::new(Self(Arc::new(resource))))
            }),
        );
    }
}

impl PhpObject for ResourceObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    /// No public property, as all the resources of the component.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn magic_serialize(&self) -> Option<PhpArray> {
        self.0.serialize().ok()
    }

    fn serialize_exception(&self) -> Option<Thrown> {
        self.0.serialize().err().map(|error| error.to_thrown())
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(ResourceInterface::to_string(self.0.as_ref()).into())
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let is_self_checking = self.0.as_self_checking().is_some();
        class.eq_ignore_ascii_case(self.0.class())
            || class.eq_ignore_ascii_case(RESOURCE_INTERFACE)
            || class.eq_ignore_ascii_case("Stringable")
            || (is_self_checking && class.eq_ignore_ascii_case(SELF_CHECKING_RESOURCE_INTERFACE))
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = vec!["__toString".to_owned()];
        if self.0.as_self_checking().is_some() {
            methods.push("isFresh".to_owned());
        }
        if self.file_resource().is_some() {
            methods.push("getResource".to_owned());
        }
        methods
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "__tostring" => self.to_php_string().map(|text| Ok(Value::String(text))),
            "isfresh" => {
                let timestamp = arguments.first().map_or(0, to_int);
                let fresh = self.0.as_self_checking()?.is_fresh(timestamp);
                Some(fresh.map(Value::from).map_err(|error| error.to_thrown()))
            }
            "getresource" => {
                let resource = self.file_resource()?.get_resource();
                Some(Ok(Value::String(resource.into())))
            }
            _ => None,
        }
    }
}

impl ResourceObject {
    fn file_resource(&self) -> Option<&FileResource> {
        self.0.as_any()?.downcast_ref()
    }
}
