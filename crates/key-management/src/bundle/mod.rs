//! Port of `KeyManagementBundle.php`: the KMS clients, their envelope encrypters and the data key store.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management KeyManagementBundle.php

mod console_config;
mod key_management_config;
mod key_management_debug_config;

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ExprType;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::argument::{IteratorArgument, LazyProxyArgument};
use symfony_dependency_injection::bundle_support::{BundleFiles, Classes, config, import, tree};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::AttributeConfiguratorReflector;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, tagged_locator,
};
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, Error, ErrorKind, InvalidBehavior, Parameter, Reference, Result,
};

use crate::composite_kms::CompositeKms;
use crate::dependency_injection::bridge::{
    BLIND_INDEXES_PASS, BridgePass, ENCRYPTED_COLUMNS_PASS, FLYSYSTEM_STORAGES_PASS,
};
use crate::dependency_injection::services::{
    BLIND_INDEX_INTERFACE, DATA_KEY_GENERATOR_INTERFACE, DECRYPTER_INTERFACE, ENCRYPTER_INTERFACE,
    ENVELOPE_DECRYPTER_INTERFACE, ENVELOPE_ENCRYPTER_INTERFACE, KMS_FACTORY_INTERFACE,
    container_error,
};
use crate::dependency_injection::{
    CheckDataKeyStoreSecretPass, KeyManagementPass, RegisterDoctrineDbalTypesPass,
};
use crate::envelope_encrypter::EnvelopeEncrypter;
use crate::exception::invalid_argument;
use crate::stored_envelope_encrypter::StoredEnvelopeEncrypter;

/// `KeyManagementBundle::class`.
pub const KEY_MANAGEMENT_BUNDLE: &str = "Symfony\\Component\\KeyManagement\\KeyManagementBundle";

const CONSOLE_APPLICATION: &str = "Symfony\\Component\\Console\\Application";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";
const DATA_KEY_STORE: &str =
    "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineDbal\\DataKeyStore";
const ENCRYPTED_TYPE: &str =
    "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineDbal\\EncryptedType";
const SCHEMA_LISTENER: &str = "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineOrm\\SchemaListener\\DataKeyStoreSchemaListener";

const KMS_INTERFACES: [&str; 3] = [
    ENCRYPTER_INTERFACE,
    DECRYPTER_INTERFACE,
    DATA_KEY_GENERATOR_INTERFACE,
];
const ENVELOPE_INTERFACES: [&str; 2] = [ENVELOPE_ENCRYPTER_INTERFACE, ENVELOPE_DECRYPTER_INTERFACE];

/// The prefix of a DSN of `clients` that names a client which the
/// application registered: it is referenced, and no factory makes it.
const SERVICE_SCHEME: &str = "service://";

/// The name of the store's envelope encrypter, as an argument and as a
/// target.
const STORE_TARGET: &str = "stored";

const KEY_MANAGEMENT: [&str; 1] = ["symfony/key-management"];

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/key-management",
    class_file: "KeyManagementBundle.php",
    configs: &[
        (
            "Resources/config/key_management.php",
            key_management_config::configure,
        ),
        (
            "Resources/config/key_management_debug.php",
            key_management_debug_config::configure,
        ),
        ("Resources/config/console.php", console_config::configure),
    ],
};

/// `class KeyManagementBundle extends AbstractBundle`: the subclass's methods;
/// [`KeyManagementBundle::bundle`] is `new KeyManagementBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct KeyManagementBundle;

