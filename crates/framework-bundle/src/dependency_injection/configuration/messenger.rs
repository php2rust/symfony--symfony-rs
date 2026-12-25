//! Port of `Configuration::addMessengerSection()`
//! (symfony/framework-bundle).
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Configuration.php

use php_value::{Key, PhpArray, Value};
use symfony_config::definition::builder::ExprType;
use symfony_config::{Class, Error};

use super::php::{assoc, count, get, invalid_argument, invalid_configuration, isset, text, values};
use super::{Env, Root, toggle};

/// The routing: each message class a list of senders.
#[expect(clippy::unnecessary_wraps, reason = "a normalization closure")]
fn normalize_routing(config: Value) -> Result<Value, Error> {
    let Value::Array(config) = config else {
        return Ok(config);
    };
    let mut new_config = PhpArray::new();
    for (k, v) in config.iter() {
        if isset(v, "senders") {
            symfony_deprecation_contracts::trigger_deprecation(
                b"symfony/framework-bundle",
                b"8.1",
                b"Using the \"senders\" nesting level for messenger routing configuration is deprecated and will be removed in version 9.0. Use a flat list of senders instead.",
            );
        }
        let senders = match get(v, "senders").filter(|s| !s.is_null()) {
            Some(senders) => senders.clone(),
            None => match v {
                Value::Array(a) => Value::Array(values(a)),
                other => Value::Array(PhpArray::list([other.clone()])),
            },
        };
        new_config.insert(k.clone(), senders);
    }
    Ok(Value::Array(new_config))
}

/// The signals stopping the worker: `SIG*` names become their value.
fn normalize_signals(env: &Env, signals: Value) -> Result<Value, Error> {
    let Value::Array(signals) = signals else {
        return Ok(signals);
    };
    let mut mapped = PhpArray::new();
    for (k, v) in signals.iter() {
        let value = match v {
            Value::String(s) if s.as_bytes().starts_with(b"SIG") => {
                // array_key_exists($v, get_defined_constants(true)['pcntl'])
                let Some(constants) = &env.platform.pcntl_constants else {
                    return Err(Error::new(
                        Class::TypeError,
                        "array_key_exists(): Argument #2 ($array) must be of type array, null given",
                    ));
                };
                match constants
                    .iter()
                    .find(|(name, _)| name.as_bytes() == s.as_bytes())
                {
                    Some((_, value)) => Value::Int(*value),
                    None => int_signal(v)?,
                }
            }
            other => int_signal(other)?,
        };
        mapped.insert(k.clone(), value);
    }
    Ok(Value::Array(mapped))
}

/// `if (!\is_int($v)) throw ...; return $v;`.
fn int_signal(v: &Value) -> Result<Value, Error> {
    match v {
        Value::Int(_) => Ok(v.clone()),
        _ => Err(invalid_configuration(
            "The \"stop_worker_on_signals\" option must be an array of pcntl signals in messenger configuration.",
        )),
    }
}

/// A middleware: `{id, arguments}` from `factory_id: arguments`.
fn normalize_middleware(middleware: Value) -> Result<Value, Error> {
    if isset(&middleware, "id") {
        return Ok(middleware);
    }
    let Value::Array(m) = &middleware else {
        return Ok(middleware);
    };
    if m.len() > 1 {
        return Err(invalid_argument(
            [
                b"Invalid middleware at path \"framework.messenger\": a map with a single factory id as key and its arguments as value was expected, ".as_slice(),
                &symfony_config::php::json_encode(&middleware).unwrap_or_default(),
                b" given.",
            ]
            .concat(),
        ));
    }
    let (id, arguments) = match m.first() {
        Some((k, v)) => (k.to_value(), v.clone()),
        None => (Value::Null, Value::Bool(false)),
    };
    Ok(Value::Array(assoc([("id", id), ("arguments", arguments)])))
}

