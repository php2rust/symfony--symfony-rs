//! Port of Tests/DependencyInjection/KeyManagementBundleExtensionTest.php.
//!
//! `DoctrineBundle` has no port in this workspace. The tests of the
//! encrypted types give the parameters and the metadata drivers that its
//! extension defines and that the passes read.
//!
//! Upstream: symfony/key-management Tests/DependencyInjection/KeyManagementBundleExtensionTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_key_management::KmsInterface;
use php2rs_rustfony_key_management::bundle::KeyManagementBundle;
use php2rs_rustfony_key_management::dependency_injection::services::kms_of;
use rstest::rstest;
use symfony_dependency_injection::argument::{
    IteratorArgument, LazyProxyArgument, ServiceLocatorArgument,
};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::{
    ContainerBuilder, Definition, Error, InvalidBehavior, Parameter, Reference, Result,
};

use crate::services::{SPEAKER, get, key, registry, registry_without, share};

const NAMESPACE: &str = "Symfony\\Component\\KeyManagement\\";
const LOGIC: &str = "Symfony\\Component\\DependencyInjection\\Exception\\LogicException";
const SODIUM: &str = "sodium://?keys[app]=AAAA";
const TYPE: &str = "Doctrine\\DBAL\\Types\\Type";
const ENCRYPTED_TYPE: &str = ".key_management.doctrine_dbal.encrypted_type";

fn class(name: &str) -> String {
    format!("{NAMESPACE}{name}")
}

/// `createContainerFromClosure($closure, $debug, $optimize)`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the parameters of the kernel"
)]
struct Fixture {
    registry: Arc<ClassRegistry>,
    debug: bool,
    optimize: bool,
}

impl Fixture {
    fn new() -> Self {
        Self {
            registry: registry(),
            debug: false,
            optimize: false,
        }
    }

    fn create(
        self,
        closure: impl FnOnce(&mut ContainerBuilder) -> Result<()>,
    ) -> Result<ContainerBuilder> {
        let mut container = ContainerBuilder::new();
        container.set_class_registry(self.registry);
        container.set_parameter("kernel.debug", self.debug)?;
        container.set_parameter("kernel.project_dir", "/app")?;
        container.set_parameter("kernel.secret", "kernel-secret")?;
        let bundle = KeyManagementBundle::bundle();
        bundle.build(&mut container)?;
        container.register_extension(bundle.get_container_extension()?.unwrap());
        closure(&mut container)?;
        if !self.optimize {
            let passes = container.get_compiler_pass_config();
            passes.set_optimization_passes(Vec::new());
            passes.set_removing_passes(Vec::new());
            passes.set_after_removing_passes(Vec::new());
        }
        container.compile(false)?;
        Ok(container)
    }
}

/// `$container->loadFromExtension('key_management', $config)`.
fn load(container: &mut ContainerBuilder, config: PhpArray) -> Result<()> {
    container.load_from_extension("key_management", Some(config))?;
    Ok(())
}

/// The compiled container with the configuration `config`.
#[track_caller]
fn container(config: PhpArray) -> ContainerBuilder {
    created(Fixture::new().create(|container| load(container, config)))
}

/// `$container->register($id, \stdClass::class)`.
fn std_class(container: &mut ContainerBuilder, id: &str) -> Result<Definition> {
    container.register(id, Some("stdClass"))
}

/// The container with `app.dbal`, before `compile()`.
fn with_dbal(config: PhpArray) -> Result<ContainerBuilder> {
    Fixture::new().create(|container| {
        std_class(container, "app.dbal")?;
        load(container, config)
    })
}

#[track_caller]
fn created(container: Result<ContainerBuilder>) -> ContainerBuilder {
    container.unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()))
}

/// `expectException($class)` and `expectExceptionMessage($message)`.
#[track_caller]
fn assert_refused(class: &str, message: &str, created: Result<ContainerBuilder>) {
    let e: Error = created.map(drop).unwrap_err();
    assert!(
        e.instance_of(class),
        "{} is no {class}: {}",
        e.class(),
        e.message()
    );
    assert!(e.message().contains(message), "{}", e.message());
}

/// `$container->getDefinition($id)`.
#[track_caller]
fn definition(container: &ContainerBuilder, id: &str) -> Definition {
    container.get_definition(id).unwrap()
}

/// `$container->getDefinition($id)->getArgument($index)`.
#[track_caller]
fn argument(container: &ContainerBuilder, id: &str, index: i64) -> Value {
    definition(container, id).argument(index).unwrap()
}

/// `(string) $reference`.
#[track_caller]
fn id_of(value: &Value) -> String {
    Reference::from_value(value).unwrap().id().to_owned()
}

/// The tag of the configuration of `Tag` in PHP's format.
fn tags(tags: PhpArray) -> PhpArray {
    PhpArray::list([Value::Array(tags)])
}

/// `(string) $container->getAlias($id)`.
#[track_caller]
fn alias(container: &ContainerBuilder, id: &str) -> String {
    container.get_alias(id).unwrap().id()
}

/// The tagged iterator of a service locator argument.
#[track_caller]
fn assert_tagged_locator(tag: &str, value: &Value) {
    let locator = ServiceLocatorArgument::from_value(value)
        .and_then(|locator| locator.tagged_iterator_argument())
        .unwrap();
    assert_eq!(Some(tag.to_owned()), locator.tag());
    assert_eq!(Some("key".to_owned()), locator.index_attribute());
}

/// `new LazyProxyArgument(new Reference($id))`.
fn assert_lazy(id: &str, value: &Value) {
    let expected = LazyProxyArgument::new(Reference::new(id), &PhpArray::new().into())
        .unwrap()
        .to_value();
    assert!(
        loose_equals(&expected, value),
        "{value:?} is no lazy proxy of {id}"
    );
}

/// The key id and the clients that most of the tests of the store have.
fn store_config(store: &PhpArray) -> PhpArray {
    let store = php_array!["connection" => "app.dbal", "client" => "app", "key_id" => "app"]
        .iter()
        .chain(store.iter())
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect::<PhpArray>();
    php_array!["clients" => php_array!["app" => SODIUM], "store" => store]
}

#[rstest]
#[case("console.command.key_management_encrypt")]
#[case("console.command.key_management_decrypt")]
#[case("console.command.key_management_generate_data_key")]
fn testCommandIsWiredWithTaggedLocator(#[case] service_id: &str) {
    let container = container(PhpArray::new());

    assert!(container.has_definition(service_id));
    assert_tagged_locator(
        "key_management.client",
        &argument(&container, service_id, 0),
    );
}

