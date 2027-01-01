//! Port of Symfony\Component\Translation\Translator.php: catalogues loaded
//! from the added resources by their format's loader, fallback catalogues
//! chained by `LocaleFallbackProvider`, global parameters, and messages
//! formatted by a `MessageFormatterInterface` (the ICU formatter for
//! `+intl-icu` domains when the formatter is one).
//!
//! With a cache directory, each locale's catalogue (its fallbacks
//! included) is written by symfony-config's `ConfigCache` as the PHP file
//! upstream writes (`catalogue.<locale>.<hash>.php`, byte for byte:
//! recorded by `scripts/record.sh translation-translator`), and read back
//! from such a file as data (`new MessageCatalogue('locale', array (...))`
//! statements, `addFallbackCatalogue()` calls and `return $catalogue;`).
//!
//! A parameter value is translated when it is a [`TranslatableMessage`]
//! (`instanceof TranslatableInterface`; another class's object is not
//! seen as one). Errors are the exceptions as thrown PHP values.
//!
//! A translator is shared between threads, which PHP does not have. A
//! catalogue is in `$catalogues` while its resources and fallbacks are
//! still loading, as upstream; only the thread that loads it sees it then,
//! and the other threads wait for it.
//!
//! `protected` members a subclass reaches (`$this->catalogues`,
//! `initializeCatalogue()`, `doLoadCatalogue()`, `loadCatalogue()`) are
//! [`TranslatorSubclass`] hooks and public methods here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Translator.php TranslatorBagInterface.php

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_config::config_cache::ConfigCacheInterface;
use symfony_config::config_cache_factory::{ConfigCacheFactory, ConfigCacheFactoryInterface};
use symfony_translation_contracts::{TranslatableInterface, TranslatorInterface};
use symfony_var_exporter::php_file::{Parser, Unsupported};

use crate::exception::{Class, Error};
use crate::formatter::{MessageFormatter, MessageFormatterInterface};
use crate::loader::LoaderInterface;
use crate::locale_fallback_provider::LocaleFallbackProvider;
use crate::message_catalogue::{INTL_DOMAIN_SUFFIX, MessageCatalogue};
use crate::php::var_export;
use crate::translatable_message::TranslatableMessage;

/// A config cache factory the translator can share.
pub type SharedConfigCacheFactory = Arc<dyn ConfigCacheFactoryInterface + Send + Sync>;

/// The methods a subclass overrides (`FrameworkBundle`'s translator, or an
/// application's own).
pub trait TranslatorSubclass: Send + Sync {
    /// Run first by `initializeCatalogue($locale)` (before the parent's).
    fn before_initialize_catalogue(&self, translator: &Translator) -> Result<(), Thrown> {
        let _ = translator;
        Ok(())
    }

    /// `computeFallbackLocales($locale)`, with what the parent's gives.
    fn compute_fallback_locales(
        &self,
        locale: &str,
        computed: Vec<String>,
    ) -> Result<Vec<String>, Thrown> {
        let _ = locale;
        Ok(computed)
    }

    /// Run after the parent's `doLoadCatalogue($locale)`, with the catalogue
    /// it made.
    fn after_do_load_catalogue(&self, catalogue: &MessageCatalogue) -> Result<(), Thrown> {
        let _ = catalogue;
        Ok(())
    }
}

/// An added resource: format, resource, domain.
type Resource = (String, Value, String);

struct State {
    /// `$catalogues`, in the order they were set.
    catalogues: Vec<(String, MessageCatalogue)>,
    locale: String,
    fallback_locales: Vec<String>,
    loaders: HashMap<String, Arc<dyn LoaderInterface>>,
    /// `$resources`, by locale in the order the locales came.
    resources: Vec<(String, Vec<Resource>)>,
    config_cache_factory: Option<SharedConfigCacheFactory>,
    locale_fallback_provider: LocaleFallbackProvider,
    global_parameters: PhpArray,
    global_translated_parameters: HashMap<String, PhpArray>,
    cache_vary: PhpArray,
    /// The thread that is loading catalogues, and how deep: loading one
    /// can load others.
    loading: Option<(ThreadId, usize)>,
}

