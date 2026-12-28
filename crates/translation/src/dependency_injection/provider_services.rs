//! The services of `translation_providers.php` as PHP object values, with
//! the constructors a container creates them with: the collection
//! factory, which reads the tagged provider factories, the collection
//! that its `fromConfig()` gives, and the null provider's factory. A
//! bridge makes its factory an object with [`provider_factory_value`].
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_dependency_injection::bundle_support::service::{
    Service, add_class, argument, type_error,
};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::from_thrown;

use super::services::iterable;
use crate::data_collector_translator::TranslatorBag;
use crate::exception::Error;
use crate::message_catalogue::MessageCatalogue;
use crate::provider::{
    NullProviderFactory, ProviderFactoryInterface, TranslationProviderCollection,
    TranslationProviderCollectionFactory,
};
use crate::translator_bag::TranslatorBagInterface;

/// `ProviderFactoryInterface::class`.
pub const PROVIDER_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\Translation\\Provider\\ProviderFactoryInterface";
/// `TranslationProviderCollection::class`.
pub const PROVIDER_COLLECTION: &str =
    "Symfony\\Component\\Translation\\Provider\\TranslationProviderCollection";
/// `TranslationProviderCollectionFactory::class`.
pub const PROVIDER_COLLECTION_FACTORY: &str =
    "Symfony\\Component\\Translation\\Provider\\TranslationProviderCollectionFactory";
const NULL_PROVIDER_FACTORY: &str =
    "Symfony\\Component\\Translation\\Provider\\NullProviderFactory";

type Factory = Arc<dyn ProviderFactoryInterface>;

/// A provider factory as an object of `class`.
pub fn provider_factory_value(class: &str, factory: Factory) -> Value {
    Service::new(class, factory)
        .implementing(&[PROVIDER_FACTORY_INTERFACE])
        .into_value()
}

/// The provider factory of a value that [`provider_factory_value`] made.
pub fn provider_factory_of(value: &Value) -> Option<Factory> {
    Service::<Factory>::of(value).cloned()
}

/// The provider collection of a `translation.provider_collection` service.
pub fn provider_collection_of(value: &Value) -> Option<TranslationProviderCollection> {
    Service::<TranslationProviderCollection>::of(value).cloned()
}

/// A translator with its catalogues as the bag that a provider reads.
struct ReadBag(Arc<dyn TranslatorBag>);

impl TranslatorBagInterface for ReadBag {
    fn get_catalogue(&self, locale: Option<&str>) -> Result<MessageCatalogue, Error> {
        self.0
            .get_catalogue(locale)
            .map_err(|e| Error::from_thrown(&e))
    }

    fn get_catalogues(&self) -> Vec<MessageCatalogue> {
        self.0.get_catalogues()
    }
}

/// The `TranslatorBagInterface` of a translator service.
pub fn translator_bag_of(value: &Value) -> Option<Arc<dyn TranslatorBagInterface>> {
    let bag = super::services::translator_bag_of(value)?;
    Some(Arc::new(ReadBag(bag)))
}

fn collection_value(collection: TranslationProviderCollection) -> Value {
    Service::new(PROVIDER_COLLECTION, collection)
        .with_methods(
            &["has", "keys", "__toString"],
            |collection, name, arguments| {
                let name_argument = || {
                    arguments
                        .first()
                        .and_then(Value::to_php_string)
                        .map_or_default(|name| name.to_string_lossy().into_owned())
                };
                Some(Ok(match name.to_ascii_lowercase().as_str() {
                    "has" => Value::Bool(collection.has(&name_argument())),
                    "keys" => {
                        let keys = collection.keys();
                        Value::Array(PhpArray::list(
                            keys.iter()
                                .map(php2rs_compatibility_tools::value::Key::to_value),
                        ))
                    }
                    "__tostring" => Value::String(collection.to_php_string()),
                    _ => return None,
                }))
            },
        )
        .into_value()
}

/// `new TranslationProviderCollectionFactory($factories, $enabledLocales)`.
fn new_collection_factory(arguments: &PhpArray) -> symfony_dependency_injection::Result<Value> {
    let factories = iterable(&argument(arguments, 0, "factories"))
        .map_err(|e| from_thrown(&e.class, &e.message.to_string_lossy()))?
        .iter()
        .map(|factory| {
            provider_factory_of(factory).ok_or_else(|| {
                type_error(
                    PROVIDER_COLLECTION_FACTORY,
                    0,
                    "factories",
                    PROVIDER_FACTORY_INTERFACE,
                    factory,
                )
            })
        })
        .collect::<symfony_dependency_injection::Result<Vec<_>>>()?;
    let enabled_locales = argument(arguments, 1, "enabledLocales");
    let factory = TranslationProviderCollectionFactory::new(
        factories,
        enabled_locales.as_array().cloned().unwrap_or_default(),
    );
    Ok(Service::new(PROVIDER_COLLECTION_FACTORY, Arc::new(factory))
        .with_methods(&["fromConfig"], |factory, name, arguments| {
            name.eq_ignore_ascii_case("fromConfig").then(|| {
                let config = arguments.first().and_then(Value::as_array);
                factory
                    .from_config(&config.cloned().unwrap_or_default())
                    .map(collection_value)
                    .map_err(|e| -> Thrown { e.to_thrown() })
            })
        })
        .into_value())
}

/// Declares to `registry` the constructors of the provider services.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_class(
        registry,
        NULL_PROVIDER_FACTORY,
        &[PROVIDER_FACTORY_INTERFACE],
        |_| {
            Ok(provider_factory_value(
                NULL_PROVIDER_FACTORY,
                Arc::new(NullProviderFactory),
            ))
        },
    );
    add_class(
        registry,
        PROVIDER_COLLECTION_FACTORY,
        &[],
        new_collection_factory,
    );
}
