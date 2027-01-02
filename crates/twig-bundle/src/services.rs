//! The constructors of the run-time services `TwigBundle` defines
//! (`Resources/config/twig.php`) that Twig gives: `twig`
//! (`Twig\Environment`), `twig.loader.native_filesystem`,
//! `twig.runtime_loader`, `twig.runtime.escaper` (with its `addSafeClass()`
//! calls), `twig.extension.debug`,
//! and `twig.configurator.environment` (`EnvironmentConfigurator`). The
//! Twig services are the bridge's thread-safe services
//! ([`symfony_twig_bridge::service`]).
//!
//! Upstream: symfony/twig-bundle DependencyInjection/Configurator/EnvironmentConfigurator.php

#![expect(
    clippy::disallowed_types,
    reason = "twig shares its extensions and runtimes (Rc); services are shared (Arc)"
)]

use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind, to_thrown};
use symfony_dependency_injection::{Result, service_object};
use symfony_expression_language::application_constants;
use symfony_translation_contracts::TranslatorInterface;
use symfony_translation_contracts::translator_object::TranslatorObject;
use symfony_twig_bridge::service::{
    CHAIN_LOADER, CONTAINER_RUNTIME_LOADER, ChainLoaderObject, ContainerRuntimeLoader, ENVIRONMENT,
    EnvironmentObject, ExtensionObject, FILESYSTEM_LOADER, LazyObjects, RuntimeObject, SOURCE,
    SourceObject, new_filesystem_loader,
};
use twig::extension::Extension;
use twig::extension::debug::DebugExtension;
use twig::extension::string_loader::StringLoaderExtension;
use twig::runtime::escaper::EscaperRuntime;
use twig::runtime_loader::Runtime;

/// `Symfony\Bundle\TwigBundle\DependencyInjection\Configurator\EnvironmentConfigurator`.
pub const ENVIRONMENT_CONFIGURATOR: &str =
    "Symfony\\Bundle\\TwigBundle\\DependencyInjection\\Configurator\\EnvironmentConfigurator";
const ESCAPER_RUNTIME: &str = "Twig\\Runtime\\EscaperRuntime";
const DEBUG_EXTENSION: &str = "Twig\\Extension\\DebugExtension";
const STRING_LOADER_EXTENSION: &str = "Twig\\Extension\\StringLoaderExtension";

/// What the container calls on the `twig.runtime.escaper` service after
/// its constructor (`addSafeClass()`, from the `twig.safe_class` resource
/// tags), for the escaper of each environment a thread builds.
#[derive(Debug, Default)]
struct EscaperSettings {
    safe_classes: Mutex<Vec<(String, Vec<Vec<u8>>)>>,
}

impl EscaperSettings {
    /// The `addSafeClass($class, $strategies)` calls, in order.
    fn safe_classes(&self) -> Vec<(String, Vec<Vec<u8>>)> {
        self.safe_classes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl PhpObject for EscaperSettings {
    fn class(&self) -> &str {
        ESCAPER_RUNTIME
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["addSafeClass".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("addSafeClass") {
            return None;
        }
        let class = arguments
            .first()
            .and_then(Value::to_php_string)
            .map_or_default(|class| class.to_string_lossy().into_owned());
        let strategies = match arguments.get(1) {
            Some(Value::Array(strategies)) => strategies
                .values()
                .filter_map(Value::to_php_string)
                .map(|strategy| strategy.as_bytes().to_vec())
                .collect(),
            _ => Vec::new(),
        };
        self.safe_classes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((class, strategies));
        Some(Ok(Value::Null))
    }
}

/// A PHP exception as the container's error.
fn error(thrown: &Thrown) -> Error {
    Error::new(
        ErrorKind::Other(thrown.class.clone()),
        thrown.message.to_string_lossy().into_owned(),
    )
}

/// A constructor argument, by position or by name.
pub(crate) fn argument<'a>(
    arguments: &'a PhpArray,
    position: i64,
    name: &str,
) -> Option<&'a Value> {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
}

/// A string argument.
pub(crate) fn string(arguments: &PhpArray, position: i64, name: &str) -> Option<String> {
    argument(arguments, position, name)
        .filter(|value| !value.is_null())
        .and_then(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned())
}

/// The `translator` argument of an extension: `None` for null, else the
/// translator the value holds.
pub(crate) fn translator(
    arguments: &PhpArray,
    class: &str,
) -> Result<Option<Arc<dyn TranslatorInterface>>> {
    match argument(arguments, 0, "translator") {
        None | Some(Value::Null) => Ok(None),
        Some(given) => TranslatorObject::of(given).map(Some).ok_or_else(|| {
            Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "{class}::__construct(): Argument #1 ($translator) must be of type ?Symfony\\Contracts\\Translation\\TranslatorInterface, {} given",
                    given.debug_type()
                ),
            )
        }),
    }
}

