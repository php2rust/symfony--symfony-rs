//! Port of Symfony\Component\Translation\Translator.php (and
//! TranslatorBagInterface.php): catalogues loaded from resources on first
//! use, fallback catalogues, global parameters.
//!
//! Without a cache directory only: the catalogue cache (`$cacheDir`,
//! `ConfigCacheFactory`, `dumpCatalogue()`), which writes PHP files to
//! `include`, is not ported. A `+intl-icu` message goes to the formatter's
//! `formatIntl()`, which [`MessageFormatter`] refuses (no `IntlFormatter`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Translator.php TranslatorBagInterface.php

use std::cell::RefCell;
#[expect(
    clippy::disallowed_types,
    reason = "loaders, the formatter and catalogues are PHP objects shared by handle"
)]
use std::rc::Rc;

use php_intl::Locale;
use php_value::string::truthy;
use php_value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_translation_contracts::{
    LocaleAwareInterface, TranslatorInterface, translatable_of, translate_parameters,
};

use crate::exception::{Class, Error};
use crate::formatter::{MessageFormatter, MessageFormatterInterface};
use crate::loader::LoaderInterface;
use crate::locale_fallback_provider::LocaleFallbackProvider;
use crate::message_catalogue::{INTL_DOMAIN_SUFFIX, MessageCatalogue};

/// A resource: its loader's format, the resource and the domain.
type Resource = (PhpString, Value, PhpString);

/// An ordered PHP array keyed by locale.
#[derive(Debug)]
struct ByLocale<T>(Vec<(PhpString, T)>);

impl<T> Default for ByLocale<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> ByLocale<T> {
    fn get(&self, locale: &[u8]) -> Option<&T> {
        self.0
            .iter()
            .find(|(l, _)| l.as_bytes() == locale)
            .map(|(_, v)| v)
    }

    fn get_mut(&mut self, locale: &[u8]) -> Option<&mut T> {
        self.0
            .iter_mut()
            .find(|(l, _)| l.as_bytes() == locale)
            .map(|(_, v)| v)
    }

    /// `$array[$locale] = $value`: in place, else appended.
    fn set(&mut self, locale: &[u8], value: T) {
        match self.get_mut(locale) {
            Some(slot) => *slot = value,
            None => self.0.push((PhpString::from(locale), value)),
        }
    }

    fn unset(&mut self, locale: &[u8]) {
        self.0.retain(|(l, _)| l.as_bytes() != locale);
    }
}

/// `Translator`.
#[expect(
    clippy::disallowed_types,
    reason = "loaders, the formatter and catalogues are PHP objects shared by handle"
)]
pub struct Translator {
    catalogues: RefCell<ByLocale<MessageCatalogue>>,
    locale: RefCell<PhpString>,
    fallback_locales: RefCell<Vec<PhpString>>,
    loaders: RefCell<Vec<(PhpString, Rc<dyn LoaderInterface>)>>,
    resources: RefCell<ByLocale<Vec<Resource>>>,
    formatter: Rc<dyn MessageFormatterInterface>,
    has_intl_formatter: bool,
    locale_fallback_provider: RefCell<LocaleFallbackProvider>,
    global_parameters: RefCell<PhpArray>,
    global_translated_parameters: RefCell<ByLocale<PhpArray>>,
}

impl std::fmt::Debug for Translator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Translator")
            .field("locale", &self.locale.borrow())
            .finish_non_exhaustive()
    }
}

impl Translator {
    pub const CLASS: &str = "Symfony\\Component\\Translation\\Translator";

    /// `new Translator($locale)`: an invalid locale throws.
    pub fn new(locale: &[u8]) -> Result<Self, Error> {
        Self::with_formatter(locale, None)
    }

