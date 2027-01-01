//! The `translator.default` service: [`Translator`] as a PHP object
//! value, with the class registry constructor a container creates it
//! with (`new Translator($container, $formatter, $defaultLocale,
//! $loaderIds, $options, $enabledLocales)`) and the methods the
//! container and the services call on it.
//!
//! `$container` is the service locator `TranslatorPass` gives: it is
//! read through [`LocatorContainer`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation DependencyInjection/Translator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_dependency_injection::ClassRegistry;
use symfony_dependency_injection::class_metadata::ClassMetadata;
use symfony_dependency_injection::config::run_time::ConfigCacheFactoryObject;
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::service_locator::ServiceLocator;

use super::services::{LOCALE_AWARE_INTERFACE, MessageFormatterObject, translator_bag_value};
use super::translator::Translator;
use super::{TRANSLATOR_BAG_INTERFACE, TRANSLATOR_INTERFACE};
use crate::data_collector_translator::TranslatorBag;
use crate::loader::LoaderObject;
use crate::message_catalogue::MessageCatalogue;
use crate::message_catalogue_object::MessageCatalogueObject;
use crate::translator::Translator as BaseTranslator;

/// `Symfony\Component\Translation\DependencyInjection\Translator`.
pub const TRANSLATOR: &str = "Symfony\\Component\\Translation\\DependencyInjection\\Translator";

/// The classes and interfaces a translator object is an instance of.
const TRANSLATOR_TYPES: &[&str] = &[
    TRANSLATOR,
    "Symfony\\Component\\Translation\\Translator",
    TRANSLATOR_INTERFACE,
    TRANSLATOR_BAG_INTERFACE,
    LOCALE_AWARE_INTERFACE,
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface",
];

/// A service locator (or any object with `get()` and `has()`) as the
/// container the translator gets its loaders from.
pub struct LocatorContainer(Value);

impl LocatorContainer {
    /// The locator `value`.
    pub const fn new(value: Value) -> Self {
        Self(value)
    }

    fn call(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.0.as_object()?.call_method(name, arguments)
    }
}

fn di_error(thrown: &Thrown) -> Error {
    Error::new(
        ErrorKind::Other(thrown.class.clone()),
        thrown.message.to_string_lossy().into_owned(),
    )
}

fn not_supported(name: &str) -> Error {
    Error::new(
        ErrorKind::Other("BadMethodCallException".to_owned()),
        format!("The translation loaders locator has no {name}()."),
    )
}

impl ContainerInterface for LocatorContainer {
    fn set(&self, _id: &str, _service: Option<Value>) -> symfony_dependency_injection::Result<()> {
        Err(not_supported("set"))
    }

    fn get(
        &self,
        id: &str,
        invalid_behavior: InvalidBehavior,
    ) -> symfony_dependency_injection::Result<Option<Value>> {
        if let Some(locator) = self
            .0
            .as_object()
            .and_then(|o| o.downcast_ref::<ServiceLocator>())
        {
            if !locator.has(id) && invalid_behavior != InvalidBehavior::Exception {
                return Ok(None);
            }
            return locator.get(id).map(Some);
        }
        match self.call("get", &[Value::from(id)]) {
            Some(result) => result.map(Some).map_err(|e| di_error(&e)),
            None => Err(not_supported("get")),
        }
    }

    fn has(&self, id: &str) -> bool {
        if let Some(locator) = self
            .0
            .as_object()
            .and_then(|o| o.downcast_ref::<ServiceLocator>())
        {
            return locator.has(id);
        }
        matches!(self.call("has", &[Value::from(id)]), Some(Ok(v)) if v.is_truthy())
    }

    fn initialized(&self, _id: &str) -> bool {
        false
    }

    fn get_parameter(&self, _name: &str) -> symfony_dependency_injection::Result<Value> {
        Err(not_supported("getParameter"))
    }

    fn has_parameter(&self, _name: &str) -> bool {
        false
    }

    fn set_parameter(
        &self,
        _name: &str,
        _value: Value,
    ) -> symfony_dependency_injection::Result<()> {
        Err(not_supported("setParameter"))
    }
}

fn string_of(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

fn strings_of(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(values)) => values.values().map(string_of).collect(),
        _ => Vec::new(),
    }
}

/// `$translator->$name(...$arguments)` for the methods of the component's
/// `Translator` beyond `trans()` and `getLocale()`: for the container value
/// of a translator that extends it ([`translator_bag_value`]).
pub fn call_translator_method(
    translator: &BaseTranslator,
    name: &str,
    arguments: &[Value],
) -> Option<Result<Value, Thrown>> {
    let argument = |i: usize| arguments.get(i).cloned().unwrap_or_default();
    let optional = |i: usize| arguments.get(i).filter(|v| !v.is_null()).map(string_of);
    Some(match name.to_ascii_lowercase().as_str() {
        "setlocale" => translator
            .set_locale(&string_of(&argument(0)))
            .map(|()| Value::Null),
        "setfallbacklocales" => {
            let locales = strings_of(arguments.first());
            let locales: Vec<&str> = locales.iter().map(String::as_str).collect();
            translator
                .set_fallback_locales(&locales)
                .map(|()| Value::Null)
        }
        "getfallbacklocales" => Ok(Value::Array(PhpArray::list(
            translator
                .get_fallback_locales()
                .into_iter()
                .map(Value::from),
        ))),
        "getcatalogue" => translator
            .get_catalogue(optional(0).as_deref())
            .map(MessageCatalogueObject::value),
        "getcatalogues" => Ok(catalogue_values(translator.get_catalogues())),
        "addloader" => {
            let loader = argument(1);
            match LoaderObject::of(&loader) {
                Some(loader) => {
                    translator.add_loader(&string_of(&argument(0)), loader);
                    Ok(Value::Null)
                }
                None => Err(Thrown::new(
                    "TypeError",
                    format!(
                        "Symfony\\Component\\Translation\\Translator::addLoader(): Argument #2 ($loader) must be of type Symfony\\Component\\Translation\\Loader\\LoaderInterface, {} given",
                        loader.debug_type()
                    ),
                    0,
                )),
            }
        }
        "setconfigcachefactory" => {
            if let Some(factory) = ConfigCacheFactoryObject::of(&argument(0)) {
                translator.set_config_cache_factory(Arc::new(factory));
            }
            Ok(Value::Null)
        }
        "addresource" => {
            let domain = optional(3);
            translator
                .add_resource(
                    &string_of(&argument(0)),
                    argument(1),
                    &string_of(&argument(2)),
                    domain.as_deref(),
                )
                .map(|()| Value::Null)
        }
        "addglobalparameter" => {
            translator.add_global_parameter(&string_of(&argument(0)), argument(1));
            Ok(Value::Null)
        }
        "getglobalparameters" => Ok(Value::Array(translator.get_global_parameters())),
        _ => return None,
    })
}

