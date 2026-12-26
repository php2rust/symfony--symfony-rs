//! The constructors of the asset services of `FrameworkBundle`
//! (`Resources/config/assets.php`): `Packages`, the packages (`Package`,
//! `PathPackage`, `UrlPackage`), the version strategies (`Empty`,
//! `Static`, `JsonManifest`) and `RequestStackContext`, as symfony-asset's
//! PHP objects. Not upstream's.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_asset::context::{ContextInterface, RequestStackContext};
use symfony_asset::service_object::{
    CONTEXT_INTERFACE, ContextObject, PACKAGE_INTERFACE, PACKAGES, PackageObject, PackagesObject,
    VERSION_STRATEGY_INTERFACE, VersionStrategyObject,
};
use symfony_asset::version_strategy::{
    EmptyVersionStrategy, JsonManifestVersionStrategy, StaticVersionStrategy,
    VersionStrategyInterface,
};
use symfony_asset::{Package, PackageInterface, Packages, PathPackage, UrlPackage};
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_http_client::HttpClientInterface;
use symfony_http_client::dependency_injection::services::{
    HTTP_CLIENT_INTERFACE, HttpClientObject,
};
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::services::arc_of;

const PACKAGE: &str = "Symfony\\Component\\Asset\\Package";
const PATH_PACKAGE: &str = "Symfony\\Component\\Asset\\PathPackage";
const URL_PACKAGE: &str = "Symfony\\Component\\Asset\\UrlPackage";
const REQUEST_STACK_CONTEXT: &str = "Symfony\\Component\\Asset\\Context\\RequestStackContext";
const EMPTY_VERSION_STRATEGY: &str =
    "Symfony\\Component\\Asset\\VersionStrategy\\EmptyVersionStrategy";
const STATIC_VERSION_STRATEGY: &str =
    "Symfony\\Component\\Asset\\VersionStrategy\\StaticVersionStrategy";
const JSON_MANIFEST_VERSION_STRATEGY: &str =
    "Symfony\\Component\\Asset\\VersionStrategy\\JsonManifestVersionStrategy";

fn add(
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

/// The argument at `position`, or named `name`; `null` when not given.
fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

/// A constructor argument of the wrong type, as PHP's `TypeError`.
fn type_error(class: &str, position: i64, name: &str, ty: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {ty}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// An error of symfony/asset, as the container throws it.
fn container_error(error: &symfony_asset::exception::Error) -> Error {
    Error::new(
        ErrorKind::Other(error.class().name().to_owned()),
        String::from_utf8_lossy(error.get_message()).into_owned(),
    )
}

/// `(string) $value`.
fn bytes(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}

/// The version strategy argument at `position`.
fn version_strategy(
    arguments: &PhpArray,
    class: &str,
    position: i64,
) -> Result<Arc<dyn VersionStrategyInterface>> {
    let value = argument(arguments, position, "versionStrategy");
    VersionStrategyObject::of(&value).ok_or_else(|| {
        type_error(
            class,
            position,
            "versionStrategy",
            VERSION_STRATEGY_INTERFACE,
            &value,
        )
    })
}

/// The optional context argument at `position`.
fn context(
    arguments: &PhpArray,
    class: &str,
    position: i64,
) -> Result<Option<Arc<dyn ContextInterface>>> {
    let value = argument(arguments, position, "context");
    if value.is_null() {
        return Ok(None);
    }
    ContextObject::of(&value).map(Some).ok_or_else(|| {
        type_error(
            class,
            position,
            "context",
            &format!("?{CONTEXT_INTERFACE}"),
            &value,
        )
    })
}

/// A package value.
fn package(value: &Value) -> Option<Arc<dyn PackageInterface>> {
    PackageObject::of(value)
}

/// `new Packages($defaultPackage, $packages)`: the named packages of an
/// iterable, by key.
fn packages(arguments: &PhpArray) -> Result<Value> {
    let default = argument(arguments, 0, "defaultPackage");
    let default_package = if default.is_null() {
        None
    } else {
        Some(package(&default).ok_or_else(|| {
            type_error(
                PACKAGES,
                0,
                "defaultPackage",
                &format!("?{PACKAGE_INTERFACE}"),
                &default,
            )
        })?)
    };
    let given = argument(arguments, 1, "packages");
    let entries: Vec<(Value, Value)> = match &given {
        Value::Null => Vec::new(),
        Value::Array(array) => array
            .iter()
            .map(|(key, value)| (Value::String(key.bytes().to_vec().into()), value.clone()))
            .collect(),
        _ => match arc_of::<RewindableGenerator>(&given) {
            Some(generator) => generator.get_iterator().collect::<Result<_>>()?,
            None => {
                return Err(type_error(PACKAGES, 1, "packages", "iterable", &given));
            }
        },
    };
    let mut named = Vec::with_capacity(entries.len());
    for (name, value) in entries {
        let package = package(&value).ok_or_else(|| {
            Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "{PACKAGES}::addPackage(): Argument #2 ($package) must be of type {PACKAGE_INTERFACE}, {} given",
                    value.debug_type()
                ),
            )
        })?;
        named.push((bytes(&name), package));
    }
    Ok(PackagesObject::value(Packages::new(default_package, named)))
}

