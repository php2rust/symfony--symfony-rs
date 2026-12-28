//! The object mapper as `HttpKernel`'s `#[Serialize(map: ...)]` calls it.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, Value};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::serialize_controller_result_attribute_listener::ResultMapper;

use crate::object_mapper_interface::{ObjectMapperInterface, Target};

/// An object mapper for `SerializeControllerResultAttributeListener`.
#[derive(Clone)]
pub struct ResultMapperAdapter(pub Arc<dyn ObjectMapperInterface>);

impl ResultMapper for ResultMapperAdapter {
    fn map(&self, source: &Object, target: &str) -> Result<Value, Throwable> {
        self.0
            .map(source, Target::Class(target.to_owned()))
            .map(Value::Object)
            .map_err(|e| Arc::new(e.into_thrown()) as Throwable)
    }
}
