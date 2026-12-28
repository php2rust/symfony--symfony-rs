//! The run-time constructors of the services that `KeyManagementBundle`
//! defines, and the values that hold them.
//!
//! An application or a bridge makes its own services with [`kms_value`],
//! [`factory_value`], [`store_value`], [`key_loader_value`] and
//! [`blind_index_value`].
//!
//! Upstream: none

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::bundle_support::service::{
    Service, add_class, add_interfaces, argument, string_argument, type_error,
};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, from_thrown, to_thrown};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::object::downcast;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::service_object::initialize_lazy_object;
use symfony_service_contracts::ResetInterface;

use crate::blind_index::BlindIndexInterface;
use crate::composite_kms::CompositeKms;
use crate::container::{KmsContainerInterface, KmsProviderInterface};
use crate::data_key_store::{DataKeyStoreInterface, RewrappableDataKeyStoreInterface};
use crate::dsn::Dsn;
use crate::envelope::Envelope;
use crate::envelope_encrypter::{
    EnvelopeCrypter, EnvelopeDecrypterInterface, EnvelopeEncrypter, EnvelopeEncrypterInterface,
};
use crate::exception::Result;
use crate::factory::{Factory, FactoryRegistry, KmsFactoryInterface};
use crate::key_loader::{FilesystemKeyLoader, InMemoryKeyLoader, KeyLoaderInterface};
use crate::kms::KmsInterface;
use crate::local::{
    OpenSslKms, OpenSslKmsFactory, SealedBoxKms, SealedBoxKmsFactory, SodiumKms, SodiumKmsFactory,
};
use crate::stored_envelope_encrypter::StoredEnvelopeEncrypter;

type ContainerResult<T> = std::result::Result<T, Error>;

/// A name of the `Symfony\Component\KeyManagement` namespace.
macro_rules! key_management {
    ($name:literal) => {
        concat!("Symfony\\Component\\KeyManagement\\", $name)
    };
}

/// `EncrypterInterface::class`.
pub const ENCRYPTER_INTERFACE: &str = key_management!("EncrypterInterface");
/// `DecrypterInterface::class`.
pub const DECRYPTER_INTERFACE: &str = key_management!("DecrypterInterface");
/// `DataKeyGeneratorInterface::class`.
pub const DATA_KEY_GENERATOR_INTERFACE: &str = key_management!("DataKeyGeneratorInterface");
/// `EnvelopeEncrypterInterface::class`.
pub const ENVELOPE_ENCRYPTER_INTERFACE: &str = key_management!("EnvelopeEncrypterInterface");
/// `EnvelopeDecrypterInterface::class`.
pub const ENVELOPE_DECRYPTER_INTERFACE: &str = key_management!("EnvelopeDecrypterInterface");
/// `DataKeyStoreInterface::class`.
pub const DATA_KEY_STORE_INTERFACE: &str = key_management!("DataKeyStoreInterface");
/// `RewrappableDataKeyStoreInterface::class`.
pub const REWRAPPABLE_DATA_KEY_STORE_INTERFACE: &str =
    key_management!("RewrappableDataKeyStoreInterface");
/// `BlindIndexInterface::class`.
pub const BLIND_INDEX_INTERFACE: &str = key_management!("BlindIndexInterface");
/// `KmsFactoryInterface::class`.
pub const KMS_FACTORY_INTERFACE: &str = key_management!("Factory\\KmsFactoryInterface");
/// `KeyLoaderInterface::class`.
pub const KEY_LOADER_INTERFACE: &str = key_management!("KeyLoader\\KeyLoaderInterface");

const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";
const TRACEABLE_KMS: &str = key_management!("Debug\\TraceableKms");
const IN_MEMORY_KEY_LOADER: &str = key_management!("KeyLoader\\InMemoryKeyLoader");
const FILESYSTEM_KEY_LOADER: &str = key_management!("KeyLoader\\FilesystemKeyLoader");
const SODIUM_KMS: &str = key_management!("Local\\SodiumKms");
const OPEN_SSL_KMS: &str = key_management!("Local\\OpenSslKms");
const SEALED_BOX_KMS: &str = key_management!("Local\\SealedBoxKms");

