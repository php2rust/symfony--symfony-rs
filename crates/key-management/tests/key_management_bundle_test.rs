//! Port of Tests/KeyManagementBundleTest.php.
//!
//! `testTheEncryptedTypesAreDeclaredOnTheConnectionOfTheirEntityManager`
//! needs the services of `DoctrineBundle`, whose port is not in this
//! workspace.
//!
//! Upstream: symfony/key-management Tests/KeyManagementBundleTest.php

use std::sync::Arc;

use crypto_box::aead::OsRng;
use crypto_box::{PublicKey, SecretKey};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_key_management::bundle::KeyManagementBundle;
use php2rs_rustfony_key_management::container::KmsLocator;
use php2rs_rustfony_key_management::data_collector::{KeyManagementDataCollector, Layer};
use php2rs_rustfony_key_management::dependency_injection::KeyManagementPass;
use php2rs_rustfony_key_management::dependency_injection::services::{
    ENCRYPTER_INTERFACE, ENVELOPE_ENCRYPTER_INTERFACE, envelope_encrypter_of, kms_of,
    store_source_of,
};
use php2rs_rustfony_key_management::envelope_encrypter::EnvelopeCrypter;
use php2rs_rustfony_key_management::exception::{INVALID_ARGUMENT, LOGIC};
use php2rs_rustfony_key_management::{DataKeyStoreInterface as _, KmsInterface, StoredDataKey};
use php2rust_doctrine_dbal::driver::poll_now;
use php2rust_doctrine_dbal::{
    Connection, Exception, ParameterType, ParameterTypes, WrapperParameterType,
};
use rstest::rstest;
use symfony_bundle_test::{TestKernel, assert_instance_of, get, load, public_aliases, try_get};
use symfony_console::application::SharedCommand;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::bundle_support::config;
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleInterface as _, KernelInterface as _,
};
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, inline_service};
use symfony_dependency_injection::{ContainerBuilder, Result};
use symfony_doctrine_dbal_key_management::{DataKeyStore, DataKeyStoreOptions};
use symfony_doctrine_orm_key_management::dependency_injection::{
    RegisterBlindIndexesPass, RegisterEncryptedColumnsPass,
};
use symfony_flysystem_key_management::dependency_injection::RegisterFlysystemStoragesPass;
use symfony_http_kernel::data_collector::LateDataCollectorInterface as _;
use symfony_http_kernel::profiler::services::collector_of;

use crate::services::{CONNECTION, DRIVER_MANAGER, connection_of, encoded, item, key, registry};

const TRACEABLE_KMS: &str = "Symfony\\Component\\KeyManagement\\Debug\\TraceableKms";
const SODIUM_KMS: &str = "Symfony\\Component\\KeyManagement\\Local\\SodiumKms";
const IN_MEMORY_KEY_LOADER: &str =
    "Symfony\\Component\\KeyManagement\\KeyLoader\\InMemoryKeyLoader";
const STORED_ENCRYPTER: &str = "key_management.stored_envelope_encrypter";
/// The secret key of the client `public`.
const PUBLIC_CLIENT_KEY: [u8; 32] = [b'p'; 32];

type Kernel = Arc<AbstractKernel<TestKernel>>;

/// `new TestKeyManagementKernel($env, $debug, $this->varDir)`, booted:
/// `$_SERVER['KMS_TEST_DSN']` is `dsn`.
fn boot(env: &'static str, debug: bool, dsn: Option<&str>) -> Kernel {
    let kernel = TestKernel::new(
        "Symfony\\Component\\KeyManagement\\Tests\\TestKeyManagementKernel",
        &registry(),
        || [Arc::new(KeyManagementBundle::bundle()) as _],
    )
    .with_configuration(move |container| configure(container, env, debug));
    let kernel = if debug {
        kernel
    } else {
        kernel.without_debug()
    }
    .create();
    if let Some(dsn) = dsn {
        let mut globals = kernel.globals();
        globals.server.insert("KMS_TEST_DSN", Value::from(dsn));
    }
    kernel
        .boot()
        .unwrap_or_else(|e| panic!("boot(): {}: {}", e.class(), e.message()));
    kernel
}

fn sodium(id: &str) -> String {
    format!("sodium://?keys[{id}]={}", key())
}

