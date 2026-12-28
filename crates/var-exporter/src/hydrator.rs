//! Port of Symfony\Component\VarExporter\Hydrator.php and
//! Internal/Hydrator.php: writes properties of an object whatever their
//! visibility, through [`crate::deep_clone::hydrate`]. The legacy
//! `Internal\Hydrator::hydrate()`, which code exported before 8.1 calls,
//! throws [`legacy_hydrate`]'s `LogicException`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-exporter Hydrator.php Internal/Hydrator.php

use php2rs_compatibility_tools::value::value::Object;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::exception::Exception;
use crate::{deep_clone, internal_classes};

/// `final class Hydrator`.
#[derive(Debug, Clone, Copy)]
pub struct Hydrator;

/// Adds the properties of `scoped_vars` (by scope) to `mangled_vars`:
/// a property of the object's own scope (or `stdClass`) by its name, the
/// others as `"\0Scope\0name"`.
pub(crate) fn merge_scoped(
    class: &str,
    mangled_vars: &PhpArray,
    scoped_vars: &[(&str, PhpArray)],
) -> PhpArray {
    let mut vars = mangled_vars.clone();
    for (scope, properties) in scoped_vars {
        let is_own_scope = *scope == class || *scope == "stdClass";
        for (name, value) in properties.iter() {
            let key = if is_own_scope {
                name.clone()
            } else {
                let mut mangled = format!("\0{scope}\0").into_bytes();
                mangled.extend_from_slice(&name.bytes());
                Key::from_bytes(&mangled)
            };
            vars.insert(key, value.clone());
        }
    }
    vars
}

/// Fills a `SplObjectStorage`, `ArrayObject` or `ArrayIterator` from the
/// `"\0"` key's state: `[object, info, ...]`, or `[storage, flags]`.
pub(crate) fn hydrate_spl(instance: &Object, state: &PhpArray) -> Result<(), Exception> {
    if instance.instance_of("SplObjectStorage") || instance.class() == "SplObjectStorage" {
        internal_classes::fill_object_storage(instance, state)?;
    } else if ["ArrayObject", "ArrayIterator"]
        .iter()
        .any(|c| instance.class() == *c || instance.instance_of(c))
    {
        let mut data = PhpArray::new();
        data.insert(0, state.get(&Key::Int(1)).cloned().unwrap_or(Value::Int(0)));
        data.insert(
            1,
            state
                .get(&Key::Int(0))
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new())),
        );
        internal_classes::fill_array_like(instance, &data)?;
    }
    Ok(())
}

impl Hydrator {
    /// `Hydrator::hydrate($instance, $mangledVars, $scopedVars)`.
    ///
    /// # Errors
    ///
    /// The `\ValueError` of a malformed key, the `\Error` of a `readonly`
    /// property written twice.
    pub fn hydrate(
        instance: &Object,
        mangled_vars: &PhpArray,
        scoped_vars: &[(&str, PhpArray)],
    ) -> Result<(), Exception> {
        let mut vars = merge_scoped(instance.class(), mangled_vars, scoped_vars);
        if let Some(Value::Array(state)) = vars.get(&Key::from("\0")).cloned() {
            vars.remove(&Key::from("\0"));
            hydrate_spl(instance, &state)?;
        }
        Ok(deep_clone::hydrate(instance, &vars)?)
    }
}

/// `Internal\Hydrator::hydrate()`.
///
/// # Errors
///
/// Always: code exported before 8.1 must be generated again.
pub fn legacy_hydrate() -> Result<(), Exception> {
    Err(Exception::Logic(
        "Code exported by symfony/var-exporter < 8.1 cannot be loaded anymore and must be regenerated."
            .to_owned(),
    ))
}
