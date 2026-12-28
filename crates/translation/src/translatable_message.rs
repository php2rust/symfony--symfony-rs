//! Port of Symfony\Component\Translation\TranslatableMessage.php: a
//! message, its parameters and its domain, translated later.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation TranslatableMessage.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_translation_contracts::translatable_object::call_trans;
use symfony_translation_contracts::{TranslatableInterface, TranslatorInterface};

/// `Symfony\Component\Translation\TranslatableMessage`.
pub const CLASS: &str = "Symfony\\Component\\Translation\\TranslatableMessage";

/// `TranslatableMessage`.
#[derive(Debug, Clone, PartialEq)]
pub struct TranslatableMessage {
    message: PhpString,
    parameters: PhpArray,
    domain: Option<String>,
}

impl TranslatableMessage {
    /// `new TranslatableMessage($message, $parameters, $domain)`.
    #[must_use]
    pub fn new(message: impl Into<PhpString>, parameters: PhpArray, domain: Option<&str>) -> Self {
        Self {
            message: message.into(),
            parameters,
            domain: domain.map(str::to_owned),
        }
    }

    /// The message as a value (a PHP object).
    #[must_use]
    pub fn value(self) -> Value {
        Value::Object(Arc::new(self))
    }

    /// The message a value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<Self>> {
        let Value::Object(object) = value else {
            return None;
        };
        let any: Arc<dyn std::any::Any + Send + Sync> = Object::clone(object);
        any.downcast::<Self>().ok()
    }

    /// `getMessage()`.
    #[must_use]
    pub const fn get_message(&self) -> &PhpString {
        &self.message
    }

    /// `getParameters()`.
    #[must_use]
    pub const fn get_parameters(&self) -> &PhpArray {
        &self.parameters
    }

    /// `getDomain()`.
    #[must_use]
    pub fn get_domain(&self) -> Option<&str> {
        self.domain.as_deref()
    }
}

impl TranslatableInterface for TranslatableMessage {
    /// `trans($translator, $locale)`: the parameters that are translatable
    /// are translated first.
    fn trans(
        &self,
        translator: &dyn TranslatorInterface,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        let mut parameters = self.get_parameters().clone();
        let keys: Vec<_> = parameters.keys().cloned().collect();
        for key in keys {
            let translatable = parameters.get(&key).and_then(Self::of);
            if let Some(translatable) = translatable {
                let translated = translatable.trans(translator, locale)?;
                parameters.insert(key, Value::String(translated));
            }
        }
        translator.trans(
            Some(self.get_message().as_bytes()),
            &parameters,
            self.get_domain(),
            locale,
        )
    }
}

impl PhpObject for TranslatableMessage {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    /// `__toString()`: the message.
    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.message.clone())
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CLASS)
            || class.eq_ignore_ascii_case("Symfony\\Contracts\\Translation\\TranslatableInterface")
    }

    fn methods(&self) -> Vec<String> {
        ["getMessage", "getParameters", "getDomain", "trans"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessage" => Value::String(self.message.clone()),
            "getparameters" => Value::Array(self.parameters.clone()),
            "getdomain" => self.domain.clone().map_or(Value::Null, Value::from),
            "trans" => return Some(call_trans(self, CLASS, arguments)),
            _ => return None,
        }))
    }
}