impl State {
    fn catalogue(&self, locale: &str) -> Option<MessageCatalogue> {
        self.catalogues
            .iter()
            .find(|(l, _)| l == locale)
            .map(|(_, c)| c.clone())
    }

    fn set_catalogue(&mut self, locale: &str, catalogue: MessageCatalogue) {
        match self.catalogues.iter_mut().find(|(l, _)| l == locale) {
            Some(entry) => entry.1 = catalogue,
            None => self.catalogues.push((locale.to_owned(), catalogue)),
        }
    }

    fn unset_catalogue(&mut self, locale: &str) {
        self.catalogues.retain(|(l, _)| l != locale);
    }
}

/// `Translator`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's two flags, $debug and whether the formatter is an ICU one"
)]
pub struct Translator {
    state: Mutex<State>,
    /// Notified when [`State::loading`] ends.
    loaded: Condvar,
    formatter: Arc<dyn MessageFormatterInterface>,
    has_intl_formatter: bool,
    cache_dir: Option<Vec<u8>>,
    debug: bool,
    subclass: Option<Arc<dyn TranslatorSubclass>>,
}

/// While it lives, the other threads wait in [`Translator::settled`].
struct Loading<'a>(&'a Translator);

impl Drop for Loading<'_> {
    fn drop(&mut self) {
        let mut state = self.0.lock();
        state.loading = match state.loading {
            Some((thread, depth)) if depth > 1 => Some((thread, depth - 1)),
            _ => None,
        };
        if state.loading.is_none() {
            self.0.loaded.notify_all();
        }
    }
}

impl std::fmt::Debug for Translator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Translator")
            .field("locale", &self.lock().locale)
            .finish_non_exhaustive()
    }
}

fn thrown(e: &Error) -> Thrown {
    e.to_thrown()
}

fn config_thrown(e: &symfony_config::Error) -> Thrown {
    Thrown::new(e.class().name(), e.get_message(), e.get_code())
}

/// `class_exists(\Locale::class) ? \Locale::getDefault() : 'en'`.
fn default_locale() -> String {
    php2rs_compatibility_tools::intl::Locale::get_default()
}

impl Translator {
    /// `new Translator($locale, $formatter, $cacheDir, $debug, $cacheVary)`.
    pub fn new(
        locale: &str,
        formatter: Option<Arc<dyn MessageFormatterInterface>>,
        cache_dir: Option<&[u8]>,
        debug: bool,
        cache_vary: PhpArray,
    ) -> Result<Self, Thrown> {
        LocaleFallbackProvider::validate_locale(locale).map_err(|e| thrown(&e))?;
        let formatter = formatter.unwrap_or_else(|| Arc::new(MessageFormatter::default()));
        let has_intl_formatter = formatter.as_intl().is_some();
        Ok(Self {
            state: Mutex::new(State {
                catalogues: Vec::new(),
                locale: locale.to_owned(),
                fallback_locales: Vec::new(),
                loaders: HashMap::new(),
                resources: Vec::new(),
                config_cache_factory: None,
                locale_fallback_provider: LocaleFallbackProvider::default(),
                global_parameters: PhpArray::new(),
                global_translated_parameters: HashMap::new(),
                cache_vary,
                loading: None,
            }),
            loaded: Condvar::new(),
            formatter,
            has_intl_formatter,
            cache_dir: cache_dir.map(<[u8]>::to_vec),
            debug,
            subclass: None,
        })
    }

    /// The subclass whose overrides this translator runs.
    #[must_use]
    pub fn with_subclass(mut self, subclass: Arc<dyn TranslatorSubclass>) -> Self {
        self.subclass = Some(subclass);
        self
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The state without another thread's half-loaded catalogues: waits
    /// until that thread has loaded them.
    fn settled(&self) -> MutexGuard<'_, State> {
        let this_thread = thread::current().id();
        self.loaded
            .wait_while(self.lock(), |state| {
                state
                    .loading
                    .is_some_and(|(thread, _)| thread != this_thread)
            })
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Makes this thread the one that loads catalogues.
    fn begin_loading(&self) -> Loading<'_> {
        let mut state = self.settled();
        let depth = state.loading.map_or(0, |(_, depth)| depth);
        state.loading = Some((thread::current().id(), depth + 1));
        drop(state);
        Loading(self)
    }