const ENVELOPE_TYPES: &[&str] = &[ENVELOPE_ENCRYPTER_INTERFACE, ENVELOPE_DECRYPTER_INTERFACE];
const FACTORY_TYPES: &[&str] = &[KMS_FACTORY_INTERFACE];
const LOADER_TYPES: &[&str] = &[KEY_LOADER_INTERFACE];
const REWRAPPABLE_TYPES: &[&str] = &[
    DATA_KEY_STORE_INTERFACE,
    REWRAPPABLE_DATA_KEY_STORE_INTERFACE,
];

/// An exception of the component, as the container throws it.
pub fn container_error(thrown: &Thrown) -> Error {
    from_thrown(&thrown.class, &thrown.message.to_string_lossy())
}

/// The arguments of the constructor of `class`.
struct Arguments<'a> {
    class: &'a str,
    given: &'a PhpArray,
}

impl Arguments<'_> {
    /// The argument that `read` reads, of the PHP type `ty`.
    fn read<T>(
        &self,
        position: i64,
        name: &str,
        ty: &str,
        read: impl Fn(&Value) -> Option<T>,
    ) -> ContainerResult<T> {
        let given = argument(self.given, position, name);
        read(&given).ok_or_else(|| type_error(self.class, position, name, ty, &given))
    }

    /// [`Self::read`] of a nullable argument.
    fn optional<T>(
        &self,
        position: i64,
        name: &str,
        ty: &str,
        read: impl Fn(&Value) -> Option<T>,
    ) -> ContainerResult<Option<T>> {
        if argument(self.given, position, name).is_null() {
            return Ok(None);
        }
        self.read(position, name, ty, read).map(Some)
    }

    fn array(&self, position: i64, name: &str) -> ContainerResult<PhpArray> {
        self.read(position, name, "array", |value| value.as_array().cloned())
    }

    #[cfg(any(feature = "console", feature = "data-collector"))]
    fn string(&self, position: i64, name: &str) -> Option<PhpString> {
        match argument(self.given, position, name) {
            Value::Null => None,
            value => value.to_php_string(),
        }
    }
}

/// Declares the constructor of `class` to `registry`.
fn add(
    registry: &mut ClassRegistry,
    class: &'static str,
    interfaces: &[&str],
    constructor: impl Fn(&Arguments<'_>) -> ContainerResult<Value> + Send + Sync + 'static,
) {
    add_class(registry, class, interfaces, move |given| {
        constructor(&Arguments { class, given })
    });
}

/// A KMS client as a service.
pub fn kms_value(kms: Arc<dyn KmsInterface>) -> Value {
    const TRACED: &[&str] = &[
        TRACEABLE_KMS,
        ENCRYPTER_INTERFACE,
        DECRYPTER_INTERFACE,
        DATA_KEY_GENERATOR_INTERFACE,
    ];
    let interfaces: &'static [&'static str] = match (
        kms.traced_kms().is_some(),
        Arc::clone(&kms).data_key_kms().is_some(),
    ) {
        (true, true) => TRACED,
        (true, false) => &[TRACEABLE_KMS, ENCRYPTER_INTERFACE, DECRYPTER_INTERFACE],
        (false, true) => &[
            ENCRYPTER_INTERFACE,
            DECRYPTER_INTERFACE,
            DATA_KEY_GENERATOR_INTERFACE,
        ],
        (false, false) => &[ENCRYPTER_INTERFACE, DECRYPTER_INTERFACE],
    };
    Service::new(kms.class().to_owned(), kms)
        .implementing(interfaces)
        .into_value()
}

/// The client of a [`kms_value`].
pub fn kms_of(value: &Value) -> Option<Arc<dyn KmsInterface>> {
    Service::<Arc<dyn KmsInterface>>::of(value).map(Arc::clone)
}

/// An envelope encrypter as a service.
pub fn envelope_encrypter_value(encrypter: Arc<dyn EnvelopeCrypter>) -> Value {
    Service::new(encrypter.class().to_owned(), encrypter)
        .implementing(ENVELOPE_TYPES)
        .into_value()
}

/// The encrypter behind a lazy proxy of the container, which makes it at
/// its first call.
#[derive(Debug)]
struct LazyEnvelopeEncrypter(Value);

impl LazyEnvelopeEncrypter {
    fn real(&self) -> Result<Arc<dyn EnvelopeCrypter>> {
        let real = initialize_lazy_object(&self.0).map_err(to_thrown)?;
        Service::<Arc<dyn EnvelopeCrypter>>::of(&real)
            .map(Arc::clone)
            .ok_or_else(|| {
                Thrown::new(
                    "TypeError",
                    format!(
                        "A lazy envelope encrypter must be of type {ENVELOPE_ENCRYPTER_INTERFACE}&{ENVELOPE_DECRYPTER_INTERFACE}, {} given",
                        real.debug_type()
                    ),
                    0,
                )
            })
    }
}

