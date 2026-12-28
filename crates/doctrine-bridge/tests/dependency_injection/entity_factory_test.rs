//! `EntityFactory`: its key, the configuration its node accepts, and the
//! child definition `create()` registers, against PHP's output
//! (`tests/data/entity_factory.json`, from
//! `oracle/recorders/doctrine_bridge_entity_factory.php`). Upstream has no
//! test of its own; the functional tests of `SecurityBundle` cover it.
//!
//! Upstream: none

use std::sync::LazyLock;

use php2rs_compatibility_tools::value::{PhpArray, Value, json};
use php2rs_rustfony_doctrine_bridge::dependency_injection::security::user_provider::EntityFactory;
use rstest::rstest;
use serde_json::Value as Json;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::ContainerBuilder;
use symfony_security_bundle::dependency_injection::security::user_provider::UserProviderFactoryInterface;

static RECORDED: LazyLock<Json> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/entity_factory.json")).unwrap());

fn factory() -> EntityFactory {
    EntityFactory::new("entity", "doctrine.orm.security.user.provider")
}

fn to_json(value: &Value) -> Json {
    let encoded = json::encode(value, 0, 512).unwrap();
    serde_json::from_str(&encoded.json.unwrap()).unwrap()
}

/// The recorded input of a case, as a PHP array.
fn input(case: &str) -> PhpArray {
    let mut config = PhpArray::new();
    let inputs: Json = serde_json::json!({
        "class_only": {"class": "App\\Entity\\User"},
        "all_keys": {"class": "App\\Entity\\User", "property": "email", "manager_name": "customer"},
        "missing_class": {"property": "email"},
        "empty_class": {"class": ""},
        "null_class": {"class": null},
        "unknown_key": {"class": "App\\Entity\\User", "table": "users"},
    });
    for (key, value) in inputs[case].as_object().unwrap() {
        let value = value.as_str().map_or(Value::Null, Value::from);
        config.insert(key.as_str(), value);
    }
    config
}

/// `$node->finalize($node->normalize($config))`, as the recorder gives it:
/// `{"config": ...}` or `{"error": [class, message]}`.
fn process(config: PhpArray) -> Json {
    let node_definition = ArrayNodeDefinition::new("entity");
    factory().add_configuration(&node_definition).unwrap();
    let node = node_definition.get_node(false).unwrap();
    match node
        .normalize(Value::Array(config))
        .and_then(|normalized| node.finalize(normalized))
    {
        Ok(config) => serde_json::json!({ "config": to_json(&config) }),
        Err(e) => serde_json::json!({
            "error": [
                if e.class().is_invalid_configuration() {
                    "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException"
                } else {
                    "other"
                },
                String::from_utf8_lossy(e.get_message()),
            ],
        }),
    }
}

#[test]
fn get_key_is_the_constructor_key() {
    assert_eq!(factory().get_key(), RECORDED["key"].as_str().unwrap());
}

#[rstest]
#[case::class_only("class_only")]
#[case::all_keys("all_keys")]
#[case::missing_class("missing_class")]
#[case::empty_class("empty_class")]
#[case::null_class("null_class")]
#[case::unknown_key("unknown_key")]
fn add_configuration_processes_as_php(#[case] case: &str) {
    assert_eq!(process(input(case)), RECORDED["configs"][case]);
}

#[test]
fn create_registers_a_child_of_the_provider() {
    let mut container = ContainerBuilder::new();
    let config = process(input("all_keys"));
    let mut processed = PhpArray::new();
    for (key, value) in config["config"].as_object().unwrap() {
        processed.insert(key.as_str(), Value::from(value.as_str().unwrap()));
    }
    factory()
        .create(
            &mut container,
            "security.user.provider.concrete.users",
            &processed,
        )
        .unwrap();

    let definition = container
        .get_definition("security.user.provider.concrete.users")
        .unwrap();
    let arguments: Vec<Json> = definition
        .arguments()
        .iter()
        .map(|(_, value)| to_json(value))
        .collect();
    let recorded = &RECORDED["definition"];
    assert_eq!(
        (definition.parent(), Json::Array(arguments)),
        (
            recorded["parent"].as_str().map(str::to_owned),
            recorded["arguments"].clone()
        )
    );
}