/// `buses` default: the `messenger.bus.default` bus.
fn default_buses() -> Value {
    Value::Array(assoc([(
        "messenger.bus.default",
        Value::Array(assoc([
            (
                "default_middleware",
                Value::Array(assoc([
                    ("enabled", Value::Bool(true)),
                    ("allow_no_handlers", Value::Bool(false)),
                    ("allow_no_senders", Value::Bool(true)),
                ])),
            ),
            ("middleware", Value::Array(PhpArray::new())),
        ])),
    )]))
}

#[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
pub(super) fn add_messenger_section(root: &Root, env: &Env) -> Result<(), Error> {
    let node = root.children().array_node("messenger", None)?;
    node.info("Messenger configuration");
    toggle(
        &node,
        env.enable_if_standalone(
            "symfony/messenger",
            "Symfony\\Component\\Messenger\\MessageBusInterface",
        ),
    )?;
    let signals_env = env.clone();
    node.validate()
        .if_true_with(|v| {
            Ok::<_, Error>(
                isset(v, "buses")
                    && count(get(v, "buses").unwrap_or(&Value::Null))? > 1
                    && get(v, "default_bus").is_none_or(Value::is_null),
            )
        })
        .then_invalid("You must specify the \"default_bus\" if you define more than one bus.")
        .end()?
        .validate()
        .if_true_with(|v| {
            let default_bus = get(v, "default_bus").cloned().unwrap_or_default();
            isset(v, "buses")
                && !default_bus.is_null()
                && !get(v, "buses").is_some_and(|b| {
                    Key::from_value(&default_bus)
                        .and_then(|k| b.as_array().and_then(|b| b.get(&k)))
                        .is_some_and(|bus| !bus.is_null())
                })
        })
        .then(|v| {
            let default_bus = get(&v, "default_bus").cloned().unwrap_or_default();
            let buses = get(&v, "buses")
                .and_then(Value::as_array)
                .map_or_else(Vec::new, |b| {
                    b.keys().map(symfony_config::php::key_bytes).collect()
                });
            Err(invalid_configuration(
                [
                    b"The specified default bus \"".as_slice(),
                    &text(&default_bus),
                    b"\" is not configured. Available buses are \"",
                    &symfony_config::php::implode(b"\", \"", buses),
                    b"\".",
                ]
                .concat(),
            ))
        })
        .end()?
        .children()
        .array_node("routing", None)?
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
        .default_value(Value::from("messenger.transport.native_php_serializer"))?
        .info("Service id to use as the default serializer for the transports.")
        .end()
        .array_node("symfony_serializer", None)?
        .add_defaults_if_not_set()
        .children()
        .scalar_node("format")?
        .default_value(Value::from("json"))?
        .info("Serialization format for the messenger.transport.symfony_serializer service (which is not the serializer used by default).")
        .end()
        .array_node("context", None)?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .default_value(Value::Array(PhpArray::new()))?
        .info("Context array for the messenger.transport.symfony_serializer service (which is not the serializer used by default).")
        .variable_prototype()?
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
        .default_null()?
        .info("Service id of a custom serializer to use.")
        .end()
        .array_node("options", Some("option"))?
        .use_attribute_as_key("key", true)
        .normalize_keys(false)
        .default_value(Value::Array(PhpArray::new()))?
        .variable_prototype()?
        .end()
        .end()
        .scalar_node("failure_transport")?
        .default_null()?
        .info("Transport name to send failed messages to (after all retries have failed).")
        .end()
        .array_node("retry_strategy", None)?
        .add_defaults_if_not_set()
        .accept_and_wrap(&[ExprType::String], Some(b"service"))?
        .before_normalization()
        .if_array()
        .then(|v| {
            if isset(&v, "service")
                && ["max_retries", "delay", "multiplier", "max_delay"]
                    .iter()
                    .any(|k| isset(&v, k))
            {
                return Err(invalid_argument(
                    "The \"service\" cannot be used along with the other \"retry_strategy\" options.",
                ));
            }
            Ok(v)
        })
        .end()?
        .children()
        .scalar_node("service")?
        .default_null()?
        .info("Service id to override the retry strategy entirely.")
        .end()
        .integer_node("max_retries")?
        .default_value(Value::Int(3))?
        .min(0)?
        .end()
        .integer_node("delay")?
        .default_value(Value::Int(1000))?
        .min(0)?
        .info("Time in ms to delay (or the initial value when multiplier is used).")
        .end()
        .float_node("multiplier")?
        .default_value(Value::Int(2))?
        .min(1)?
        .info("If greater than 1, delay will grow exponentially for each retry: this delay = (delay * (multiple ^ retries)).")
        .end()
        .integer_node("max_delay")?
        .default_value(Value::Int(0))?
        .min(0)?
        .info("Max time in ms that a retry should ever be delayed (0 = infinite).")
        .end()
        .float_node("jitter")?
        .default_value(Value::Float(0.1))?
        .min(0)?
        .max(1)?
        .info("Randomness to apply to the delay (between 0 and 1).")
        .end()
        .end()
        .end()
        .scalar_node("rate_limiter")?
        .default_null()?
        .info("Rate limiter name to use when processing messages.")
        .end()
        .end()
        .end()
        .end()
        .scalar_node("failure_transport")?
        .default_null()?
        .info("Transport name to send failed messages to (after all retries have failed).")
        .end()
        .array_node("stop_worker_on_signals", Some("stop_worker_on_signal"))?
        .default_value(Value::Array(PhpArray::new()))?
        .info("A list of signals that should stop the worker; defaults to SIGTERM and SIGINT.")
        .accept_and_wrap(&[ExprType::Int, ExprType::String], None)?
        .before_normalization()
        .if_array()
        .then(move |signals| normalize_signals(&signals_env, signals))
        .end()?
        .scalar_prototype()?
        .end()
        .end()
        .scalar_node("default_bus")?
        .default_null()?
        .end()
        .array_node("buses", Some("bus"))?
        .default_value(default_buses())?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .array_prototype()?
        .add_defaults_if_not_set()
        .children()
        .array_node("default_middleware", None)?
        .before_normalization()
        .if_string()
        .then(|v| {
            let allow = v
                .as_string()
                .is_some_and(|s| s.as_bytes() == b"allow_no_handlers");
            Ok(Value::Array(assoc([
                ("enabled", Value::Bool(allow)),
                ("allow_no_handlers", Value::Bool(allow)),
            ])))
        })
        .end()?
        .before_normalization()
        .if_true()
        .then(|_| Ok(Value::Array(assoc([("enabled", Value::Bool(true))]))))
        .end()?
        .before_normalization()
        .if_false()
        .then(|_| Ok(Value::Array(assoc([("enabled", Value::Bool(false))]))))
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
        .then(|v| {
            let first_is_string = v
                .as_array()
                .and_then(|a| a.first())
                .is_some_and(|(k, _)| matches!(k, Key::Str(_)));
            Ok(if first_is_string {
                Value::Array(PhpArray::list([v]))
            } else {
                v
            })
        })
        .end()?
        .default_value(Value::Array(PhpArray::new()))?
        .array_prototype()?
        .normalize_keys(false)
        .accept_and_wrap(&[ExprType::String], Some(b"id"))?
        .before_normalization()
        .if_array()
        .then(normalize_middleware)
        .end()?
        .children()
        .scalar_node("id")?
        .is_required()?
        .cannot_be_empty()?
        .end()
        .array_node("arguments", Some("argument"))?
        .normalize_keys(false)
        .default_value(Value::Array(PhpArray::new()))?
        .variable_prototype()?
        .end()
        .end()
        .end()
        .end()
        .end()
        .end()
        .end()
        .end()
        .end()
        .end();
    Ok(())
}