impl EnvelopeEncrypterInterface for LazyEnvelopeEncrypter {
    fn encrypt(&self, key: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Envelope> {
        self.real()?.encrypt(key, plaintext, aad)
    }
}

impl EnvelopeDecrypterInterface for LazyEnvelopeEncrypter {
    fn decrypt(&self, envelope: &Envelope, aad: &[u8]) -> Result<Vec<u8>> {
        self.real()?.decrypt(envelope, aad)
    }
}

impl EnvelopeCrypter for LazyEnvelopeEncrypter {
    fn class(&self) -> &str {
        self.0
            .as_object()
            .map_or(EnvelopeEncrypter::CLASS, |object| object.class())
    }
}

/// The encrypter of an [`envelope_encrypter_value`], or of a lazy proxy of
/// one, which is made at its first call.
pub fn envelope_encrypter_of(value: &Value) -> Option<Arc<dyn EnvelopeCrypter>> {
    if let Some(encrypter) = Service::<Arc<dyn EnvelopeCrypter>>::of(value) {
        return Some(Arc::clone(encrypter));
    }
    symfony_dependency_injection::service_object::is_lazy_object(value)
        .then(|| Arc::new(LazyEnvelopeEncrypter(value.clone())) as _)
}

/// What `forget()` of a store does.
type Forget = Arc<dyn Fn() + Send + Sync>;

/// A data key store as a service.
struct StoreService {
    store: Arc<dyn DataKeyStoreInterface>,
    rewrappable: Option<Arc<dyn RewrappableDataKeyStoreInterface>>,
    source: Option<Arc<dyn Any + Send + Sync>>,
    forget: Option<Forget>,
}

impl fmt::Debug for StoreService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoreService")
            .field("store", &self.store)
            .finish_non_exhaustive()
    }
}

/// The store of an application or a bridge as a service: `forget` is its
/// method `forget()`, which the container calls after a unit of work.
pub fn store_value<T: RewrappableDataKeyStoreInterface + 'static>(
    store: Arc<T>,
    forget: fn(&T),
) -> Value {
    let class = store.class().to_owned();
    let service = StoreService {
        store: Arc::clone(&store) as _,
        rewrappable: Some(Arc::clone(&store) as _),
        source: Some(Arc::clone(&store) as _),
        forget: Some(Arc::new(move || forget(&store))),
    };
    Service::new(class, service)
        .implementing(REWRAPPABLE_TYPES)
        .with_methods(&["forget"], |service, _, _| {
            service.forget.as_ref()?();
            Some(Ok(Value::Null))
        })
        .into_value()
}

/// A store that cannot rewrap its keys as a service.
#[cfg(feature = "data-collector")]
fn plain_store_value(store: Arc<dyn DataKeyStoreInterface>) -> Value {
    let class = store.class().to_owned();
    let service = StoreService {
        store,
        rewrappable: None,
        source: None,
        forget: None,
    };
    Service::new(class, service)
        .implementing(&[DATA_KEY_STORE_INTERFACE])
        .into_value()
}

/// The store of a [`store_value`].
pub fn store_of(value: &Value) -> Option<Arc<dyn DataKeyStoreInterface>> {
    Service::<StoreService>::of(value).map(|service| Arc::clone(&service.store))
}

/// The store of a [`store_value`], to rewrap its keys.
pub fn rewrappable_store_of(value: &Value) -> Option<Arc<dyn RewrappableDataKeyStoreInterface>> {
    Service::<StoreService>::of(value)?
        .rewrappable
        .as_ref()
        .map(Arc::clone)
}

/// The store of a [`store_value`], to get its own type.
pub fn store_source_of(value: &Value) -> Option<Arc<dyn Any + Send + Sync>> {
    Service::<StoreService>::of(value)?
        .source
        .as_ref()
        .map(Arc::clone)
}

/// A key loader as a service.
pub fn key_loader_value(class: impl Into<String>, loader: Arc<dyn KeyLoaderInterface>) -> Value {
    Service::new(class, loader)
        .implementing(LOADER_TYPES)
        .into_value()
}

