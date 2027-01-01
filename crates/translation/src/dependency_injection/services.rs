//! The services of symfony/translation as PHP object values, with the
//! class registry constructors a container creates them with:
//! `identity_translator`, `translator.formatter.default` and the
//! `translation.loader.*` loaders. [`TranslatorObject`] holds any
//! translator (a `TranslatorInterface` value), [`MessageFormatterObject`]
//! a message formatter.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_dependency_injection::ClassRegistry;
use symfony_dependency_injection::argument::rewindable_generator::RewindableGenerator;
use symfony_dependency_injection::bundle_support::service::{Service, add_class, typed_argument};
use symfony_dependency_injection::class_metadata::ClassMetadata;
use symfony_dependency_injection::logger_object::logger_of;
pub use symfony_translation_contracts::translator_object::{Methods, TranslatorObject};
use symfony_translation_contracts::{LocaleAwareInterface, TranslatorInterface};

use super::TRANSLATOR_INTERFACE;
use crate::data_collector_translator::{DataCollectorTranslator, TranslatorBag};
use crate::formatter::{IntlFormatterInterface, MessageFormatter, MessageFormatterInterface};
use crate::html_translator::HtmlTranslator;
use crate::identity_translator::IdentityTranslator;
use crate::loader::{
    CsvFileLoader, IcuDatFileLoader, IcuResFileLoader, IniFileLoader, JsonFileLoader,
    LoaderInterface, LoaderObject, MoFileLoader, PhpFileLoader, PoFileLoader, QtFileLoader,
    XliffFileLoader, YamlFileLoader,
};
use crate::locale_switcher::{self, LocaleSwitcher, LocaleSwitcherObject};
use crate::logging_translator::LoggingTranslator;
use crate::message_catalogue_object::MessageCatalogueObject;

/// `Symfony\Component\Translation\IdentityTranslator`.
pub const IDENTITY_TRANSLATOR: &str = "Symfony\\Component\\Translation\\IdentityTranslator";
/// `Symfony\Component\Translation\Formatter\MessageFormatter`.
pub const MESSAGE_FORMATTER: &str = "Symfony\\Component\\Translation\\Formatter\\MessageFormatter";
/// `Symfony\Contracts\Translation\LocaleAwareInterface`.
pub const LOCALE_AWARE_INTERFACE: &str = "Symfony\\Contracts\\Translation\\LocaleAwareInterface";

const MESSAGE_FORMATTER_TYPES: &[&str] = &[
    MESSAGE_FORMATTER,
    "Symfony\\Component\\Translation\\Formatter\\MessageFormatterInterface",
    "Symfony\\Component\\Translation\\Formatter\\IntlFormatterInterface",
];
const IDENTITY_TRANSLATOR_TYPES: &[&str] = &[
    IDENTITY_TRANSLATOR,
    TRANSLATOR_INTERFACE,
    LOCALE_AWARE_INTERFACE,
];

pub(super) fn string_of(value: &Value) -> Option<String> {
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
}

/// `IdentityTranslator`, which `setLocale()` changes.
#[derive(Debug, Default)]
struct SharedIdentityTranslator(Mutex<IdentityTranslator>);

impl TranslatorInterface for SharedIdentityTranslator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        domain: Option<&str>,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .trans(id, parameters, domain, locale)
    }

    fn get_locale(&self) -> String {
        TranslatorInterface::get_locale(&*self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// `new IdentityTranslator()`.
pub fn identity_translator() -> Value {
    let translator = Arc::new(SharedIdentityTranslator::default());
    let setter = Arc::clone(&translator);
    TranslatorObject::new(IDENTITY_TRANSLATOR_TYPES, translator)
        .with_methods(Arc::new(move |name, arguments| {
            name.eq_ignore_ascii_case("setLocale").then(|| {
                let locale = arguments.first().and_then(string_of).unwrap_or_default();
                setter
                    .0
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .set_locale(&locale);
                Ok(Value::Null)
            })
        }))
        .into_value()
}

/// A message formatter as a PHP object.
#[derive(Clone)]
pub struct MessageFormatterObject {
    types: &'static [&'static str],
    formatter: Arc<dyn MessageFormatterInterface>,
}

impl fmt::Debug for MessageFormatterObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MessageFormatterObject")
            .field("class", &self.types.first())
            .finish_non_exhaustive()
    }
}

