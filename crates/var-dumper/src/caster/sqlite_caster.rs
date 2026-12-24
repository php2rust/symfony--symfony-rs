//! Port of Symfony\Component\VarDumper\Caster\SqliteCaster.php: the
//! column names of an `SQLite3Result` (`numColumns()` and
//! `columnName()`, called as PHP methods; [`crate::ext::sqlite3`] has one
//! with the `sqlite` feature).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Caster/SqliteCaster.php

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::caster::Caster;
use crate::cloner::stub::Stub;

/// `castSqlite3Result()`.
///
/// # Errors
///
/// What the methods threw.
pub fn cast_sqlite3_result(
    result: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let Some(result) = result.as_object() else {
        return Ok(a);
    };
    let num_columns = result
        .call_method("numColumns", &[])
        .transpose()?
        .map_or(0, |v| php_value::ops::to_int(&v));
    let key = format!("{}columnNames", Caster::PREFIX_VIRTUAL);
    for i in 0..num_columns {
        let name = result
            .call_method("columnName", &[Value::Int(i)])
            .transpose()?
            .unwrap_or_default();
        let mut names = match a.get(&key.as_str().into()) {
            Some(Value::Array(names)) => names.clone(),
            _ => PhpArray::new(),
        };
        names.insert(i, name);
        a.insert(key.as_str(), Value::Array(names));
    }
    Ok(a)
}
