//! Port of `MessengerBundle.php`: the buses, their middleware, the transports, the worker's listeners and commands
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger MessengerBundle.php

mod console;
mod extension;
mod messenger;
mod messenger_debug;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
#[cfg(not(feature = "console"))]
use symfony_config::Class;
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ExprType;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{BundleFiles, Classes, config, import, tree};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{ContainerBuilder, Result};

use crate::dependency_injection::{MessengerPass, RemoveMissingDependenciesPass};

/// `MessengerBundle::class`.
pub const MESSENGER_BUNDLE: &str = "Symfony\\Component\\Messenger\\MessengerBundle";
const CONSOLE_BUNDLE: &str = "Symfony\\Component\\Console\\ConsoleBundle";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/messenger",
    class_file: "MessengerBundle.php",
    configs: &[
        ("Resources/config/console.php", console::configure),
        ("Resources/config/messenger.php", messenger::configure),
        (
            "Resources/config/messenger_debug.php",
            messenger_debug::configure,
        ),
    ],
};

/// `class MessengerBundle extends AbstractBundle`: the subclass's methods;
/// [`MessengerBundle::bundle`] is `new MessengerBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MessengerBundle;

impl MessengerBundle {
    /// `new MessengerBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(MESSENGER_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![
            RequiredBundle::new(SERVICES_BUNDLE, false),
            RequiredBundle::new(CONSOLE_BUNDLE, true),
        ]
    }
}