impl MessageFormatterObject {
    /// `formatter` as an object of `types[0]`, an instance of every class
    /// and interface in `types`.
    pub fn value(
        types: &'static [&'static str],
        formatter: Arc<dyn MessageFormatterInterface>,
    ) -> Value {
        Value::new_object(Self { types, formatter })
    }

    /// The formatter a value holds.
    pub fn of(value: &Value) -> Option<Arc<dyn MessageFormatterInterface>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.formatter))
    }
}

impl PhpObject for MessageFormatterObject {
    fn class(&self) -> &str {
        self.types.first().copied().unwrap_or_default()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.types.iter().any(|t| t.eq_ignore_ascii_case(class))
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let format = |intl: bool| {
            let message = arguments
                .first()
                .and_then(Value::to_php_string)
                .unwrap_or_default();
            let locale = arguments.get(1).and_then(string_of).unwrap_or_default();
            let parameters = match arguments.get(2) {
                Some(Value::Array(parameters)) => parameters.clone(),
                _ => PhpArray::new(),
            };
            let formatted = if intl {
                match self.formatter.as_intl() {
                    Some(intl) => intl.format_intl(message.as_bytes(), &locale, &parameters),
                    None => {
                        return Err(Thrown::new(
                            "Error",
                            format!("Call to undefined method {}::formatIntl()", self.class()),
                            0,
                        ));
                    }
                }
            } else {
                self.formatter
                    .format(message.as_bytes(), &locale, &parameters)
            };
            formatted.map(Value::String)
        };
        match name.to_ascii_lowercase().as_str() {
            "format" => Some(format(false)),
            "formatintl" => Some(format(true)),
            _ => None,
        }
    }
}

/// An argument by position or by name.
pub(super) fn argument<'a>(
    arguments: &'a PhpArray,
    position: i64,
    name: &str,
) -> Option<&'a Value> {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .filter(|value| !value.is_null())
}

/// An intl formatter that calls `formatIntl()` of any object.
struct CallingIntlFormatter(Value);

impl IntlFormatterInterface for CallingIntlFormatter {
    fn format_intl(
        &self,
        message: &[u8],
        locale: &str,
        parameters: &PhpArray,
    ) -> Result<PhpString, Thrown> {
        let Value::Object(object) = &self.0 else {
            return Err(Thrown::new(
                "Error",
                format!(
                    "Call to a member function formatIntl() on {}",
                    self.0.debug_type()
                ),
                0,
            ));
        };
        let arguments = [
            Value::String(PhpString::from(message)),
            Value::from(locale),
            Value::Array(parameters.clone()),
        ];
        object
            .call_method("formatIntl", &arguments)
            .unwrap_or_else(|| {
                Err(Thrown::new(
                    "Error",
                    format!("Call to undefined method {}::formatIntl()", object.class()),
                    0,
                ))
            })
            .map(|v| v.to_php_string().unwrap_or_default())
    }
}

/// `new MessageFormatter($translator, $intlFormatter)`.
fn construct_message_formatter(arguments: &PhpArray) -> Value {
    let translator = argument(arguments, 0, "translator").and_then(TranslatorObject::of);
    let intl_formatter = argument(arguments, 1, "intlFormatter").map(|formatter| {
        Arc::new(CallingIntlFormatter(formatter.clone())) as Arc<dyn IntlFormatterInterface>
    });
    MessageFormatterObject::value(
        MESSAGE_FORMATTER_TYPES,
        Arc::new(MessageFormatter::new(translator, intl_formatter)),
    )
}

/// `array_map('strval', $values)` of an array argument.
fn strings(values: Option<&Value>) -> Vec<Vec<u8>> {
    match values {
        Some(Value::Array(values)) => values
            .values()
            .filter_map(Value::to_php_string)
            .map(|value| value.as_bytes().to_vec())
            .collect(),
        _ => Vec::new(),
    }
}

