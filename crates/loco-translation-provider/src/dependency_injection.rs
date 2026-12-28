//! The constructor of the factory that `TranslationBundle` defines as a
//! service (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::bundle_support::service::{add_class, argument, typed_argument};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::logger_object::{LOGGER_INTERFACE, logger_of};
use symfony_http_client::dependency_injection::services::{
    HTTP_CLIENT_INTERFACE, HttpClientObject,
};
use symfony_translation::dependency_injection::provider_services::{
    PROVIDER_FACTORY_INTERFACE, provider_factory_value, translator_bag_of,
};
use symfony_translation::dependency_injection::writer_services::DumperObject;
use symfony_translation::loader::LoaderObject;

use crate::LocoProviderFactory;

const CLASS: &str = "Symfony\\Component\\Translation\\Bridge\\Loco\\LocoProviderFactory";
const LOADER_INTERFACE: &str = "Symfony\\Component\\Translation\\Loader\\LoaderInterface";

/// `new LocoProviderFactory($client, $logger, $loader, $translatorBag, $dumper)`.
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
    let translator_bag = translator_bag_of(&argument(arguments, 3, "translatorBag"));
    let dumper = DumperObject::xliff_of(&argument(arguments, 4, "dumper"));
    let factory = LocoProviderFactory::new(
        Arc::new(client),
        logger,
        loader,
        translator_bag,
        dumper.map(|dumper| Arc::new(dumper) as _),
    );
    Ok(provider_factory_value(CLASS, Arc::new(factory)))
}

/// Gives `registry` the factory.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_class(registry, CLASS, &[PROVIDER_FACTORY_INTERFACE], construct);
}