/// `configureContainer()` of the kernel's environment `env`.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in its order"
)]
fn configure(container: &ContainerConfigurator, env: &str, debug: bool) -> Result<()> {
    let mut config = php_array!["clients" => sodium("app")];
    container
        .parameters()
        .set("kernel.secret", "kernel-secret")?;
    let services = container.services()?;
    let envelopes = "key_management.envelope_encrypter.default";
    match env {
        "redundant" => {
            config = php_array![
                "clients" => php_array![
                    "primary" => sodium("app"),
                    "secondary" => sodium("backup"),
                    "redundant" => php_array![
                        "members" => php_array!["primary" => Value::Null, "secondary" => "backup"],
                    ],
                ],
                "default_client" => "redundant",
            ];
            public_aliases(
                container,
                &[
                    ("test.kms", ENCRYPTER_INTERFACE),
                    ("test.redundant_kms", "key_management.redundant"),
                    ("test.envelope_encrypter", ENVELOPE_ENCRYPTER_INTERFACE),
                ],
            )?;
        }
        _ => public_aliases(
            container,
            &[
                ("test.kms", "key_management.default"),
                ("test.envelope_encrypter", envelopes),
            ],
        )?,
    }

    if ["env_dsn", "env_service"].contains(&env) {
        config = php_array!["clients" => php_array!["default" => "%env(KMS_TEST_DSN)%"]];
    }
    if ["service", "env_service"].contains(&env) {
        // `str_replace('%', '%%', random_bytes(32))`
        let secret = php2rs_rustfony_key_management::crypto::random_bytes(32).unwrap();
        let secret: Vec<u8> = secret
            .into_iter()
            .flat_map(|byte| std::iter::repeat_n(byte, if byte == b'%' { 2 } else { 1 }))
            .collect();
        let loader = inline_service(Some(IN_MEMORY_KEY_LOADER))
            .args(php_array![php_array!["app" => PhpString::from(secret)]])?;
        services
            .set(Some("app.kms"), Some(SODIUM_KMS))?
            .args(php_array![loader])?
            .public()?;
    }
    if env == "service" {
        config = php_array!["clients" => "service://app.kms"];
    }

    if debug || env == "profiler" {
        // the data collector is kept only when a profiler collects it
        services.set(Some("profiler"), Some("stdClass"))?;
        public_aliases(
            container,
            &[("test.data_collector", "key_management.data_collector")],
        )?;
    }

    let mut store = php_array![
        "connection" => "test.dbal",
        "client" => "default",
        "key_id" => "app",
    ];
    if env == "store" {
        store.insert("read_self_contained", Value::Bool(true));
        config.insert("store", Value::Array(store.clone()));
    }
    if [
        "store_clients",
        "trusted_store_clients",
        "rotated_store_secret",
    ]
    .contains(&env)
    {
        let public = SecretKey::from(PUBLIC_CLIENT_KEY);
        let keypair = [public.to_bytes(), *public.public_key().as_bytes()].concat();
        let clients = php_array![
            "default" => config::get(&config, "clients").clone(),
            "public" => format!("sodium-sealed-box://?keys[app]={}", encoded(&keypair)),
            "legacy" => sodium("app"),
        ];
        config.insert("clients", Value::Array(clients));
        if env == "trusted_store_clients" {
            store.insert("allowed_clients", Value::Array(php_array!["legacy"]));
        }
        if env == "rotated_store_secret" {
            store.insert("secret", Value::Array(php_array!["new", "old"]));
        }
        config.insert("store", Value::Array(store));
        public_aliases(
            container,
            &[
                ("test.store", "key_management.store"),
                (
                    "test.rewrap",
                    "console.command.key_management_rewrap_data_keys",
                ),
            ],
        )?;
    }
    if config.contains_key(&Key::from("store")) {
        services
            .set(Some("test.dbal"), Some(CONNECTION))?
            .factory(php_array![DRIVER_MANAGER, "getConnection"])?
            .args(php_array![
                php_array!["driver" => "pdo_sqlite", "memory" => true]
            ])?
            .public()?;
        public_aliases(
            container,
            &[("test.stored_envelope_encrypter", STORED_ENCRYPTER)],
        )?;
    }
    container.extension("key_management", config, false)
}

fn kms(kernel: &Kernel) -> Arc<dyn KmsInterface> {
    kms_of(&get(kernel, "test.kms")).unwrap()
}