/// A loader class and the loader its constructor makes.
type LoaderFactory = (&'static str, fn(&PhpArray) -> Arc<dyn LoaderInterface>);

/// The loaders of `translation.loader.*` this port has.
const LOADERS: [LoaderFactory; 11] = [
    (
        "Symfony\\Component\\Translation\\Loader\\PhpFileLoader",
        |_| Arc::new(PhpFileLoader),
    ),
    (
        "Symfony\\Component\\Translation\\Loader\\YamlFileLoader",
        |_| Arc::new(YamlFileLoader::new()),
    ),
    (
        "Symfony\\Component\\Translation\\Loader\\XliffFileLoader",
        |arguments| {
            let dirs = argument(arguments, 0, "skipValidationDirs");
            Arc::new(XliffFileLoader::new(strings(dirs)))
        },
    ),
    (
        "Symfony\\Component\\Translation\\Loader\\PoFileLoader",
        |_| Arc::new(PoFileLoader),
    ),
    (
        "Symfony\\Component\\Translation\\Loader\\MoFileLoader",
        |_| Arc::new(MoFileLoader),
    ),
    (
        "Symfony\\Component\\Translation\\Loader\\QtFileLoader",
        |_| Arc::new(QtFileLoader),
    ),
    (
        "Symfony\\Component\\Translation\\Loader\\CsvFileLoader",
        |_| Arc::new(CsvFileLoader::new()),
    ),
    (
        "Symfony\\Component\\Translation\\Loader\\IcuResFileLoader",
        |_| Arc::new(IcuResFileLoader),
    ),
    (
        "Symfony\\Component\\Translation\\Loader\\IcuDatFileLoader",
        |_| Arc::new(IcuDatFileLoader),
    ),
    (
        "Symfony\\Component\\Translation\\Loader\\IniFileLoader",
        |_| Arc::new(IniFileLoader),
    ),
    (
        "Symfony\\Component\\Translation\\Loader\\JsonFileLoader",
        |_| Arc::new(JsonFileLoader),
    ),
];

/// The services of an iterable argument (a `RewindableGenerator` or an
/// array).
pub(super) fn iterable(value: &Value) -> Result<Vec<Value>, Thrown> {
    if let Some(generator) =
        symfony_dependency_injection::object::downcast::<RewindableGenerator>(value)
    {
        return generator
            .get_iterator()
            .map(|pair| {
                pair.map(|(_, service)| service)
                    .map_err(|e| Thrown::new(e.class(), e.message(), e.code()))
            })
            .collect();
    }
    Ok(value
        .as_array()
        .map_or_default(|array| array.iter().map(|(_, v)| v.clone()).collect()))
}

/// `new LocaleSwitcher($locale, $localeAwareServices, $requestContext)`.
fn construct_locale_switcher(arguments: &PhpArray) -> Value {
    let locale = argument(arguments, 0, "locale")
        .and_then(string_of)
        .unwrap_or_default();
    let services = argument(arguments, 1, "localeAwareServices")
        .cloned()
        .unwrap_or_default();
    let request_context = argument(arguments, 2, "requestContext")
        .filter(|context| !context.is_null())
        .cloned();
    LocaleSwitcherObject::value(Arc::new(LocaleSwitcher::with_iterable(
        &locale,
        move || iterable(&services),
        request_context,
    )))
}

/// Declares to `registry` the constructors of the services: the
/// identity translator, the message formatter, the locale switcher and
/// the loaders. The
/// metadata the registry already has (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    register_data_collector_translator(registry);
    register_logging_translator(registry);
    #[cfg(feature = "data-collector")]
    crate::data_collector::services::register_classes(registry);
    let mut add = |class: &str, constructor: Arc<dyn Fn(&PhpArray) -> Value + Send + Sync>| {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(move |arguments| Ok(constructor(arguments)));
        registry.add_class(metadata);
    };
    add(IDENTITY_TRANSLATOR, Arc::new(|_| identity_translator()));
    add(MESSAGE_FORMATTER, Arc::new(construct_message_formatter));
    add(locale_switcher::CLASS, Arc::new(construct_locale_switcher));
    add(HTML_TRANSLATOR, Arc::new(construct_html_translator));
    for (class, loader) in LOADERS {
        add(
            class,
            Arc::new(move |arguments| LoaderObject::value(class, loader(arguments))),
        );
    }
}

/// `Symfony\Component\Translation\HtmlTranslator`.
pub const HTML_TRANSLATOR: &str = "Symfony\\Component\\Translation\\HtmlTranslator";

/// The HTML translator of a `translator.html` service.
pub fn html_translator_of(value: &Value) -> Option<Arc<HtmlTranslator>> {
    Service::<Arc<HtmlTranslator>>::of(value).cloned()
}