impl KeyManagementBundle {
    /// `new KeyManagementBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(KEY_MANAGEMENT_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for KeyManagementBundle {
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
        .root_node()
    .accept_and_wrap(&[ExprType::String], Some(b"clients"))?
    .can_be_disabled(None)?
    .children()
    .scalar_node("default_client")?
    .resolves_at_compile_time(true)
    .info("Name of the default client (must match an entry of \"clients\"); inferred when only one client is registered.")
    .default_null()?
    .end()
    .array_node("clients", Some("client"))?
    .info("Map of client name to DSN, or to the members of a composite client; \"service://<id>\" takes the client the application registered under that service id instead of building one from a DSN.")
    .before_normalization()
    .if_string()
    .then(|dsn| Ok(Value::Array(php_array!["default" => dsn])))
    .end()?
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .validate()
    .always_then(check_clients)
    .end()?
    .array_prototype()?
    .before_normalization()
    .if_string()
    .then(|dsn| Ok(Value::Array(php_array!["dsn" => dsn])))
    .end()?
    .validate()
    .if_true_with(|client| has_dsn(client) == lists(client, "members"))
    .then_invalid("A KMS client is either a DSN or the members of a composite client, not both nor neither.")
    .end()?
    .validate()
    .if_true_with(|client| has_dsn(client) && lists(client, "retired"))
    .then_invalid("A KMS client with a DSN cannot have retired members.")
    .end()?
    .children()
    .string_node("dsn")?
    .cannot_be_empty()?
    .end()
    .array_node("members", Some("member"))?
    .info("Map of member name to the master key it wraps under, null for the key id given to each call. Everything the composite client encrypts is wrapped by each member and read back through the first one that answers, the first member minting the data keys, so that losing one provider loses nothing. Each member is a full path to the data.")
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .scalar_prototype()?
    .default_null()?
    .end()
    .end()
    .array_node("retired", None)?
    .resolves_at_compile_time(true)
    .info("Former member names accepted for reads but never used for writes. Each remains a full path to the plaintext.")
    .validate()
    .if_true_with(is_not_a_list)
    .then_invalid("The retired members of a composite KMS client are a list of names, got %s.")
    .end()?
    .validate()
    .if_true_with(has_duplicates)
    .then_invalid("The retired members of a composite KMS client are listed once each, got %s.")
    .end()?
    .scalar_prototype()?
    .cannot_be_empty()?
    .validate()
    .if_true_with(is_no_member_name)
    .then_invalid("A retired KMS client name is a string of at most 255 bytes, got %s.")
    .end()?
    .end()
    .end()
    .end()
    .end()
    .end()
    .array_node("store", None)?
    .info("Data key store: payloads then refer to a stored data key instead of carrying it, so the KMS is reached once per key and per process, and that key can be rewrapped under another provider without rewriting a payload.")
    .children()
    .scalar_node("connection")?
    .resolves_at_compile_time(true)
    .info("Service id of the DBAL connection holding the table.")
    .default_value(Value::from("doctrine.dbal.default_connection"))?
    .cannot_be_empty()?
    .end()
    .scalar_node("client")?
    .resolves_at_compile_time(true)
    .info("Name of the client wrapping the data keys this store creates (must match an entry of \"clients\"); defaults to the default client.")
    .default_null()?
    .cannot_be_empty()?
    .end()
    .array_node("allowed_clients", None)?
    .resolves_at_compile_time(true)
    .info("Additional clients trusted to wrap and unwrap stored data keys. The store client is always trusted.")
    .scalar_prototype()?
    .cannot_be_empty()?
    .end()
    .default_value(Value::from(PhpArray::new()))?
    .end()
    .scalar_node("key_id")?
    .info("Master key wrapping the data keys this store creates (backend-specific: alias, ARN, key URL, ...).")
    .is_required()?
    .cannot_be_empty()?
    .end()
    .array_node("secret", None)?
    .info("Secret used to authenticate the stored data keys, defaults to the \"kernel.secret\" parameter. List several to rotate it: the first one signs, all of them verify.")
    .accept_and_wrap(&[ExprType::String], None)?
    .perform_no_deep_merging()
    .scalar_prototype()?
    .cannot_be_empty()?
    .end()
    .end()
    .scalar_node("table")?
    .info("Name of the table holding the wrapped data keys.")
    .default_value(Value::from("key_management_data_keys"))?
    .cannot_be_empty()?
    .end()
    .boolean_node("read_self_contained")?
    .resolves_at_compile_time(true)
    .info("Whether a payload carrying its own wrapped data key is still read, through the default client. On while migrating to the stored format, off afterwards: such a payload resolves no row, so nothing the store checks applies to it.")
    .default_false()?
    .end()
    .boolean_node("bind_wrapping_context")?
    .info("Whether the backend authenticates the reference and the scope of each data key as it wraps it. Off by default: not every backend accepts authenticated data, and turning it on needs the stored keys rewrapped.")
    .default_false()?
    .end()
    .variable_node("max_age")?
    .info("Seconds after which the current root key of a scope is retired. The default is 30 days; 0 forces rotation on every call and null disables retirement.")
    .default_value(Value::from(2_592_000))?
    .validate()
    .if_true_with(is_no_max_age)
    .then_invalid("The maximum age of a data key must be null or a positive integer, got %s.")
    .end()?
    .end()
    .end()
    .end()
    .array_node("doctrine_dbal", None)?
    .children()
    .array_node("types", Some("type"))?
    .info("Encrypted Doctrine DBAL types by name.")
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .array_prototype()?
    .children()
    .string_node("type")?
    .info("Doctrine type converting the value before it is encrypted.")
    .is_required()?
    .cannot_be_empty()?
    .end()
    .string_node("key")?
    .info("Master key encrypting the values, or the scope of their data key when \"store\" is configured.")
    .is_required()?
    .cannot_be_empty()?
    .end()
    .end()
    .end()
    .end()
    .end()
    .end()
    .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for KeyManagementBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        if !config::truthy(config, "enabled") {
            return Ok(());
        }