/// Declares to `registry` the constructors of the asset services.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, PACKAGES, packages);
    add(registry, PACKAGE, |arguments| {
        let strategy = version_strategy(arguments, PACKAGE, 0)?;
        let context = context(arguments, PACKAGE, 1)?;
        Ok(PackageObject::value(
            PACKAGE,
            Arc::new(Package::new(strategy, context)),
        ))
    });
    add(registry, PATH_PACKAGE, |arguments| {
        let base_path = bytes(&argument(arguments, 0, "basePath"));
        let strategy = version_strategy(arguments, PATH_PACKAGE, 1)?;
        let context = context(arguments, PATH_PACKAGE, 2)?;
        Ok(PackageObject::value(
            PATH_PACKAGE,
            Arc::new(PathPackage::new(&base_path, strategy, context)),
        ))
    });
    add(registry, URL_PACKAGE, |arguments| {
        // `string|array $baseUrls`.
        let base_urls: Vec<Vec<u8>> = match argument(arguments, 0, "baseUrls") {
            Value::Array(urls) => urls.values().map(bytes).collect(),
            other => vec![bytes(&other)],
        };
        let strategy = version_strategy(arguments, URL_PACKAGE, 1)?;
        let context = context(arguments, URL_PACKAGE, 2)?;
        let urls: Vec<&[u8]> = base_urls.iter().map(Vec::as_slice).collect();
        let package = UrlPackage::new(&urls, strategy, context).map_err(|e| container_error(&e))?;
        Ok(PackageObject::value(URL_PACKAGE, Arc::new(package)))
    });
    add(registry, REQUEST_STACK_CONTEXT, |arguments| {
        let stack = argument(arguments, 0, "requestStack");
        let Some(stack) = RequestStackObject::stack(&stack) else {
            return Err(type_error(
                REQUEST_STACK_CONTEXT,
                0,
                "requestStack",
                "Symfony\\Component\\HttpFoundation\\RequestStack",
                &stack,
            ));
        };
        let base_path = bytes(&argument(arguments, 1, "basePath"));
        let secure = argument(arguments, 2, "secure").is_truthy();
        Ok(ContextObject::value(
            REQUEST_STACK_CONTEXT,
            Arc::new(RequestStackContext::new(stack, base_path, secure)),
        ))
    });
    add(registry, EMPTY_VERSION_STRATEGY, |_| {
        Ok(VersionStrategyObject::value(
            EMPTY_VERSION_STRATEGY,
            Arc::new(EmptyVersionStrategy),
        ))
    });
    add(registry, STATIC_VERSION_STRATEGY, |arguments| {
        let version = bytes(&argument(arguments, 0, "version"));
        let format = argument(arguments, 1, "format");
        let format = (!format.is_null()).then(|| bytes(&format));
        Ok(VersionStrategyObject::value(
            STATIC_VERSION_STRATEGY,
            Arc::new(StaticVersionStrategy::new(version, format.as_deref())),
        ))
    });
    add(registry, JSON_MANIFEST_VERSION_STRATEGY, |arguments| {
        let given = argument(arguments, 1, "httpClient");
        let client = if given.is_null() {
            None
        } else {
            let client = HttpClientObject::of(&given).ok_or_else(|| {
                type_error(
                    JSON_MANIFEST_VERSION_STRATEGY,
                    1,
                    "httpClient",
                    &format!("?{HTTP_CLIENT_INTERFACE}"),
                    &given,
                )
            })?;
            Some(Arc::new(client) as Arc<dyn HttpClientInterface>)
        };
        let strategy = JsonManifestVersionStrategy::new(
            bytes(&argument(arguments, 0, "manifestPath")),
            client,
            argument(arguments, 2, "strictMode").is_truthy(),
        )
        .map_err(|e| container_error(&e))?;
        Ok(VersionStrategyObject::value(
            JSON_MANIFEST_VERSION_STRATEGY,
            Arc::new(strategy),
        ))
    });
}