#[rstest]
#[case::hashicorp_vault("key_management.factory.hashicorp_vault_transit")]
#[case::azure("key_management.factory.azure_key_vault")]
#[case::google_cloud("key_management.factory.google_cloud_kms")]
#[case::aws("key_management.factory.aws_kms")]
#[case::scaleway("key_management.factory.scaleway")]
fn testAnHttpFactoryGetsTheApplicationHttpClient(#[case] service_id: &str) {
    let container = container(PhpArray::new());

    let client = argument(&container, service_id, 0);
    let client = Reference::from_value(&client).unwrap();
    assert_eq!("http_client", client.id());
    assert_eq!(InvalidBehavior::Null, client.invalid_behavior());
}

#[rstest]
#[case::flysystem(
    "key_management.factory.flysystem",
    "Bridge\\Flysystem\\FlysystemKmsFactory",
    "symfony/flysystem-key-management"
)]
#[case::hashicorp_vault(
    "key_management.factory.hashicorp_vault_transit",
    "Bridge\\HashiCorpVault\\TransitKmsFactory",
    "symfony/hashicorp-vault-key-management"
)]
#[case::aws(
    "key_management.factory.aws_kms",
    "Bridge\\AwsKms\\AwsKmsFactory",
    "symfony/aws-key-management"
)]
#[case::azure(
    "key_management.factory.azure_key_vault",
    "Bridge\\AzureKeyVault\\AzureKeyVaultFactory",
    "symfony/azure-keyvault-key-management"
)]
#[case::google_cloud(
    "key_management.factory.google_cloud_kms",
    "Bridge\\GoogleCloudKms\\GoogleCloudKmsFactory",
    "symfony/google-cloud-key-management"
)]
#[case::scaleway(
    "key_management.factory.scaleway",
    "Bridge\\Scaleway\\ScalewayKmsFactory",
    "symfony/scaleway-key-management"
)]
#[case::kmip(
    "key_management.factory.kmip",
    "Bridge\\Kmip\\KmipKmsFactory",
    "symfony/kmip-key-management"
)]
#[case::blind_index_listener(
    "key_management.blind_index_listener",
    "Bridge\\DoctrineOrm\\EventListener\\BlindIndexListener",
    "symfony/doctrine-orm-key-management"
)]
#[case::encrypted_column_listener(
    "key_management.encrypted_column_listener",
    "Bridge\\DoctrineOrm\\EventListener\\EncryptedColumnListener",
    "symfony/doctrine-orm-key-management"
)]
#[case::envelope_normalizer("serializer.normalizer.key_management_envelope", "", "")]
fn testAnOptionalServiceNamesThePackageItNeeds(
    #[case] service_id: &str,
    #[case] name: &str,
    #[case] package: &str,
) {
    let container = created(Fixture::new().create(|container| {
        // the blind index listener is dropped when the application registers no index at all
        container
            .register("app.email_index", Some(&class("BlindIndex")))?
            .set_autoconfigured(true)
            .add_tag("key_management.blind_index", php_array!["index" => "email"]);
        load(container, PhpArray::new())
    }));

    let expected = if package.is_empty() {
        php_array!["class" => "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface"]
    } else {
        php_array![
            "class" => class(name),
            "package" => package,
            "parent_packages" => php_array!["symfony/key-management"],
        ]
    };
    assert_eq!(
        tags(expected),
        definition(&container, service_id).tag("container.remove_if_missing")
    );
}

#[test]
fn testTheRewrapCommandGetsTheStoreAndTheClients() {
    let container = container(PhpArray::new());

    let command = "console.command.key_management_rewrap_data_keys";
    assert_eq!(
        "key_management.store",
        id_of(&argument(&container, command, 0))
    );
    assert_eq!(
        ".key_management.store.clients",
        id_of(&argument(&container, command, 1))
    );
}

#[test]
fn testFlysystemFactoryIsWiredWithTaggedLocator() {
    let container = container(php_array!["clients" => SODIUM]);

    let factory = "key_management.factory.flysystem";
    assert_tagged_locator(
        "key_management.flysystem",
        &argument(&container, factory, 0),
    );
    assert_eq!(
        tags(php_array!["method" => "reset"]),
        definition(&container, factory).tag("kernel.reset")
    );
}

#[test]
fn testClientCanBeAServiceTheApplicationRegistered() {
    let container = created(Fixture::new().create(|container| {
        std_class(container, "app.my_kms")?;
        load(
            container,
            php_array![
                "clients" => php_array!["legacy" => "service://app.my_kms"],
            ],
        )
    }));

    let client = definition(&container, "key_management.legacy");
    assert_eq!(
        Value::from("current"),
        client.factory(),
        "the client is taken as it is instead of being built from a DSN."
    );
    let clients = client.argument(0).unwrap();
    assert_eq!(
        "app.my_kms",
        id_of(clients.as_array().unwrap().get(&Key::from(0)).unwrap())
    );
    assert_eq!(
        tags(php_array!["key" => "legacy"]),
        client.tag("key_management.client")
    );

    assert_eq!(
        "key_management.legacy",
        id_of(&argument(
            &container,
            "key_management.envelope_encrypter.legacy",
            0
        ))
    );
    let encrypter = class("EncrypterInterface");
    assert_eq!(
        "key_management.legacy",
        alias(&container, &format!("{encrypter} $legacyKms"))
    );
    assert_eq!(
        "key_management.legacy",
        alias(&container, &encrypter),
        "the only client registered is the default one, wherever it comes from."
    );
}

#[test]
fn testClientAsAServiceRequiresAServiceId() {
    assert_refused(
        "Symfony\\Component\\KeyManagement\\Exception\\InvalidArgumentException",
        "The DSN of the KMS client \"legacy\" must name a service id after \"service://\".",
        Fixture::new().create(|container| {
            load(
                container,
                php_array!["clients" => php_array!["legacy" => "service://"]],
            )
        }),
    );
}

#[test]
fn testClientFromAnEnvVarIsAlwaysBuiltFromADsn() {
    let container = container(php_array!["clients" => php_array!["app" => "%env(KMS_DSN)%"]]);

    let factory = definition(&container, "key_management.app").factory();
    let factory = factory.as_array().unwrap();
    assert_eq!(
        "key_management.factory",
        id_of(factory.get(&Key::from(0)).unwrap())
    );
    assert_eq!(Some(&Value::from("fromString")), factory.get(&Key::from(1)));
}

#[test]
fn testFactoryTheApplicationRegistersIsAutoconfigured() {
    let container = container(php_array!["clients" => php_array!["app" => SODIUM]]);

    let autoconfigured = container.get_autoconfigured_instanceof();
    let factory = autoconfigured
        .get(&class("Factory\\KmsFactoryInterface"))
        .unwrap();
    assert_eq!(
        php_array!["key_management.factory" => tags(PhpArray::new())],
        factory.tags(),
        "a backend the application brings extends the schemes a DSN can use without being tagged by hand."
    );
}

