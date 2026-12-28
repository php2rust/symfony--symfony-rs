//! Port of Symfony\Component\Translation\DependencyInjection\Translator.php: the
//! translation component's translator, which gets its loaders from the
//! container (`$loaderIds`: service id to format aliases) and defers the
//! added resources and the `resource_files` option until a catalogue is
//! first initialized. Each loaded catalogue gets a resource for each
//! scanned directory (for a directory of a vendor package, the
//! `installed.json` file of its vendor directory), and `warmUp()` dumps the catalogues of the enabled
//! locales.
//!
//! The upstream class extends the component's translator. Here it holds
//! one ([`BaseTranslator`], reached through `Deref`) and its overrides of
//! `initializeCatalogue()` and `doLoadCatalogue()` run as that
//! translator's [`TranslatorSubclass`] hooks. Errors are the exceptions as
//! thrown PHP values.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation DependencyInjection/Translator.php

use std::ops::Deref;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use php2rs_compatibility_tools::value::path::basename;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_config::resource::ResourceInterface;
use symfony_config::resource::composer_resource::ComposerResource;
use symfony_config::resource::directory_resource::DirectoryResource;
use symfony_config::resource::file_existence_resource::FileExistenceResource;
use symfony_config::resource::file_resource::FileResource;
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_translation_contracts::TranslatorInterface;

use crate::exception::{Class, Error};
use crate::formatter::MessageFormatterInterface;
use crate::loader::LoaderObject;
use crate::message_catalogue::MessageCatalogue;
use crate::translator::{Translator as BaseTranslator, TranslatorSubclass};

/// The options the translator knows, in upstream's order.
const OPTIONS: [&str; 5] = [
    "cache_dir",
    "debug",
    "resource_files",
    "scanned_directories",
    "cache_vary",
];

/// A resource `addResource()` deferred: format, resource, locale, domain.
type DeferredResource = (String, Value, String, Option<String>);

/// `$resources` and `$resourceFiles`, which change as resources are added.
#[derive(Default)]
struct Deferred {
    resources: Vec<DeferredResource>,
    /// `$resourceFiles`: the files of each locale.
    resource_files: Vec<Vec<Value>>,
}

/// The overriding part of the translator.
struct Overrides {
    container: Arc<dyn ContainerInterface>,
    /// `$loaderIds`: service id, then the formats it loads.
    loader_ids: Vec<(String, Vec<String>)>,
    scanned_directories: Vec<Vec<u8>>,
    deferred: Mutex<Deferred>,
    /// `$vendors`, once `findVendor()` asked for it.
    vendors: OnceLock<Vec<Vec<u8>>>,
}

/// `realpath($path)`, or `None` for `false`.
fn realpath(path: &[u8]) -> Option<Vec<u8>> {
    let resolved =
        std::fs::canonicalize(php2rs_compatibility_tools::value::path::to_path(path)?).ok()?;
    Some(php2rs_compatibility_tools::value::path::from_path(
        &resolved,
    ))
}

fn thrown(error: &Error) -> Thrown {
    error.to_thrown()
}

fn config_thrown(error: &symfony_config::Error) -> Thrown {
    Thrown::new(error.class().name(), error.get_message(), error.get_code())
}

impl Overrides {
    fn lock(&self) -> MutexGuard<'_, Deferred> {
        self.deferred.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `addResource()`.
    fn add_resource(
        &self,
        format: &str,
        resource: Value,
        locale: &str,
        domain: Option<&str>,
    ) -> Result<(), Thrown> {
        if !self.lock().resource_files.is_empty() {
            self.add_resource_files()?;
        }
        self.lock().resources.push((
            format.to_owned(),
            resource,
            locale.to_owned(),
            domain.map(str::to_owned),
        ));
        Ok(())
    }

    /// `addResourceFiles()`.
    fn add_resource_files(&self) -> Result<(), Thrown> {
        let files_by_locale = std::mem::take(&mut self.lock().resource_files);
        for files in files_by_locale {
            for file in files {
                let Some(path) = file.to_php_string() else {
                    return Err(Thrown::new(
                        "TypeError",
                        format!(
                            "basename(): Argument #1 ($path) must be of type string, {} given",
                            file.debug_type()
                        ),
                        0,
                    ));
                };
                // filename is domain.locale.format
                let name = String::from_utf8_lossy(basename(path.as_bytes())).into_owned();
                let mut parts: Vec<&str> = name.split('.').collect();
                let format = parts.pop().unwrap_or_default().to_owned();
                let Some(locale) = parts.pop() else {
                    return Err(Thrown::new(
                        "TypeError",
                        "Symfony\\Component\\Translation\\DependencyInjection\\Translator::addResource(): Argument #3 ($locale) must be of type string, null given",
                        0,
                    ));
                };
                let locale = locale.to_owned();
                let domain = parts.join(".");
                self.add_resource(&format, Value::String(path), &locale, Some(&domain))?;
            }
        }
        Ok(())
    }
}