/// The loader of a [`key_loader_value`].
pub fn key_loader_of(value: &Value) -> Option<Arc<dyn KeyLoaderInterface>> {
    Service::<Arc<dyn KeyLoaderInterface>>::of(value).map(Arc::clone)
}

/// A blind index as a service.
pub fn blind_index_value(class: impl Into<String>, index: Arc<dyn BlindIndexInterface>) -> Value {
    Service::new(class, index)
        .implementing(&[BLIND_INDEX_INTERFACE])
        .into_value()
}

/// The index of a [`blind_index_value`].
pub fn blind_index_of(value: &Value) -> Option<Arc<dyn BlindIndexInterface>> {
    Service::<Arc<dyn BlindIndexInterface>>::of(value).map(Arc::clone)
}

/// A factory of KMS clients as a service.
struct FactoryService {
    factory: Factory,
    reset: Option<Arc<dyn Fn() + Send + Sync>>,
}

/// A factory of KMS clients as a service.
pub fn factory_value(class: impl Into<String>, factory: Factory) -> Value {
    let reset = None;
    Service::new(class, FactoryService { factory, reset })
        .implementing(FACTORY_TYPES)
        .into_value()
}

/// A factory whose method `reset()` the container calls after a unit of
/// work, as a service.
pub fn resettable_factory_value<T: KmsFactoryInterface + ResetInterface + 'static>(
    class: impl Into<String>,
    factory: Arc<T>,
) -> Value {
    let resettable = Arc::clone(&factory);
    let service = FactoryService {
        factory,
        reset: Some(Arc::new(move || resettable.reset())),
    };
    Service::new(class, service)
        .implementing(&[KMS_FACTORY_INTERFACE, RESET_INTERFACE])
        .with_methods(&["reset"], |service, _, _| {
            service.reset.as_ref()?();
            Some(Ok(Value::Null))
        })
        .into_value()
}

/// Declares the factory `class`, which `constructor` makes.
pub fn register_factory(
    registry: &mut ClassRegistry,
    class: &'static str,
    constructor: impl Fn(&PhpArray) -> ContainerResult<Factory> + Send + Sync + 'static,
) {
    add_class(registry, class, FACTORY_TYPES, move |arguments| {
        constructor(arguments).map(|factory| factory_value(class, factory))
    });
}

/// Declares the factory `class` of a bridge, which takes the HTTP client
/// of the application or null.
#[cfg(feature = "http-client")]
pub fn register_http_factory<T: KmsFactoryInterface + 'static>(
    registry: &mut ClassRegistry,
    class: &'static str,
    new: fn(Option<Arc<dyn symfony_http_client::shared::ConfigurableClient>>) -> T,
) {
    use symfony_http_client::dependency_injection::services::{
        HTTP_CLIENT_INTERFACE, HttpClientObject,
    };
    use symfony_http_client::shared::ConfigurableClient;

    register_factory(registry, class, move |given| {
        let client = Arguments { class, given }.optional(
            0,
            "client",
            &format!("?{HTTP_CLIENT_INTERFACE}"),
            HttpClientObject::of,
        )?;
        let client = client.map(|client| Arc::new(client) as Arc<dyn ConfigurableClient>);
        Ok(Arc::new(new(client)) as Factory)
    });
}

/// A factory that the container could not make: its exception comes when a
/// client needs it, as it comes from the iterator of the factories in PHP.
struct FailedFactory(Thrown);

impl KmsFactoryInterface for FailedFactory {
    fn supports(&self, _dsn: &Dsn) -> bool {
        true
    }

    fn create(&self, _dsn: &Dsn) -> Result<Arc<dyn KmsInterface>> {
        Err(self.0.clone())
    }
}

/// The factory of a service of the tag `key_management.factory`.
fn tagged_factory(entry: ContainerResult<Value>) -> Factory {
    let thrown = match entry {
        Ok(value) => match Service::<FactoryService>::of(&value) {
            Some(service) => return Arc::clone(&service.factory),
            None => Thrown::new(
                "TypeError",
                format!(
                    "A service with the tag \"key_management.factory\" must be of type {KMS_FACTORY_INTERFACE}, {} given",
                    value.debug_type()
                ),
                0,
            ),
        },
        Err(error) => to_thrown(error),
    };
    Arc::new(FailedFactory(thrown))
}