#[test]
fn testStoreConfigCreatesTheStoreAndItsEncrypter() {
    let container = created(with_dbal(store_config(&php_array![
        "key_id" => "alias/app-key",
        "table" => "deks",
        "max_age" => 3600,
    ])));

    let store = definition(&container, "key_management.store");
    let argument_of = |index: i64| store.argument(index).unwrap();
    assert_eq!("app.dbal", id_of(&argument_of(0)));
    assert_eq!(".key_management.store.clients", id_of(&argument_of(1)));
    assert_eq!(Value::from("app"), argument_of(2));
    assert_eq!(Value::from("alias/app-key"), argument_of(3));
    assert_eq!(
        "kernel.secret",
        Parameter::from_value(&argument_of(4)).unwrap().to_string()
    );
    assert_eq!(Value::from("deks"), argument_of(5));
    assert_eq!(Value::from(3600), argument_of(7));
    let clock = argument_of(8);
    let clock = Reference::from_value(&clock).unwrap();
    assert_eq!("clock", clock.id());
    assert_eq!(InvalidBehavior::Null, clock.invalid_behavior());
    assert_eq!(
        Value::Bool(false),
        argument_of(9),
        "a store wraps under no authenticated data unless the deployment states that its backend enforces some."
    );
    assert_eq!(
        tags(php_array!["method" => "forget"]),
        store.tag("kernel.reset"),
        "the retained plaintexts must not survive a unit of work in a long-running process."
    );

    let encrypter = "key_management.stored_envelope_encrypter";
    assert_eq!(
        "key_management.store",
        id_of(&argument(&container, encrypter, 0))
    );
    assert_eq!(
        Value::Null,
        argument(&container, encrypter, 1),
        "a payload carrying its own data key bypasses the store, so reading one is asked for rather than inherited from having a default client."
    );

    let rewrap = "console.command.key_management_rewrap_data_keys";
    assert_eq!(Value::from("app"), argument(&container, rewrap, 2));
    assert_eq!(
        Value::from("alias/app-key"),
        argument(&container, rewrap, 3)
    );
}

/// The container with `app.dbal` and without the parameter `kernel.secret`.
fn without_kernel_secret(config: PhpArray) -> Result<ContainerBuilder> {
    Fixture::new().create(|container| {
        container.get_parameter_bag_mut().remove("kernel.secret")?;
        std_class(container, "app.dbal")?;
        load(container, config)
    })
}

#[test]
fn testAStoreWithoutASecretIsReportedWhenTheContainerIsCompiled() {
    assert_refused(
        LOGIC,
        "The \"key_management.store\" needs a secret to authenticate its data keys: set \"key_management.store.secret\", or define the \"kernel.secret\" parameter, for example with \"framework.secret\".",
        without_kernel_secret(store_config(&PhpArray::new())),
    );
}

#[test]
fn testAStoreSecretMakesTheKernelSecretUnnecessary() {
    let config = store_config(&php_array!["secret" => "store-secret"]);
    let container = created(without_kernel_secret(config));

    assert_eq!(
        Value::Array(php_array!["store-secret"]),
        argument(&container, "key_management.store", 4)
    );
}

#[test]
fn testTheStoreSecretCanBeRotated() {
    let config = store_config(&php_array!["secret" => php_array!["new", "old"]]);
    let container = created(with_dbal(config));

    assert_eq!(
        Value::Array(php_array!["new", "old"]),
        argument(&container, "key_management.store", 4)
    );
}

#[test]
fn testASingleStoreSecretIsAccepted() {
    let config = store_config(&php_array!["secret" => "store-secret"]);
    let container = created(with_dbal(config));

    assert_eq!(
        Value::Array(php_array!["store-secret"]),
        argument(&container, "key_management.store", 4)
    );
}

#[test]
fn testAnUnknownAllowedStoreClientIsRejected() {
    assert_refused(
        LOGIC,
        "The KMS client \"missing\" set in \"key_management.store.allowed_clients\" is not registered",
        with_dbal(store_config(
            &php_array!["allowed_clients" => php_array!["missing"]],
        )),
    );
}

#[test]
fn testReadingSelfContainedPayloadsNeedsAClientToReadThemWith() {
    assert_refused(
        LOGIC,
        "The \"key_management.store.read_self_contained\" option needs a client to read those payloads with",
        with_dbal(php_array![
            "clients" => php_array![
                "app" => "sodium://?keys[app]=AAAA",
                "other" => "sodium://?keys[other]=AAAA",
            ],
            "store" => php_array![
                "connection" => "app.dbal",
                "client" => "app",
                "key_id" => "alias/app-key",
                "read_self_contained" => true,
            ],
        ]),
    );
}

#[test]
fn testTheStoreIsToldToBindItsWrappingContextWhenAsked() {
    let config = store_config(&php_array!["bind_wrapping_context" => true]);
    let container = created(with_dbal(config));

    assert_eq!(
        Value::Bool(true),
        argument(&container, "key_management.store", 9)
    );
}

#[test]
fn testStoreBringsTheListenerThatPutsItsTableInTheSchema() {
    let container = created(with_dbal(store_config(&PhpArray::new())));

    let listener = definition(&container, "key_management.store.schema_listener");
    assert_eq!(
        Some(class(
            "Bridge\\DoctrineOrm\\SchemaListener\\DataKeyStoreSchemaListener"
        )),
        listener.class()
    );
    assert_eq!(
        tags(php_array!["event" => "postGenerateSchema"]),
        listener.tag("doctrine.event_listener")
    );
    let stores = listener.argument(0).unwrap();
    let stores = IteratorArgument::from_value(&stores).unwrap().values();
    let stores: Vec<String> = stores.values().map(id_of).collect();
    assert_eq!(vec!["key_management.store".to_owned()], stores);
}

#[test]
fn testStoreRotatesOnTheDefaultAgeWhenTheConfigurationIsSilent() {
    let container = created(with_dbal(store_config(&PhpArray::new())));

    assert_eq!(
        Value::from(2_592_000),
        argument(&container, "key_management.store", 7)
    );
}

#[test]
fn testStoreNeverRotatesWhenTheMaxAgeIsNull() {
    let config = store_config(&php_array!["max_age" => Value::Null]);
    let container = created(with_dbal(config));

    assert_eq!(Value::Null, argument(&container, "key_management.store", 7));
}

#[test]
fn testWithoutAStoreRegistersNoSchemaListener() {
    let container = container(php_array!["clients" => php_array!["app" => SODIUM]]);

    assert!(!container.has_definition("key_management.store.schema_listener"));
}