impl ConfigurableInterface for MessengerBundle {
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
    .can_be_disabled(None)?
    .validate()
    .if_true_with(|v| tree::isset(v, "buses") && buses(v).len() > 1 && default_bus(v).is_null())
    .then_invalid("You must specify the \"default_bus\" if you define more than one bus.")
    .end()?
    .validate()
    .if_true_with(|v| tree::isset(v, "buses") && !default_bus(v).is_null() && buses(v).get(&bus_key(default_bus(v))).is_none_or(Value::is_null))
    .then(unknown_default_bus)
    .end()?
    .children()
    .array_node("routing", None)?
    .resolves_at_compile_time(true)
    .normalize_keys(false)
    .use_attribute_as_key("message_class", true)
    .before_normalization()
    .if_array()
    .then(normalize_routing)
    .end()?
    .array_prototype()?
    .requires_at_least_one_element()
    .accept_and_wrap(&[ExprType::String], None)?
    .perform_no_deep_merging()
    .scalar_prototype()?
    .end()
    .end()
    .end()
    .array_node("serializer", None)?
    .add_defaults_if_not_set()
    .children()
    .scalar_node("default_serializer")?
    .resolves_at_compile_time(true)
    .default_value(Value::from("messenger.transport.native_php_serializer"))?
    .info("Service id to use as the default serializer for the transports.")
    .end()
    .array_node("signing_secret", None)?
    .info("Secret used to sign messages, defaults to the \"kernel.secret\" parameter. List several to rotate it: the first one signs, all of them verify.")
    .accept_and_wrap(&[ExprType::String], None)?
    .perform_no_deep_merging()
    .scalar_prototype()?
    .cannot_be_empty()?
    .end()
    .end()
    .array_node("symfony_serializer", None)?
    .add_defaults_if_not_set()
    .children()
    .scalar_node("service")?
    .resolves_at_compile_time(true)
    .info("Service id of the Symfony serializer behind the messenger.transport.symfony_serializer service, e.g. \"serializer.api\" for the named serializer \"api\".")
    .default_null()?
    .end()
    .scalar_node("format")?
    .default_value(Value::from("json"))?
    .info("Serialization format for the messenger.transport.symfony_serializer service (which is not the serializer used by default).")
    .end()
    .array_node("context", None)?
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .default_value(Value::from(PhpArray::new()))?
    .info("Context array for the messenger.transport.symfony_serializer service (which is not the serializer used by default).")
    .prototype("variable")?
    .end()
    .end()
    .end()
    .end()
    .end()
    .end()
    .array_node("transports", Some("transport"))?
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .array_prototype()?
    .accept_and_wrap(&[ExprType::String], Some(b"dsn"))?
    .children()
    .scalar_node("dsn")?
    .end()
    .scalar_node("serializer")?
    .resolves_at_compile_time(true)
    .default_null()?
    .info("Service id of a custom serializer to use.")
    .end()
    .boolean_node("sign")?
    .resolves_at_compile_time(true)
    .default_false()?
    .info("Whether to sign every message sent to this transport with its trust level, and to refuse any message received from it that is unsigned, or signed as unverified when this is not a failure transport. Handlers with the \"sign\" option require it on the transports their messages come from.")
    .end()
    .array_node("claim_check", None)?
    .children()
    .scalar_node("cache_pool")?
    .resolves_at_compile_time(true)
    .is_required()?
    .cannot_be_empty()?
    .info("Service id of the dedicated cache pool used to store claims. Pools declared under \"framework.cache.pools\" must define a \"default_lifetime\".")
    .end()
    .integer_node("max_size")?
    .is_required()?
    .min(1)?
    .info("Maximum encoded message size in bytes before using a claim check.")
    .end()
    .end()
    .end()
    .array_node("options", Some("option"))?
    .use_attribute_as_key("key", true)
    .normalize_keys(false)
    .default_value(Value::from(PhpArray::new()))?
    .prototype("variable")?
    .end()
    .end()
    .scalar_node("failure_transport")?
    .resolves_at_compile_time(true)
    .default_null()?
    .info("Transport name to send failed messages to (after all retries have failed).")
    .end()
    .scalar_node("outbox")?
    .default_null()?
    .info("Name or DSN of the transport that stores the messages inside the current database transaction; consume that transport to forward them to this one. A value that is not the name of a configured transport is a DSN, used to create the \"orders.outbox\" transport for an \"orders\" transport.")
    .end()
    .array_node("inbox", None)?
    .info("Records the handled messages in a database table, in the transaction of their handlers, so that a redelivered message is not handled twice. Needs the \"identity_stamps\" option and a middleware that runs the handlers in a transaction.")
    .can_be_enabled(None)?
    .children()
    .scalar_node("connection")?
    .resolves_at_compile_time(true)
    .default_null()?
    .info("Name of the Doctrine DBAL connection of that transaction, the default connection when not set.")
    .end()
    .scalar_node("table_name")?
    .default_value(Value::from("messenger_inbox"))?
    .cannot_be_empty()?
    .end()
    .integer_node("retention")?
    .default_value(Value::from(604_800))?
    .min(1)?
    .info("Number of seconds a record is kept, which must exceed the time the transport can take to redeliver a message.")
    .end()
    .end()
    .end()
    .array_node("retry_strategy", None)?
    .add_defaults_if_not_set()
    .accept_and_wrap(&[ExprType::String], Some(b"service"))?
    .before_normalization()
    .if_array()
    .then(|v| exclusive_service(v, "retry_strategy", &["max_retries", "delay", "multiplier", "max_delay"]))
    .end()?
    .children()
    .scalar_node("service")?
    .resolves_at_compile_time(true)
    .default_null()?
    .info("Service id to override the retry strategy entirely.")
    .end()
    .integer_node("max_retries")?
    .default_value(Value::from(3))?
    .min(0)?
    .end()
    .integer_node("delay")?
    .default_value(Value::from(1000))?
    .min(0)?
    .info("Time in ms to delay (or the initial value when multiplier is used).")
    .end()
    .float_node("multiplier")?
    .default_value(Value::from(2))?
    .min(1)?
    .info("If greater than 1, delay will grow exponentially for each retry: this delay = (delay * (multiple ^ retries)).")
    .end()
    .integer_node("max_delay")?
    .default_value(Value::from(0))?
    .min(0)?
    .info("Max time in ms that a retry should ever be delayed (0 = infinite).")
    .end()
    .float_node("jitter")?
    .default_value(Value::from(0.1))?
    .min(0)?
    .max(1)?
    .info("Randomness to apply to the delay (between 0 and 1).")
    .end()
    .end()
    .end()
    .array_node("cooldown_strategy", None)?
    .info("Stops consuming this transport for a while after its messages fail. With the default strategy, each worker counts its own failures.")
    .accept_and_wrap(&[ExprType::String], Some(b"service"))?
    .can_be_enabled(None)?
    .before_normalization()
    .if_array()
    .then(|v| exclusive_service(v, "cooldown_strategy", &["failure_threshold", "delay", "multiplier", "max_delay", "jitter"]))
    .end()?
    .children()
    .scalar_node("service")?
    .resolves_at_compile_time(true)
    .default_null()?
    .info("Service id to override the cooldown strategy entirely.")
    .end()
    .integer_node("failure_threshold")?
    .default_value(Value::from(5))?
    .min(1)?
    .info("Number of failures in a row that start a cooldown.")
    .end()
    .integer_node("delay")?
    .default_value(Value::from(1000))?
    .min(0)?
    .info("Duration in ms of the first cooldown (or the initial value when multiplier is used).")
    .end()
    .float_node("multiplier")?
    .default_value(Value::from(2))?
    .min(1)?
    .info("If greater than 1, the cooldown will grow exponentially for each further failure in a row: this delay = (delay * (multiplier ^ (failures - failure_threshold))).")
    .end()
    .integer_node("max_delay")?
    .default_value(Value::from(60000))?
    .min(0)?
    .info("Max duration in ms of a cooldown (0 = infinite).")
    .end()
    .float_node("jitter")?
    .default_value(Value::from(0.1))?
    .min(0)?
    .max(1)?
    .info("Randomness to apply to the duration (between 0 and 1).")
    .end()
    .end()
    .end()
    .scalar_node("rate_limiter")?
    .resolves_at_compile_time(true)
    .default_null()?
    .info("Rate limiter name to use when processing messages.")
    .end()
    .integer_node("priority")?
    .resolves_at_compile_time(true)
    .default_value(Value::from(0))?
    .info("Order in which \"messenger:consume --all\" consumes this transport, higher comes first.")
    .end()
    .end()
    .end()
    .end()
    .scalar_node("failure_transport")?
    .resolves_at_compile_time(true)
    .default_null()?
    .info("Transport name to send failed messages to (after all retries have failed).")
    .end()
    .array_node("stop_worker_on_signals", Some("stop_worker_on_signal"))?
    .default_value(Value::from(PhpArray::new()))?
    .info("A list of signals that should stop the worker; defaults to SIGTERM and SIGINT.")
    .accept_and_wrap(&[ExprType::Int, ExprType::String], None)?
    .before_normalization()
    .if_array()
    .then(normalize_signals)
    .end()?
    .scalar_prototype()?
    .end()
    .end()
    .boolean_node("reject_redelivered_messages")?
    .resolves_at_compile_time(true)
    .default_true()?
    .info("Whether redeliveries should be rejected and retried through a new message instead of being handled directly. This mostly makes sense for AMQP, which redelivers messages that were neither acknowledged nor rejected. Disabling it avoids losing a message when the retry or the failure transport is unreachable, at the risk of a redelivery loop that blocks the queue.")
    .end()
    .array_node("deduplication", None)?
    .add_defaults_if_not_set()
    .children()
    .scalar_node("lock_factory")?
    .resolves_at_compile_time(true)
    .info("The service ID of the lock factory used to deduplicate messages, \"lock.factory\" when not set.")
    .default_null()?
    .end()
    .end()
    .end()
    .boolean_node("identity_stamps")?
    .resolves_at_compile_time(true)
    .default_false()?
    .info("Adds a message id and a causation id to dispatched messages, and a correlation id at the start of each flow.")
    .end()
    .scalar_node("default_bus")?
    .resolves_at_compile_time(true)
    .default_null()?
    .end()
    .array_node("buses", Some("bus"))?
    .default_value(Value::from(php_array!["messenger.bus.default" => php_array!["default_middleware" => php_array!["enabled" => true, "allow_no_handlers" => false, "allow_no_senders" => true], "middleware" => PhpArray::new(), "messages" => PhpArray::new(), "unwrap_exceptions" => false]]))?
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .array_prototype()?
    .add_defaults_if_not_set()
    .children()
    .array_node("default_middleware", None)?
    .before_normalization()
    .if_string()
    .then(|v| {
        let allow = matches!(&v, Value::String(s) if s.as_bytes() == b"allow_no_handlers");
        Ok(Value::Array(php_array!["enabled" => allow, "allow_no_handlers" => allow]))
    })
    .end()?
    .before_normalization()
    .if_true()
    .then(|_| Ok(Value::Array(php_array!["enabled" => true])))
    .end()?
    .before_normalization()
    .if_false()
    .then(|_| Ok(Value::Array(php_array!["enabled" => false])))
    .end()?
    .can_be_disabled(None)?
    .children()
    .boolean_node("allow_no_handlers")?
    .default_false()?
    .end()
    .boolean_node("allow_no_senders")?
    .default_true()?
    .end()
    .end()
    .end()
    .array_node("middleware", None)?
    .normalize_keys(false)
    .perform_no_deep_merging()
    .accept_and_wrap(&[ExprType::String], None)?
    .before_normalization()
    .if_array()
    .then(wrap_named_middleware)
    .end()?
    .default_value(Value::from(PhpArray::new()))?
    .array_prototype()?
    .normalize_keys(false)
    .accept_and_wrap(&[ExprType::String], Some(b"id"))?
    .before_normalization()
    // if_array() would make the JSON schema reject the {id: arguments} form
    .if_true_with(|v| matches!(v, Value::Array(_)))
    .then(normalize_middleware)
    .end()?
    .children()
    .scalar_node("id")?
    .resolves_at_compile_time(true)
    .is_required()?
    .cannot_be_empty()?
    .end()
    .array_node("arguments", Some("argument"))?
    .normalize_keys(false)
    .default_value(Value::from(PhpArray::new()))?
    .prototype("variable")?
    .end()
    .end()
    .end()
    .end()
    .end()
    .array_node("messages", Some("message"))?
    .resolves_at_compile_time(true)
    .info("The classes or interfaces of the messages the application can dispatch on this bus, any message when empty.")
    .accept_and_wrap(&[ExprType::String], None)?
    .scalar_prototype()?
    .end()
    .end()
    .boolean_node("unwrap_exceptions")?
    .resolves_at_compile_time(true)
    .info("Whether the application gets the exception of the failing handler instead of a HandlerFailedException when it dispatches a message.")
    .default_false()?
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

impl ConfigurableExtensionInterface for MessengerBundle {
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
        extension::autoconfigure(&mut lock(container));