pub(crate) fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares to `registry` the constructors of the run-time Twig services.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, ENVIRONMENT, |arguments| {
        let loader = argument(arguments, 0, "loader")
            .cloned()
            .unwrap_or_default();
        let options = match argument(arguments, 1, "options") {
            Some(Value::Array(options)) => options.clone(),
            _ => PhpArray::new(),
        };
        Ok(Value::Object(EnvironmentObject::with_lazy_objects(
            loader,
            options,
            Some(LazyObjects {
                is_lazy: service_object::is_lazy_object,
                initialize: |object| {
                    service_object::initialize_lazy_object(object).map_err(to_thrown)
                },
            }),
        )))
    });
    add(registry, FILESYSTEM_LOADER, |arguments| {
        new_filesystem_loader(arguments).map_err(|thrown| error(&thrown))
    });
    add(registry, CONTAINER_RUNTIME_LOADER, |arguments| {
        let container = argument(arguments, 0, "container")
            .cloned()
            .unwrap_or_default();
        Ok(ContainerRuntimeLoader::value(container))
    });
    add(registry, ESCAPER_RUNTIME, |arguments| {
        let charset = string(arguments, 0, "charset").unwrap_or_else(|| "UTF-8".to_owned());
        let settings = Arc::new(EscaperSettings::default());
        let calls = Arc::clone(&settings);
        Ok(RuntimeObject::with_object(
            ESCAPER_RUNTIME,
            move || {
                let mut escaper = EscaperRuntime::new(charset.as_bytes());
                for (class, strategies) in calls.safe_classes() {
                    let strategies: Vec<&[u8]> = strategies.iter().map(Vec::as_slice).collect();
                    escaper.add_safe_class(&class, &strategies);
                }
                let runtime: Runtime = Rc::new(escaper);
                Ok(runtime)
            },
            settings,
        ))
    });
    add(registry, SOURCE, |arguments| {
        let parameters = ["code", "name", "path"];
        let given = (0..).zip(parameters).map(|(index, name)| {
            let given = argument(arguments, index, name).cloned();
            given.unwrap_or_default()
        });
        Ok(SourceObject::construct(&given.collect::<Vec<_>>()))
    });
    add(registry, CHAIN_LOADER, |arguments| {
        let loaders = argument(arguments, 0, "loaders").and_then(Value::as_array);
        let loaders = loaders.map_or_default(|loaders| loaders.values().cloned().collect());
        Ok(Value::Object(Arc::new(ChainLoaderObject::new(loaders))))
    });
    add(registry, DEBUG_EXTENSION, |_| {
        Ok(ExtensionObject::value(DEBUG_EXTENSION, || {
            // PHP's CLI SAPI: `dump`'s output is safe for HTML
            let extension: Rc<dyn Extension> = Rc::new(DebugExtension::new(true));
            Ok(extension)
        }))
    });
    // Not a service of the bundle: an application adds it for
    // `template_from_string()`.
    add(registry, STRING_LOADER_EXTENSION, |_| {
        Ok(ExtensionObject::value(STRING_LOADER_EXTENSION, || {
            let extension: Rc<dyn Extension> = Rc::new(StringLoaderExtension);
            Ok(extension)
        }))
    });
    add(registry, ENVIRONMENT_CONFIGURATOR, |arguments| {
        let int = |position: i64, name: &str| {
            argument(arguments, position, name)
                .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
        };
        Ok(Value::Object(Arc::new(EnvironmentConfigurator {
            date_format: string(arguments, 0, "dateFormat").unwrap_or_default(),
            interval_format: string(arguments, 1, "intervalFormat").unwrap_or_default(),
            timezone: string(arguments, 2, "timezone"),
            decimals: int(3, "decimals"),
            decimal_point: string(arguments, 4, "decimalPoint").unwrap_or_default(),
            thousands_separator: string(arguments, 5, "thousandsSeparator").unwrap_or_default(),
        })))
    });
}

/// `EnvironmentConfigurator`: the `twig.date` and `twig.number_format`
/// settings, which `configure()` gives `CoreExtension`. Its undefined
/// filter and function callbacks change only how templates compile, which
/// the build does.
///
/// The templates know the constants of the application that are in
/// [`application_constants`], because Rust has no table of them.
#[derive(Clone, Debug)]
pub struct EnvironmentConfigurator {
    date_format: String,
    interval_format: String,
    timezone: Option<String>,
    decimals: i64,
    decimal_point: String,
    thousands_separator: String,
}

impl EnvironmentConfigurator {
    /// `configure($environment)`.
    pub fn configure(&self, environment: &EnvironmentObject) {
        let configurator = self.clone();
        environment.configure(move |environment| {
            let mut core = environment.core_options_mut();
            core.date_formats = [
                configurator.date_format.as_bytes().to_vec(),
                configurator.interval_format.as_bytes().to_vec(),
            ];
            if let Some(timezone) = &configurator.timezone {
                core.timezone = Some(timezone.clone());
            }
            core.number_format = (
                configurator.decimals,
                configurator.decimal_point.as_bytes().to_vec(),
                configurator.thousands_separator.as_bytes().to_vec(),
            );
            // `constant()` and `enum()` find each constant of the program.
            if core.enums.is_empty() {
                core.enums = application_constants::current();
            }
        });
    }
}

impl PhpObject for EnvironmentConfigurator {
    fn class(&self) -> &str {
        ENVIRONMENT_CONFIGURATOR
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["configure".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<MethodResult<Value>> {
        if !name.eq_ignore_ascii_case("configure") {
            return None;
        }
        let Some(environment) = arguments.first().and_then(EnvironmentObject::of) else {
            return Some(Err(Thrown::new(
                "TypeError",
                PhpString::from(format!(
                    "{ENVIRONMENT_CONFIGURATOR}::configure(): Argument #1 ($environment) must be of type {ENVIRONMENT}"
                )),
                0,
            )));
        };
        self.configure(&environment);
        Some(Ok(Value::Null))
    }
}

/// What a PHP method call returns.
type MethodResult<T> = std::result::Result<T, Thrown>;
