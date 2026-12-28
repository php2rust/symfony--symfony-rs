//! `DataCollectorTranslator`: a translator that records each message it
//! translates (`getCollectedMessages()`), for the profiler's translation
//! panel. [`TranslatorBag`] is what it decorates: PHP's
//! `TranslatorInterface&TranslatorBagInterface&LocaleAwareInterface`, with
//! the methods it calls when the translator has them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation DataCollectorTranslator.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use symfony_translation_contracts::TranslatorInterface;

use crate::message_catalogue::MessageCatalogue;
use crate::translator::Translator;

/// A translator that is also a catalogue bag and locale aware, which
/// [`DataCollectorTranslator`] decorates.
pub trait TranslatorBag: TranslatorInterface + Send + Sync {
    /// `getCatalogue($locale)`.
    ///
    /// # Errors
    ///
    /// The catalogue could not be loaded.
    fn get_catalogue(&self, locale: Option<&str>) -> Result<MessageCatalogue, Thrown>;

    /// `getCatalogues()`.
    fn get_catalogues(&self) -> Vec<MessageCatalogue>;

    /// `setLocale($locale)`.
    ///
    /// # Errors
    ///
    /// An invalid locale.
    fn set_locale(&self, locale: &str) -> Result<(), Thrown>;

    /// `getFallbackLocales()`, if the translator has it.
    fn get_fallback_locales(&self) -> Option<Vec<String>> {
        None
    }

    /// `getGlobalParameters()`, if the translator has it.
    fn get_global_parameters(&self) -> Option<PhpArray> {
        None
    }

    /// `warmUp($cacheDir, $buildDir)`, if the translator is a
    /// `WarmableInterface`.
    fn warm_up(
        &self,
        _cache_dir: &str,
        _build_dir: Option<&str>,
    ) -> Option<Result<Vec<String>, Thrown>> {
        None
    }

    /// The translator as a `DataCollectorTranslator`, when it is one.
    fn data_collector_translator(self: Arc<Self>) -> Option<Arc<DataCollectorTranslator>> {
        None
    }
}

impl TranslatorBag for Translator {
    fn get_catalogue(&self, locale: Option<&str>) -> Result<MessageCatalogue, Thrown> {
        Self::get_catalogue(self, locale)
    }

    fn get_catalogues(&self) -> Vec<MessageCatalogue> {
        Self::get_catalogues(self)
    }

    fn set_locale(&self, locale: &str) -> Result<(), Thrown> {
        Self::set_locale(self, locale)
    }

    fn get_fallback_locales(&self) -> Option<Vec<String>> {
        Some(Self::get_fallback_locales(self))
    }

    fn get_global_parameters(&self) -> Option<PhpArray> {
        Some(Self::get_global_parameters(self))
    }
}

/// `DataCollectorTranslator::MESSAGE_DEFINED`.
pub const MESSAGE_DEFINED: i64 = 0;
/// `DataCollectorTranslator::MESSAGE_MISSING`.
pub const MESSAGE_MISSING: i64 = 1;
/// `DataCollectorTranslator::MESSAGE_EQUALS_FALLBACK`.
pub const MESSAGE_EQUALS_FALLBACK: i64 = 2;

/// `new DataCollectorTranslator($translator)`.
pub struct DataCollectorTranslator {
    translator: Arc<dyn TranslatorBag>,
    messages: Mutex<Vec<PhpArray>>,
}

impl fmt::Debug for DataCollectorTranslator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DataCollectorTranslator")
            .finish_non_exhaustive()
    }
}

/// `isset($parameters['%count%']) && is_numeric($parameters['%count%'])
/// ? $parameters['%count%'] : null`.
fn trans_choice_number(parameters: &PhpArray) -> Value {
    match parameters.get(&"%count%".into()) {
        Some(count @ (Value::Int(_) | Value::Float(_))) => count.clone(),
        Some(count @ Value::String(s))
            if php2rs_compatibility_tools::value::numeric::is_numeric(s.as_bytes()) =>
        {
            count.clone()
        }
        _ => Value::Null,
    }
}