/// `new FactoryRegistry($factories)`.
fn factory_registry(arguments: &Arguments<'_>) -> ContainerResult<Value> {
    let factories = arguments.read(0, "factories", "iterable", |value| match value {
        Value::Array(_) | Value::Object(_) => Some(value.clone()),
        _ => None,
    })?;
    let registry = FactoryRegistry::from_rewindable(move || {
        if downcast::<RewindableGenerator>(&factories).is_some() {
            // the iterator borrows the generator: it stops at the first
            // factory that supports the DSN, so make the services one by one
            let factories = factories.clone();
            let mut position = 0;
            return Box::new(std::iter::from_fn(move || {
                let entry = downcast::<RewindableGenerator>(&factories)?
                    .get_iterator()
                    .nth(position)?;
                position += 1;
                Some(tagged_factory(entry.map(|(_, factory)| factory)))
            }));
        }
        #[expect(
            clippy::needless_collect,
            reason = "the iterator does not borrow the closure's value"
        )]
        let factories: Vec<Factory> = factories
            .as_array()
            .into_iter()
            .flat_map(PhpArray::values)
            .map(|factory| tagged_factory(Ok(factory.clone())))
            .collect();
        Box::new(factories.into_iter())
    });
    Ok(Service::new(FactoryRegistry::CLASS, registry)
        .implementing(FACTORY_TYPES)
        .with_methods(&["fromString"], |registry, _, arguments| {
            let dsn = arguments
                .first()
                .and_then(Value::to_php_string)
                .unwrap_or_default();
            Some(registry.from_string(dsn.as_bytes()).map(kms_value))
        })
        .into_value())
}

/// The clients that a service locator of the container gives.
#[derive(Debug)]
struct ClientLocator(Value);

impl ClientLocator {
    fn of(value: &Value) -> Option<Arc<Self>> {
        downcast::<ServiceLocator>(value).map(|_| Arc::new(Self(value.clone())))
    }

    fn locator(&self) -> Option<&ServiceLocator> {
        downcast::<ServiceLocator>(&self.0)
    }
}

impl KmsContainerInterface for ClientLocator {
    fn has(&self, id: &[u8]) -> bool {
        self.locator()
            .is_some_and(|locator| locator.has(&String::from_utf8_lossy(id)))
    }

    fn get(&self, id: &[u8]) -> Result<Arc<dyn KmsInterface>> {
        let id = String::from_utf8_lossy(id);
        let client = self
            .locator()
            .map_or(Ok(Value::Null), |locator| locator.get(&id))
            .map_err(to_thrown)?;
        kms_of(&client).ok_or_else(|| {
            Thrown::new(
                "TypeError",
                format!(
                    "The KMS client \"{id}\" must be of type {ENCRYPTER_INTERFACE}&{DECRYPTER_INTERFACE}, {} given",
                    client.debug_type()
                ),
                0,
            )
        })
    }
}

impl KmsProviderInterface for ClientLocator {
    fn get_provided_services(&self) -> Vec<PhpString> {
        self.locator()
            .map_or_default(ServiceLocator::get_provided_services)
            .into_iter()
            .map(|(name, _)| PhpString::from(name))
            .collect()
    }
}

/// The clients of a service locator, for a service of a bridge that takes
/// them.
pub fn client_locator_of(value: &Value) -> Option<Arc<dyn KmsContainerInterface>> {
    ClientLocator::of(value).map(|clients| clients as _)
}

/// `new CompositeKms($clients, $members, $retired, $logger)`.
fn composite_kms(arguments: &Arguments<'_>) -> ContainerResult<Value> {
    let clients = arguments.read(
        0,
        "clients",
        "Psr\\Container\\ContainerInterface",
        client_locator_of,
    )?;
    let logger = arguments.optional(3, "logger", "?Psr\\Log\\LoggerInterface", logger_of)?;
    let retired = arguments.optional(2, "retired", "array", |value| value.as_array().cloned())?;
    CompositeKms::new(
        clients,
        &arguments.array(1, "members")?,
        &retired.unwrap_or_default(),
        logger,
    )
    .map(|kms| kms_value(Arc::new(kms)))
    .map_err(|thrown| container_error(&thrown))
}

/// `new EnvelopeEncrypter($kms)`.
fn envelope_encrypter(arguments: &Arguments<'_>) -> ContainerResult<Value> {
    let kms = arguments.read(0, "kms", DATA_KEY_GENERATOR_INTERFACE, |value| {
        kms_of(value)?.data_key_kms()
    })?;
    Ok(envelope_encrypter_value(Arc::new(EnvelopeEncrypter::new(
        kms,
    ))))
}

