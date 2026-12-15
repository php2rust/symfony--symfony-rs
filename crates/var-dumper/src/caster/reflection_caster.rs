//! Part of a port of Symfony\Component\VarDumper\Caster\ReflectionCaster.php:
//! `castClosure()` (with what it uses of `castFunctionAbstract()` and
//! `getSignature()`) for the closures of [`reflection::ClosureObject`].
//!
//! A closure here is anonymous and has neither `$this` nor `use`
//! variables nor attributes; the other `Reflection*` casters are not
//! ported. Any other `\Closure` value keeps the empty cast of
//! `Caster::castObject()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Caster/ReflectionCaster.php

use php_value::{PhpArray, Value};

use super::caster::Caster;
use super::exception_caster::signature;
use super::{class_stub, link_stub};
use crate::cloner::stub::Stub;
use crate::reflection::ClosureObject;

/// `ReflectionCaster::castClosure()`. `a` is returned as it is for a
/// value that is not a [`ClosureObject`].
pub fn cast_closure(c: &Value, mut a: PhpArray, stub: &mut Stub, filter: i64) -> PhpArray {
    let Some(closure) = c
        .as_object()
        .and_then(|o| o.downcast_ref::<ClosureObject>())
    else {
        return a;
    };
    let prefix = Caster::PREFIX_VIRTUAL;
    let function = &closure.function;

    // castFunctionAbstract(): returnsReference, returnType, class
    if function.info.returns_reference {
        a.insert(
            format!("{prefix}returnsReference").as_str(),
            Value::Bool(true),
        );
    }
    if let Some(ty) = &function.info.return_type {
        let name = ty.name().map_or_else(|| ty.to_string(), str::to_owned);
        let shown = if ty.name().is_some() && ty.allows_null() && name != "mixed" && name != "null"
        {
            format!("?{name}")
        } else {
            name
        };
        a.insert(
            format!("{prefix}returnType").as_str(),
            class_stub::new(&shown).to_value(),
        );
    }
    if let Some(class) = &closure.called_class {
        a.insert(
            format!("{prefix}class").as_str(),
            class_stub::new(class).to_value(),
        );
    }

    // $stub->class .= self::getSignature($a);
    let class = stub
        .class
        .to_php_string()
        .map_or_default(|c| c.to_string_lossy().into_owned());
    stub.class = Value::from(format!("{class}{}", signature(function)).as_str());

    let location = function.location.as_ref();
    if let Some(location) = location {
        stub.attr.insert(
            "file",
            Value::from(String::from_utf8_lossy(&location.file).as_ref()),
        );
        stub.attr.insert("line", Value::Int(location.line));
    }

    if filter & Caster::EXCLUDE_VERBOSE != 0 {
        stub.cut += i64::from(location.is_some()) * 2 + i64::try_from(a.len()).unwrap_or(0);

        return PhpArray::new();
    }

    if let Some(location) = location {
        a.insert(
            format!("{prefix}file").as_str(),
            link_stub::new(&location.file, location.line, None).to_value(),
        );
        a.insert(
            format!("{prefix}line").as_str(),
            Value::from(format!("{} to {}", location.line, closure.end_line).as_str()),
        );
    }

    a
}