#[test]
fn testBringsTheListenerFillingTheBlindIndexColumns() {
    let container = created(Fixture::new().create(|container| {
        container
            .register("app.email_index", Some(&class("BlindIndex")))?
            .set_autoconfigured(true)
            .add_tag("key_management.blind_index", php_array!["index" => "email"]);
        load(
            container,
            php_array!["clients" => php_array!["app" => SODIUM]],
        )
    }));

    let listener = definition(&container, "key_management.blind_index_listener");
    assert_eq!(
        Some(class(
            "Bridge\\DoctrineOrm\\EventListener\\BlindIndexListener"
        )),
        listener.class()
    );
    assert_eq!(
        tags(php_array!["event" => "onFlush"]),
        listener.tag("doctrine.event_listener")
    );
    // the pass hands the listener the blind indexes of the application
    let locator = id_of(&listener.argument(0).unwrap());
    let indexes = argument(&container, &locator, 0);
    let indexes: Vec<Key> = indexes.as_array().unwrap().keys().cloned().collect();
    assert_eq!(
        vec![Key::from("email")],
        indexes,
        "the listener reaches an index by the name its tag states."
    );
    let autoconfigured = container.get_autoconfigured_instanceof();
    assert_eq!(
        php_array!["key_management.blind_index" => tags(PhpArray::new())],
        autoconfigured
            .get(&class("BlindIndexInterface"))
            .unwrap()
            .tags(),
        "an index the application registers is tagged without being tagged by hand, so the pass asks it for its name rather than dropping the listener."
    );
}

#[test]
fn testTheBlindIndexListenerGoesWhenNoIndexIsRegistered() {
    let container = container(php_array!["clients" => php_array!["app" => SODIUM]]);

    assert!(!container.has_definition("key_management.blind_index_listener"));
}

#[test]
fn testStoreIsWhatTheEnvelopeInterfacesResolveTo() {
    let container = created(with_dbal(store_config(&PhpArray::new())));

    let encrypter = class("EnvelopeEncrypterInterface");
    let decrypter = class("EnvelopeDecrypterInterface");
    for (id, target) in [
        (class("DataKeyStoreInterface"), "key_management.store"),
        (
            class("RewrappableDataKeyStoreInterface"),
            "key_management.store",
        ),
        // configuring a store is what makes it the encrypter the application gets
        (
            encrypter.clone(),
            "key_management.stored_envelope_encrypter",
        ),
        (
            decrypter.clone(),
            "key_management.stored_envelope_encrypter",
        ),
        // the per-client encrypter stays reachable under its own name
        (
            format!("{encrypter} $appEnvelopeEncrypter"),
            "key_management.envelope_encrypter.app",
        ),
        (
            format!("{encrypter} $storedEnvelopeEncrypter"),
            "key_management.stored_envelope_encrypter",
        ),
    ] {
        assert_eq!(target, alias(&container, &id), "{id}");
    }
    // the store is reachable through #[Target('stored')] like any client
    assert!(container.has_alias(&format!(".{encrypter} $stored")));
    assert!(container.has_alias(&format!(".{decrypter} $stored")));
}

#[test]
fn testAClientCannotBeNamedAfterTheStore() {
    assert_refused(
        LOGIC,
        "A KMS client cannot be named \"stored\" while a data key store is configured",
        with_dbal(php_array![
            "clients" => php_array!["stored" => "sodium://?keys[main]=AAAA"],
            "store" => php_array![
                "connection" => "app.dbal",
                "client" => "stored",
                "key_id" => "k",
            ],
        ]),
    );
}

#[rstest]
#[case(false)]
#[case(true)]
fn testProfilerTracesTheClientsAndTheirEnvelopeEncrypters(#[case] debug: bool) {
    let fixture = Fixture {
        debug,
        ..Fixture::new()
    };
    let container = created(fixture.create(|container| {
        std_class(container, "profiler")?;
        std_class(container, "app.kms")?
            .add_tag("key_management.client", php_array!["key" => "tagged"]);
        load(
            container,
            php_array!["clients" => php_array!["app" => SODIUM]],
        )
    }));

    assert_eq!(
        Value::Array(php_array!["tagged", "app"]),
        argument(&container, "key_management.data_collector", 0),
        "a client the application tags itself is traced like a configured one."
    );

    let client = definition(&container, "debug.key_management.app");
    assert_eq!(
        Value::Array(php_array![class("Debug\\TraceableKms"), "wrap"]),
        client.factory(),
        "the decorator mirrors the capabilities of the client it wraps rather than claiming them all."
    );
    assert_eq!("key_management.app", decorated(&client));
    assert_eq!(Value::from("app"), client.argument(2).unwrap());

    let encrypter = definition(&container, "debug.key_management.envelope_encrypter.app");
    assert_eq!(
        Some(class("Debug\\TraceableEnvelopeEncrypter")),
        encrypter.class()
    );
    assert_eq!(
        "key_management.envelope_encrypter.app",
        decorated(&encrypter)
    );

    assert_eq!(
        "app.kms",
        decorated(&definition(&container, "debug.app.kms"))
    );
    assert!(
        !container.has_definition("debug.key_management.envelope_encrypter.tagged"),
        "a tagged client has no envelope encrypter of its own to trace."
    );
}

/// `$definition->getDecoratedService()[0]`.
#[track_caller]
fn decorated(definition: &Definition) -> String {
    let service = definition.decorated_service().unwrap().to_array();
    let id = service.get(&Key::from(0)).unwrap();
    id.to_php_string().unwrap().to_string_lossy().into_owned()
}

#[rstest]
#[case(false)]
#[case(true)]
fn testProfilerLeavesTheServicesAloneWhenItIsNotThere(#[case] debug: bool) {
    let fixture = Fixture {
        debug,
        ..Fixture::new()
    };
    let container = created(fixture.create(|container| {
        load(
            container,
            php_array!["clients" => php_array!["app" => SODIUM]],
        )
    }));

    assert!(
        !container.has_definition("key_management.data_collector"),
        "the collector goes when no profiler collects it."
    );
    assert!(!container.has_definition("debug.key_management.app"));
}

/// The container with a profiler, a connection and debug mode.
fn traced_store(store: &PhpArray) -> ContainerBuilder {
    let fixture = Fixture {
        debug: true,
        ..Fixture::new()
    };
    created(fixture.create(|container| {
        std_class(container, "profiler")?;
        std_class(container, "app.dbal")?;
        load(container, store_config(store))
    }))
}

#[test]
fn testProfilerWrapsTheDataKeyStoreInsteadOfDecoratingIt() {
    let container = traced_store(&PhpArray::new());

    let traced = definition(&container, "debug.key_management.store");
    assert_eq!(Some(class("Debug\\TraceableDataKeyStore")), traced.class());
    assert!(
        traced.decorated_service().is_none(),
        "decorating would move the \"kernel.reset\" tag onto a decorator with no forget() to offer, and the retained plaintexts would survive a unit of work."
    );
    assert_eq!(
        tags(php_array!["method" => "forget"]),
        definition(&container, "key_management.store").tag("kernel.reset")
    );

    assert_eq!(
        "debug.key_management.store",
        alias(&container, &class("DataKeyStoreInterface"))
    );
    assert_eq!(
        "key_management.store",
        alias(&container, &class("RewrappableDataKeyStoreInterface")),
        "the rewrapping half keeps resolving to the store itself."
    );
    let encrypter = "key_management.stored_envelope_encrypter";
    assert_eq!(
        "debug.key_management.store",
        id_of(&argument(&container, encrypter, 0))
    );
    assert_eq!(
        encrypter,
        decorated(&definition(
            &container,
            "debug.key_management.stored_envelope_encrypter"
        ))
    );
}