/// `new StoredEnvelopeEncrypter($store, $selfContained)`.
fn stored_envelope_encrypter(arguments: &Arguments<'_>) -> ContainerResult<Value> {
    let store = arguments.read(0, "store", DATA_KEY_STORE_INTERFACE, store_of)?;
    let self_contained = arguments.optional(
        1,
        "selfContained",
        &format!("?{ENVELOPE_DECRYPTER_INTERFACE}"),
        envelope_encrypter_of,
    )?;
    let encrypter = StoredEnvelopeEncrypter::new(
        store,
        self_contained.map(|encrypter| encrypter as Arc<dyn EnvelopeDecrypterInterface>),
    );
    Ok(envelope_encrypter_value(Arc::new(encrypter)))
}

/// `new InMemoryKeyLoader($keys)`.
fn in_memory_key_loader(arguments: &Arguments<'_>) -> ContainerResult<Value> {
    let keys = arguments.array(0, "keys")?;
    let loader = InMemoryKeyLoader::new(keys.iter().map(|(id, key)| {
        (
            id.to_value().to_php_string().unwrap_or_default(),
            key.to_php_string().unwrap_or_default().as_bytes().to_vec(),
        )
    }));
    Ok(key_loader_value(arguments.class, Arc::new(loader)))
}

/// `new FilesystemKeyLoader($directory, $extension)`.
fn filesystem_key_loader(arguments: &Arguments<'_>) -> ContainerResult<Value> {
    let directory = string_argument(arguments.given, 0, "directory").unwrap_or_default();
    let extension = string_argument(arguments.given, 1, "extension").unwrap_or_default();
    let loader = FilesystemKeyLoader::new(directory.as_bytes(), extension)
        .map_err(|thrown| container_error(&thrown))?;
    Ok(key_loader_value(arguments.class, Arc::new(loader)))
}

fn register_key_loaders(registry: &mut ClassRegistry) {
    add(
        registry,
        IN_MEMORY_KEY_LOADER,
        LOADER_TYPES,
        in_memory_key_loader,
    );
    add(
        registry,
        FILESYSTEM_KEY_LOADER,
        LOADER_TYPES,
        filesystem_key_loader,
    );
}

/// The local clients and their factories.
fn register_local(registry: &mut ClassRegistry) {
    fn add_kms(
        registry: &mut ClassRegistry,
        class: &'static str,
        new: fn(Arc<dyn KeyLoaderInterface>) -> Arc<dyn KmsInterface>,
    ) {
        let interfaces = [
            ENCRYPTER_INTERFACE,
            DECRYPTER_INTERFACE,
            DATA_KEY_GENERATOR_INTERFACE,
        ];
        add(registry, class, &interfaces, move |arguments| {
            let keys = arguments.read(0, "keys", KEY_LOADER_INTERFACE, key_loader_of)?;
            Ok(kms_value(new(keys)))
        });
    }
    add_kms(registry, SODIUM_KMS, |keys| Arc::new(SodiumKms::new(keys)));
    add_kms(registry, OPEN_SSL_KMS, |keys| {
        Arc::new(OpenSslKms::new(keys))
    });
    add_kms(registry, SEALED_BOX_KMS, |keys| {
        Arc::new(SealedBoxKms::new(keys))
    });

    register_factory(registry, SodiumKmsFactory::CLASS, |_| {
        Ok(Arc::new(SodiumKmsFactory))
    });
    register_factory(registry, OpenSslKmsFactory::CLASS, |_| {
        Ok(Arc::new(OpenSslKmsFactory))
    });
    register_factory(registry, SealedBoxKmsFactory::CLASS, |_| {
        Ok(Arc::new(SealedBoxKmsFactory))
    });
}

#[cfg(feature = "console")]
mod commands {
    use symfony_console::application::SharedCommand;
    use symfony_console::command::command::Command;
    use symfony_console::exception::Result;

    use super::{
        Arc, Arguments, ClassRegistry, ClientLocator, ContainerResult, KmsProviderInterface,
        REWRAPPABLE_DATA_KEY_STORE_INTERFACE, Value, add, rewrappable_store_of,
    };
    use crate::command::{
        DecryptCommand, EncryptCommand, GenerateDataKeyCommand, RewrapDataKeysCommand,
    };