fn envelopes(kernel: &Kernel, id: &str) -> Arc<dyn EnvelopeCrypter> {
    envelope_encrypter_of(&get(kernel, id)).unwrap()
}

/// `$this->assertSame('secret', $kms->decrypt($kms->encrypt('app',
/// 'secret')))`.
#[track_caller]
fn assert_encrypts(kms: &dyn KmsInterface) {
    let ciphertext = kms.encrypt(b"app", b"secret", b"").unwrap();
    assert_eq!(b"secret", &*kms.decrypt(&ciphertext, b"").unwrap());
}

/// The same of an envelope encrypter.
#[track_caller]
fn assert_encrypts_envelopes(encrypter: &dyn EnvelopeCrypter) {
    let envelope = encrypter.encrypt(b"app", b"secret", b"").unwrap();
    assert_eq!(b"secret", &*encrypter.decrypt(&envelope, b"").unwrap());
}

/// `$container->get('test.data_collector')`, with its class.
fn collector(kernel: &Kernel) -> KeyManagementDataCollector {
    let service = get(kernel, "test.data_collector");
    assert_instance_of(KeyManagementDataCollector::CLASS, &service);
    let collector = collector_of(&service).unwrap();
    let collector = collector.lock().unwrap();
    collector
        .as_any()
        .downcast_ref::<KeyManagementDataCollector>()
        .unwrap()
        .clone()
}

#[test]
fn testTheDefaultClientEncryptsAndDecrypts() {
    let kernel = boot("test", false, None);

    assert_instance_of(ENCRYPTER_INTERFACE, &get(&kernel, "test.kms"));
    assert_encrypts(&*kms(&kernel));

    let encrypter = get(&kernel, "test.envelope_encrypter");
    assert_instance_of(ENVELOPE_ENCRYPTER_INTERFACE, &encrypter);
    assert_encrypts_envelopes(&*envelopes(&kernel, "test.envelope_encrypter"));
}

#[test]
fn testAClientReadsItsDsnFromAnEnvVar() {
    let dsn = format!("sodium://default?keys[app]={}", key());
    let kernel = boot("env_dsn", false, Some(&dsn));

    assert_encrypts(&*kms(&kernel));
}

#[test]
fn testAServiceDsnTakesTheClientTheApplicationRegistered() {
    let kernel = boot("service", false, None);

    let own = kms_of(&get(&kernel, "app.kms")).unwrap();
    assert!(Arc::ptr_eq(&own, &kms(&kernel)));
    assert_encrypts(&*own);
}

#[test]
fn testAServiceDsnCannotBeReadFromAnEnvVar() {
    let kernel = boot("env_service", false, Some("service://app.kms"));

    let e = try_get(&kernel, "test.kms").unwrap_err();
    assert!(
        e.instance_of(INVALID_ARGUMENT),
        "{}: {}",
        e.class(),
        e.message()
    );
    assert_eq!(
        "A \"service://\" KMS DSN is resolved when the container is compiled, so it cannot be read from an environment variable.",
        e.message()
    );
}

#[rstest]
#[case("debug", true)]
#[case("profiler", false)]
fn testTheClientsAreTracedWhenTheProfilerIsEnabled(#[case] env: &'static str, #[case] debug: bool) {
    let kernel = boot(env, debug, None);

    assert_instance_of(TRACEABLE_KMS, &get(&kernel, "test.kms"));
    assert_encrypts(&*kms(&kernel));
    // the collector has the class of the component
    let _ = collector(&kernel);
}

/// `$services[$name]['operations']` of `layer`.
fn operations(collector: &KeyManagementDataCollector, layer: Layer, name: &str) -> Value {
    let services = Value::Array(collector.get_services());
    item(&item(&item(&services, layer.name()), name), "operations")
}

#[test]
fn testAStoredEncrypterReadingASelfContainedEnvelopeIsRecordedOnce() {
    let kernel = boot("store", true, None);

    let envelope = envelopes(&kernel, "test.envelope_encrypter")
        .encrypt(b"app", b"secret", b"")
        .unwrap();
    let stored = envelopes(&kernel, "test.stored_envelope_encrypter");
    assert_eq!(b"secret", &*stored.decrypt(&envelope, b"").unwrap());

    let mut collector = collector(&kernel);
    collector.late_collect();

    assert_eq!(
        2,
        collector.get_call_count(Layer::Envelope),
        "the write and the read, not the fallback the read went through."
    );
    assert_eq!(
        Value::Array(php_array!["decrypt" => 1]),
        operations(&collector, Layer::Envelope, "stored")
    );
    assert_eq!(
        Value::Array(php_array!["encrypt" => 1]),
        operations(&collector, Layer::Envelope, "default")
    );
}