#[test]
fn testProfilerHandsTheStoredEncrypterAFallbackThatIsNotTracedTwice() {
    let container = traced_store(&php_array!["read_self_contained" => true]);

    assert_eq!(
        "debug.key_management.envelope_encrypter.app.inner",
        id_of(&argument(
            &container,
            "key_management.stored_envelope_encrypter",
            1
        ))
    );
}

#[test]
fn testWithoutAStoreKeepsTheSelfContainedEncrypter() {
    let container = container(php_array!["clients" => php_array!["app" => SODIUM]]);

    assert_eq!(
        "key_management.envelope_encrypter.app",
        alias(&container, &class("EnvelopeEncrypterInterface"))
    );
    assert!(!container.has_alias(&class("DataKeyStoreInterface")));
}

#[test]
fn testStoreWrapsWithTheDefaultClientWhenToldNoOther() {
    let container = created(with_dbal(php_array![
        "clients" => php_array!["app" => "sodium://?keys[app]=AAAA"],
        "store" => php_array!["connection" => "app.dbal", "key_id" => "alias/app-key"],
    ]));

    assert_eq!(
        Value::from("app"),
        argument(&container, "key_management.store", 2)
    );
}

#[test]
fn testStoreWrapsWithACompositeClientLikeAnyOther() {
    let container = created(with_dbal(php_array![
        "clients" => php_array![
            "aws" => "sodium://?keys[main]=AAAA",
            "azure" => "sodium://?keys[backup]=AAAA",
            "main" => php_array![
                "members" => php_array!["aws" => Value::Null, "azure" => "backup"],
            ],
        ],
        "default_client" => "main",
        "store" => php_array![
            "connection" => "app.dbal",
            "key_id" => "alias/app-key",
            "read_self_contained" => true,
        ],
    ]));

    assert_eq!(
        Value::from("main"),
        argument(&container, "key_management.store", 2)
    );
    assert_eq!(
        "key_management.envelope_encrypter.main",
        id_of(&argument(
            &container,
            "key_management.stored_envelope_encrypter",
            1
        )),
        "the fallback reads the self-contained envelopes the composite client wrote."
    );
}

#[test]
fn testStoreWithoutAClientNorADefaultOneIsRefused() {
    assert_refused(
        LOGIC,
        "The \"key_management.store\" needs a client to wrap its data keys with",
        with_dbal(php_array![
            "clients" => php_array![
                "aws" => "sodium://?keys[main]=AAAA",
                "azure" => "sodium://?keys[backup]=AAAA",
            ],
            "store" => php_array!["connection" => "app.dbal", "key_id" => "alias/app-key"],
        ]),
    );
}

#[test]
fn testStoreRejectsAClientThatIsNotRegistered() {
    assert_refused(
        LOGIC,
        "The KMS client \"gone\" set on \"key_management.store\" is not registered",
        with_dbal(store_config(&php_array!["client" => "gone"])),
    );
}

#[test]
fn testStoreWithoutAnyClientIsRefused() {
    assert_refused(
        LOGIC,
        "The KMS client \"app\" set on \"key_management.store\" is not registered",
        with_dbal(php_array![
            "store" => php_array![
                "connection" => "app.dbal",
                "client" => "app",
                "key_id" => "k",
            ],
        ]),
    );
}

#[test]
fn testDefaultClientWithoutAnyClientIsRefused() {
    assert_refused(
        LOGIC,
        "Default KMS client \"app\" is not registered in \"key_management.clients\".",
        Fixture::new().create(|container| load(container, php_array!["default_client" => "app"])),
    );
}

#[test]
fn testWithoutAnyClientRegistersTheFactoriesAndNoDefault() {
    let container = container(PhpArray::new());

    assert!(container.has_definition("key_management.factory"));
    assert!(!container.has_alias(&class("EncrypterInterface")));
}

/// The clients `app` and `vault`, of which `app` is the default one.
fn two_clients() -> PhpArray {
    php_array![
        "clients" => php_array![
            "app" => "sodium://?keys[main]=AAAA",
            "vault" => "hashicorp-vault-transit://t@vault.local:8200/v1/",
        ],
        "default_client" => "app",
    ]
}

#[test]
fn testClientsConfigCreatesTaggedServicesAndAliases() {
    let container = container(two_clients());

    for id in [
        "key_management.app",
        "key_management.vault",
        "key_management.envelope_encrypter.app",
        "key_management.envelope_encrypter.vault",
    ] {
        assert!(container.has_definition(id), "{id}");
    }

    assert_eq!(
        tags(php_array!["key" => "app"]),
        definition(&container, "key_management.app").tag("key_management.client")
    );
    assert_eq!(
        "key_management.app",
        alias(&container, &class("EncrypterInterface"))
    );
    assert_eq!(
        "key_management.envelope_encrypter.app",
        alias(&container, &class("EnvelopeEncrypterInterface"))
    );
}

#[test]
fn testSingleClientBecomesDefaultAutomatically() {
    let container = container(php_array!["clients" => php_array!["only" => SODIUM]]);

    assert_eq!(
        "key_management.only",
        alias(&container, &class("EncrypterInterface"))
    );
}

/// The container after `$container->setExtensionConfig('key_management',
/// [$dsn])`.
#[track_caller]
fn from_dsn(dsn: &str) -> ContainerBuilder {
    created(Fixture::new().create(|container| {
        container.set_extension_config("key_management", vec![Value::from(dsn)]);
        Ok(())
    }))
}

#[test]
fn testScalarShorthandIsExpandedToDefaultClient() {
    let container = from_dsn(SODIUM);

    assert!(container.has_definition("key_management.default"));
    assert_eq!(
        "key_management.default",
        alias(&container, &class("EncrypterInterface"))
    );
}

/// The interfaces whose aliases have a target.
const TARGETED: [&str; 5] = [
    "EncrypterInterface",
    "DecrypterInterface",
    "DataKeyGeneratorInterface",
    "EnvelopeEncrypterInterface",
    "EnvelopeDecrypterInterface",
];