/// `new HtmlTranslator($translator, $charset)`.
fn construct_html_translator(arguments: &PhpArray) -> Value {
    let given = argument(arguments, 0, "translator")
        .cloned()
        .unwrap_or_default();
    let translator = match (translator_bag_of(&given), TranslatorObject::of(&given)) {
        (Some(bag), _) => HtmlTranslator::new(bag),
        (None, Some(translator)) => HtmlTranslator::with_translator(translator),
        (None, None) => HtmlTranslator::with_translator(Arc::new(IdentityTranslator::default())),
    };
    let translator = match argument(arguments, 1, "charset").and_then(string_of) {
        Some(charset) => translator.with_charset(&charset),
        None => translator,
    };
    Service::new(HTML_TRANSLATOR, Arc::new(translator))
        .with_methods(&["trans"], |translator, name, arguments| {
            name.eq_ignore_ascii_case("trans").then(|| {
                let array = |i: usize| {
                    let given = arguments.get(i).and_then(Value::as_array);
                    given.cloned().unwrap_or_default()
                };
                let id = arguments.first().and_then(Value::to_php_string);
                let domain = arguments.get(3).and_then(optional_string);
                let locale = arguments.get(4).and_then(optional_string);
                translator
                    .trans(
                        id.unwrap_or_default().as_bytes(),
                        &array(1),
                        &array(2),
                        domain.as_deref(),
                        locale.as_deref(),
                    )
                    .map(Value::String)
            })
        })
        .into_value()
}

/// A `?string` argument.
fn optional_string(value: &Value) -> Option<String> {
    (!value.is_null()).then(|| string_of(value)).flatten()
}

/// `Symfony\Component\Translation\DataCollectorTranslator`.
pub const DATA_COLLECTOR_TRANSLATOR: &str =
    "Symfony\\Component\\Translation\\DataCollectorTranslator";

/// The classes and interfaces a `DataCollectorTranslator` is an instance
/// of.
const DATA_COLLECTOR_TRANSLATOR_TYPES: &[&str] = &[
    DATA_COLLECTOR_TRANSLATOR,
    TRANSLATOR_INTERFACE,
    super::TRANSLATOR_BAG_INTERFACE,
    LOCALE_AWARE_INTERFACE,
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
];

/// The translator a translator object value was made from, when it is a
/// [`TranslatorBag`] (`with_source(Arc::new(bag))` with `bag` an
/// `Arc<dyn TranslatorBag>`).
pub fn translator_bag_of(value: &Value) -> Option<Arc<dyn TranslatorBag>> {
    let source = TranslatorObject::source_of(value)?;
    source.downcast_ref::<Arc<dyn TranslatorBag>>().cloned()
}

/// `translator` as a translator object value whose source is
/// `translator` as a [`TranslatorBag`], with `methods`.
pub fn translator_bag_value(
    types: &[&str],
    translator: Arc<dyn TranslatorBag>,
    methods: Methods,
) -> Value {
    TranslatorObject::new(
        types,
        Arc::clone(&translator) as Arc<dyn TranslatorInterface>,
    )
    .with_methods(methods)
    .with_source(Arc::new(translator))
    .into_value()
}

/// The `DataCollectorTranslator` methods beyond `trans()` and
/// `getLocale()`.
fn data_collector_translator_call(
    collector: &DataCollectorTranslator,
    inner: &Value,
    name: &str,
    arguments: &[Value],
) -> Option<Result<Value, Thrown>> {
    Some(match name.to_ascii_lowercase().as_str() {
        "reset" => {
            collector.reset();
            Ok(Value::Null)
        }
        "getcollectedmessages" => Ok(Value::Array(collector.get_collected_messages())),
        _ => return decorator_call(collector, inner, name, arguments),
    })
}

/// The methods beyond `trans()` and `getLocale()` of a translator that
/// decorates `inner`; another method goes to `inner` (`__call()`).
fn decorator_call(
    decorator: &dyn TranslatorBag,
    inner: &Value,
    name: &str,
    arguments: &[Value],
) -> Option<Result<Value, Thrown>> {
    let argument = |i: usize| arguments.get(i).and_then(string_of).unwrap_or_default();
    Some(match name.to_ascii_lowercase().as_str() {
        "setlocale" => decorator.set_locale(&argument(0)).map(|()| Value::Null),
        "getfallbacklocales" => Ok(Value::Array(PhpArray::list(
            decorator
                .get_fallback_locales()
                .unwrap_or_default()
                .into_iter()
                .map(Value::from),
        ))),
        "getcatalogue" => {
            let locale = arguments
                .first()
                .filter(|v| !v.is_null())
                .and_then(string_of);
            decorator
                .get_catalogue(locale.as_deref())
                .map(MessageCatalogueObject::value)
        }
        "getcatalogues" => Ok(super::translator_object::catalogue_values(
            decorator.get_catalogues(),
        )),
        "getglobalparameters" => Ok(Value::Array(
            decorator.get_global_parameters().unwrap_or_default(),
        )),
        "warmup" => {
            let build_dir = arguments
                .get(1)
                .filter(|v| !v.is_null())
                .and_then(string_of);
            decorator
                .warm_up(&argument(0), build_dir.as_deref())
                .unwrap_or_else(|| Ok(Vec::new()))
                .map(|files| Value::Array(PhpArray::list(files.into_iter().map(Value::from))))
        }
        "trans" | "getlocale" => return None,
        _ => return inner.as_object()?.call_method(name, arguments),
    })
}

