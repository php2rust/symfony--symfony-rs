//! Port of Symfony\Component\HttpClient\Internal\ArrayBodyCaster.php: the
//! values of an array body cast the same way for all clients and
//! decorators.
//!
//! PHP's `StreamableInterface` value is a response as a PHP object, a
//! [`ResponseValue`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-client Internal/ArrayBodyCaster.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::stream::Resource;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::exception::Result;
use crate::response::stream_wrapper::StreamWrapper;
use crate::shared::ResponseValue;

/// `$onStream`: called with each stream, including the ones made of a
/// response.
pub type OnStream<'a> = dyn FnMut(Resource) -> Result<Value> + 'a;

/// `cast($body, $onStream)`: objects become arrays of their properties or
/// strings, and streams what `on_stream` returns.
///
/// # Errors
///
/// What `on_stream` or a response's `toStream()` raises.
pub fn cast(body: &PhpArray, on_stream: &mut OnStream<'_>) -> Result<PhpArray> {
    body.iter()
        .map(|(key, value)| Ok((key.clone(), cast_value(value, on_stream)?)))
        .collect()
}

fn cast_value(value: &Value, on_stream: &mut OnStream<'_>) -> Result<Value> {
    let object = match value {
        Value::Array(children) => return cast(children, on_stream).map(Value::Array),
        Value::Resource(resource) => return on_stream(resource.clone()),
        Value::Object(object) => object,
        scalar => return Ok(scalar.clone()),
    };
    if let Some(stream) =
        ResponseValue::of(object).and_then(|response| Arc::clone(&response).to_stream(false))
    {
        return on_stream(StreamWrapper::into_resource(stream?));
    }
    let vars = object.properties();
    if !vars.is_empty() {
        return cast(&vars, on_stream).map(Value::Array);
    }
    Ok(object
        .to_php_string()
        .map_or_else(|| Value::Array(PhpArray::new()), Value::String))
}