    /// `setConfigCacheFactory()`.
    pub fn set_config_cache_factory(&self, factory: SharedConfigCacheFactory) {
        self.lock().config_cache_factory = Some(factory);
    }

    /// `addLoader($format, $loader)`.
    pub fn add_loader(&self, format: &str, loader: Arc<dyn LoaderInterface>) {
        self.lock().loaders.insert(format.to_owned(), loader);
    }

    /// `addResource($format, $resource, $locale, $domain)`.
    pub fn add_resource(
        &self,
        format: &str,
        resource: Value,
        locale: &str,
        domain: Option<&str>,
    ) -> Result<(), Thrown> {
        let domain = domain.unwrap_or("messages").to_owned();
        LocaleFallbackProvider::validate_locale(locale).map_err(|e| thrown(&e))?;
        let locale = if locale.is_empty() {
            default_locale()
        } else {
            locale.to_owned()
        };
        let mut state = self.lock();
        let entry = (format.to_owned(), resource, domain);
        match state.resources.iter_mut().find(|(l, _)| *l == locale) {
            Some((_, list)) => list.push(entry),
            None => state.resources.push((locale.clone(), vec![entry])),
        }
        state.global_translated_parameters.clear();
        // Loaded catalogues hold their own copies of explicit and implicit fallbacks.
        state.catalogues.retain(|(_, catalogue)| {
            let mut chain = std::iter::successors(
                Some(catalogue.clone()),
                MessageCatalogue::get_fallback_catalogue,
            );
            !chain.any(|c| c.get_locale().as_bytes() == locale.as_bytes())
        });
        Ok(())
    }

    /// `setLocale($locale)`.
    pub fn set_locale(&self, locale: &str) -> Result<(), Thrown> {
        LocaleFallbackProvider::validate_locale(locale).map_err(|e| thrown(&e))?;
        locale.clone_into(&mut self.lock().locale);
        Ok(())
    }

    /// `getLocale()`.
    pub fn get_locale(&self) -> String {
        let locale = self.lock().locale.clone();
        if locale.is_empty() {
            default_locale()
        } else {
            locale
        }
    }

    /// `setFallbackLocales($locales)`.
    pub fn set_fallback_locales(&self, locales: &[&str]) -> Result<(), Thrown> {
        let locales: Vec<String> = locales.iter().map(|l| (*l).to_owned()).collect();
        let mut state = self.lock();
        if state.fallback_locales == locales {
            return Ok(());
        }
        state.locale_fallback_provider =
            LocaleFallbackProvider::new(locales.clone()).map_err(|e| thrown(&e))?;
        state.cache_vary.insert(
            Key::from("fallback_locales"),
            Value::Array(PhpArray::list(
                locales.iter().map(|l| Value::from(l.as_str())),
            )),
        );
        state.fallback_locales = locales;
        state.catalogues.clear();
        state.global_translated_parameters.clear();
        Ok(())
    }

    /// `getFallbackLocales()`.
    pub fn get_fallback_locales(&self) -> Vec<String> {
        self.lock().fallback_locales.clone()
    }

    /// `addGlobalParameter($id, $value)`: a string, int, float or
    /// translatable value.
    pub fn add_global_parameter(&self, id: &str, value: Value) {
        let mut state = self.lock();
        state.global_parameters.insert(Key::from(id), value);
        state.global_translated_parameters.clear();
    }

    /// `getGlobalParameters()`.
    pub fn get_global_parameters(&self) -> PhpArray {
        self.lock().global_parameters.clone()
    }