/// `Symfony\Component\Translation\LoggingTranslator`.
pub const LOGGING_TRANSLATOR: &str = "Symfony\\Component\\Translation\\LoggingTranslator";

/// The classes and interfaces a `LoggingTranslator` is an instance of.
const LOGGING_TRANSLATOR_TYPES: &[&str] = &[
    LOGGING_TRANSLATOR,
    TRANSLATOR_INTERFACE,
    super::TRANSLATOR_BAG_INTERFACE,
    LOCALE_AWARE_INTERFACE,
];

/// Declares to `registry` the constructor of `LoggingTranslator`
/// (`translator.logging`).
fn register_logging_translator(registry: &mut ClassRegistry) {
    let interfaces = &LOGGING_TRANSLATOR_TYPES[1..];
    add_class(registry, LOGGING_TRANSLATOR, interfaces, |arguments| {
        let translator = typed_argument(
            arguments,
            LOGGING_TRANSLATOR,
            (0, "translator"),
            &format!(
                "{TRANSLATOR_INTERFACE}&{}&{LOCALE_AWARE_INTERFACE}",
                super::TRANSLATOR_BAG_INTERFACE
            ),
            translator_bag_of,
        )?;
        let logger = typed_argument(
            arguments,
            LOGGING_TRANSLATOR,
            (1, "logger"),
            "Psr\\Log\\LoggerInterface",
            logger_of,
        )?;
        let inner = argument(arguments, 0, "translator")
            .cloned()
            .unwrap_or_default();
        let translator = Arc::new(LoggingTranslator::new(translator, logger));
        let decorator = Arc::clone(&translator);
        Ok(translator_bag_value(
            LOGGING_TRANSLATOR_TYPES,
            translator,
            Arc::new(move |name, arguments| {
                decorator_call(decorator.as_ref(), &inner, name, arguments)
            }),
        ))
    });
}

/// `new DataCollectorTranslator($translator)`.
///
/// # Errors
///
/// `TypeError` when `$translator` is not a translator with catalogues.
fn construct_data_collector_translator(
    arguments: &PhpArray,
) -> symfony_dependency_injection::Result<Value> {
    let inner = arguments
        .get(&Key::Int(0))
        .or_else(|| arguments.get(&Key::from("translator")))
        .cloned()
        .unwrap_or_default();
    let translator = translator_bag_of(&inner).ok_or_else(|| {
        symfony_dependency_injection::exception::Error::new(
            symfony_dependency_injection::exception::ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{DATA_COLLECTOR_TRANSLATOR}::__construct(): Argument #1 ($translator) must be of type {TRANSLATOR_INTERFACE}&{}&{LOCALE_AWARE_INTERFACE}, {} given",
                super::TRANSLATOR_BAG_INTERFACE,
                inner.debug_type()
            ),
        )
    })?;
    let collector = Arc::new(DataCollectorTranslator::new(translator));
    let methods_collector = Arc::clone(&collector);
    Ok(translator_bag_value(
        DATA_COLLECTOR_TRANSLATOR_TYPES,
        collector,
        Arc::new(move |name, arguments| {
            data_collector_translator_call(&methods_collector, &inner, name, arguments)
        }),
    ))
}

/// Declares to `registry` the constructor of `DataCollectorTranslator`
/// (`translator.data_collector`). The metadata the registry already has
/// is kept.
fn register_data_collector_translator(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(DATA_COLLECTOR_TRANSLATOR)
        .map_or_else(
            || {
                ClassMetadata::class(DATA_COLLECTOR_TRANSLATOR)
                    .with_interfaces(&DATA_COLLECTOR_TRANSLATOR_TYPES[1..])
            },
            |c| (*c).clone(),
        )
        .with_constructor(construct_data_collector_translator);
    registry.add_class(metadata);
}