impl Overrides {
    /// `findVendor($directory)`.
    fn find_vendor(&self, directory: &[u8]) -> Option<&[u8]> {
        let vendors = self
            .vendors
            .get_or_init(|| ComposerResource::new().get_vendors());
        let resolved = realpath(directory);
        let directory = resolved.as_deref().unwrap_or(directory);
        vendors
            .iter()
            .find(|vendor| {
                directory
                    .strip_prefix(vendor.as_slice())
                    .and_then(<[u8]>::first)
                    .is_some_and(|separator| {
                        [b'/', std::path::MAIN_SEPARATOR as u8].contains(separator)
                    })
            })
            .map(Vec::as_slice)
    }
}

impl TranslatorSubclass for Overrides {
    /// `initializeCatalogue()` runs `initialize()` first.
    fn before_initialize_catalogue(&self, translator: &BaseTranslator) -> Result<(), Thrown> {
        if !self.lock().resource_files.is_empty() {
            self.add_resource_files()?;
        }
        let resources = std::mem::take(&mut self.lock().resources);
        for (format, resource, locale, domain) in resources {
            translator.add_resource(&format, resource, &locale, domain.as_deref())?;
        }

        for (id, aliases) in &self.loader_ids {
            for alias in aliases {
                let service = self
                    .container
                    .get(id, InvalidBehavior::Exception)
                    .map_err(|e| Thrown::new(e.class(), e.message(), e.code()))?
                    .unwrap_or(Value::Null);
                let loader = LoaderObject::of(&service).ok_or_else(|| {
                    Thrown::new(
                        "TypeError",
                        format!(
                            "Symfony\\Component\\Translation\\Translator::addLoader(): Argument #2 ($loader) must be of type Symfony\\Component\\Translation\\Loader\\LoaderInterface, {} given",
                            service.debug_type()
                        ),
                        0,
                    )
                })?;
                translator.add_loader(alias, loader);
            }
        }
        Ok(())
    }

    /// `doLoadCatalogue()` then adds the scanned directories.
    fn after_do_load_catalogue(&self, catalogue: &MessageCatalogue) -> Result<(), Thrown> {
        let mut resources: Vec<Arc<dyn ResourceInterface>> = Vec::new();
        for directory in &self.scanned_directories {
            let exists = php2rs_compatibility_tools::value::path::to_path(directory)
                .is_some_and(|p| p.exists());
            let resource: Arc<dyn ResourceInterface> = if let Some(vendor) =
                self.find_vendor(directory)
            {
                // the directories of packages only change when installing them, which updates installed.json
                let mut installed = vendor.to_vec();
                installed.extend_from_slice(b"/composer/installed.json");
                Arc::new(FileResource::new(&installed).map_err(|e| config_thrown(&e))?)
            } else if exists {
                Arc::new(DirectoryResource::new(directory, None).map_err(|e| config_thrown(&e))?)
            } else {
                Arc::new(FileExistenceResource::new(directory))
            };
            resources.push(resource);
        }
        for resource in resources {
            catalogue.add_resource(resource);
        }
        Ok(())
    }
}

/// `Translator`.
pub struct Translator {
    base: BaseTranslator,
    overrides: Arc<Overrides>,
    has_cache_dir: bool,
    /// `$resourceLocales`.
    resource_locales: Vec<String>,
    enabled_locales: Vec<String>,
}

impl std::fmt::Debug for Translator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Translator")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

fn key_string(key: &Key) -> String {
    String::from_utf8_lossy(&key.bytes()).into_owned()
}

fn list_of(value: Option<&Value>) -> Vec<Value> {
    match value {
        Some(Value::Array(array)) => array.values().cloned().collect(),
        _ => Vec::new(),
    }
}