        import(configurator, "Resources/config/key_management.php")?;
        import(configurator, "Resources/config/key_management_debug.php")?;

        {
            let mut container = lock(container);
            if container.get_parameter("kernel.debug")?.is_truthy() {
                // so that a change of the mapping is seen without a cache:clear
                container.remove_definition("cache.key_management.encrypted_columns");
            }
        }

        let console = Classes(lock(container).class_registry()).class_exists(CONSOLE_APPLICATION);
        if console {
            import(configurator, "Resources/config/console.php")?;
        }

        load_services(&mut lock(container), config)
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for KeyManagementBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        // the container can drop the collector that this pass looks for, so it runs after that
        container.add_compiler_pass(
            Pass::new(KeyManagementPass),
            PassType::BeforeOptimization,
            -16,
        )?;
        container.add_compiler_pass(
            Pass::new(CheckDataKeyStoreSecretPass),
            PassType::BeforeOptimization,
            0,
        )?;
        for class in [
            FLYSYSTEM_STORAGES_PASS,
            BLIND_INDEXES_PASS,
            ENCRYPTED_COLUMNS_PASS,
        ] {
            add_bridge_pass(container, class)?;
        }
        // after RegisterEncryptedColumnsPass and the passes that add mapping
        // drivers, before the pass of DoctrineBundle that reads the tag
        // "doctrine.dbal.type" at priority -10
        container.add_compiler_pass(
            Pass::new(RegisterDoctrineDbalTypesPass),
            PassType::BeforeOptimization,
            -5,
        )?;
        Ok(())
    }
}

/// `preg_match('/^[a-zA-Z_][a-zA-Z0-9_.-]*$/', $name)`.
fn is_client_name(name: &[u8]) -> bool {
    let name = name.strip_suffix(b"\n").unwrap_or(name);
    name.first()
        .is_some_and(|first| first.is_ascii_alphabetic() || *first == b'_')
        && name
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(byte))
}

/// The names of the clients, and what a composite client lists.
fn check_clients(clients: Value) -> std::result::Result<Value, ConfigError> {
    for (key, client) in clients.as_array().into_iter().flat_map(PhpArray::iter) {
        let name = config::key(key);
        if !is_client_name(name.as_bytes()) {
            return Err(tree::invalid_argument(format!(
                "The KMS client name \"{name}\" is invalid: it must start with a letter or an underscore and contain only letters, digits, underscores, dots and dashes."
            )));
        }
        let members = config::at(client, "members").as_array();
        let is_member = |key: &Key| members.is_some_and(|members| members.contains_key(key));
        if is_member(key) {
            return Err(tree::invalid_argument(format!(
                "The composite KMS client \"{name}\" cannot be a member of itself."
            )));
        }
        let retired: Vec<&Value> = config::at(client, "retired")
            .as_array()
            .into_iter()
            .flat_map(PhpArray::values)
            .collect();
        if retired
            .iter()
            .any(|retired| tree::text(retired) == name.as_bytes())
        {
            return Err(tree::invalid_argument(format!(
                "The composite KMS client \"{name}\" cannot be a retired member of itself."
            )));
        }
        for retired in retired {
            if is_member(&tree::offset(retired)?) {
                return Err(tree::invalid_argument(format!(
                    "The KMS client \"{}\" cannot be both an active and a retired member of the composite KMS client \"{name}\".",
                    config::string(retired)
                )));
            }
        }
    }
    Ok(clients)
}

