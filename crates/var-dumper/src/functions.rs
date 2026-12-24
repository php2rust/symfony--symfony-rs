//! Port of symfony/var-dumper's Resources/functions/dump.php: the global
//! `dump()` function. `dd()` ends the PHP process (`exit(1)`), which a
//! library does not do here, so it is not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Resources/functions/dump.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use crate::caster::scalar_stub;
use crate::var_dumper;

/// `dump(...$vars)`: positional arguments have int keys, named ones
/// string keys. One positional argument is returned; several arguments
/// are returned as the array; a single named argument is returned.
///
/// # Errors
///
/// What the handler throws.
pub fn dump(vars: &PhpArray) -> Result<Value, Thrown> {
    if vars.is_empty() {
        var_dumper::dump(&Value::Object(scalar_stub::new(Value::from("🐛"))), None)?;
        return Ok(Value::Null);
    }

    let last = if vars.len() == 1 && vars.contains_key(&Key::Int(0)) {
        if let Some(var) = vars.get(&Key::Int(0)) {
            var_dumper::dump(var, None)?;
        }
        Some(Key::Int(0))
    } else {
        let mut last = None;
        for (k, v) in vars.iter() {
            let label = match k {
                Key::Int(i) => (1 + i).to_string(),
                Key::Str(s) => s.to_string_lossy().into_owned(),
            };
            var_dumper::dump(v, Some(&label))?;
            last = Some(k.clone());
        }
        last
    };

    if 1 < vars.len() {
        return Ok(Value::Array(vars.clone()));
    }

    Ok(last
        .and_then(|k| vars.get(&k).cloned())
        .unwrap_or(Value::Null))
}
