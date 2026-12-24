//! Port of Symfony\Component\VarDumper\Caster\ResourceCaster.php: the
//! `:stream` caster. `castDba()` and `castProcess()` are not ported
//! (php-value has no dba or process resources).
//!
//! php-value has no stream contexts: `stream_context_get_params()` of a
//! stream is PHP's answer for a stream opened without one,
//! `['options' => []]`.
//!
//! Upstream: symfony/var-dumper Caster/ResourceCaster.php

use php2rs_compatibility_tools::value::stream::stream_get_meta_data;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use crate::caster::link_stub;
use crate::cloner::stub::Stub;

/// `castStream($stream, $a, $stub, $isNested)`.
///
/// # Errors
///
/// What `stream_get_meta_data()` throws for a value that is not a stream.
pub fn cast_stream(
    stream: &Value,
    a: PhpArray,
    stub: &mut Stub,
    is_nested: bool,
) -> Result<PhpArray, Thrown> {
    let Value::Resource(resource) = stream else {
        return Ok(a);
    };
    let mut out = stream_get_meta_data(resource)?;
    out.union(&cast_stream_context(stream, a, stub, is_nested));
    let uri = Key::from("uri");
    if let Some(Value::String(path)) = out.get(&uri).filter(|v| v.is_truthy()).cloned() {
        out.insert(uri, link_stub::new(path.as_bytes(), 0, None).to_value());
    }
    Ok(out)
}

/// `castStreamContext($stream, $a, $stub, $isNested)`:
/// `stream_context_get_params($stream)`, which is never empty.
pub fn cast_stream_context(
    _stream: &Value,
    _a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
) -> PhpArray {
    let mut params = PhpArray::new();
    params.insert("options", Value::Array(PhpArray::new()));
    params
}