fn run<T>(future: impl Future<Output = std::result::Result<T, Exception>>) -> T {
    poll_now(future).unwrap().unwrap()
}

/// The store of the service `test.store`, with its table.
fn store(kernel: &Kernel) -> Arc<DataKeyStore> {
    let store = store_source_of(&get(kernel, "test.store")).unwrap();
    let store = store.downcast::<DataKeyStore>().unwrap();
    store.create_table().unwrap();
    store
}

fn connection(kernel: &Kernel) -> Arc<Connection> {
    connection_of(&get(kernel, "test.dbal")).unwrap()
}

/// `$tester->execute(['--to' => $to, '--key-id' => 'app'])` of the command
/// `test.rewrap`: the exit code and the output.
fn rewrap(kernel: &Kernel, to: &str) -> (i64, String) {
    let command = SharedCommand::from_value(&get(kernel, "test.rewrap")).unwrap();
    let mut tester = CommandTester::new(command);
    let input = php_array!["--to" => to, "--key-id" => "app"];
    let status = tester.execute(input, ExecuteOptions::default()).unwrap();
    (status, tester.get_display(false).unwrap())
}

#[rstest]
#[case("read")]
#[case("write")]
#[case("rewrap")]
fn testAnUnrelatedClientCannotSupplyAStoredDataKey(#[case] operation: &str) {
    let kernel = boot("store_clients", false, None);
    let store = store(&kernel);
    let reference = store.current(b"user.email").unwrap().reference.clone();
    let key = [b'a'; 32];
    let sealed = PublicKey::from(&SecretKey::from(PUBLIC_CLIENT_KEY))
        .seal(&mut OsRng, &key)
        .unwrap();
    let connection = connection(&kernel);
    // bound under the secret of the store on purpose, so that only the
    // client check refuses the row
    let binding =
        StoredDataKey::binding_for(reference.as_bytes(), b"user.email", &key, b"kernel-secret");
    let binary = |names: &[&str]| -> ParameterTypes {
        names
            .iter()
            .map(|name| {
                let ty = WrapperParameterType::Parameter(ParameterType::Binary);
                (Key::from(*name), ty)
            })
            .collect()
    };
    run(connection.update(
        DataKeyStore::DEFAULT_TABLE,
        &php_array![
            "client" => "public",
            "key_material" => PhpString::from(sealed),
            "binding" => binding,
        ],
        &php_array!["id" => Value::String(reference.clone())],
        &binary(&["id", "key_material", "binding"]),
    ));
    store.forget();

    if operation == "rewrap" {
        let (status, display) = rewrap(&kernel, "default");
        assert_eq!(1, status, "{display}");
        let client = run(connection.fetch_one(
            "SELECT client FROM key_management_data_keys",
            &PhpArray::new(),
            &ParameterTypes::new(),
        ));
        assert_eq!(Some(Value::from("public")), client);
        return;
    }

    let refused = match operation {
        "read" => store.get(reference.as_bytes()),
        _ => store.current(b"user.email"),
    };
    let e = refused.map(drop).unwrap_err();
    assert!(
        php2rs_rustfony_key_management::exception::is_a(&e, LOGIC),
        "{e:?}"
    );
}

#[test]
fn testAnExplicitlyTrustedClientCanRewrapStoredKeys() {
    let kernel = boot("trusted_store_clients", false, None);
    let store = store(&kernel);
    let encrypter = envelopes(&kernel, "test.stored_envelope_encrypter");
    let envelope = encrypter.encrypt(b"user.email", b"secret", b"").unwrap();
    let (status, display) = rewrap(&kernel, "legacy");
    assert_eq!(0, status, "{display}");
    store.forget();

    assert_eq!(b"secret", &*encrypter.decrypt(&envelope, b"").unwrap());
}