/// `isset($client['dsn'])`.
fn has_dsn(client: &Value) -> bool {
    tree::isset(client, "dsn")
}

/// `(bool) $client[$key]`.
fn lists(client: &Value, key: &str) -> bool {
    config::at(client, key).is_truthy()
}

/// `!array_is_list($retired)`.
fn is_not_a_list(retired: &Value) -> bool {
    retired.as_array().is_some_and(|retired| !retired.is_list())
}

/// `\count($retired) !== \count(array_unique($retired))`.
fn has_duplicates(retired: &Value) -> bool {
    retired
        .as_array()
        .is_some_and(|retired| retired.len() != config::unique_values(retired).len())
}

/// `!\is_string($name) || 0xFF < \strlen($name)`.
fn is_no_member_name(name: &Value) -> bool {
    !matches!(name, Value::String(name) if name.len() <= 0xFF)
}

/// `null !== $maxAge && (!\is_int($maxAge) || $maxAge < 0)`.
fn is_no_max_age(max_age: &Value) -> bool {
    !matches!(max_age, Value::Null | Value::Int(0..))
}

/// The pass that a bridge gives, when the application knows the bridge.
fn add_bridge_pass(container: &mut ContainerBuilder, class: &str) -> Result<()> {
    if let Some(bridge) = BridgePass::of(&container.class_registry(), class)? {
        container.add_compiler_pass(bridge.new_pass(), PassType::BeforeOptimization, 0)?;
    }
    Ok(())
}

fn logic(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Logic, message)
}

fn reference(id: impl Into<String>) -> Value {
    Value::from(Reference::new(id.into()))
}

/// The autoconfiguration of the factories, the blind indexes and the
/// mapped classes.
fn autoconfigure(container: &mut ContainerBuilder) -> Result<()> {
    container
        .register_for_autoconfiguration(KMS_FACTORY_INTERFACE)
        .add_tag("key_management.factory", PhpArray::new());
    // The tag has the name of the index, which nothing here can know, so
    // RegisterBlindIndexesPass refuses one without it. Each index gets the
    // tag, so that it is refused: without a tag the listener would go and
    // each indexed column would stay empty.
    container
        .register_for_autoconfiguration(BLIND_INDEX_INTERFACE)
        .add_tag("key_management.blind_index", PhpArray::new());

    let bridge = BridgePass::of(&container.class_registry(), ENCRYPTED_COLUMNS_PASS)?;
    if let Some(configurator) = bridge.as_ref().and_then(BridgePass::autoconfigure) {
        for mapping in ["Entity", "Embeddable", "MappedSuperclass"] {
            container.register_attribute_for_autoconfiguration_with_reflector(
                &format!("Doctrine\\ORM\\Mapping\\{mapping}"),
                Arc::clone(&configurator),
                AttributeConfiguratorReflector::Typed(vec!["ReflectionClass".to_owned()]),
            );
        }
    }
    Ok(())
}

/// The rest of `loadExtension()`: the clients, the store and the types.
///
/// A client that the application registers itself has a `service://<id>`
/// DSN. That scheme is resolved here, when the container is built, and
/// never reaches the factory registry: from an environment variable it
/// gives an exception at run time. It registers a definition and not an
/// alias, so that the client keeps the tag of the console commands, the
/// profiler decorates it, and it gets an envelope encrypter and named
/// aliases, as a client from a DSN.
fn load_services(container: &mut ContainerBuilder, config: &PhpArray) -> Result<()> {
    autoconfigure(container)?;

    let clients = config::array(config, "clients");
    let names: Vec<String> = clients.keys().map(config::key).collect();
    let default_name = config::opt_string(config, "default_client").or_else(|| match &*names {
        [only] => Some(only.clone()),
        _ => None,
    });
    if let Some(default) = &default_name
        && !names.contains(default)
    {
        return Err(logic(format!(
            "Default KMS client \"{default}\" is not registered in \"key_management.clients\"."
        )));
    }

    for (key, client) in clients.iter() {
        register_client(container, &config::key(key), client, &clients)?;
    }

    if let Some(default) = &default_name {
        for interface in KMS_INTERFACES {
            let _ = container.set_alias(interface, format!("key_management.{default}"))?;
        }
        for interface in ENVELOPE_INTERFACES {
            let id = format!("key_management.envelope_encrypter.{default}");
            let _ = container.set_alias(interface, id)?;
        }
    }

    let store = config::array(config, "store");
    let has_store = config::isset(&store, "key_id");
    if has_store {
        register_store(container, &store, &names, default_name.as_deref())?;
    }

    let types = config::array(&config::array(config, "doctrine_dbal"), "types");
    let encrypter = if has_store {
        Some("key_management.stored_envelope_encrypter".to_owned())
    } else {
        default_name.map(|default| format!("key_management.envelope_encrypter.{default}"))
    };
    register_doctrine_dbal_types(container, types, encrypter)
}