    /// `trans($id, $parameters, $domain, $locale)`.
    pub fn trans_message(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        domain: Option<&str>,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        let Some(id) = id.filter(|id| !id.is_empty()) else {
            return Ok(PhpString::from(&b""[..]));
        };
        let domain = domain.unwrap_or("messages");
        let mut catalogue = self.get_catalogue(locale)?;
        let mut locale = catalogue.get_locale().to_string_lossy().into_owned();
        while !catalogue.defines(id, domain.as_bytes()) {
            match catalogue.get_fallback_catalogue() {
                Some(cat) => {
                    catalogue = cat;
                    locale = catalogue.get_locale().to_string_lossy().into_owned();
                }
                None => break,
            }
        }

        let mut parameters = parameters.clone();
        let translatable: Vec<(Key, Arc<TranslatableMessage>)> = parameters
            .iter()
            .filter_map(|(k, v)| TranslatableMessage::of(v).map(|m| (k.clone(), m)))
            .collect();
        for (key, message) in translatable {
            let value = message.trans(self, Some(&locale))?;
            parameters.insert(key, Value::String(value));
        }

        let cached = || {
            self.settled()
                .global_translated_parameters
                .get(&locale)
                .cloned()
        };
        let global_parameters = if let Some(globals) = cached() {
            globals
        } else {
            let _loading = self.begin_loading();
            let globals = self.translate_global_parameters(&locale);
            let mut state = self.lock();
            match &globals {
                Ok(globals) => state
                    .global_translated_parameters
                    .insert(locale.clone(), globals.clone()),
                Err(_) => state.global_translated_parameters.remove(&locale),
            };
            drop(state);
            globals?
        };
        if !global_parameters.is_empty() {
            parameters.union(&global_parameters);
        }

        let mut intl_domain = domain.as_bytes().to_vec();
        intl_domain.extend_from_slice(INTL_DOMAIN_SUFFIX.as_bytes());
        let is_intl = self.has_intl_formatter
            && (catalogue.defines(id, &intl_domain)
                || (domain.len() > INTL_DOMAIN_SUFFIX.len()
                    && domain.ends_with(INTL_DOMAIN_SUFFIX)));
        let message = catalogue.get(id, domain.as_bytes());
        if is_intl && let Some(intl) = self.formatter.as_intl() {
            return intl.format_intl(message.as_bytes(), &locale, &parameters);
        }
        self.formatter
            .format(message.as_bytes(), &locale, &parameters)
    }

    /// The global parameters with the translatable ones translated. A
    /// translation made meanwhile sees the values so far, as with PHP's
    /// `$globalParameters = &$this->globalTranslatedParameters[$locale]`.
    fn translate_global_parameters(&self, locale: &str) -> Result<PhpArray, Thrown> {
        let mut globals = PhpArray::new();
        let mut translatables: Vec<(Key, Arc<TranslatableMessage>)> = Vec::new();
        for (key, value) in self.lock().global_parameters.iter() {
            match TranslatableMessage::of(value) {
                Some(message) => translatables.push((key.clone(), message)),
                None => globals.insert(key.clone(), value.clone()),
            }
        }

        // Nested translations see the values of the previous pass, so the
        // registration order does not matter
        let mut changed = PhpArray::new();
        for _ in 0..=translatables.len() {
            self.lock()
                .global_translated_parameters
                .insert(locale.to_owned(), globals.clone());
            changed = PhpArray::new();
            let mut translated = globals.clone();
            for (key, message) in &translatables {
                let value = Value::String(message.trans(self, Some(locale))?);
                if globals.get(key) != Some(&value) {
                    changed.insert(key.clone(), key_value(key));
                }
                translated.insert(key.clone(), value);
            }
            globals = translated;
            if changed.is_empty() {
                break;
            }
        }

        // Values that still change after one pass per global come from
        // circular references
        changed.union(&globals);
        Ok(changed)
    }