#[test]
fn testClientsAreReachableViaTargetAttribute() {
    let container = container(two_clients());

    for name in TARGETED {
        assert!(
            container.has_alias(&format!(".{} $vault", class(name))),
            "{name}"
        );
    }

    let vault = |name: &str| alias(&container, &format!("{NAMESPACE}{name}"));
    assert_eq!(
        "key_management.vault",
        vault("EncrypterInterface $vaultKms")
    );
    assert_eq!(
        "key_management.vault",
        vault("DataKeyGeneratorInterface $vaultKms")
    );
    assert_eq!(
        "key_management.envelope_encrypter.vault",
        vault("EnvelopeEncrypterInterface $vaultEnvelopeEncrypter")
    );
}

#[test]
fn testAClientDeclaredByItsMembersIsACompositeOne() {
    let container = container(php_array![
        "clients" => php_array![
            "aws" => "sodium://?keys[main]=AAAA",
            "azure" => "sodium://?keys[backup]=AAAA",
            "main" => php_array![
                "members" => php_array!["aws" => Value::Null, "azure" => "backup"],
            ],
        ],
        "default_client" => "main",
    ]);

    let main = definition(&container, "key_management.main");
    let argument_of = |index: i64| main.argument(index).unwrap();
    assert_eq!(Some(class("CompositeKms")), main.class());
    // the members are resolved lazily through the locator of the tagged clients
    assert_tagged_locator("key_management.client", &argument_of(0));
    assert_eq!(
        Value::Array(php_array!["aws" => Value::Null, "azure" => "backup"]),
        argument_of(1)
    );
    assert_eq!(
        Value::Array(PhpArray::new()),
        argument_of(2),
        "nothing is retired until a member is replaced."
    );
    let logger = argument_of(3);
    let logger = Reference::from_value(&logger).unwrap();
    assert_eq!(
        "logger",
        logger.id(),
        "a member passed over is only ever reported to the logger."
    );
    assert_eq!(InvalidBehavior::Null, logger.invalid_behavior());
    assert_eq!(
        tags(php_array!["channel" => "key_management"]),
        main.tag("monolog.logger")
    );
    assert_eq!(
        tags(php_array!["key" => "main"]),
        main.tag("key_management.client"),
        "a composite client is a client like any other for the commands and the profiler."
    );

    assert_eq!(
        "key_management.main",
        id_of(&argument(
            &container,
            "key_management.envelope_encrypter.main",
            0
        ))
    );
    assert_eq!(
        "key_management.main",
        alias(&container, &class("EncrypterInterface")),
        "and it is the default when named so, like any other."
    );
    assert_eq!(
        "key_management.envelope_encrypter.main",
        alias(&container, &class("EnvelopeEncrypterInterface"))
    );

    for name in TARGETED {
        assert!(
            container.has_alias(&format!(".{} $main", class(name))),
            "{name}"
        );
        assert!(
            container.has_alias(&format!(".{} $aws", class(name))),
            "each member stays reachable on its own."
        );
    }
}

/// The message about the configuration `config`.
#[track_caller]
fn assert_config_refused(message: &str, config: PhpArray) {
    assert_refused(
        LOGIC,
        message,
        Fixture::new().create(|container| load(container, config)),
    );
}

#[test]
fn testAMemberMustBeARegisteredClient() {
    assert_config_refused(
        "The member \"gcp\" of the composite KMS client \"main\" is not registered in \"key_management.clients\".",
        php_array![
            "clients" => php_array![
                "aws" => "sodium://?keys[main]=AAAA",
                "main" => php_array![
                    "members" => php_array!["aws" => Value::Null, "gcp" => "backup"],
                ],
            ],
        ],
    );
}

#[test]
fn testARetiredMemberIsPassedToTheCompositeClient() {
    let container = container(php_array![
        "clients" => php_array![
            "old" => "sodium://?keys[main]=AAAA",
            "new" => "sodium://?keys[main]=AAAA",
            "main" => php_array![
                "members" => php_array!["new" => Value::Null],
                "retired" => php_array!["old"],
            ],
        ],
    ]);

    assert_eq!(
        Value::Array(php_array!["old"]),
        argument(&container, "key_management.main", 2)
    );
}

#[test]
fn testARetiredMemberMustBeRegistered() {
    assert_config_refused(
        "The member \"old\" of the composite KMS client \"main\" is not registered",
        php_array![
            "clients" => php_array![
                "new" => "sodium://?keys[main]=AAAA",
                "main" => php_array![
                    "members" => php_array!["new" => Value::Null],
                    "retired" => php_array!["old"],
                ],
            ],
        ],
    );
}

#[test]
fn testARetiredMemberCannotBeACompositeClientItself() {
    assert_config_refused(
        "The member \"inner\" of the composite KMS client \"outer\" is a composite client itself",
        php_array![
            "clients" => php_array![
                "aws" => "sodium://?keys[main]=AAAA",
                "inner" => php_array!["members" => php_array!["aws" => Value::Null]],
                "outer" => php_array![
                    "members" => php_array!["aws" => Value::Null],
                    "retired" => php_array!["inner"],
                ],
            ],
        ],
    );
}

#[test]
fn testAMemberCannotBeACompositeClientItself() {
    assert_config_refused(
        "The member \"inner\" of the composite KMS client \"outer\" is a composite client itself",
        php_array![
            "clients" => php_array![
                "aws" => "sodium://?keys[main]=AAAA",
                "inner" => php_array!["members" => php_array!["aws" => Value::Null]],
                "outer" => php_array!["members" => php_array!["inner" => Value::Null]],
            ],
            "default_client" => "outer",
        ],
    );
}

#[test]
fn testTheDefaultClientIsTheDataKeyGeneratorToo() {
    let container = container(php_array!["clients" => php_array!["app" => SODIUM]]);

    assert_eq!(
        "key_management.app",
        alias(&container, &class("DataKeyGeneratorInterface"))
    );
}

#[test]
fn testAwsBridgeIsWiredWhenInstalled() {
    let container = from_dsn("aws-kms://default?region=eu-west-1");

    assert!(container.has_definition("key_management.default"));
    assert!(container.has_definition("key_management.factory.aws_kms"));
}

/// The client of the service `id` of a container that has all its passes.
fn client(container: ContainerBuilder, ids: &[&str]) -> Vec<Arc<dyn KmsInterface>> {
    let container = share(container);
    ids.iter()
        .map(|id| kms_of(&get(&container, id)).unwrap())
        .collect()
}