    /// `new Translator($locale, $formatter)`.
    #[expect(
        clippy::disallowed_types,
        reason = "the formatter is a PHP object shared by handle"
    )]
    pub fn with_formatter(
        locale: &[u8],
        formatter: Option<Rc<dyn MessageFormatterInterface>>,
    ) -> Result<Self, Error> {
        let formatter = formatter.unwrap_or_else(|| Rc::new(MessageFormatter::default()));
        let translator = Self {
            catalogues: RefCell::default(),
            locale: RefCell::default(),
            fallback_locales: RefCell::default(),
            loaders: RefCell::default(),
            resources: RefCell::default(),
            has_intl_formatter: formatter.as_intl().is_some(),
            formatter,
            locale_fallback_provider: RefCell::default(),
            global_parameters: RefCell::default(),
            global_translated_parameters: RefCell::default(),
        };
        translator.set_locale(locale)?;
        Ok(translator)
    }

    /// `addLoader($format, $loader)`.
    #[expect(
        clippy::disallowed_types,
        reason = "a loader is a PHP object shared by handle"
    )]
    pub fn add_loader(&self, format: &[u8], loader: Rc<dyn LoaderInterface>) {
        let mut loaders = self.loaders.borrow_mut();
        match loaders.iter_mut().find(|(f, _)| f.as_bytes() == format) {
            Some((_, slot)) => *slot = loader,
            None => loaders.push((PhpString::from(format), loader)),
        }
    }

    /// `addResource($format, $resource, $locale, $domain)`: an invalid
    /// locale throws.
    pub fn add_resource(
        &self,
        format: &[u8],
        resource: Value,
        locale: &[u8],
        domain: Option<&[u8]>,
    ) -> Result<(), Error> {
        let domain = domain.unwrap_or(b"messages");

        self.assert_valid_locale(locale)?;
        let locale = if truthy(locale) {
            PhpString::from(locale)
        } else {
            PhpString::from(Locale::get_default())
        };

        let entry = (PhpString::from(format), resource, PhpString::from(domain));
        {
            let mut resources = self.resources.borrow_mut();
            match resources.get_mut(locale.as_bytes()) {
                Some(list) => list.push(entry),
                None => resources.set(locale.as_bytes(), vec![entry]),
            }
        }

        if self.fallback_locales.borrow().contains(&locale) {
            *self.catalogues.borrow_mut() = ByLocale::default();
        } else {
            self.catalogues.borrow_mut().unset(locale.as_bytes());
        }
        Ok(())
    }

    /// `setLocale($locale)`: an invalid locale throws.
    pub fn set_locale(&self, locale: &[u8]) -> Result<(), Error> {
        self.assert_valid_locale(locale)?;
        *self.locale.borrow_mut() = PhpString::from(locale);
        Ok(())
    }

    /// `getLocale()`: the locale, else `Locale::getDefault()`.
    pub fn get_locale(&self) -> PhpString {
        let locale = self.locale.borrow();
        if truthy(locale.as_bytes()) {
            locale.clone()
        } else {
            PhpString::from(Locale::get_default())
        }
    }

    /// `setFallbackLocales($locales)`: an invalid locale throws.
    pub fn set_fallback_locales(&self, locales: Vec<PhpString>) -> Result<(), Error> {
        if *self.fallback_locales.borrow() == locales {
            return Ok(());
        }

        *self.locale_fallback_provider.borrow_mut() = LocaleFallbackProvider::new(locales.clone())?;
        *self.fallback_locales.borrow_mut() = locales;
        *self.catalogues.borrow_mut() = ByLocale::default();
        Ok(())
    }

    /// `getFallbackLocales()`.
    pub fn get_fallback_locales(&self) -> Vec<PhpString> {
        self.fallback_locales.borrow().clone()
    }

    /// `addGlobalParameter($id, $value)`: a string, number or translatable.
    pub fn add_global_parameter(&self, id: &[u8], value: Value) {
        self.global_parameters
            .borrow_mut()
            .insert(Key::from_bytes(id), value);
        *self.global_translated_parameters.borrow_mut() = ByLocale::default();
    }

    /// `getGlobalParameters()`.
    pub fn get_global_parameters(&self) -> PhpArray {
        self.global_parameters.borrow().clone()
    }

    /// `trans($id, $parameters, $domain, $locale)`.
    pub fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        domain: Option<&[u8]>,
        locale: Option<&[u8]>,
    ) -> Result<PhpString, Thrown> {
        let Some(id) = id.filter(|id| !id.is_empty()) else {
            return Ok(PhpString::default());
        };

        let domain = domain.unwrap_or(b"messages");

        let mut catalogue = self.get_catalogue(locale)?;
        let mut locale = catalogue.get_locale();
        while !catalogue.defines(id, domain) {
            if let Some(cat) = catalogue.get_fallback_catalogue() {
                catalogue = cat;
                locale = catalogue.get_locale();
            } else {
                break;
            }
        }

        let mut parameters = translate_parameters(parameters, self, Some(locale.as_bytes()))?;

        let cached = self
            .global_translated_parameters
            .borrow()
            .get(locale.as_bytes())
            .cloned();
        let global_parameters = if let Some(cached) = cached {
            cached
        } else {
            // `$globalParameters` is a reference into the cache: a
            // translatable translated below already sees the untranslated
            // parameters there, then each translation as it is made.
            let raw = self.global_parameters.borrow().clone();
            self.global_translated_parameters
                .borrow_mut()
                .set(locale.as_bytes(), raw.clone());
            for (key, value) in raw.iter() {
                if let Some(translatable) = translatable_of(value) {
                    let translated = translatable.trans(self, Some(locale.as_bytes()))?;
                    if let Some(cached) = self
                        .global_translated_parameters
                        .borrow_mut()
                        .get_mut(locale.as_bytes())
                    {
                        cached.insert(key.clone(), Value::String(translated));
                    }
                }
            }
            self.global_translated_parameters
                .borrow()
                .get(locale.as_bytes())
                .cloned()
                .unwrap_or_default()
        };

        if !global_parameters.is_empty() {
            parameters.union(&global_parameters);
        }

        let mut intl_domain = domain.to_vec();
        intl_domain.extend_from_slice(INTL_DOMAIN_SUFFIX.as_bytes());
        let message = catalogue.get(id, domain);
        if self.has_intl_formatter
            && (catalogue.defines(id, &intl_domain)
                || (domain.len() > INTL_DOMAIN_SUFFIX.len()
                    && domain.ends_with(INTL_DOMAIN_SUFFIX.as_bytes())))
            && let Some(intl) = self.formatter.as_intl()
        {
            return intl.format_intl(message.as_bytes(), locale.as_bytes(), &parameters);
        }

        self.formatter
            .format(message.as_bytes(), locale.as_bytes(), &parameters)
    }

    /// `getCatalogue($locale)`: an invalid locale throws, so does loading.
    pub fn get_catalogue(&self, locale: Option<&[u8]>) -> Result<MessageCatalogue, Error> {
        let locale = match locale.filter(|l| truthy(l)) {
            None => self.get_locale(),
            Some(locale) => {
                self.assert_valid_locale(locale)?;
                PhpString::from(locale)
            }
        };

        if self.catalogues.borrow().get(locale.as_bytes()).is_none() {
            self.load_catalogue(locale.as_bytes())?;
        }

        self.catalogue(locale.as_bytes())
    }

    /// `getCatalogues()`.
    pub fn get_catalogues(&self) -> Vec<MessageCatalogue> {
        self.catalogues
            .borrow()
            .0
            .iter()
            .map(|(_, c)| c.clone())
            .collect()
    }

    /// `getLoaders()`.
    #[expect(
        clippy::disallowed_types,
        reason = "a loader is a PHP object shared by handle"
    )]
    pub fn get_loaders(&self) -> Vec<(PhpString, Rc<dyn LoaderInterface>)> {
        self.loaders.borrow().clone()
    }

    /// `$this->catalogues[$locale]`.
    fn catalogue(&self, locale: &[u8]) -> Result<MessageCatalogue, Error> {
        self.catalogues
            .borrow()
            .get(locale)
            .cloned()
            .ok_or_else(|| {
                Error::new(
                    Class::PhpError,
                    format!(
                        "Undefined array key \"{}\"",
                        String::from_utf8_lossy(locale)
                    ),
                )
            })
    }

    /// `loadCatalogue($locale)`.
    fn load_catalogue(&self, locale: &[u8]) -> Result<(), Error> {
        self.initialize_catalogue(locale)
    }

    /// `initializeCatalogue($locale)`.
    fn initialize_catalogue(&self, locale: &[u8]) -> Result<(), Error> {
        self.assert_valid_locale(locale)?;

        if let Err(e) = self.do_load_catalogue(locale)
            && (*e.class() != Class::NotFoundResource
                || self.compute_fallback_locales(locale)?.is_empty())
        {
            return Err(e);
        }
        self.load_fallback_catalogues(locale)
    }

    /// `doLoadCatalogue($locale)`.
    fn do_load_catalogue(&self, locale: &[u8]) -> Result<(), Error> {
        let catalogue = MessageCatalogue::new(locale, PhpArray::new());
        self.catalogues.borrow_mut().set(locale, catalogue.clone());

        let resources = self.resources.borrow().get(locale).cloned();
        for (format, resource, domain) in resources.unwrap_or_default() {
            let loader = self
                .loaders
                .borrow()
                .iter()
                .find(|(f, _)| *f == format)
                .map(|(_, loader)| loader.clone());
            let Some(loader) = loader else {
                let mut message = b"No loader is registered for the \"".to_vec();
                message.extend_from_slice(format.as_bytes());
                if let Value::String(resource) = &resource {
                    message.extend_from_slice(b"\" format when loading the \"");
                    message.extend_from_slice(resource.as_bytes());
                    message.extend_from_slice(b"\" resource.");
                } else {
                    message.extend_from_slice(b"\" format.");
                }
                return Err(Error::new(Class::Runtime, message));
            };
            catalogue.add_catalogue(&loader.load(&resource, locale, domain.as_bytes())?)?;
        }
        Ok(())
    }

    /// `loadFallbackCatalogues($locale)`.
    fn load_fallback_catalogues(&self, locale: &[u8]) -> Result<(), Error> {
        let mut current = self.catalogue(locale)?;

        for fallback in self.compute_fallback_locales(locale)? {
            if self.catalogues.borrow().get(fallback.as_bytes()).is_none() {
                self.initialize_catalogue(fallback.as_bytes())?;
            }

            let loaded = self.catalogue(fallback.as_bytes())?;
            let fallback_catalogue = MessageCatalogue::new(fallback, get_all_messages(&loaded));
            for resource in loaded.get_resources() {
                fallback_catalogue.add_resource(resource);
            }
            current.add_fallback_catalogue(&fallback_catalogue)?;
            current = fallback_catalogue;
        }
        Ok(())
    }

    /// `computeFallbackLocales($locale)`.
    pub fn compute_fallback_locales(&self, locale: &[u8]) -> Result<Vec<PhpString>, Error> {
        self.locale_fallback_provider
            .borrow()
            .compute_fallback_locales(locale)
    }

    /// `assertValidLocale($locale)`.
    #[expect(clippy::unused_self, reason = "a protected method subclasses override")]
    fn assert_valid_locale(&self, locale: &[u8]) -> Result<(), Error> {
        LocaleFallbackProvider::validate_locale(locale)
    }
}