impl DataCollectorTranslator {
    /// `new DataCollectorTranslator($translator)`.
    pub fn new(translator: Arc<dyn TranslatorBag>) -> Self {
        Self {
            translator,
            messages: Mutex::new(Vec::new()),
        }
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.lock().clear();
    }

    /// `getCollectedMessages()`.
    pub fn get_collected_messages(&self) -> PhpArray {
        PhpArray::list(self.lock().iter().cloned().map(Value::Array))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<PhpArray>> {
        self.messages.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `collectMessage($locale, $domain, $id, $translation, $parameters)`.
    fn collect_message(
        &self,
        locale: Option<&str>,
        domain: Option<&str>,
        id: &[u8],
        translation: PhpString,
        parameters: &PhpArray,
    ) -> Result<(), Thrown> {
        let domain = domain.unwrap_or("messages").as_bytes();
        let catalogue = self.translator.get_catalogue(locale)?;
        let locale = catalogue.get_locale();
        let mut fallback_locale = Value::Null;
        let state = if catalogue.defines(id, domain) {
            MESSAGE_DEFINED
        } else if catalogue.has(id, domain) {
            let mut fallback_catalogue = catalogue.get_fallback_catalogue();
            while let Some(fallback) = fallback_catalogue {
                if fallback.defines(id, domain) {
                    fallback_locale = Value::String(fallback.get_locale());
                    break;
                }
                fallback_catalogue = fallback.get_fallback_catalogue();
            }
            MESSAGE_EQUALS_FALLBACK
        } else {
            MESSAGE_MISSING
        };

        let mut message = PhpArray::new();
        message.insert("locale", Value::String(locale));
        message.insert("fallbackLocale", fallback_locale);
        message.insert("domain", Value::String(PhpString::from(domain)));
        message.insert("id", Value::String(PhpString::from(id)));
        message.insert("translation", Value::String(translation));
        message.insert("parameters", Value::Array(parameters.clone()));
        message.insert("state", Value::Int(state));
        message.insert("transChoiceNumber", trans_choice_number(parameters));
        self.lock().push(message);
        Ok(())
    }
}

impl TranslatorInterface for DataCollectorTranslator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        domain: Option<&str>,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        // `$id = (string) $id`.
        let id = id.unwrap_or_default();
        let trans = self
            .translator
            .trans(Some(id), parameters, domain, locale)?;
        self.collect_message(locale, domain, id, trans.clone(), parameters)?;
        Ok(trans)
    }

    fn get_locale(&self) -> String {
        self.translator.get_locale()
    }
}

impl TranslatorBag for DataCollectorTranslator {
    fn data_collector_translator(self: Arc<Self>) -> Option<Arc<Self>> {
        Some(self)
    }

    fn get_catalogue(&self, locale: Option<&str>) -> Result<MessageCatalogue, Thrown> {
        self.translator.get_catalogue(locale)
    }

    fn get_catalogues(&self) -> Vec<MessageCatalogue> {
        self.translator.get_catalogues()
    }

    fn set_locale(&self, locale: &str) -> Result<(), Thrown> {
        self.translator.set_locale(locale)
    }

    fn get_fallback_locales(&self) -> Option<Vec<String>> {
        Some(self.translator.get_fallback_locales().unwrap_or_default())
    }

    fn get_global_parameters(&self) -> Option<PhpArray> {
        Some(self.translator.get_global_parameters().unwrap_or_default())
    }

    fn warm_up(
        &self,
        cache_dir: &str,
        build_dir: Option<&str>,
    ) -> Option<Result<Vec<String>, Thrown>> {
        Some(
            self.translator
                .warm_up(cache_dir, build_dir)
                .unwrap_or_else(|| Ok(Vec::new())),
        )
    }
}