    /// `getCatalogue($locale)`.
    pub fn get_catalogue(&self, locale: Option<&str>) -> Result<MessageCatalogue, Thrown> {
        let locale = match locale.filter(|l| !l.is_empty() && *l != "0") {
            None => self.get_locale(),
            Some(locale) => {
                LocaleFallbackProvider::validate_locale(locale).map_err(|e| thrown(&e))?;
                locale.to_owned()
            }
        };
        if !self.has_catalogue(&locale) {
            let _loading = self.begin_loading();
            // Another thread may have loaded it before this one began.
            if !self.has_catalogue(&locale) {
                self.load_catalogue(&locale)?;
            }
        }
        self.settled().catalogue(&locale).ok_or_else(|| {
            Thrown::new(
                "Error",
                format!("Undefined array key \"{locale}\" in the catalogues"),
                0,
            )
        })
    }

    /// `getCatalogues()`.
    pub fn get_catalogues(&self) -> Vec<MessageCatalogue> {
        self.settled()
            .catalogues
            .iter()
            .map(|(_, c)| c.clone())
            .collect()
    }

    /// `isset($this->catalogues[$locale])`.
    pub fn has_catalogue(&self, locale: &str) -> bool {
        self.settled().catalogue(locale).is_some()
    }

    /// `unset($this->catalogues[$locale])`.
    pub fn unset_catalogue(&self, locale: &str) {
        self.lock().unset_catalogue(locale);
    }

    /// `getLoaders()`.
    pub fn get_loaders(&self) -> HashMap<String, Arc<dyn LoaderInterface>> {
        self.lock().loaders.clone()
    }

    /// `loadCatalogue($locale)`.
    pub fn load_catalogue(&self, locale: &str) -> Result<(), Thrown> {
        let _loading = self.begin_loading();
        if self.cache_dir.is_none() {
            self.initialize_catalogue(locale)
        } else {
            self.initialize_cache_catalogue(locale)
        }
    }

    /// `initializeCatalogue($locale)`, after the subclass's own first part.
    pub fn initialize_catalogue(&self, locale: &str) -> Result<(), Thrown> {
        let _loading = self.begin_loading();
        if let Some(subclass) = &self.subclass {
            subclass.before_initialize_catalogue(self)?;
        }
        LocaleFallbackProvider::validate_locale(locale).map_err(|e| thrown(&e))?;
        if let Err(e) = self.do_load_catalogue(locale) {
            let not_found = e.class == Class::NotFoundResource.name();
            if !not_found || self.compute_fallback_locales(locale)?.is_empty() {
                return Err(e);
            }
        }
        self.load_fallback_catalogues(locale)
    }

    fn initialize_cache_catalogue(&self, locale: &str) -> Result<(), Thrown> {
        if self.has_catalogue(locale) {
            /* Catalogue already initialized. */
            return Ok(());
        }
        LocaleFallbackProvider::validate_locale(locale).map_err(|e| thrown(&e))?;
        let factory = self.get_config_cache_factory();
        let path = self.get_catalogue_cache_path(locale);
        let mut failure = None;
        let cache = factory.cache(&path, &mut |cache: &mut dyn ConfigCacheInterface| {
            if let Err(e) = self.dump_catalogue(locale, cache) {
                failure = Some(e);
                return Err(symfony_config::Error::new(
                    symfony_config::Class::Runtime,
                    "the catalogue could not be written",
                ));
            }
            Ok(())
        });
        if let Some(e) = failure {
            return Err(e);
        }
        let cache = cache.map_err(|e| config_thrown(&e))?;
        if self.has_catalogue(locale) {
            /* Catalogue has been initialized as it was written out to cache. */
            return Ok(());
        }
        /* Read catalogue from cache. */
        let path = cache.get_path().to_vec();
        let content = std::fs::read(
            php2rs_compatibility_tools::value::path::to_path(&path).unwrap_or_default(),
        )
        .map_err(|e| {
            Thrown::new(
                "Error",
                format!(
                    "Failed opening required '{}': {e}",
                    String::from_utf8_lossy(&path)
                ),
                0,
            )
        })?;
        let catalogue = read_cached_catalogue(&content).map_err(|e| {
            Thrown::new(
                Class::Refused.name(),
                format!(
                    "the cached catalogue \"{}\" is not read: {} on line {} column {}",
                    String::from_utf8_lossy(&path),
                    e.message,
                    e.line,
                    e.column
                ),
                0,
            )
        })?;
        self.lock().set_catalogue(locale, catalogue);
        Ok(())
    }