    type Clients = Option<Arc<dyn KmsProviderInterface>>;

    const PROVIDER: &str = "?Symfony\\Contracts\\Service\\ServiceProviderInterface";

    /// The clients that the argument at `position` names.
    fn clients(arguments: &Arguments<'_>, position: i64) -> ContainerResult<Clients> {
        arguments.optional(position, "clients", PROVIDER, |value| {
            ClientLocator::of(value).map(|clients| clients as _)
        })
    }

    fn shared(command: Result<Command>) -> ContainerResult<Value> {
        command
            .map(|command| SharedCommand::new(command).to_value())
            .map_err(|error| super::container_error(&error.into_thrown()))
    }

    pub(super) fn register(registry: &mut ClassRegistry) {
        type New = fn(Clients) -> Result<Command>;
        let commands: [(&str, New); 3] = [
            (EncryptCommand::CLASS, EncryptCommand::command),
            (DecryptCommand::CLASS, DecryptCommand::command),
            (
                GenerateDataKeyCommand::CLASS,
                GenerateDataKeyCommand::command,
            ),
        ];
        for (class, command) in commands {
            add(registry, class, &[], move |arguments| {
                shared(command(clients(arguments, 0)?))
            });
        }
        add(registry, RewrapDataKeysCommand::CLASS, &[], |arguments| {
            let store = arguments.optional(
                0,
                "store",
                &format!("?{REWRAPPABLE_DATA_KEY_STORE_INTERFACE}"),
                rewrappable_store_of,
            )?;
            shared(RewrapDataKeysCommand::command(
                store,
                clients(arguments, 1)?,
                arguments.string(2, "client"),
                arguments.string(3, "keyId"),
            ))
        });
    }
}

#[cfg(feature = "data-collector")]
mod debug {
    use symfony_dependency_injection::class_metadata::{
        ClassMetadata, MethodMetadata, ParameterMetadata,
    };
    use symfony_http_kernel::profiler::collector::collector;
    use symfony_http_kernel::profiler::services::{
        LATE_COLLECTOR, collector_of, collector_value, register_collector_class,
    };

    use super::{
        Arc, Arguments, ClassRegistry, ContainerResult, DATA_KEY_STORE_INTERFACE,
        ENCRYPTER_INTERFACE, ENVELOPE_ENCRYPTER_INTERFACE, ENVELOPE_TYPES, KmsInterface, PhpArray,
        TRACEABLE_KMS, Value, add, envelope_encrypter_of, envelope_encrypter_value, kms_of,
        kms_value, plain_store_value, store_of,
    };
    use crate::data_collector::KeyManagementDataCollector;
    use crate::debug::{TraceableDataKeyStore, TraceableEnvelopeEncrypter, TraceableKms};

    /// The collector that the traced services report to.
    fn traced(value: &Value) -> Option<KeyManagementDataCollector> {
        let collector = collector_of(value)?;
        let collector = collector
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        collector
            .as_any()
            .downcast_ref::<KeyManagementDataCollector>()
            .cloned()
    }