/// One client: from its members, from a service or from its DSN, with its
/// envelope encrypter and its named aliases.
fn register_client(
    container: &mut ContainerBuilder,
    name: &str,
    client: &Value,
    clients: &PhpArray,
) -> Result<()> {
    let service_id = format!("key_management.{name}");
    let definition = container.register(&service_id, Some(ENCRYPTER_INTERFACE))?;
    definition.add_tag("key_management.client", php_array!["key" => name]);

    let dsn = config::at(client, "dsn");
    if lists(client, "members") {
        configure_composite_client(&definition, name, client, clients)?;
    } else if let Some(referenced) = tree::text(dsn).strip_prefix(SERVICE_SCHEME.as_bytes()) {
        if referenced.is_empty() {
            return Err(container_error(&invalid_argument(format!(
                "The DSN of the KMS client \"{name}\" must name a service id after \"{SERVICE_SCHEME}\"."
            ))));
        }
        let referenced = String::from_utf8_lossy(referenced);
        definition
            .set_factory("current")
            .set_arguments(php_array![php_array![reference(referenced)]]);
    } else {
        definition
            .set_factory(php_array![
                reference("key_management.factory"),
                "fromString"
            ])
            .set_arguments(php_array![dsn.clone()]);
    }

    let envelope_id = format!("key_management.envelope_encrypter.{name}");
    container
        .register(&envelope_id, Some(EnvelopeEncrypter::CLASS))?
        .set_arguments(php_array![reference(service_id.as_str())]);

    for interface in KMS_INTERFACES {
        let argument = format!("{name}.kms");
        let _ = container.register_alias_for_argument(
            &service_id,
            interface,
            Some(&argument),
            Some(name),
        )?;
    }
    register_envelope_aliases(container, &envelope_id, name)
}

/// The named aliases of the envelope encrypter `id`.
fn register_envelope_aliases(container: &mut ContainerBuilder, id: &str, name: &str) -> Result<()> {
    let argument = format!("{name}.envelope_encrypter");
    for interface in ENVELOPE_INTERFACES {
        let _ =
            container.register_alias_for_argument(id, interface, Some(&argument), Some(name))?;
    }
    Ok(())
}

/// `configureCompositeClient()`: a composite client is a client like any
/// other, with a tag and with aliases under its name.
///
/// Its members are configured clients, which the locator of the tagged ones
/// gives when they are needed. They are checked here, so that a wrong name
/// is reported when the container compiles. A client of the application
/// joins with a `service://` DSN. No member can be a composite client: two
/// that name each other would read without end.
fn configure_composite_client(
    definition: &Definition,
    name: &str,
    client: &Value,
    clients: &PhpArray,
) -> Result<()> {
    let members = config::at(client, "members");
    let retired = config::at(client, "retired");
    let active = members.as_array().into_iter().flat_map(PhpArray::keys);
    let former = retired.as_array().into_iter().flat_map(PhpArray::values);
    for member in active.map(config::key).chain(former.map(config::string)) {
        let Some(known) = clients.get(&Key::from(member.as_str())) else {
            return Err(logic(format!(
                "The member \"{member}\" of the composite KMS client \"{name}\" is not registered in \"key_management.clients\"."
            )));
        };
        if lists(known, "members") {
            return Err(logic(format!(
                "The member \"{member}\" of the composite KMS client \"{name}\" is a composite client itself, which is not supported: list its members instead."
            )));
        }
    }

    definition
        .set_class(Some(CompositeKms::CLASS))
        .set_arguments(php_array![
            tagged_locator("key_management.client", Some("key"), PhpArray::new(), true),
            members.clone(),
            retired.clone(),
            Reference::with_behavior("logger", InvalidBehavior::Null),
        ])
        .add_tag("monolog.logger", php_array!["channel" => "key_management"]);
    Ok(())
}