    fn dump_catalogue(
        &self,
        locale: &str,
        cache: &mut dyn ConfigCacheInterface,
    ) -> Result<(), Thrown> {
        self.initialize_catalogue(locale)?;
        let catalogue = self
            .lock()
            .catalogue(locale)
            .ok_or_else(|| Thrown::new("Error", format!("Undefined array key \"{locale}\""), 0))?;
        let mut content = b"<?php\n\nuse Symfony\\Component\\Translation\\MessageCatalogue;\n\n$catalogue = new MessageCatalogue('".to_vec();
        content.extend_from_slice(locale.as_bytes());
        content.extend_from_slice(b"', ");
        content.extend_from_slice(&var_export(&Value::Array(get_all_messages(&catalogue))));
        content.extend_from_slice(b");\n\n");
        content.extend_from_slice(&get_fallback_content(&catalogue));
        content.extend_from_slice(b"\nreturn $catalogue;\n");
        let resources = catalogue.get_resources();
        cache
            .write(&content, Some(&resources))
            .map_err(|e| config_thrown(&e))
    }

    /// `getCatalogueCachePath($locale)`.
    fn get_catalogue_cache_path(&self, locale: &str) -> Vec<u8> {
        let vary = self.lock().cache_vary.clone();
        let serialized =
            php2rs_compatibility_tools::value::serialize::serialize(&Value::Array(vary));
        let hash = twox_hash::XxHash3_128::oneshot(serialized.as_bytes()).to_be_bytes();
        let encoded = php2rs_compatibility_tools::value::base64::encode(&hash);
        let part: String = encoded
            .chars()
            .take(7)
            .map(|c| if c == '/' { '_' } else { c })
            .collect();
        let mut path = self.cache_dir.clone().unwrap_or_default();
        path.extend_from_slice(b"/catalogue.");
        path.extend_from_slice(locale.as_bytes());
        path.push(b'.');
        path.extend_from_slice(part.as_bytes());
        path.extend_from_slice(b".php");
        path
    }

    /// `doLoadCatalogue($locale)`, then the subclass's own part.
    pub fn do_load_catalogue(&self, locale: &str) -> Result<(), Thrown> {
        let _loading = self.begin_loading();
        let catalogue = MessageCatalogue::new(locale, PhpArray::new());
        let (resources, loaders) = {
            let mut state = self.lock();
            state.set_catalogue(locale, catalogue.clone());
            let resources = state
                .resources
                .iter()
                .find(|(l, _)| l == locale)
                .map_or_else(Vec::new, |(_, r)| r.clone());
            (resources, state.loaders.clone())
        };
        for (format, resource, domain) in &resources {
            let Some(loader) = loaders.get(format) else {
                let message = match resource {
                    Value::String(s) => format!(
                        "No loader is registered for the \"{format}\" format when loading the \"{}\" resource.",
                        s.to_string_lossy()
                    ),
                    _ => format!("No loader is registered for the \"{format}\" format."),
                };
                return Err(Thrown::new(Class::Runtime.name(), message, 0));
            };
            let messages = loader
                .load_value(resource, locale.as_bytes(), domain.as_bytes())
                .map_err(|e| thrown(&e))?;
            catalogue.add_catalogue(&messages).map_err(|e| thrown(&e))?;
        }
        if let Some(subclass) = &self.subclass {
            subclass.after_do_load_catalogue(&catalogue)?;
        }
        Ok(())
    }