#[test]
fn testKmipClientsAreBuiltFromTheirDsn() {
    let fixture = Fixture {
        optimize: true,
        ..Fixture::new()
    };
    let container = created(fixture.create(|container| {
        load(container, php_array![
            "clients" => php_array![
                "default" => "kmip://default.example?cert=/missing/cert&key=/missing/key&version=2.0",
                "long" => "kmip://long.example?cert=/missing/cert&key=/missing/key&version=1.4&iv_length=16",
            ],
        ])?;
        for name in ["default", "long"] {
            container
                .set_alias(&format!("test.kmip.{name}"), format!("key_management.{name}"))?
                .set_public(true);
        }
        Ok(())
    }));

    let clients = client(container, &["test.kmip.default", "test.kmip.long"]);
    for (kms, iv_length) in clients.iter().zip([12, 16]) {
        assert_eq!(class("Bridge\\Kmip\\KmipKms"), kms.class());
        let dump = format!("{kms:?}");
        assert!(dump.contains(&format!("iv_length: {iv_length}")), "{dump}");
    }
}

/// What the extension of `DoctrineBundle` defines for the entity managers
/// `managers`, each with a connection of its own name, and the namespace of
/// its entities.
fn register_doctrine_services(
    container: &mut ContainerBuilder,
    managers: &[(&str, Option<&str>)],
) -> Result<()> {
    let by_name = |format: fn(&str) -> String| -> PhpArray {
        managers
            .iter()
            .map(|(name, _)| (Key::from(*name), Value::from(format(name))))
            .collect()
    };
    container.set_parameter(
        "doctrine.connections",
        by_name(|name| format!("doctrine.dbal.{name}_connection")),
    )?;
    container.set_parameter(
        "doctrine.entity_managers",
        by_name(|name| format!("doctrine.orm.{name}_entity_manager")),
    )?;
    container.set_parameter(
        "doctrine.entity_manager_connections",
        by_name(str::to_owned),
    )?;
    for (name, namespace) in managers {
        std_class(container, &format!("doctrine.orm.{name}_entity_manager"))?;
        let driver = std_class(container, &format!("doctrine.orm.{name}_metadata_driver"))?;
        if let Some(namespace) = namespace {
            let id = format!("doctrine.orm.{name}_attribute_metadata_driver");
            driver.add_method_call(
                "addDriver",
                php_array![Reference::new(id), *namespace],
                false,
            )?;
        }
    }
    Ok(())
}

/// `self::parentType($connection, $type)`.
fn assert_parent_type(connection: &str, name: &str, parent: &Value) {
    let parent = Definition::from_value(parent).unwrap();
    assert_eq!(Some(TYPE.to_owned()), parent.class());
    assert_eq!(php_array![name], parent.arguments());
    assert_eq!(
        php_array![
            format!("@doctrine.dbal.{connection}_connection.type_provider"),
            "get"
        ],
        symfony_bundle_test::plain(parent.factory().as_array().unwrap())
    );
}

fn encrypted_phone(clients: PhpArray) -> PhpArray {
    let mut config = php_array!["clients" => clients];
    config.insert(
        "doctrine_dbal",
        Value::Array(php_array![
            "types" => php_array![
                "encrypted_phone" => php_array!["type" => "string", "key" => "app"],
            ],
        ]),
    );
    config
}

#[test]
fn testDoctrineDbalTypesEncryptWithTheDefaultClientWithoutAStore() {
    let container = created(Fixture::new().create(|container| {
        register_doctrine_services(container, &[("default", None)])?;
        load(container, encrypted_phone(php_array!["app" => SODIUM]))
    }));

    let ty = definition(
        &container,
        &format!("{ENCRYPTED_TYPE}.encrypted_phone~default"),
    );
    assert_eq!(
        Some(class("Bridge\\DoctrineDbal\\EncryptedType")),
        ty.class()
    );
    assert!(!ty.is_abstract());
    assert_lazy(
        "key_management.envelope_encrypter.app",
        &ty.argument(1).unwrap(),
    );
    assert_eq!(Value::from("app"), ty.argument(2).unwrap());
}

/// The tags `doctrine.dbal.type` of the container, by service id, for the
/// types and the connections `expected`.
#[track_caller]
fn assert_dbal_types(expected: &[(&str, &str)], mut container: ContainerBuilder) {
    let ids = container
        .find_tagged_service_ids("doctrine.dbal.type", false)
        .unwrap();
    let mut given: Vec<(String, PhpArray)> = ids
        .iter()
        .map(|(id, tags)| (id.to_string(), tags.clone()))
        .collect();
    let mut expected: Vec<(String, PhpArray)> = expected
        .iter()
        .map(|(name, connection)| {
            (
                format!("{ENCRYPTED_TYPE}.{name}~{connection}"),
                tags(php_array!["type_name" => *name, "connection" => *connection]),
            )
        })
        .collect();
    given.sort_by(|a, b| a.0.cmp(&b.0));
    expected.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(expected, given);
}

#[test]
fn testDoctrineDbalTypesAreDeclaredOnTheConnectionsOfTheirEntityManagers() {
    let container = created(Fixture::new().create(|container| {
        register_doctrine_services(
            container,
            &[
                ("default", Some("App\\Entity")),
                (
                    "speaker",
                    Some("Symfony\\Component\\KeyManagement\\Tests\\Fixtures\\Entity"),
                ),
            ],
        )?;
        container
            .register(SPEAKER, Some(SPEAKER))?
            .set_autoconfigured(true);
        load(container, encrypted_phone(php_array!["app" => SODIUM]))
    }));

    let parent = |id: &str| argument(&container, &format!("{ENCRYPTED_TYPE}.{id}"), 0);
    assert_parent_type("default", "string", &parent("encrypted_phone~default"));
    assert_parent_type("speaker", "string", &parent("encrypted_phone~speaker"));
    let automatic = "encrypted_string@speaker.contact~speaker";
    assert_parent_type("speaker", "string", &parent(automatic));
    let ty = definition(&container, &format!("{ENCRYPTED_TYPE}.{automatic}"));
    assert_lazy(
        "key_management.envelope_encrypter.app",
        &ty.argument(1).unwrap(),
    );
    assert_eq!(Value::from("speaker.contact"), ty.argument(2).unwrap());
    assert_eq!(Value::from("string"), ty.argument(3).unwrap());

    // a configured type goes to every connection, the type of a column to
    // the connections of its entity managers
    assert_dbal_types(
        &[
            ("encrypted_phone", "default"),
            ("encrypted_phone", "speaker"),
            ("encrypted_string@speaker.contact", "speaker"),
        ],
        container,
    );
}

#[test]
fn testTheTypeOfAnEncryptedColumnNoEntityManagerMapsIsDeclaredOnEveryConnection() {
    let container = created(Fixture::new().create(|container| {
        let managers = [("default", Some("App\\Entity")), ("other", None)];
        register_doctrine_services(container, &managers)?;
        container
            .register(SPEAKER, Some(SPEAKER))?
            .set_autoconfigured(true);
        load(
            container,
            php_array!["clients" => php_array!["app" => SODIUM]],
        )
    }));

    assert_dbal_types(
        &[
            ("encrypted_string@speaker.contact", "default"),
            ("encrypted_string@speaker.contact", "other"),
        ],
        container,
    );
}

