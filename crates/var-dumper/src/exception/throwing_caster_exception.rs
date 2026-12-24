//! Port of Symfony\Component\VarDumper\Exception\ThrowingCasterException.php:
//! what a dump shows in place of a caster that threw.
//!
//! The object has the `\Exception` properties a dump shows (`message`,
//! `code`, and `previous` as the class and message of the caster's
//! exception); the trace, file and line PHP adds do not exist here.
//!
//! Upstream: symfony/var-dumper Exception/ThrowingCasterException.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, PropertyInfo, PropertyStore, Visibility,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

/// The class name.
pub const CLASS: &str = "Symfony\\Component\\VarDumper\\Exception\\ThrowingCasterException";

/// A `ThrowingCasterException`.
#[derive(Debug)]
pub struct ThrowingCasterException {
    previous: Thrown,
    properties: PropertyStore,
}

impl ThrowingCasterException {
    /// `new ThrowingCasterException($prev)`.
    pub fn new(prev: &Thrown) -> Self {
        let message = format!(
            "Unexpected {} thrown from a caster: {}",
            prev.class,
            String::from_utf8_lossy(prev.message.as_bytes())
        );
        let mut values = PhpArray::new();
        values.insert("message", Value::from(message));
        values.insert("code", Value::Int(0));
        Self {
            previous: prev.clone(),
            properties: PropertyStore::from_array(values),
        }
    }

    /// `getPrevious()`.
    pub const fn get_previous(&self) -> &Thrown {
        &self.previous
    }
}

/// The exception as a value.
pub fn new(prev: &Thrown) -> Value {
    Value::new_object(ThrowingCasterException::new(prev))
}

impl PhpObject for ThrowingCasterException {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        ["Exception", "Throwable", "Stringable"]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        static INFO: LazyLock<ClassInfo> = LazyLock::new(|| {
            let protected = |name: &str| {
                let mut p = PropertyInfo::new(name);
                "Exception".clone_into(&mut p.class);
                p.visibility = Visibility::Protected;
                p
            };
            ClassInfo::new(CLASS)
                .extends_name("Exception")
                .implements("Throwable")
                .implements("Stringable")
                .property(protected("message"))
                .property(protected("code"))
        });
        Some(&INFO)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.properties)
    }
}