impl Translator {
    /// `new Translator($container, $formatter, $defaultLocale, $loaderIds,
    /// $options, $enabledLocales)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an option it does not know, and what
    /// the component's constructor throws.
    pub fn new(
        container: Arc<dyn ContainerInterface>,
        formatter: Arc<dyn MessageFormatterInterface>,
        default_locale: &str,
        loader_ids: Vec<(String, Vec<String>)>,
        options: &PhpArray,
        enabled_locales: Vec<String>,
    ) -> Result<Self, Thrown> {
        // check option names
        let diff: Vec<String> = options
            .keys()
            .map(key_string)
            .filter(|k| !OPTIONS.contains(&k.as_str()))
            .collect();
        if !diff.is_empty() {
            return Err(thrown(&Error::new(
                Class::InvalidArgument,
                format!(
                    "The Translator does not support the following options: '{}'.",
                    diff.join("', '")
                ),
            )));
        }

        let option = |name: &str| options.get(&Key::from(name));
        let cache_dir = match option("cache_dir") {
            None | Some(Value::Null) => None,
            Some(value) => Some(value.to_php_string().unwrap_or_default()),
        };
        let debug = option("debug").is_some_and(Value::is_truthy);
        let (resource_locales, resource_files) = match option("resource_files") {
            Some(Value::Array(files)) => files
                .iter()
                .map(|(locale, files)| (key_string(locale), list_of(Some(files))))
                .unzip(),
            _ => (Vec::new(), Vec::new()),
        };
        let scanned_directories = list_of(option("scanned_directories"))
            .iter()
            .map(|d| d.to_php_string().unwrap_or_default().as_bytes().to_vec())
            .collect();
        let cache_vary = match option("cache_vary") {
            Some(Value::Array(vary)) => vary.clone(),
            _ => PhpArray::new(),
        };

        let overrides = Arc::new(Overrides {
            container,
            loader_ids,
            scanned_directories,
            deferred: Mutex::new(Deferred {
                resources: Vec::new(),
                resource_files,
            }),
            vendors: OnceLock::new(),
        });
        let base = BaseTranslator::new(
            default_locale,
            Some(formatter),
            cache_dir.as_ref().map(PhpString::as_bytes),
            debug,
            cache_vary,
        )?
        .with_subclass(Arc::clone(&overrides) as Arc<dyn TranslatorSubclass>);
        Ok(Self {
            base,
            overrides,
            has_cache_dir: cache_dir.is_some(),
            resource_locales,
            enabled_locales,
        })
    }

    /// The component's translator this one extends.
    pub fn base(&self) -> &BaseTranslator {
        &self.base
    }

    /// `warmUp($cacheDir, $buildDir)`.
    ///
    /// # Errors
    ///
    /// What loading a catalogue throws.
    pub fn warm_up(&self, cache_dir: &str, build_dir: Option<&str>) -> Result<Vec<String>, Thrown> {
        let _ = (cache_dir, build_dir);
        // skip warmUp when translator doesn't use cache
        if !self.has_cache_dir {
            return Ok(Vec::new());
        }

        let locales_to_warm_up = if self.enabled_locales.is_empty() {
            let mut locales = self.base.get_fallback_locales();
            locales.push(self.base.get_locale());
            locales.extend(self.resource_locales.iter().cloned());
            locales
        } else {
            self.enabled_locales.clone()
        };

        let mut seen: Vec<&str> = Vec::new();
        for locale in &locales_to_warm_up {
            if seen.contains(&locale.as_str()) {
                continue;
            }
            seen.push(locale);
            // reset catalogue in case it's already loaded during the dump of the other locales.
            self.base.unset_catalogue(locale);

            self.base.load_catalogue(locale)?;
        }

        Ok(Vec::new())
    }

    /// `addResource($format, $resource, $locale, $domain)`: kept until a
    /// catalogue is initialized.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a `resource_files` file whose name has no locale.
    pub fn add_resource(
        &self,
        format: &str,
        resource: Value,
        locale: &str,
        domain: Option<&str>,
    ) -> Result<(), Thrown> {
        self.overrides
            .add_resource(format, resource, locale, domain)
    }
}

impl Deref for Translator {
    type Target = BaseTranslator;

    fn deref(&self) -> &BaseTranslator {
        &self.base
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
        self.base.trans_message(id, parameters, domain, locale)
    }

    fn get_locale(&self) -> String {
        self.base.get_locale()
    }
}

#[cfg(test)]
mod tests {
    use super::basename;

    #[test]
    fn basename_is_the_last_part() {
        assert_eq!(basename(b"/a/b/messages.fr.yml/"), b"messages.fr.yml");
    }
}
