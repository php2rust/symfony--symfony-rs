//! `RecursiveArrayAccess::get()`: the value at a path of indices.
//!
//! Upstream: symfony/intl Data/Util/RecursiveArrayAccess.php

use php2rs_compatibility_tools::value::{Key, Value};

use crate::Error;

/// `RecursiveArrayAccess::get($array, $indices)`.
///
/// # Errors
///
/// `OutOfBoundsException` for the first index the value does not have.
pub fn get(array: &Value, indices: &[Key]) -> Result<Value, Error> {
    let mut current = array;
    for index in indices {
        if let Value::Array(a) = current
            && let Some(value) = a.get(index)
        {
            current = value;
            continue;
        }
        return Err(Error::OutOfBounds(format!(
            "The index \"{}\" does not exist.",
            String::from_utf8_lossy(&index.bytes())
        )));
    }
    Ok(current.clone())
}
