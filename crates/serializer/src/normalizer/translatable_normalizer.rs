//! Port of Symfony\Component\Serializer\Normalizer\TranslatableNormalizer.php:
//! a `TranslatableInterface` object as its translation.
//!
//! The translatable and the translator are PHP objects: the normalizer
//! calls the translatable's `trans($translator, $locale)` method.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/TranslatableNormalizer.php

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};

use super::{NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::{Context, Result, SerializerComponent, php};

/// `TranslatableNormalizer::NORMALIZATION_LOCALE_KEY`.
pub const NORMALIZATION_LOCALE_KEY: &str = "translatable_normalization_locale";

/// `TranslatableInterface::class`.
const TRANSLATABLE_INTERFACE: &str = "Symfony\\Contracts\\Translation\\TranslatableInterface";

/// `TranslatableNormalizer`.
#[derive(Debug)]
pub struct TranslatableNormalizer {
    translator: Object,
    default_context: PhpArray,
}

impl TranslatableNormalizer {
    /// `new TranslatableNormalizer($translator, $defaultContext)`.
    pub fn new(translator: Object, default_context: &PhpArray) -> Self {
        let mut defaults = PhpArray::new();
        defaults.insert(NORMALIZATION_LOCALE_KEY, Value::Null);
        Self {
            translator,
            default_context: crate::mapping::array_merge(&defaults, default_context),
        }
    }
}

impl SupportedTypesInterface for TranslatableNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(TRANSLATABLE_INTERFACE.to_owned(), Some(true))]
    }
}

impl NormalizerInterface for TranslatableNormalizer {
    fn normalize(&self, data: &Value, _format: Option<&str>, context: &Context) -> Result<Value> {
        let Some(object) = data
            .as_object()
            .filter(|object| php::instance_of(object, TRANSLATABLE_INTERFACE))
        else {
            return Err(Error::for_unexpected_data_type(
                format!("The object must implement the \"{TRANSLATABLE_INTERFACE}\"."),
                data,
                &[TRANSLATABLE_INTERFACE],
                None,
                false,
            ));
        };

        let locale = php::option(context, &self.default_context, NORMALIZATION_LOCALE_KEY)
            .cloned()
            .unwrap_or(Value::Null);
        object
            .call_method("trans", &[Value::Object(self.translator.clone()), locale])
            .unwrap_or_else(|| {
                Err(php2rs_compatibility_tools::value::Thrown::new(
                    "Error",
                    format!("Call to undefined method {}::trans()", object.class()),
                    0,
                ))
            })
            .map_err(Error::php)
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(php::value_instance_of(data, TRANSLATABLE_INTERFACE))
    }
}

impl SerializerComponent for TranslatableNormalizer {
    fn default_context(&self) -> Option<PhpArray> {
        Some(self.default_context.clone())
    }

    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\TranslatableNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }
}