#[test]
fn testDoctrineDbalTypesNeedDoctrineBundle() {
    assert_config_refused(
        "The encrypted Doctrine DBAL types \"encrypted_phone\" can only be declared on the connections of DoctrineBundle. Try running \"composer require doctrine/doctrine-bundle\".",
        encrypted_phone(php_array!["app" => SODIUM]),
    );
}

#[test]
fn testCircularEncryptedTypeParentsAreRefused() {
    assert_refused(
        LOGIC,
        "The encrypted type \"first\" has a circular parent type definition.",
        Fixture::new().create(|container| {
            register_doctrine_services(container, &[("default", None)])?;
            load(
                container,
                php_array![
                    "clients" => php_array!["app" => "sodium://?keys[app]=AAAA"],
                    "doctrine_dbal" => php_array![
                        "types" => php_array![
                            "first" => php_array!["type" => "second", "key" => "app"],
                            "second" => php_array!["type" => "first", "key" => "app"],
                        ],
                    ],
                ],
            )
        }),
    );
}

#[test]
fn testWithoutDoctrineDbalTypesNothingIsRegisteredForThem() {
    let config = php_array!["clients" => php_array!["app" => SODIUM]];

    assert_dbal_types(&[], container(config));
}

#[test]
fn testDoctrineDbalTypesWithoutAStoreNorADefaultClientAreRefused() {
    assert_config_refused(
        "The \"key_management.doctrine_dbal.types\" need an envelope encrypter: configure \"key_management.store\", or set \"key_management.default_client\".",
        encrypted_phone(two_defaultless_clients()),
    );
}

/// Two clients, neither of which is the default one.
fn two_defaultless_clients() -> PhpArray {
    php_array![
        "aws" => "sodium://?keys[main]=AAAA",
        "azure" => "sodium://?keys[backup]=AAAA",
    ]
}

#[rstest]
#[case::the_bridge(
    "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineDbal\\",
    "symfony/doctrine-dbal-key-management"
)]
#[case::dbal("Doctrine\\DBAL\\", "doctrine/dbal")]
fn testDoctrineDbalTypesNameThePackageTheyNeed(#[case] namespace: &str, #[case] package: &str) {
    let fixture = Fixture {
        registry: registry_without(namespace),
        ..Fixture::new()
    };

    assert_refused(
        LOGIC,
        &format!(
            "Configuring \"key_management.doctrine_dbal.types\" requires the \"{package}\" package. Try running \"composer require {package}\"."
        ),
        fixture.create(|container| load(container, encrypted_phone(php_array!["app" => SODIUM]))),
    );
}

#[test]
fn testTheEncryptedColumnsOfTheScannedEntitiesGetTheirTypes() {
    let container = created(Fixture::new().create(|container| {
        let namespace = "Symfony\\Component\\KeyManagement\\Tests\\Fixtures\\Entity";
        register_doctrine_services(container, &[("default", Some(namespace))])?;
        container
            .register(SPEAKER, Some(SPEAKER))?
            .set_autoconfigured(true);
        load(
            container,
            php_array!["clients" => php_array!["app" => SODIUM]],
        )
    }));

    let ty = format!("{ENCRYPTED_TYPE}.encrypted_string@speaker.contact~default");
    assert_lazy(
        "key_management.envelope_encrypter.app",
        &argument(&container, &ty, 1),
    );
    assert_eq!(Value::from("speaker.contact"), argument(&container, &ty, 2));

    let listener = definition(&container, "key_management.encrypted_column_listener");
    assert_eq!(
        Some(class(
            "Bridge\\DoctrineOrm\\EventListener\\EncryptedColumnListener"
        )),
        listener.class()
    );
    assert_eq!(
        tags(php_array!["event" => "loadClassMetadata", "priority" => -1024]),
        listener.tag("doctrine.event_listener")
    );
    assert_eq!(
        Value::Array(php_array![
            "speaker.contact" => php_array!["string" => "encrypted_string@speaker.contact"],
        ]),
        listener.argument(0).unwrap()
    );
}

#[test]
fn testTheEncryptedColumnListenerStaysWithoutEncryptedColumns() {
    let container = container(php_array!["clients" => php_array!["app" => SODIUM]]);

    assert_eq!(
        Value::Array(PhpArray::new()),
        argument(&container, "key_management.encrypted_column_listener", 0),
        "the listener reports an entity the container did not scan."
    );
}

/// The container with the service `cache.system`.
fn with_system_cache(debug: bool) -> ContainerBuilder {
    let fixture = Fixture {
        debug,
        ..Fixture::new()
    };
    created(fixture.create(|container| {
        std_class(container, "cache.system")?.set_abstract(true);
        load(
            container,
            php_array!["clients" => php_array!["app" => SODIUM]],
        )
    }))
}

#[test]
fn testTheTypesOfAutomaticColumnsAreCachedInASystemPool() {
    let id = "cache.key_management.encrypted_columns";
    let pool = definition(&with_system_cache(false), id);
    assert_eq!(Some("cache.system".to_owned()), pool.parent());
    assert!(pool.has_tag("cache.pool"));

    let container = container(php_array!["clients" => php_array!["app" => SODIUM]]);
    assert!(!container.has_definition(id));
}

#[test]
fn testTheTypesOfAutomaticColumnsAreNotCachedInDebugMode() {
    let container = with_system_cache(true);

    assert!(!container.has_definition("cache.key_management.encrypted_columns"));
}

#[test]
fn testEncryptedColumnsWithoutAStoreNorADefaultClientAreRefused() {
    assert_refused(
        "LogicException",
        &format!(
            "The encrypted columns of \"{SPEAKER}\" need an envelope encrypter: configure \"key_management.store\", or set \"key_management.default_client\"."
        ),
        Fixture::new().create(|container| {
            container
                .register(SPEAKER, Some(SPEAKER))?
                .set_autoconfigured(true);
            load(
                container,
                php_array!["clients" => two_defaultless_clients()],
            )
        }),
    );
}

#[test]
fn testBundleLoadsWithoutTheKmipBridge() {
    let fixture = Fixture {
        registry: registry_without("Symfony\\Component\\KeyManagement\\Bridge\\Kmip\\"),
        optimize: true,
        ..Fixture::new()
    };
    let container = created(fixture.create(|container| {
        let dsn = format!("openssl://?keys[app]={}", key());
        container.set_extension_config("key_management", vec![Value::from(dsn)]);
        container
            .set_alias("test.kms", "key_management.default")?
            .set_public(true);
        Ok(())
    }));

    assert!(!container.has_definition("key_management.factory.kmip"));
    let kms = client(container, &["test.kms"]).remove(0);
    let ciphertext = kms.encrypt(b"app", b"working", b"").unwrap();
    assert_eq!(b"working", &*kms.decrypt(&ciphertext, b"").unwrap());
}