/// Catalogues as a PHP list.
pub(super) fn catalogue_values(catalogues: Vec<MessageCatalogue>) -> Value {
    Value::Array(PhpArray::list(
        catalogues.into_iter().map(MessageCatalogueObject::value),
    ))
}

/// The methods that the container's translator overrides, then those of
/// the component's.
fn call(translator: &Translator, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
    let argument = |i: usize| arguments.get(i).cloned().unwrap_or_default();
    let optional = |i: usize| arguments.get(i).filter(|v| !v.is_null()).map(string_of);
    Some(match name.to_ascii_lowercase().as_str() {
        "addresource" => {
            let domain = optional(3);
            translator
                .add_resource(
                    &string_of(&argument(0)),
                    argument(1),
                    &string_of(&argument(2)),
                    domain.as_deref(),
                )
                .map(|()| Value::Null)
        }
        "warmup" => {
            let build_dir = optional(1);
            translator
                .warm_up(&string_of(&argument(0)), build_dir.as_deref())
                .map(|files| Value::Array(PhpArray::list(files.into_iter().map(Value::from))))
        }
        _ => return call_translator_method(translator, name, arguments),
    })
}

/// `translator` as the PHP object a container holds.
pub fn translator_value(translator: Arc<Translator>) -> Value {
    let methods = Arc::clone(&translator);
    translator_bag_value(
        TRANSLATOR_TYPES,
        translator,
        Arc::new(move |name, arguments| call(&methods, name, arguments)),
    )
}

impl TranslatorBag for Translator {
    fn get_catalogue(&self, locale: Option<&str>) -> Result<MessageCatalogue, Thrown> {
        (**self).get_catalogue(locale)
    }

    fn get_catalogues(&self) -> Vec<MessageCatalogue> {
        (**self).get_catalogues()
    }

    fn set_locale(&self, locale: &str) -> Result<(), Thrown> {
        (**self).set_locale(locale)
    }

    fn get_fallback_locales(&self) -> Option<Vec<String>> {
        Some((**self).get_fallback_locales())
    }

    fn get_global_parameters(&self) -> Option<PhpArray> {
        Some((**self).get_global_parameters())
    }

    fn warm_up(
        &self,
        cache_dir: &str,
        build_dir: Option<&str>,
    ) -> Option<Result<Vec<String>, Thrown>> {
        Some(Self::warm_up(self, cache_dir, build_dir))
    }
}

fn thrown_error(thrown: &Thrown) -> Error {
    di_error(thrown)
}

/// `new Translator($container, $formatter, $defaultLocale, $loaderIds,
/// $options, $enabledLocales)`, by position or by name.
fn construct(arguments: &PhpArray) -> symfony_dependency_injection::Result<Value> {
    let argument = |i: i64, name: &str| {
        arguments
            .get(&Key::Int(i))
            .or_else(|| arguments.get(&Key::from(name)))
            .cloned()
            .unwrap_or_default()
    };
    let container: Arc<dyn ContainerInterface> =
        Arc::new(LocatorContainer::new(argument(0, "container")));
    let formatter = argument(1, "formatter");
    let formatter = MessageFormatterObject::of(&formatter).ok_or_else(|| {
        Error::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{TRANSLATOR}::__construct(): Argument #2 ($formatter) must be of type Symfony\\Component\\Translation\\Formatter\\MessageFormatterInterface, {} given",
                formatter.debug_type()
            ),
        )
    })?;
    let loader_ids = match argument(3, "loaderIds") {
        Value::Array(ids) => ids
            .iter()
            .map(|(id, aliases)| {
                (
                    String::from_utf8_lossy(&id.bytes()).into_owned(),
                    strings_of(Some(aliases)),
                )
            })
            .collect(),
        _ => Vec::new(),
    };
    let options = match argument(4, "options") {
        Value::Array(options) => options,
        _ => PhpArray::new(),
    };
    let enabled_locales = strings_of(Some(&argument(5, "enabledLocales")));
    let translator = Translator::new(
        container,
        formatter,
        &string_of(&argument(2, "defaultLocale")),
        loader_ids,
        &options,
        enabled_locales,
    )
    .map_err(|e| thrown_error(&e))?;
    Ok(translator_value(Arc::new(translator)))
}

/// Declares to `registry` the constructor of `translator.default`. The
/// metadata the registry already has (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(TRANSLATOR)
        .map_or_else(
            || ClassMetadata::class(TRANSLATOR).with_interfaces(&TRANSLATOR_TYPES[2..]),
            |c| (*c).clone(),
        )
        .with_constructor(construct);
    registry.add_class(class);
}
