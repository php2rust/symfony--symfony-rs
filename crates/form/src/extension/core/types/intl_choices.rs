//! What the intl choice types (`CountryType`, `CurrencyType`,
//! `LanguageType`, `LocaleType`, `TimezoneType`) share: their
//! `choice_loader` option is a cached `IntlCallbackChoiceLoader`.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_options_resolver::OptionsResolver;
use symfony_options_resolver::exception::Error as ResolverError;

use crate::callable::Callable;
use crate::choice_list::ChoiceList;
use crate::choice_list::loader::IntlCallbackChoiceLoader;
use crate::choice_list::values::choice_loader_value;
use crate::exception::Error;

/// A symfony-intl error as this component's error.
pub(crate) fn intl_error(error: &symfony_intl::Error) -> Error {
    Error::php(Thrown::new(error.class(), error.message(), 0))
}

/// A form error as an options resolver error, for a closure of the
/// options.
pub(crate) fn closure_error(error: &Error) -> ResolverError {
    ResolverError::other(error.class_name(), error.message.clone())
}

/// `array_flip($array)` of an array of names.
pub(crate) fn array_flip(array: &PhpArray) -> PhpArray {
    let mut flipped = PhpArray::new();
    for (key, value) in array.iter() {
        if let Some(value) = Key::from_value(value) {
            flipped.insert(value, Value::from(key.clone()));
        }
    }
    flipped
}

/// `$options['choice_translation_locale'] ?? \Locale::getDefault()`.
pub(crate) fn choice_translation_locale(
    options: &OptionsResolver,
) -> Result<String, ResolverError> {
    Ok(match options.offset_get("choice_translation_locale")? {
        Value::String(value) => value.to_string_lossy().into_owned(),
        _ => php2rs_compatibility_tools::intl::Locale::get_default(),
    })
}

/// `ChoiceList::loader($this, new IntlCallbackChoiceLoader($choices),
/// $vary)` as an option value, for the type with the id `form_type_id`.
pub(crate) fn loader(
    form_type_id: i64,
    choices: impl Fn() -> Result<PhpArray, Error> + Send + Sync + 'static,
    vary: &Value,
) -> Value {
    let callback = Callable::new(move |_| choices().map(Value::from));
    choice_loader_value(ChoiceList::loader_for_id(
        form_type_id,
        Arc::new(IntlCallbackChoiceLoader::new(callback)),
        vary,
    ))
}
