//! Reading the service definitions of a container, for the factory and
//! extension tests.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::dependency_injection::security::factory::AuthenticatorFactoryInterface;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::argument::{IteratorArgument, ServiceClosureArgument};
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{ContainerBuilder, Definition};

/// `InvalidConfigurationException::class`.
pub(crate) const INVALID_CONFIGURATION_EXCEPTION: &str =
    "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException";

/// What a configuration tree or a container throws.
#[derive(Debug)]
pub(crate) struct Failure {
    class: String,
    message: String,
}

impl From<symfony_config::Error> for Failure {
    fn from(error: symfony_config::Error) -> Self {
        Self {
            class: if error.class().is_invalid_configuration() {
                INVALID_CONFIGURATION_EXCEPTION.to_owned()
            } else {
                format!("{:?}", error.class())
            },
            message: String::from_utf8_lossy(error.get_message()).into_owned(),
        }
    }
}

impl From<symfony_dependency_injection::Error> for Failure {
    fn from(error: symfony_dependency_injection::Error) -> Self {
        Self {
            class: error.class(),
            message: error.message(),
        }
    }
}

/// `expectException($class)` and `expectExceptionMessage($message)`.
pub(crate) fn assert_fails(run: impl FnOnce() -> Result<(), Failure>, class: &str, message: &str) {
    let failure = run().unwrap_err();
    assert_eq!(failure.class, class, "{}", failure.message);
    assert!(failure.message.contains(message), "{}", failure.message);
}

/// `$node->finalize($node->normalize($config))` for the factory's node.
pub(crate) fn process(
    factory: &dyn AuthenticatorFactoryInterface,
    name: &str,
    config: PhpArray,
) -> Result<PhpArray, Failure> {
    let node_definition = ArrayNodeDefinition::new(name);
    factory.add_configuration(&node_definition)?;
    let node = node_definition.get_node(false)?;
    let finalized = node.finalize(node.normalize(Value::Array(config))?)?;
    Ok(finalized.as_array().cloned().unwrap())
}

/// `$factory->createAuthenticator($container, $firewallName, $config, $userProviderId)`.
pub(crate) fn create(
    factory: &dyn AuthenticatorFactoryInterface,
    container: &mut ContainerBuilder,
    firewall_name: &str,
    config: &PhpArray,
    user_provider_id: &str,
) -> Result<(), Failure> {
    factory.create_authenticator(container, firewall_name, config, Some(user_provider_id))?;
    Ok(())
}

/// The definition in an argument.
pub(crate) fn definition(value: &Value) -> Definition {
    Definition::from_value(value).unwrap()
}

/// `(string) $reference`.
pub(crate) fn id(value: &Value) -> String {
    Reference::from_value(value).unwrap().id().to_owned()
}

/// A string value.
pub(crate) fn text(value: &Value) -> String {
    let Value::String(text) = value else {
        panic!("not a string: {value:?}")
    };
    text.to_string_lossy().into_owned()
}

/// `$array[$key]`, or nothing.
pub(crate) fn maybe(array: &Value, key: impl Into<Key>) -> Option<Value> {
    array.as_array().unwrap().get(&key.into()).cloned()
}

/// `$array[$key]`.
pub(crate) fn at(array: &Value, key: impl Into<Key>) -> Value {
    maybe(array, key).unwrap()
}

/// `$array[$key]` of a PHP array.
pub(crate) fn item(array: &PhpArray, key: impl Into<Key>) -> Value {
    array.get(&key.into()).cloned().unwrap()
}

/// `\array_key_exists($key, $array)`.
pub(crate) fn has(array: &Value, key: impl Into<Key>) -> bool {
    maybe(array, key).is_some()
}

/// `$array + $other`.
pub(crate) fn union(mut array: PhpArray, other: &PhpArray) -> PhpArray {
    for (key, value) in other.iter() {
        if !array.contains_key(key) {
            array.insert(key.clone(), value.clone());
        }
    }
    array
}

/// `$iteratorArgument->getValues()`.
pub(crate) fn values(argument: &Value) -> PhpArray {
    IteratorArgument::from_value(argument).unwrap().values()
}

/// A value with its definitions and references spelled out, for
/// `assertEquals()`.
pub(crate) fn norm(value: &Value) -> Value {
    if let Some(definition) = Definition::from_value(value) {
        return Value::Array(php_array![
            "parent" => definition.parent().map_or(Value::Null, Value::from),
            "class" => definition.class().map_or(Value::Null, Value::from),
            "factory" => norm(&definition.factory()),
            "arguments" => norm(&Value::Array(definition.arguments())),
        ]);
    }
    if let Some(reference) = Reference::from_value(value) {
        return Value::from(format!("@{}", reference.id()));
    }
    if let Some(closure) = ServiceClosureArgument::from_value(value) {
        return Value::Array(php_array!["service_closure" => norm(&closure.value())]);
    }
    match value {
        // assertEquals() compares arrays by their pairs, in any order.
        Value::Array(array) => {
            let mut pairs: Vec<(Key, Value)> = array
                .iter()
                .map(|(key, value)| (key.clone(), norm(value)))
                .collect();
            pairs.sort_by_key(|(key, _)| key.bytes().into_owned());
            let mut out = PhpArray::new();
            for (key, value) in pairs {
                out.insert(key, value);
            }
            Value::Array(out)
        }
        value => value.clone(),
    }
}
