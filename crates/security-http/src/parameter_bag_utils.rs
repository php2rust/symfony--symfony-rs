//! Port of Symfony\Component\Security\Http\ParameterBagUtils.php: reads a
//! request parameter by a property path (`_target_path[value]`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http ParameterBagUtils.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_foundation::parameter_bag::ParameterBag;
use symfony_http_foundation::request::Request;
use symfony_http_kernel::exception::Throwable;
use symfony_property_access::PropertyAccess;
use symfony_property_access::property_accessor::{PropertyAccessor, PropertyAccessorInterface};

/// `self::$propertyAccessor`.
static PROPERTY_ACCESSOR: LazyLock<PropertyAccessor> =
    LazyLock::new(PropertyAccess::create_property_accessor);

const ACCESS_EXCEPTION: &str = "Symfony\\Component\\PropertyAccess\\Exception\\AccessException";
const UNEXPECTED_TYPE_EXCEPTION: &str =
    "Symfony\\Component\\PropertyAccess\\Exception\\UnexpectedTypeException";

/// `readPath($value, $path)`: `null` for a path that leads to nothing.
fn read_path(value: &Value, path: &str) -> Result<Value, Throwable> {
    // a scalar sent where the path expects a nested structure, e.g. "foo=1"
    // for "foo[bar]"
    if !matches!(value, Value::Array(_) | Value::Object(_)) {
        return Ok(Value::Null);
    }

    match PROPERTY_ACCESSOR.get_value(value, path.into()) {
        Ok(value) => Ok(value),
        Err(e) if e.is_a(ACCESS_EXCEPTION) || e.is_a(UNEXPECTED_TYPE_EXCEPTION) => Ok(Value::Null),
        Err(e) => Err(Arc::new(e)),
    }
}

fn key(path: &str) -> Key {
    Key::from_bytes(path.as_bytes())
}

/// `$array[$key] ?? null`.
fn item(array: &PhpArray, path: &str) -> Value {
    array.get(&key(path)).cloned().unwrap_or(Value::Null)
}

/// `getParameterBagValue($parameters, $path)`: a "parameter" value, or a
/// value inside one (`foo[bar]`).
///
/// # Errors
///
/// What the property accessor throws, an `AccessException` or an
/// `UnexpectedTypeException` aside.
pub fn get_parameter_bag_value(parameters: &PhpArray, path: &str) -> Result<Value, Throwable> {
    let Some(pos) = path.find('[') else {
        return Ok(item(parameters, path));
    };

    let value = item(parameters, &path[..pos]);
    if value.is_null() {
        return Ok(Value::Null);
    }

    read_path(&value, &path[pos..])
}

/// [`get_parameter_bag_value`] of a `ParameterBag`.
///
/// # Errors
///
/// See [`get_parameter_bag_value`].
pub fn get_bag_value(parameters: &ParameterBag, path: &str) -> Result<Value, Throwable> {
    get_parameter_bag_value(parameters.all(), path)
}

/// `$request->attributes->get($path) ?? $request->query->all()[$path] ??
/// (POST data unless the method is GET or HEAD)`.
fn request_value(request: &mut Request, path: &str) -> Result<Value, Throwable> {
    let attribute = request.attributes().get(path, Value::Null);
    if !attribute.is_null() {
        return Ok(attribute);
    }
    let query = item(request.query().all(), path);
    if !query.is_null() {
        return Ok(query);
    }
    let method = request.get_method().map_err(|e| Arc::new(e) as Throwable)?;
    if matches!(method.as_bytes(), b"GET" | b"HEAD") {
        return Ok(Value::Null);
    }
    Ok(item(request.request().all(), path))
}

/// `getRequestParameterValue($request, $path, $parameters)`: a request
/// "parameter" value (`parameters` first, then the attributes, the query
/// and the POST data), or a value inside one (`foo[bar]`).
///
/// # Errors
///
/// What the property accessor throws, an `AccessException` or an
/// `UnexpectedTypeException` aside.
pub fn get_request_parameter_value(
    request: &mut Request,
    path: &str,
    parameters: &PhpArray,
) -> Result<Value, Throwable> {
    let Some(pos) = path.find('[') else {
        let given = item(parameters, path);
        return if given.is_null() {
            request_value(request, path)
        } else {
            Ok(given)
        };
    };

    let root = &path[..pos];
    let given = item(parameters, root);
    let value = if given.is_null() {
        request_value(request, root)?
    } else {
        given.clone()
    };
    if value.is_null() {
        return Ok(Value::Null);
    }

    let mut value = read_path(&value, &path[pos..])?;
    if value.is_null() && !given.is_null() {
        let from_request = request_value(request, root)?;
        if !from_request.is_null() {
            value = read_path(&from_request, &path[pos..])?;
        }
    }
    Ok(value)
}