        if !config::truthy(config, "enabled") {
            return Ok(());
        }

        import(configurator, "Resources/config/messenger.php")?;
        import(configurator, "Resources/config/messenger_debug.php")?;
        let has_console =
            Classes(lock(container).class_registry()).class_exists(extension::APPLICATION);
        if has_console {
            import(configurator, "Resources/config/console.php")?;
        }

        extension::load(config, has_console, &mut lock(container))
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for MessengerBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(RemoveMissingDependenciesPass),
            PassType::BeforeOptimization,
            0,
        )?;
        container.add_compiler_pass(
            Pass::new(MessengerPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }
}

/// `$v['buses']`.
fn buses(config: &Value) -> PhpArray {
    tree::get(config, "buses")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// `$v['default_bus']`.
fn default_bus(config: &Value) -> &Value {
    config::at(config, "default_bus")
}

/// The default bus's name as an array key.
fn bus_key(name: &Value) -> Key {
    Key::from(config::string(name).as_str())
}

/// The exception of a `default_bus` that is not configured.
#[expect(clippy::needless_pass_by_value, reason = "a normalization closure")]
fn unknown_default_bus(config: Value) -> std::result::Result<Value, ConfigError> {
    let names: Vec<String> = buses(&config).keys().map(config::key).collect();
    Err(tree::invalid_configuration(format!(
        "The specified default bus \"{}\" is not configured. Available buses are \"{}\".",
        config::string(default_bus(&config)),
        names.join("\", \"")
    )))
}

/// The routing: each message class a list of senders.
#[expect(clippy::unnecessary_wraps, reason = "a normalization closure")]
fn normalize_routing(config: Value) -> std::result::Result<Value, ConfigError> {
    let Value::Array(config) = config else {
        return Ok(config);
    };
    let mut new_config = PhpArray::new();
    for (message, v) in config.iter() {
        if tree::isset(v, "senders") {
            symfony_deprecation_contracts::trigger_deprecation(
                b"symfony/framework-bundle",
                b"8.1",
                b"Using the \"senders\" nesting level for messenger routing configuration is deprecated and will be removed in version 9.0. Use a flat list of senders instead.",
            );
        }
        let senders = match tree::get(v, "senders").filter(|senders| !senders.is_null()) {
            Some(senders) => senders.clone(),
            None => match v {
                Value::Array(senders) => Value::Array(tree::values(senders)),
                sender => Value::Array(php_array![sender.clone()]),
            },
        };
        new_config.insert(message.clone(), senders);
    }
    Ok(Value::Array(new_config))
}

/// A strategy's `service` excludes its other options.
fn exclusive_service(
    v: Value,
    strategy: &str,
    others: &[&str],
) -> std::result::Result<Value, ConfigError> {
    if tree::isset(&v, "service") && others.iter().any(|option| tree::isset(&v, option)) {
        return Err(tree::invalid_argument(format!(
            "The \"service\" cannot be used along with the other \"{strategy}\" options."
        )));
    }
    Ok(v)
}

/// The signals that stop the worker: the `SIG*` names become numbers.
fn normalize_signals(signals: Value) -> std::result::Result<Value, ConfigError> {
    let Value::Array(signals) = signals else {
        return Ok(signals);
    };
    let mut mapped = PhpArray::new();
    for (key, signal) in signals.iter() {
        let number = match signal {
            Value::String(name) if name.as_bytes().starts_with(b"SIG") => {
                signal_number(name.as_bytes())?
            }
            Value::Int(number) => Some(*number),
            _ => None,
        };
        let Some(number) = number else {
            return Err(tree::invalid_configuration(
                "The \"stop_worker_on_signals\" option must be an array of pcntl signals in messenger configuration.",
            ));
        };
        mapped.insert(key.clone(), Value::Int(number));
    }
    Ok(Value::Array(mapped))
}

/// `get_defined_constants(true)['pcntl'][$name] ?? null`: the pcntl
/// emulation of the Console component.
#[cfg(feature = "console")]
#[expect(clippy::unnecessary_wraps, reason = "fails without the console")]
fn signal_number(name: &[u8]) -> std::result::Result<Option<i64>, ConfigError> {
    Ok(symfony_console::pcntl::CONSTANTS
        .iter()
        .find(|(constant, _)| constant.as_bytes() == name)
        .map(|(_, number)| *number))
}

/// The same without the pcntl extension (feature `console`).
#[cfg(not(feature = "console"))]
fn signal_number(_name: &[u8]) -> std::result::Result<Option<i64>, ConfigError> {
    Err(ConfigError::new(
        Class::TypeError,
        "array_key_exists(): Argument #2 ($array) must be of type array, null given",
    ))
}

/// `\is_string(key($v)) ? [$v] : $v`.
#[expect(clippy::unnecessary_wraps, reason = "a normalization closure")]
fn wrap_named_middleware(v: Value) -> std::result::Result<Value, ConfigError> {
    let named = v
        .as_array()
        .and_then(|v| v.keys().next())
        .is_some_and(|key| matches!(key, Key::Str(_)));
    Ok(if named {
        Value::Array(php_array![v])
    } else {
        v
    })
}

/// A middleware: `['id' => ..., 'arguments' => ...]` from
/// `[$factoryId => $arguments]`.
fn normalize_middleware(middleware: Value) -> std::result::Result<Value, ConfigError> {
    if tree::isset(&middleware, "id") {
        return Ok(middleware);
    }
    let Value::Array(factory) = &middleware else {
        return Ok(middleware);
    };
    if factory.len() > 1 {
        return Err(tree::invalid_argument(
            [
                b"Invalid middleware at path \"messenger\": a map with a single factory id as key and its arguments as value was expected, ".as_slice(),
                &symfony_config::php::json_encode(&middleware).unwrap_or_default(),
                b" given.",
            ]
            .concat(),
        ));
    }
    let (id, arguments) = factory
        .first()
        .map_or((Value::Null, Value::Bool(false)), |(id, arguments)| {
            (id.to_value(), arguments.clone())
        });
    Ok(Value::Array(
        php_array!["id" => id, "arguments" => arguments],
    ))
}