    fn load_fallback_catalogues(&self, locale: &str) -> Result<(), Thrown> {
        let mut current = self
            .lock()
            .catalogue(locale)
            .ok_or_else(|| Thrown::new("Error", format!("Undefined array key \"{locale}\""), 0))?;
        for fallback in self.compute_fallback_locales(locale)? {
            if !self.has_catalogue(&fallback) {
                self.initialize_catalogue(&fallback)?;
            }
            let loaded = self.lock().catalogue(&fallback).ok_or_else(|| {
                Thrown::new("Error", format!("Undefined array key \"{fallback}\""), 0)
            })?;
            let fallback_catalogue =
                MessageCatalogue::new(fallback.as_str(), get_all_messages(&loaded));
            for resource in loaded.get_resources() {
                fallback_catalogue.add_resource(resource);
            }
            current
                .add_fallback_catalogue(&fallback_catalogue)
                .map_err(|e| thrown(&e))?;
            current = fallback_catalogue;
        }
        Ok(())
    }

    /// `computeFallbackLocales($locale)`.
    pub fn compute_fallback_locales(&self, locale: &str) -> Result<Vec<String>, Thrown> {
        let provider = self.lock().locale_fallback_provider.clone();
        let computed = provider
            .compute_fallback_locales(locale)
            .map_err(|e| thrown(&e))?;
        match &self.subclass {
            Some(subclass) => subclass.compute_fallback_locales(locale, computed),
            None => Ok(computed),
        }
    }

    fn get_config_cache_factory(&self) -> SharedConfigCacheFactory {
        let mut state = self.lock();
        Arc::clone(
            state
                .config_cache_factory
                .get_or_insert_with(|| Arc::new(ConfigCacheFactory::new(self.debug))),
        )
    }
}

impl TranslatorInterface for Translator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        domain: Option<&str>,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        self.trans_message(id, parameters, domain, locale)
    }

    fn get_locale(&self) -> String {
        Self::get_locale(self)
    }
}

/// `$key` as a value.
fn key_value(key: &Key) -> Value {
    match key {
        Key::Int(i) => Value::Int(*i),
        Key::Str(s) => Value::String(s.clone()),
    }
}

/// `getAllMessages($catalogue)`: each domain's messages, its `+intl-icu`
/// messages first under their own domain.
pub fn get_all_messages(catalogue: &MessageCatalogue) -> PhpArray {
    let mut all_messages = PhpArray::new();
    for (domain, messages) in catalogue.all(None).iter() {
        let domain = match domain {
            Key::Int(i) => i.to_string().into_bytes(),
            Key::Str(s) => s.as_bytes().to_vec(),
        };
        let mut messages = messages.as_array().cloned().unwrap_or_default();
        let mut intl_domain = domain.clone();
        intl_domain.extend_from_slice(INTL_DOMAIN_SUFFIX.as_bytes());
        let intl_messages = catalogue.all(Some(&intl_domain));
        if !intl_messages.is_empty() {
            for key in intl_messages.keys() {
                messages.remove(key);
            }
            all_messages.insert(Key::from_bytes(&intl_domain), Value::Array(intl_messages));
        }
        if !messages.is_empty() {
            all_messages.insert(Key::from_bytes(&domain), Value::Array(messages));
        }
    }
    all_messages
}

/// `ucfirst(preg_replace('/[^a-z0-9_]/i', '_', $locale))`.
fn suffix(locale: &[u8]) -> Vec<u8> {
    let mut s: Vec<u8> = locale
        .iter()
        .map(|&b| {
            if b.is_ascii_alphanumeric() || b == b'_' {
                b
            } else {
                b'_'
            }
        })
        .collect();
    if let Some(first) = s.first_mut() {
        *first = first.to_ascii_uppercase();
    }
    s
}

