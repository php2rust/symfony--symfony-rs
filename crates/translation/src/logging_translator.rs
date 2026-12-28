//! Port of Symfony\Component\Translation\LoggingTranslator.php: a
//! translator that logs the messages it does not find (a warning) and
//! the ones a fallback catalogue answers (debug), and the locale changes.
//!
//! The translator it decorates is a [`TranslatorBag`] (PHP's
//! `TranslatorInterface&TranslatorBagInterface&LocaleAwareInterface`);
//! `__call()` to other methods of the translator is not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation LoggingTranslator.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown};
use psr_log::{ContextValue, LoggerInterface};
use symfony_translation_contracts::TranslatorInterface;

use crate::data_collector_translator::TranslatorBag;
use crate::message_catalogue::MessageCatalogue;

/// `LoggingTranslator`.
pub struct LoggingTranslator {
    translator: Arc<dyn TranslatorBag>,
    logger: Arc<dyn LoggerInterface>,
}

impl fmt::Debug for LoggingTranslator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoggingTranslator").finish_non_exhaustive()
    }
}

impl LoggingTranslator {
    /// `new LoggingTranslator($translator, $logger)`.
    pub fn new(translator: Arc<dyn TranslatorBag>, logger: Arc<dyn LoggerInterface>) -> Self {
        Self { translator, logger }
    }

    /// `log($id, $domain, $locale)`.
    fn log(&self, id: &[u8], domain: Option<&str>, locale: Option<&str>) -> Result<(), Thrown> {
        let domain = domain.unwrap_or("messages");
        let catalogue = self.translator.get_catalogue(locale)?;
        if catalogue.defines(id, domain.as_bytes()) {
            return Ok(());
        }
        let context = vec![
            (
                "id".to_owned(),
                ContextValue::String(String::from_utf8_lossy(id).into_owned()),
            ),
            ("domain".to_owned(), ContextValue::String(domain.to_owned())),
            (
                "locale".to_owned(),
                ContextValue::String(catalogue.get_locale().to_string_lossy().into_owned()),
            ),
        ];
        if catalogue.has(id, domain.as_bytes()) {
            self.logger
                .debug("Translation use fallback catalogue.", context);
        } else {
            self.logger.warning("Translation not found.", context);
        }
        Ok(())
    }
}

impl TranslatorInterface for LoggingTranslator {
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
        self.log(id, domain, locale)?;
        Ok(trans)
    }

    fn get_locale(&self) -> String {
        self.translator.get_locale()
    }
}

impl TranslatorBag for LoggingTranslator {
    fn get_catalogue(&self, locale: Option<&str>) -> Result<MessageCatalogue, Thrown> {
        self.translator.get_catalogue(locale)
    }

    fn get_catalogues(&self) -> Vec<MessageCatalogue> {
        self.translator.get_catalogues()
    }

    /// `setLocale($locale)`: a debug message when the locale changes.
    fn set_locale(&self, locale: &str) -> Result<(), Thrown> {
        let prev = self.translator.get_locale();
        self.translator.set_locale(locale)?;
        if prev == locale {
            return Ok(());
        }
        self.logger.debug(
            &format!("The locale of the translator has changed from \"{prev}\" to \"{locale}\"."),
            Vec::new(),
        );
        Ok(())
    }

    /// `getFallbackLocales()`: the translator's, or none.
    fn get_fallback_locales(&self) -> Option<Vec<String>> {
        Some(self.translator.get_fallback_locales().unwrap_or_default())
    }

    /// `getGlobalParameters()`: the translator's, or none.
    fn get_global_parameters(&self) -> Option<PhpArray> {
        Some(self.translator.get_global_parameters().unwrap_or_default())
    }

    fn warm_up(
        &self,
        cache_dir: &str,
        build_dir: Option<&str>,
    ) -> Option<Result<Vec<String>, Thrown>> {
        self.translator.warm_up(cache_dir, build_dir)
    }
}
