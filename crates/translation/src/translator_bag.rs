//! Port of Symfony\Component\Translation\TranslatorBag.php: message
//! catalogues by locale, as translation providers read and write them,
//! with the difference and intersection of two bags.
//!
//! A bag is shared, as PHP's object is a handle: `getCatalogue()` of a
//! locale it does not have adds an empty catalogue, also when another
//! bag's `diff()` or `intersect()` asks for it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation TranslatorBag.php TranslatorBagInterface.php

use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::catalogue::{Batch, TargetOperation};
use crate::exception::Error;
use crate::formatter::MESSAGE_FORMATTER_EXISTS;
use crate::message_catalogue::MessageCatalogue;

/// `TranslatorBagInterface`.
pub trait TranslatorBagInterface: Send + Sync {
    /// `getCatalogue($locale)`.
    ///
    /// # Errors
    ///
    /// The catalogue could not be loaded.
    fn get_catalogue(&self, locale: Option<&str>) -> Result<MessageCatalogue, Error>;

    /// `getCatalogues()`.
    fn get_catalogues(&self) -> Vec<MessageCatalogue>;
}

/// `TranslatorBag`.
#[derive(Debug, Default)]
pub struct TranslatorBag {
    /// `$this->catalogues`: by locale (`null` is the key `''`).
    catalogues: Mutex<Vec<(PhpString, MessageCatalogue)>>,
}

/// `array_diff($values, $without)`: the values whose string is not one of
/// `$without`'s, keys kept.
pub(crate) fn array_diff(values: &PhpArray, without: &PhpArray) -> PhpArray {
    let strings: Vec<Option<PhpString>> = without.values().map(Value::to_php_string).collect();
    values
        .iter()
        .filter(|(_, value)| !strings.contains(&value.to_php_string()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

impl TranslatorBag {
    /// `new TranslatorBag()`.
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, Vec<(PhpString, MessageCatalogue)>> {
        self.catalogues
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `$this->catalogues[$locale] = $catalogue`.
    fn set(&self, locale: PhpString, catalogue: MessageCatalogue) {
        let mut catalogues = self.lock();
        match catalogues.iter_mut().find(|(l, _)| *l == locale) {
            Some(slot) => slot.1 = catalogue,
            None => catalogues.push((locale, catalogue)),
        }
    }

    /// `addCatalogue($catalogue)`: the catalogue, with the messages of the
    /// one the bag had for its locale added to it.
    ///
    /// # Errors
    ///
    /// None in practice: both catalogues have the same locale.
    pub fn add_catalogue(&self, catalogue: MessageCatalogue) -> Result<(), Error> {
        let locale = catalogue.get_locale();
        let existing = self.catalogue(Some(&locale));
        catalogue.add_catalogue(&existing)?;
        self.set(locale, catalogue);
        Ok(())
    }

    /// `addBag($bag)`.
    ///
    /// # Errors
    ///
    /// See [`Self::add_catalogue`].
    pub fn add_bag(&self, bag: &dyn TranslatorBagInterface) -> Result<(), Error> {
        for catalogue in bag.get_catalogues() {
            self.add_catalogue(catalogue)?;
        }
        Ok(())
    }

    /// `getCatalogue($locale)`: a new empty catalogue for `null` or a
    /// locale the bag does not have yet, which the bag keeps.
    pub fn catalogue(&self, locale: Option<&PhpString>) -> MessageCatalogue {
        let key = locale.cloned().unwrap_or_default();
        if locale.is_some()
            && let Some((_, catalogue)) = self.lock().iter().find(|(l, _)| *l == key)
        {
            return catalogue.clone();
        }
        let catalogue = MessageCatalogue::new(key.clone(), PhpArray::new());
        self.set(key, catalogue.clone());
        catalogue
    }

    /// `diff($diffBag)`: per locale, the messages of this bag that the
    /// other one does not have.
    ///
    /// # Errors
    ///
    /// An error of the other bag's `getCatalogue()`.
    pub fn diff(&self, diff_bag: &dyn TranslatorBagInterface) -> Result<Self, Error> {
        let diff = Self::new();
        let catalogues = self.lock().clone();
        for (locale, catalogue) in catalogues {
            let diff_catalogue = diff_bag.get_catalogue(Some(&locale.to_string_lossy()))?;
            let mut operation = TargetOperation::new(diff_catalogue, catalogue.clone())?;
            operation
                .move_messages_to_intl_domains_if_possible(Batch::New, MESSAGE_FORMATTER_EXISTS)?;
            let new_catalogue = MessageCatalogue::new(locale, PhpArray::new());
            for domain in catalogue.get_domains().values() {
                let domain = domain.to_php_string().unwrap_or_default();
                let messages = operation.get_new_messages(domain.as_bytes())?;
                new_catalogue.add(&messages, domain.as_bytes());
            }
            diff.add_catalogue(new_catalogue)?;
        }
        Ok(diff)
    }

    /// `intersect($intersectBag)`: per locale, the messages both bags have.
    ///
    /// # Errors
    ///
    /// An error of the other bag's `getCatalogue()`.
    pub fn intersect(&self, intersect_bag: &dyn TranslatorBagInterface) -> Result<Self, Error> {
        let diff = Self::new();
        let catalogues = self.lock().clone();
        for (locale, catalogue) in catalogues {
            let intersect_catalogue =
                intersect_bag.get_catalogue(Some(&locale.to_string_lossy()))?;
            let mut operation = TargetOperation::new(catalogue, intersect_catalogue)?;
            operation.move_messages_to_intl_domains_if_possible(
                Batch::Obsolete,
                MESSAGE_FORMATTER_EXISTS,
            )?;
            let obsolete_catalogue = MessageCatalogue::new(locale, PhpArray::new());
            for domain in operation.get_domains().values() {
                let domain = domain.to_php_string().unwrap_or_default();
                let messages = operation.get_messages(domain.as_bytes())?;
                let new_messages = operation.get_new_messages(domain.as_bytes())?;
                obsolete_catalogue.add(&array_diff(&messages, &new_messages), domain.as_bytes());
            }
            diff.add_catalogue(obsolete_catalogue)?;
        }
        Ok(diff)
    }
}

impl TranslatorBagInterface for TranslatorBag {
    fn get_catalogue(&self, locale: Option<&str>) -> Result<MessageCatalogue, Error> {
        Ok(self.catalogue(locale.map(PhpString::from).as_ref()))
    }

    fn get_catalogues(&self) -> Vec<MessageCatalogue> {
        self.lock().iter().map(|(_, c)| c.clone()).collect()
    }
}