/// `getFallbackContent($catalogue)`.
fn get_fallback_content(catalogue: &MessageCatalogue) -> Vec<u8> {
    let mut content = Vec::new();
    let mut current: Vec<u8> = Vec::new();
    let mut fallback_catalogue = catalogue.get_fallback_catalogue();
    while let Some(fallback) = fallback_catalogue {
        let locale = fallback.get_locale();
        let fallback_suffix = suffix(locale.as_bytes());
        let current_suffix = suffix(&current);
        content.extend_from_slice(b"$catalogue");
        content.extend_from_slice(&fallback_suffix);
        content.extend_from_slice(b" = new MessageCatalogue('");
        content.extend_from_slice(locale.as_bytes());
        content.extend_from_slice(b"', ");
        content.extend_from_slice(&var_export(&Value::Array(get_all_messages(&fallback))));
        content.extend_from_slice(b");\n$catalogue");
        content.extend_from_slice(&current_suffix);
        content.extend_from_slice(b"->addFallbackCatalogue($catalogue");
        content.extend_from_slice(&fallback_suffix);
        content.extend_from_slice(b");\n");
        current = locale.as_bytes().to_vec();
        fallback_catalogue = fallback.get_fallback_catalogue();
    }
    content
}

/// A `$name` variable.
fn variable(parser: &mut Parser<'_>) -> Result<Vec<u8>, Unsupported> {
    parser.skip_trivia();
    if !parser.eat(b'$') {
        return Err(parser.error("expected a variable"));
    }
    let mut name = Vec::new();
    while let Some(c) = parser
        .peek()
        .filter(|c| c.is_ascii_alphanumeric() || *c == b'_')
    {
        parser.eat(c);
        name.push(c);
    }
    Ok(name)
}

fn expect(parser: &mut Parser<'_>, text: &[u8]) -> Result<(), Unsupported> {
    parser.skip_trivia();
    if parser.eat_bytes(text) {
        Ok(())
    } else {
        Err(parser.error(&format!("expected `{}`", String::from_utf8_lossy(text))))
    }
}

/// `include` of a cached catalogue file: the statements `dumpCatalogue()`
/// writes, read as data.
pub fn read_cached_catalogue(content: &[u8]) -> Result<MessageCatalogue, Unsupported> {
    let mut parser = Parser::new(content);
    parser.open_tag()?;
    parser.skip_trivia();
    if parser.keyword(b"use") {
        expect(
            &mut parser,
            b"Symfony\\Component\\Translation\\MessageCatalogue",
        )?;
        expect(&mut parser, b";")?;
    }
    let mut variables: Vec<(Vec<u8>, MessageCatalogue)> = Vec::new();
    let find = |variables: &[(Vec<u8>, MessageCatalogue)], name: &[u8]| {
        variables
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, c)| c.clone())
    };
    loop {
        parser.skip_trivia();
        if parser.keyword(b"return") {
            let name = variable(&mut parser)?;
            expect(&mut parser, b";")?;
            return find(&variables, &name).ok_or_else(|| parser.error("undefined variable"));
        }
        let name = variable(&mut parser)?;
        parser.skip_trivia();
        if parser.eat_bytes(b"->") {
            expect(&mut parser, b"addFallbackCatalogue(")?;
            let argument = variable(&mut parser)?;
            expect(&mut parser, b")")?;
            expect(&mut parser, b";")?;
            let (Some(target), Some(fallback)) =
                (find(&variables, &name), find(&variables, &argument))
            else {
                return Err(parser.error("undefined variable"));
            };
            target
                .add_fallback_catalogue(&fallback)
                .map_err(|_| parser.error("circular fallback catalogues"))?;
            continue;
        }
        expect(&mut parser, b"=")?;
        parser.skip_trivia();
        if !parser.keyword(b"new") {
            return Err(parser.error("expected `new MessageCatalogue(...)`"));
        }
        expect(&mut parser, b"MessageCatalogue(")?;
        parser.skip_trivia();
        let locale = parser.expression()?;
        expect(&mut parser, b",")?;
        parser.skip_trivia();
        let messages = parser.expression()?;
        expect(&mut parser, b")")?;
        expect(&mut parser, b";")?;
        let (Value::String(locale), Value::Array(messages)) = (locale, messages) else {
            return Err(parser.error("expected a locale and an array of messages"));
        };
        let catalogue = MessageCatalogue::new(locale, messages);
        variables.retain(|(n, _)| *n != name);
        variables.push((name, catalogue));
    }
}
