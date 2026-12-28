//! Port of Symfony\Component\VarExporter\Instantiator.php: makes an object
//! without its constructor and writes its properties
//! ([`crate::deep_clone::instantiate`], [`crate::deep_clone::hydrate`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-exporter Instantiator.php

use php2rs_compatibility_tools::value::value::Object;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::deep_clone;
use crate::exception::Exception;
use crate::hydrator::{hydrate_spl, merge_scoped};

/// `final class Instantiator` (deprecated upstream since 8.1).
#[derive(Debug, Clone, Copy)]
pub struct Instantiator;

impl Instantiator {
    /// `Instantiator::instantiate($class, $mangledVars, $scopedVars)`.
    ///
    /// # Errors
    ///
    /// `ClassNotFoundException`, `NotInstantiableTypeException`, or what
    /// writing a property throws.
    pub fn instantiate(
        class: &str,
        mangled_vars: &PhpArray,
        scoped_vars: &[(&str, PhpArray)],
    ) -> Result<Object, Exception> {
        let mut vars = merge_scoped(class, mangled_vars, scoped_vars);
        let spl_state = match vars.get(&Key::from("\0")).cloned() {
            Some(Value::Array(state)) => {
                vars.remove(&Key::from("\0"));
                Some(state)
            }
            _ => None,
        };
        let instance = deep_clone::instantiate(class)?;
        deep_clone::hydrate(&instance, &vars)?;
        if let Some(state) = spl_state {
            hydrate_spl(&instance, &state)?;
        }
        Ok(instance)
    }
}
