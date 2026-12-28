//! The constructor of the factory that `TranslationBundle` defines as a
//! service (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_cache::adapter::SharedAdapter;
use symfony_cache::dependency_injection::pool_of;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::bundle_support::service::{
    add_class, string_argument, typed_argument,
};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::logger_object::{LOGGER_INTERFACE, logger_of};
use symfony_http_client::dependency_injection::services::{
    HTTP_CLIENT_INTERFACE, HttpClientObject,
};
use symfony_translation::dependency_injection::provider_services::{
    PROVIDER_FACTORY_INTERFACE, provider_factory_value,
};
use symfony_translation::dependency_injection::writer_services::{DumperObject, XLIFF_FILE_DUMPER};
use symfony_translation::loader::LoaderObject;

use crate::PhraseProviderFactory;

const CLASS: &str = "Symfony\\Component\\Translation\\Bridge\\Phrase\\PhraseProviderFactory";
const CACHE_ITEM_POOL_INTERFACE: &str = "Psr\\Cache\\CacheItemPoolInterface";
const LOADER_INTERFACE: &str = "Symfony\\Component\\Translation\\Loader\\LoaderInterface";

/// `new PhraseProviderFactory($client, $logger, $loader, $xliffFileDumper, $cache, $defaultLocale)`.
fn construct(arguments: &PhpArray) -> Result<Value> {
    let client = typed_argument(
        arguments,
        CLASS,
        (0, "client"),
        HTTP_CLIENT_INTERFACE,
        HttpClientObject::of,
    )?;
    let logger = typed_argument(arguments, CLASS, (1, "logger"), LOGGER_INTERFACE, logger_of)?;
    let loader = typed_argument(
        arguments,
        CLASS,
        (2, "loader"),
        LOADER_INTERFACE,
        LoaderObject::of,
    )?;
    let dumper = typed_argument(
        arguments,
        CLASS,
        (3, "xliffFileDumper"),
        XLIFF_FILE_DUMPER,
        DumperObject::xliff_of,
    )?;
    let cache = typed_argument(
        arguments,
        CLASS,
        (4, "cache"),
        CACHE_ITEM_POOL_INTERFACE,
        pool_of,
    )?;
    let default_locale = string_argument(arguments, 5, "defaultLocale").unwrap_or_default();
    let factory = PhraseProviderFactory::new(
        Arc::new(client),
        logger,
        loader,
        Arc::new(dumper),
        Arc::new(SharedAdapter(cache)),
        &default_locale,
    );
    Ok(provider_factory_value(CLASS, Arc::new(factory)))
}

/// Gives `registry` the factory.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_class(registry, CLASS, &[PROVIDER_FACTORY_INTERFACE], construct);
}
