//! `ParameterBag::resolveValue()` for a bag that reads its parameters from
//! somewhere else, as `ContainerBag` reads them from its container.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection ParameterBag/ParameterBag.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use super::parameter_bag::{callback_string, escape_value, placeholder_at};
use crate::exception::{Error, Result};

/// `get($name)`, for a name of any bytes.
pub type Getter<'a> = dyn Fn(&[u8]) -> Result<Value> + 'a;

/// Replaces the placeholders with the parameters that `get` gives.
pub struct Resolver<'a> {
    pub get: &'a Getter<'a>,
    /// The parameters are resolved, so nothing is resolved in them.
    pub is_resolved: bool,
}

impl Resolver<'_> {
    /// `resolveValue($value, $resolving)`: placeholders in strings, and in
    /// array keys and values.
    pub fn resolve_value(&self, value: &Value, resolving: &[String]) -> Result<Value> {
        match value {
            Value::Array(array) => {
                let mut args = PhpArray::new();
                for (key, v) in array.iter() {
                    let resolved_key = match key {
                        Key::Str(s) => {
                            let resolved =
                                self.resolve_value(&Value::String(s.clone()), resolving)?;
                            let scalar_or_stringable = match &resolved {
                                Value::Bool(_)
                                | Value::Int(_)
                                | Value::Float(_)
                                | Value::String(_) => true,
                                Value::Object(o) => o.is_stringable(),
                                Value::Null | Value::Array(_) | Value::Resource(_) => false,
                            };
                            if !scalar_or_stringable {
                                return Err(Error::runtime(format!(
                                    "Array keys must be a scalar-value, but found key \"{}\" to resolve to type \"{}\".",
                                    s.to_string_lossy(),
                                    resolved.debug_type()
                                )));
                            }
                            match &resolved {
                                Value::Object(o) => {
                                    Key::from(o.to_php_string().unwrap_or_default())
                                }
                                other => Key::from_value(other).unwrap_or_else(|| key.clone()),
                            }
                        }
                        Key::Int(_) => key.clone(),
                    };
                    args.insert(resolved_key, self.resolve_value(v, resolving)?);
                }
                Ok(Value::Array(args))
            }
            Value::String(s) if !s.is_empty() && s.as_bytes().contains(&b'%') => {
                self.resolve_string(s, resolving)
            }
            other => Ok(other.clone()),
        }
    }

    /// `resolveString($value, $resolving)`.
    pub fn resolve_string(&self, value: &PhpString, resolving: &[String]) -> Result<Value> {
        let bytes = value.as_bytes();
        // `/^%([^%\s]+)%$/D`
        if let Some((name, len)) = placeholder_at(bytes)
            && len == bytes.len()
        {
            let key = String::from_utf8_lossy(name).into_owned();
            if resolving.contains(&key) {
                return Err(Error::parameter_circular_reference(resolving.to_vec()));
            }
            let mut resolving = resolving.to_vec();
            resolving.push(key);
            let found = (self.get)(name)?;
            return if self.is_resolved {
                Ok(escape_value(&found))
            } else {
                self.resolve_value(&found, &resolving)
            };
        }
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i..].starts_with(b"%%") {
                out.extend_from_slice(b"%%");
                i += 2;
                continue;
            }
            let Some((name, len)) = placeholder_at(&bytes[i..]) else {
                out.push(bytes[i]);
                i += 1;
                continue;
            };
            let key = String::from_utf8_lossy(name).into_owned();
            if resolving.contains(&key) {
                return Err(Error::parameter_circular_reference(resolving.to_vec()));
            }
            let resolved = (self.get)(name)?;
            let text = match &resolved {
                Value::String(s) => s.clone(),
                Value::Int(_) | Value::Float(_) => resolved.to_php_string().unwrap_or_default(),
                other => {
                    return Err(Error::runtime(format!(
                        "A string value must be composed of strings and/or numbers, but found parameter \"{key}\" of type \"{}\" inside string value \"{}\".",
                        other.debug_type(),
                        value.to_string_lossy()
                    )));
                }
            };
            let mut inner = resolving.to_vec();
            inner.push(key);
            let replacement = if self.is_resolved {
                escape_value(&Value::String(text))
            } else {
                self.resolve_string(&text, &inner)?
            };
            // preg_replace_callback() casts the callback's result to string.
            out.extend_from_slice(callback_string(&replacement).as_bytes());
            i += len;
        }
        Ok(Value::String(PhpString::from(out)))
    }
}