/// `getAllMessages($catalogue)`: the messages by domain, a domain's
/// `+intl-icu` messages under their own domain.
fn get_all_messages(catalogue: &MessageCatalogue) -> PhpArray {
    let mut all_messages = PhpArray::new();

    for (domain, messages) in catalogue.all(None).iter() {
        let mut messages = messages.as_array().cloned().unwrap_or_default();
        let mut intl_domain = domain.bytes().into_owned();
        intl_domain.extend_from_slice(INTL_DOMAIN_SUFFIX.as_bytes());
        let intl_messages = catalogue.all(Some(&intl_domain));
        if !intl_messages.is_empty() {
            all_messages.insert(
                Key::from_bytes(&intl_domain),
                Value::Array(intl_messages.clone()),
            );
            let mut rest = PhpArray::new();
            for (id, message) in messages.iter() {
                if !intl_messages.contains_key(id) {
                    rest.insert(id.clone(), message.clone());
                }
            }
            messages = rest;
        }
        if !messages.is_empty() {
            all_messages.insert(domain.clone(), Value::Array(messages));
        }
    }

    all_messages
}

impl TranslatorInterface for Translator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        domain: Option<&[u8]>,
        locale: Option<&[u8]>,
    ) -> Result<PhpString, Thrown> {
        Self::trans(self, id, parameters, domain, locale)
    }

    fn get_locale(&self) -> PhpString {
        Self::get_locale(self)
    }
}

impl LocaleAwareInterface for Translator {
    fn set_locale(&self, locale: &[u8]) -> Result<(), Thrown> {
        Self::set_locale(self, locale).map_err(Thrown::from)
    }

    fn get_locale(&self) -> PhpString {
        Self::get_locale(self)
    }
}
