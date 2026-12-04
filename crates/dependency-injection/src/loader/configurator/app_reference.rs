//! Port of AppReference.php: `App::config([...])`, which adds the
//! `_defaults` of autowired and autoconfigured services to an array
//! configuration.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/AppReference.php

use php_value::{Key, PhpArray, Value};

/// `AppReference` (and its alias `App`).
pub struct AppReference;

impl AppReference {
    /// `AppReference::config($config)`.
    pub fn config(mut config: PhpArray) -> PhpArray {
        let mut defaults_inner = PhpArray::new();
        defaults_inner.insert("autowire", Value::Bool(true));
        defaults_inner.insert("autoconfigure", Value::Bool(true));
        let mut defaults = PhpArray::new();
        defaults.insert("_defaults", Value::Array(defaults_inner));

        let services = Key::from("services");
        if let Some(Value::Array(s)) = config.get(&services) {
            let merged = array_replace_recursive(&defaults, s);
            config.insert(services.clone(), Value::Array(merged));
        }

        let keys: Vec<Key> = config.keys().cloned().collect();
        for key in keys {
            let is_when = matches!(&key, Key::Str(s) if s.as_bytes().starts_with(b"when@"));
            if !is_when {
                continue;
            }
            let Some(Value::Array(value)) = config.get(&key).cloned() else {
                continue;
            };
            if let Some(Value::Array(s)) = value.get(&services) {
                let merged = array_replace_recursive(&defaults, s);
                let mut value = value.clone();
                value.insert(services.clone(), Value::Array(merged));
                config.insert(key, Value::Array(value));
            }
        }

        config
    }
}

/// `array_replace_recursive($base, $replacement)`.
pub(crate) fn array_replace_recursive(base: &PhpArray, replacement: &PhpArray) -> PhpArray {
    let mut out = base.clone();
    for (k, v) in replacement.iter() {
        let merged = match (out.get(k), v) {
            (Some(Value::Array(a)), Value::Array(b)) => Value::Array(array_replace_recursive(a, b)),
            _ => v.clone(),
        };
        out.insert(k.clone(), merged);
    }
    out
}