    impl Arguments<'_> {
        fn collector(&self) -> ContainerResult<KeyManagementDataCollector> {
            self.read(1, "collector", KeyManagementDataCollector::CLASS, traced)
        }
    }

    /// `TraceableKms::wrap($kms, $collector, $name)`.
    fn wrap(given: &PhpArray) -> ContainerResult<Value> {
        let arguments = Arguments {
            class: TRACEABLE_KMS,
            given,
        };
        let traceable = TraceableKms::wrap(
            arguments.read(0, "kms", ENCRYPTER_INTERFACE, kms_of)?,
            &arguments.collector()?,
            arguments.string(2, "name").unwrap_or_default(),
        );
        let kms: Arc<dyn KmsInterface> = match traceable.generator() {
            Some(generator) => Arc::new(generator),
            None => Arc::new(traceable),
        };
        Ok(kms_value(kms))
    }

    pub(super) fn register(registry: &mut ClassRegistry) {
        add(
            registry,
            KeyManagementDataCollector::CLASS,
            LATE_COLLECTOR,
            |arguments| {
                let clients = arguments.array(0, "clients")?;
                let clients = clients.values().filter_map(Value::to_php_string).collect();
                Ok(collector_value(
                    KeyManagementDataCollector::CLASS,
                    collector(Box::new(KeyManagementDataCollector::new(clients))),
                    LATE_COLLECTOR,
                    Vec::new(),
                    None,
                ))
            },
        );
        // A stored profile's collector, read back.
        register_collector_class(
            KeyManagementDataCollector::CLASS,
            Arc::new(|data| {
                let mut collector = KeyManagementDataCollector::default();
                collector.unserialize(data);
                Box::new(collector)
            }),
        );

        let parameters = vec![
            ParameterMetadata::new("kms", None),
            ParameterMetadata::new("collector", Some(KeyManagementDataCollector::CLASS)),
            ParameterMetadata::new("name", Some("string")),
        ];
        registry.add_class(
            ClassMetadata::class(TRACEABLE_KMS)
                .with_interfaces(&[ENCRYPTER_INTERFACE, super::DECRYPTER_INTERFACE])
                .with_method(
                    MethodMetadata::public("wrap")
                        .with_static(true)
                        .with_parameters(parameters)
                        .with_return_type("self")
                        .with_implementation(wrap),
                ),
        );
        add(
            registry,
            TraceableDataKeyStore::CLASS,
            &[DATA_KEY_STORE_INTERFACE],
            |arguments| {
                Ok(plain_store_value(Arc::new(TraceableDataKeyStore::new(
                    arguments.read(0, "store", DATA_KEY_STORE_INTERFACE, store_of)?,
                    &arguments.collector()?,
                    arguments.string(2, "name").unwrap_or_default(),
                ))))
            },
        );
        add(
            registry,
            TraceableEnvelopeEncrypter::CLASS,
            ENVELOPE_TYPES,
            |arguments| {
                let encrypter = arguments.read(
                    0,
                    "encrypter",
                    ENVELOPE_ENCRYPTER_INTERFACE,
                    envelope_encrypter_of,
                )?;
                Ok(envelope_encrypter_value(Arc::new(
                    TraceableEnvelopeEncrypter::new(
                        encrypter,
                        &arguments.collector()?,
                        arguments.string(2, "name").unwrap_or_default(),
                    ),
                )))
            },
        );
    }
}

/// Gives `registry` the classes of the component's services, with their
/// constructors. Each bridge has its own `register_classes()`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_interfaces(
        registry,
        &[
            ENCRYPTER_INTERFACE,
            DECRYPTER_INTERFACE,
            DATA_KEY_GENERATOR_INTERFACE,
            ENVELOPE_ENCRYPTER_INTERFACE,
            ENVELOPE_DECRYPTER_INTERFACE,
            DATA_KEY_STORE_INTERFACE,
            REWRAPPABLE_DATA_KEY_STORE_INTERFACE,
            BLIND_INDEX_INTERFACE,
            KMS_FACTORY_INTERFACE,
            KEY_LOADER_INTERFACE,
        ],
    );
    register_key_loaders(registry);
    register_local(registry);
    add(
        registry,
        FactoryRegistry::CLASS,
        FACTORY_TYPES,
        factory_registry,
    );
    add(
        registry,
        CompositeKms::CLASS,
        &[
            ENCRYPTER_INTERFACE,
            DECRYPTER_INTERFACE,
            DATA_KEY_GENERATOR_INTERFACE,
        ],
        composite_kms,
    );
    add(
        registry,
        EnvelopeEncrypter::CLASS,
        ENVELOPE_TYPES,
        envelope_encrypter,
    );
    add(
        registry,
        StoredEnvelopeEncrypter::CLASS,
        ENVELOPE_TYPES,
        stored_envelope_encrypter,
    );
    // the pass that names the indexes reads these classes
    for class in [
        crate::blind_index::BlindIndex::CLASS,
        crate::blind_index::StoredKeyBlindIndex::CLASS,
    ] {
        if registry.class(class).is_none() {
            registry
                .add_class(ClassMetadata::class(class).with_interfaces(&[BLIND_INDEX_INTERFACE]));
        }
    }
    #[cfg(feature = "serializer")]
    {
        use symfony_serializer::component_object::ComponentObject;

        use crate::serializer::EnvelopeNormalizer;

        add(registry, EnvelopeNormalizer::CLASS, &[], |_| {
            Ok(ComponentObject::value(Arc::new(EnvelopeNormalizer)))
        });
    }
    #[cfg(feature = "console")]
    commands::register(registry);
    #[cfg(feature = "data-collector")]
    debug::register(registry);
}