/// The checks of `registerStore()`; gives the name of the client that wraps
/// the data keys.
fn check_store(
    container: &ContainerBuilder,
    config: &PhpArray,
    clients: &[String],
    default_name: Option<&str>,
) -> Result<String> {
    if !Classes(container.class_registry()).will_be_available(
        "symfony/doctrine-dbal-key-management",
        DATA_KEY_STORE,
        &KEY_MANAGEMENT,
    ) {
        return Err(logic(
            "Configuring \"key_management.store\" requires the \"symfony/doctrine-dbal-key-management\" package. Try running \"composer require symfony/doctrine-dbal-key-management\".",
        ));
    }
    if clients.iter().any(|name| name == STORE_TARGET) {
        return Err(logic(format!(
            "A KMS client cannot be named \"{STORE_TARGET}\" while a data key store is configured: the store registers the autowiring aliases of that name, which would leave the client of the same name unreachable. Rename the \"{STORE_TARGET}\" client."
        )));
    }
    let Some(client) =
        config::opt_string(config, "client").or_else(|| default_name.map(str::to_owned))
    else {
        return Err(logic(
            "The \"key_management.store\" needs a client to wrap its data keys with: set \"key_management.store.client\", or \"key_management.default_client\" to have it inferred.",
        ));
    };
    if !clients.contains(&client) {
        return Err(logic(format!(
            "The KMS client \"{client}\" set on \"key_management.store\" is not registered in \"key_management.clients\"."
        )));
    }
    if config::truthy(config, "read_self_contained") && default_name.is_none() {
        return Err(logic(
            "The \"key_management.store.read_self_contained\" option needs a client to read those payloads with: set \"key_management.default_client\", or turn the option off.",
        ));
    }
    Ok(client)
}

/// `registerStore()`: the encrypter of the store is the one that the
/// envelope interfaces give.
///
/// The option `read_self_contained` lets it read the payloads from before
/// the store, which have their own wrapped data key: nothing that the store
/// checks applies to them. The encrypter of each client stays there under
/// its own name.
///
/// The store and its rewrap command use only the clients that the
/// configuration trusts.
fn register_store(
    container: &mut ContainerBuilder,
    config: &PhpArray,
    clients: &[String],
    default_name: Option<&str>,
) -> Result<()> {
    let client = check_store(container, config, clients, default_name)?;

    let mut allowed_clients = PhpArray::new();
    allowed_clients.insert(
        client.as_str(),
        reference(format!("key_management.{client}")),
    );
    for name in config::array(config, "allowed_clients").values() {
        let name = config::string(name);
        if !clients.contains(&name) {
            return Err(logic(format!(
                "The KMS client \"{name}\" set in \"key_management.store.allowed_clients\" is not registered in \"key_management.clients\"."
            )));
        }
        allowed_clients.insert(name.as_str(), reference(format!("key_management.{name}")));
    }
    container
        .register(".key_management.store.clients", Some(SERVICE_LOCATOR))?
        .set_arguments(php_array![allowed_clients])
        .add_tag("container.service_locator", PhpArray::new());

    let option = |name: &str| config::get(config, name).clone();
    let secret = option("secret");
    let secret = if secret.is_truthy() {
        secret
    } else {
        Value::from(Parameter::new("kernel.secret"))
    };
    container
        .register("key_management.store", Some(DATA_KEY_STORE))?
        .set_arguments(php_array![
            reference(config::string(config::get(config, "connection"))),
            reference(".key_management.store.clients"),
            client.as_str(),
            option("key_id"),
            secret,
            option("table"),
            32,
            option("max_age"),
            Reference::with_behavior("clock", InvalidBehavior::Null),
            option("bind_wrapping_context"),
        ])
        .add_tag("kernel.reset", php_array!["method" => "forget"]);

    let rewrap = "console.command.key_management_rewrap_data_keys";
    if container.has_definition(rewrap) {
        container
            .get_definition(rewrap)?
            .set_argument(2, client)
            .set_argument(3, option("key_id"));
    }

    let encrypter = "key_management.stored_envelope_encrypter";
    let fallback = match default_name {
        Some(default) if config::truthy(config, "read_self_contained") => {
            reference(format!("key_management.envelope_encrypter.{default}"))
        }
        _ => Value::Null,
    };
    container
        .register(encrypter, Some(StoredEnvelopeEncrypter::CLASS))?
        .set_arguments(php_array![reference("key_management.store"), fallback]);

    for interface in [
        "Symfony\\Component\\KeyManagement\\DataKeyStoreInterface",
        "Symfony\\Component\\KeyManagement\\RewrappableDataKeyStoreInterface",
    ] {
        let _ = container.set_alias(interface, "key_management.store")?;
    }
    for interface in ENVELOPE_INTERFACES {
        let _ = container.set_alias(interface, encrypter)?;
    }
    register_envelope_aliases(container, encrypter, STORE_TARGET)?;

    register_schema_listener(container)
}

