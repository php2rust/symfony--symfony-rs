//! Port of Symfony\Component\Translation\TranslatableMessage.php: a
//! message, its parameters and domain, translated later.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation TranslatableMessage.php

use std::sync::Arc;

use php_value::{PhpArray, PhpString, Thrown, Value};
use symfony_translation_contracts::{
    TranslatableInterface, TranslatableObject, TranslatorInterface, translate_parameters,
};

/// `TranslatableMessage`.
#[derive(Clone, Debug)]
pub struct TranslatableMessage {
    message: PhpString,
    parameters: PhpArray,
    domain: Option<PhpString>,
}

impl TranslatableMessage {
    pub const CLASS: &str = "Symfony\\Component\\Translation\\TranslatableMessage";

    /// `new TranslatableMessage($message, $parameters, $domain)`.
    pub fn new(
        message: impl Into<PhpString>,
        parameters: PhpArray,
        domain: Option<PhpString>,
    ) -> Self {
        Self {
            message: message.into(),
            parameters,
            domain,
        }
    }

    /// As a PHP object.
    pub fn into_value(self) -> Value {
        TranslatableObject::value(Arc::new(self))
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &PhpString {
        &self.message
    }

    /// `getParameters()`.
    pub fn get_parameters(&self) -> &PhpArray {
        &self.parameters
    }

    /// `getDomain()`.
    pub fn get_domain(&self) -> Option<&PhpString> {
        self.domain.as_ref()
    }
}

impl TranslatableInterface for TranslatableMessage {
    fn trans(
        &self,
        translator: &dyn TranslatorInterface,
        locale: Option<&[u8]>,
    ) -> Result<PhpString, Thrown> {
        let parameters = translate_parameters(self.get_parameters(), translator, locale)?;

        translator.trans(
            Some(self.get_message().as_bytes()),
            &parameters,
            self.get_domain().map(PhpString::as_bytes),
            locale,
        )
    }

    fn class(&self) -> &str {
        Self::CLASS
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "getMessage",
            "getParameters",
            "getDomain",
            "trans",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let _ = arguments;
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessage" => Value::String(self.message.clone()),
            "getparameters" => Value::Array(self.parameters.clone()),
            "getdomain" => self.domain.clone().map_or(Value::Null, Value::String),
            _ => return None,
        }))
    }
}
