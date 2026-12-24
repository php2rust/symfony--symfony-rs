//! Port of Symfony\Component\VarDumper\Caster\PdoCaster.php: a `PDO`'s
//! attributes (as `ConstStub`s where they have names), its transaction
//! state and last error, and a `PDOStatement`'s last error. The methods
//! are called as PHP methods ([`crate::ext::pdo`] has a `PDO` with the
//! `sqlite` feature).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Caster/PdoCaster.php

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value};

use super::caster::Caster;
use super::{args_stub, class_stub, const_stub, enum_stub};
use crate::cloner::stub::Stub;

/// `PDO::ATTR_ERRMODE`.
const ATTR_ERRMODE: i64 = 3;
/// `PDO::ERRMODE_EXCEPTION`.
const ERRMODE_EXCEPTION: i64 = 2;

/// An attribute's name, its `PDO::ATTR_*` value, and the names of its
/// values.
type Attribute = (&'static str, i64, &'static [(i64, &'static str)]);

/// `PDO_ATTRIBUTES`: the attribute, its `PDO::ATTR_*` value, and the names
/// of its values.
const PDO_ATTRIBUTES: &[Attribute] = &[
    ("CASE", 8, &[(2, "LOWER"), (0, "NATURAL"), (1, "UPPER")]),
    (
        "ERRMODE",
        3,
        &[(0, "SILENT"), (1, "WARNING"), (2, "EXCEPTION")],
    ),
    ("TIMEOUT", 2, &[]),
    ("PREFETCH", 1, &[]),
    ("AUTOCOMMIT", 0, &[]),
    ("PERSISTENT", 12, &[]),
    ("DRIVER_NAME", 16, &[]),
    ("SERVER_INFO", 6, &[]),
    (
        "ORACLE_NULLS",
        11,
        &[(0, "NATURAL"), (1, "EMPTY_STRING"), (2, "TO_STRING")],
    ),
    ("CLIENT_VERSION", 5, &[]),
    ("SERVER_VERSION", 4, &[]),
    ("STATEMENT_CLASS", 13, &[]),
    ("EMULATE_PREPARES", 20, &[]),
    ("CONNECTION_STATUS", 7, &[]),
    ("STRINGIFY_FETCHES", 17, &[]),
    (
        "DEFAULT_FETCH_MODE",
        19,
        &[
            (2, "ASSOC"),
            (4, "BOTH"),
            (1, "LAZY"),
            (3, "NUM"),
            (5, "OBJ"),
        ],
    ),
];

fn call(c: &Object, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    c.call_method(method, arguments)
        .unwrap_or_else(|| Ok(Value::Null))
}

/// `isset($a[1], $a[2])` of an `errorInfo()`.
fn has_error(info: &Value) -> bool {
    let Value::Array(info) = info else {
        return false;
    };
    [1, 2]
        .iter()
        .all(|k| info.get(&Key::Int(*k)).is_some_and(|v| !v.is_null()))
}

/// `castPdo()`.
///
/// # Errors
///
/// What `getAttribute(ATTR_ERRMODE)`, `setAttribute()`, `errorInfo()` or
/// `inTransaction()` threw (other attributes that throw are left out).
pub fn cast_pdo(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let Some(c) = c.as_object() else {
        return Ok(a);
    };
    let mut attr = PhpArray::new();
    let errmode = call(c, "getAttribute", &[Value::Int(ATTR_ERRMODE)])?;
    call(
        c,
        "setAttribute",
        &[Value::Int(ATTR_ERRMODE), Value::Int(ERRMODE_EXCEPTION)],
    )?;

    for (name, id, names) in PDO_ATTRIBUTES {
        let value = if *name == "ERRMODE" {
            Ok(errmode.clone())
        } else {
            call(c, "getAttribute", &[Value::Int(*id)])
        };
        // catch (\Exception)
        let Ok(value) = value else { continue };
        let named = match &value {
            Value::Int(v) => names.iter().find(|(n, _)| n == v).map(|(_, s)| *s),
            _ => None,
        };
        let value = match named {
            Some(label) => const_stub::new(label, Some(value)).to_value(),
            None => value,
        };
        attr.insert(*name, value);
    }
    if let Some(Value::Array(mut class)) = attr.get(&Key::from("STATEMENT_CLASS")).cloned()
        && class.get(&Key::Int(1)).is_some()
    {
        let name = class
            .get(&Key::Int(0))
            .map_or_default(|v| String::from_utf8_lossy(crate::string(v).as_bytes()).into_owned());
        if let Some(Value::Array(args)) = class.get(&Key::Int(1)).cloned()
            && !args.is_empty()
        {
            class.insert(
                1,
                args_stub::new(&args, "__construct", Some(&name)).to_value(),
            );
        }
        class.insert(0, class_stub::new(&name).to_value());
        attr.insert("STATEMENT_CLASS", Value::Array(class));
    }

    let prefix = Caster::PREFIX_VIRTUAL;
    let in_transaction = format!("{prefix}inTransaction");
    let error_info = format!("{prefix}errorInfo");
    let attributes = format!("{prefix}attributes");
    // $a += [...]
    if a.get(&Key::from(in_transaction.as_str())).is_none() {
        a.insert(
            in_transaction.as_str(),
            Value::Bool(
                c.methods()
                    .iter()
                    .any(|m| m.eq_ignore_ascii_case("inTransaction")),
            ),
        );
    }
    if a.get(&Key::from(error_info.as_str())).is_none() {
        a.insert(error_info.as_str(), call(c, "errorInfo", &[])?);
    }
    if a.get(&Key::from(attributes.as_str())).is_none() {
        a.insert(attributes.as_str(), enum_stub::new(attr, true).to_value());
    }

    if a.get(&Key::from(in_transaction.as_str()))
        .is_some_and(Value::is_truthy)
    {
        a.insert(in_transaction.as_str(), call(c, "inTransaction", &[])?);
    } else {
        a.remove(&Key::from(in_transaction.as_str()));
    }
    if !a
        .get(&Key::from(error_info.as_str()))
        .is_some_and(has_error)
    {
        a.remove(&Key::from(error_info.as_str()));
    }

    call(c, "setAttribute", &[Value::Int(ATTR_ERRMODE), errmode])?;
    Ok(a)
}

/// `castPdoStatement()`.
///
/// # Errors
///
/// What `errorInfo()` threw.
pub fn cast_pdo_statement(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let Some(c) = c.as_object() else {
        return Ok(a);
    };
    let key = format!("{}errorInfo", Caster::PREFIX_VIRTUAL);
    let info = call(c, "errorInfo", &[])?;
    if has_error(&info) {
        a.insert(key.as_str(), info);
    } else {
        a.remove(&Key::from(key.as_str()));
    }
    Ok(a)
}