/// The listener that puts the table of the store in Doctrine's schema:
/// without it, `doctrine:schema:update` ignores the table and a migration
/// proposes to drop it. `DoctrineBundle` registers the listeners of the
/// other stores and does not know this one.
fn register_schema_listener(container: &mut ContainerBuilder) -> Result<()> {
    let classes = Classes(container.class_registry());
    if classes.will_be_available(
        "symfony/doctrine-bridge",
        "Symfony\\Bridge\\Doctrine\\SchemaListener\\AbstractSchemaListener",
        &[
            "symfony/doctrine-orm-key-management",
            "symfony/key-management",
        ],
    ) && classes.will_be_available(
        "symfony/doctrine-orm-key-management",
        SCHEMA_LISTENER,
        &KEY_MANAGEMENT,
    ) {
        let stores = php_array![reference("key_management.store")];
        container
            .register(
                "key_management.store.schema_listener",
                Some(SCHEMA_LISTENER),
            )?
            .set_arguments(php_array![IteratorArgument::new(stores)])
            .add_tag(
                "doctrine.event_listener",
                php_array!["event" => "postGenerateSchema"],
            );
    }
    Ok(())
}

/// `registerDoctrineDbalTypes()`: the encrypted types, which
/// `RegisterDoctrineDbalTypesPass` declares on the connections of
/// `DoctrineBundle`.
///
/// The parameter `.key_management.doctrine_dbal.types` lists the types, and
/// each one is made from the definition
/// `.key_management.doctrine_dbal.encrypted_type`. They use the encrypter
/// that the envelope interfaces give, as a lazy proxy, so that a type does
/// not make the store and its connection.
///
/// With the Doctrine ORM bridge the parameter is there even without a
/// configured type: `RegisterEncryptedColumnsPass` adds the types of the
/// columns with the attribute `#[Encrypted]`.
fn register_doctrine_dbal_types(
    container: &mut ContainerBuilder,
    types: PhpArray,
    encrypter: Option<String>,
) -> Result<()> {
    let classes = Classes(container.class_registry());
    let bridge = "symfony/doctrine-dbal-key-management";
    if types.is_empty() {
        if !classes.class_exists(ENCRYPTED_COLUMNS_PASS) {
            return Ok(());
        }
    } else {
        for (package, class, parents) in [
            (
                "doctrine/dbal",
                "Doctrine\\DBAL\\Types\\Type",
                &[bridge, "symfony/key-management"][..],
            ),
            (bridge, ENCRYPTED_TYPE, &KEY_MANAGEMENT[..]),
        ] {
            if !classes.will_be_available(package, class, parents) {
                return Err(logic(format!(
                    "Configuring \"key_management.doctrine_dbal.types\" requires the \"{package}\" package. Try running \"composer require {package}\"."
                )));
            }
        }
        if encrypter.is_none() {
            return Err(logic(
                "The \"key_management.doctrine_dbal.types\" need an envelope encrypter: configure \"key_management.store\", or set \"key_management.default_client\".",
            ));
        }
    }
    let Some(encrypter) = encrypter else {
        return Ok(());
    };

    let encrypter = LazyProxyArgument::new(Reference::new(encrypter), &PhpArray::new().into())?;
    container
        .register(
            ".key_management.doctrine_dbal.encrypted_type",
            Some(ENCRYPTED_TYPE),
        )?
        .set_abstract(true)
        .set_arguments(php_array![
            abstract_arg("the parent type"),
            encrypter,
            abstract_arg("the key"),
            abstract_arg("the parent type name"),
        ]);
    container.set_parameter(".key_management.doctrine_dbal.types", types)
}
