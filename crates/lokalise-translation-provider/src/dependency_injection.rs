//! The constructor of the factory that `TranslationBundle` defines as a
//! service (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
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
use symfony_translation::loader::LoaderObject;

use crate::LokaliseProviderFactory;

const CLASS: &str = "Symfony\\Component\\Translation\\Bridge\\Lokalise\\LokaliseProviderFactory";
const LOADER_INTERFACE: &str = "Symfony\\Component\\Translation\\Loader\\LoaderInterface";

/// `new LokaliseProviderFactory($client, $logger, $defaultLocale, $loader)`.
fn construct(arguments: &PhpArray) -> Result<Value> {
    let client = typed_argument(
        arguments,
        CLASS,
        (0, "client"),
        HTTP_CLIENT_INTERFACE,
        HttpClientObject::of,
    )?;
    let logger = typed_argument(arguments, CLASS, (1, "logger"), LOGGER_INTERFACE, logger_of)?;
    let default_locale = string_argument(arguments, 2, "defaultLocale").unwrap_or_default();
    let loader = typed_argument(
        arguments,
        CLASS,
        (3, "loader"),
        LOADER_INTERFACE,
        LoaderObject::of,
    )?;
    let factory = LokaliseProviderFactory::new(Arc::new(client), logger, &default_locale, loader);
    Ok(provider_factory_value(CLASS, Arc::new(factory)))
}

/// Gives `registry` the factory.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_class(registry, CLASS, &[PROVIDER_FACTORY_INTERFACE], construct);
}