#[test]
fn testRewrappingBindsTheStoredKeysUnderTheFirstSecret() {
    let kernel = boot("rotated_store_secret", false, None);
    drop(store(&kernel));
    let connection = connection(&kernel);
    let with_secret = |secret: &str| {
        DataKeyStore::new(
            Arc::clone(&connection),
            Arc::new(KmsLocator::new([("default", kms(&kernel))])),
            "default",
            "app",
            [secret],
            DataKeyStoreOptions::default(),
        )
        .unwrap()
    };
    let handle = with_secret("old").current(b"user.email").unwrap();
    let reference = handle.reference.clone();

    let (status, display) = rewrap(&kernel, "default");
    assert_eq!(0, status, "{display}");

    with_secret("new").get(reference.as_bytes()).unwrap();
}

#[test]
fn testACompositeClientIsADefaultLikeAnyOtherAndEachMemberIsTraced() {
    let kernel = boot("redundant", true, None);

    assert_instance_of(TRACEABLE_KMS, &get(&kernel, "test.kms"));
    let redundant = kms_of(&get(&kernel, "test.redundant_kms")).unwrap();
    assert!(Arc::ptr_eq(&redundant, &kms(&kernel)));
    assert_encrypts(&*redundant);
    assert_encrypts_envelopes(&*envelopes(&kernel, "test.envelope_encrypter"));

    let mut collector = collector(&kernel);
    collector.late_collect();

    let each_once = Value::Array(php_array![
        "encrypt" => 1,
        "decrypt" => 1,
        "generate_data_key" => 1,
        "unwrap_data_key" => 1,
    ]);
    assert_eq!(each_once, operations(&collector, Layer::Kms, "redundant"));
    assert_eq!(
        each_once,
        operations(&collector, Layer::Kms, "primary"),
        "the first member is asked to read and answers."
    );
    assert_eq!(
        Value::Array(php_array!["encrypt" => 2]),
        operations(&collector, Layer::Kms, "secondary"),
        "the second member wraps everything and is never asked to read while the first one answers."
    );
}

/// `new ContainerBuilder(new ParameterBag(['kernel.debug' => $debug]))`.
fn container(debug: bool) -> ContainerBuilder {
    symfony_bundle_test::container(&registry(), &php_array!["kernel.debug" => debug]).unwrap()
}

#[rstest]
#[case(false)]
#[case(true)]
fn testTheDataCollectorGoesWithTheProfiler(#[case] debug: bool) {
    let config = php_array!["clients" => php_array!["app" => "sodium://?keys[app]=AAAA"]];
    let container = load(
        &KeyManagementBundle::bundle(),
        &[Value::Array(config)],
        container(debug),
    )
    .unwrap();

    let collector = container
        .get_definition("key_management.data_collector")
        .unwrap();
    assert_eq!(
        php_array![php_array!["service" => "profiler"]],
        collector.tag("container.remove_if_missing")
    );
}

#[test]
fn testNothingIsRegisteredWhenDisabled() {
    let container = load(
        &KeyManagementBundle::bundle(),
        &[Value::Array(php_array!["enabled" => false])],
        container(true),
    )
    .unwrap();

    let ids: Vec<&str> = container
        .get_definitions()
        .keys()
        .map(AsRef::as_ref)
        .collect();
    assert_eq!(vec!["service_container"], ids);
    assert_eq!(0, container.get_autoconfigured_instanceof().len());
}

/// `$this->buildPasses()`.
fn build_passes() -> Vec<String> {
    let mut container = container(false);
    KeyManagementBundle::bundle().build(&mut container).unwrap();

    let passes = container.get_compiler_pass_config().get_passes();
    passes
        .iter()
        .map(symfony_dependency_injection::compiler::Pass::class)
        .collect()
}

#[track_caller]
fn assert_has_pass(class: &str) {
    let passes = build_passes();
    assert!(passes.iter().any(|pass| pass == class), "{passes:?}");
}

#[test]
fn testTheProfilerPassIsRegistered() {
    assert_has_pass(KeyManagementPass::CLASS);
}

#[test]
fn testTheFlysystemStoragesPassIsRegisteredWhenTheBridgeIsInstalled() {
    assert_has_pass(RegisterFlysystemStoragesPass::CLASS);
}

#[test]
fn testTheEncryptedColumnsPassIsRegisteredWhenTheBridgeIsInstalled() {
    assert_has_pass(RegisterEncryptedColumnsPass::CLASS);
}

#[test]
fn testTheBlindIndexesPassIsRegisteredWhenTheBridgeIsInstalled() {
    assert_has_pass(RegisterBlindIndexesPass::CLASS);
}
