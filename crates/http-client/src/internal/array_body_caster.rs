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
use php2rs_compatibility_tools::value::value::{Object, same_object};
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::exception::{Exception, Result};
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
/// What `on_stream` or a response's `toStream()` raises, or an
/// `InvalidArgumentException` for an object that contains itself.
pub fn cast(body: &PhpArray, on_stream: &mut OnStream<'_>) -> Result<PhpArray> {
    cast_array(body, on_stream, &mut Vec::new())
}

/// `cast($body, $onStream, $parents)`: `parents` are the objects that
/// contain `body`.
fn cast_array(
    body: &PhpArray,
    on_stream: &mut OnStream<'_>,
    parents: &mut Vec<Object>,
) -> Result<PhpArray> {
    body.iter()
        .map(|(key, value)| Ok((key.clone(), cast_value(value, on_stream, parents)?)))
        .collect()
}

fn cast_value(
    value: &Value,
    on_stream: &mut OnStream<'_>,
    parents: &mut Vec<Object>,
) -> Result<Value> {
    let object = match value {
        Value::Array(children) => {
            return cast_array(children, on_stream, parents).map(Value::Array);
        }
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
        if parents.iter().any(|parent| same_object(parent, object)) {
            return Err(Exception::invalid_argument(format!(
                "Circular reference to \"{}\" in the request body.",
                object.class()
            )));
        }
        parents.push(object.clone());
        let vars = cast_array(&vars, on_stream, parents)?;
        parents.pop();
        return Ok(Value::Array(vars));
    }
    Ok(object
        .to_php_string()
        .map_or_else(|| Value::Array(PhpArray::new()), Value::String))
}
