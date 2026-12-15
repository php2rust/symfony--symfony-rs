//! Port of Symfony\Contracts\Translation\TranslatorInterface.php,
//! TranslatableInterface.php and LocaleAwareInterface.php; `TranslatorTrait`
//! is in [`translator_trait`].
//!
//! A translator's methods take `&self`, as PHP objects are shared handles:
//! an implementation keeps its locale behind interior mutability. What a
//! translator throws is a [`Thrown`], the PHP exception's class and
//! message.
//!
//! A translatable value inside a parameter array is a PHP object; this
//! crate's [`TranslatableObject`] carries a [`TranslatableInterface`] as
//! one, and [`translatable_of`] is `$value instanceof
//! TranslatableInterface`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation-contracts TranslatorInterface.php TranslatableInterface.php LocaleAwareInterface.php

#![forbid(unsafe_code)]

pub mod test;
pub mod translator_trait;

use std::fmt;
use std::sync::Arc;

use php_value::{PhpArray, PhpObject, PhpString, Thrown, Value};
pub use translator_trait::TranslatorTrait;

/// `Symfony\Contracts\Translation\TranslatableInterface`.
pub const TRANSLATABLE_INTERFACE: &str = "Symfony\\Contracts\\Translation\\TranslatableInterface";

/// `TranslatorInterface`.
pub trait TranslatorInterface {
    /// `trans(?string $id, array $parameters = [], ?string $domain = null,
    /// ?string $locale = null)`. The parameters are PHP values: a
    /// [`TranslatableObject`] among them is translated first.
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        domain: Option<&[u8]>,
        locale: Option<&[u8]>,
    ) -> Result<PhpString, Thrown>;

    /// `getLocale()`.
    fn get_locale(&self) -> PhpString;
}

/// `LocaleAwareInterface`.
pub trait LocaleAwareInterface {
    /// `setLocale(string $locale)`: an invalid locale throws.
    fn set_locale(&self, locale: &[u8]) -> Result<(), Thrown>;

    /// `getLocale()`.
    fn get_locale(&self) -> PhpString;
}

/// `TranslatableInterface`.
pub trait TranslatableInterface: Send + Sync + fmt::Debug {
    /// `trans(TranslatorInterface $translator, ?string $locale = null)`.
    fn trans(
        &self,
        translator: &dyn TranslatorInterface,
        locale: Option<&[u8]>,
    ) -> Result<PhpString, Thrown>;

    /// The PHP class name.
    fn class(&self) -> &str;

    /// The properties, as `(array)` lists the public ones.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    /// The public methods (`getMessage()`, ...), for Twig's attribute
    /// access; `None` when there is no such method.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let _ = (name, arguments);
        None
    }

    /// The public method names.
    fn methods(&self) -> Vec<String> {
        Vec::new()
    }

    /// `(string) $object` for a `\Stringable` class.
    fn to_php_string(&self) -> Option<PhpString> {
        None
    }
}

/// A [`TranslatableInterface`] as a PHP object.
#[derive(Debug, Clone)]
pub struct TranslatableObject(pub Arc<dyn TranslatableInterface>);

impl TranslatableObject {
    /// As a PHP value.
    pub fn value(translatable: Arc<dyn TranslatableInterface>) -> Value {
        Value::new_object(Self(translatable))
    }
}

impl PhpObject for TranslatableObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        self.0.properties()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case(TRANSLATABLE_INTERFACE)
    }

    fn methods(&self) -> Vec<String> {
        self.0.methods()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.0.call_method(name, arguments)
    }

    fn to_php_string(&self) -> Option<PhpString> {
        self.0.to_php_string()
    }
}

/// `$value instanceof TranslatableInterface`: the translatable it holds.
pub fn translatable_of(value: &Value) -> Option<&dyn TranslatableInterface> {
    value
        .as_object()?
        .downcast_ref::<TranslatableObject>()
        .map(|t| t.0.as_ref())
}

/// `$parameters` with each translatable value replaced by
/// `$value->trans($translator, $locale)`.
pub fn translate_parameters(
    parameters: &PhpArray,
    translator: &dyn TranslatorInterface,
    locale: Option<&[u8]>,
) -> Result<PhpArray, Thrown> {
    let mut out = parameters.clone();
    for (key, value) in parameters.iter() {
        if let Some(translatable) = translatable_of(value) {
            let translated = translatable.trans(translator, locale)?;
            out.insert(key.clone(), Value::String(translated));
        }
    }
    Ok(out)
}
