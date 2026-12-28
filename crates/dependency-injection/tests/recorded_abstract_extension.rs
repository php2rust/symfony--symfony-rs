//! Replays `data/abstract_extension.json` (`oracle/recorders/di_abstract_extension.php`,
//! `scripts/record.sh di-abstract-extension`): `AbstractExtension`
//! subclasses' configuration, `prepend()` and `load()` in containers with
//! and without a "kernel.environment", and what they left (the extension
//! configs of "third", the parameters, the services, the resources), or
//! the exception.
//!
//! The recorder declares each class in `{root}/Extension/<Class>.php` next
//! to a copy of upstream's `Tests/Fixtures/config`; here `{root}` is
//! upstream's Tests directory itself, and each subclass a
//! [`TestSubject`].
//!
//! Upstream: none
#![allow(clippy::unwrap_used)]

use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_dependency_injection::container_builder::ContainerBuilder;
use php2rs_rustfony_dependency_injection::extension::{
    AbstractExtension, ExtensionInterface, PrependExtensionInterface,
};
use php2rs_rustfony_dependency_injection::loader::from_config_error;
use php2rs_rustfony_dependency_injection::parameter_bag::ParameterBag;
use serde_json::{Value as Json, json};
use symfony_config::definition::{Configuration, ConfigurationInterface, Processor};

use crate::abstract_extension_test::{TestSubject, import, scalar};
use crate::loader_support;

fn data() -> Json {
    serde_json::from_str(include_str!("data/abstract_extension.json")).unwrap()
}

/// The recorder's class `class`.
fn subclass(tests: &str, class: &str) -> AbstractExtension<TestSubject> {
    let subject = subject_of(tests, class);
    let (subject, alias) = match class {
        "PrependExtension" => (
            subject
                .configure(|definition| scalar(&definition.root_node(), "foo", None))
                .prepend(|container, _| {
                    let mut config = PhpArray::new();
                    config.insert(Key::from("foo"), Value::from("pong"));
                    container.extension("third", config, true)?;
                    import(container, "../Fixtures/config/packages/ping.yaml")
                })
                .load(|config, container, _| {
                    container.parameters().set(
                        "foo_param",
                        config
                            .get(&Key::from("foo"))
                            .cloned()
                            .unwrap_or(Value::Null),
                    )?;
                    Ok(())
                }),
            Some("third"),
        ),
        "ThirdExtension" => (
            subject.configure(|definition| {
                definition.import("../Fixtures/config/definition/foo.php", None, false)
            }),
            Some("third"),
        ),
        "LoadExtension" => (
            subject
                .configure(|definition| {
                    definition.import("../Fixtures/config/definition/foo.php", None, false)
                })
                .load(|config, container, _| {
                    container
                        .parameters()
                        .set("foo_param", Value::Array(config.clone()))?;
                    container
                        .services()?
                        .set(Some("foo_service"), Some("stdClass"))?;
                    import(container, "../Fixtures/config/services.php")
                }),
            Some("micro"),
        ),
        "MissingImportExtension" => (
            subject
                .prepend(|container, _| import(container, "../Fixtures/config/packages/nope.yaml")),
            None,
        ),
        "BuilderExtension" => (
            subject
                .configure(|definition| scalar(&definition.root_node(), "foo", Some("one")))
                .load(|config, container, builder| {
                    // The guard is dropped before the configurator locks
                    // the same container.
                    let has_kernel_env = builder
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .has_parameter("kernel.environment");
                    container
                        .parameters()
                        .set("env_seen", container.env().map_or(Value::Null, Value::from))?
                        .set("has_kernel_env", has_kernel_env)?;
                    builder
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .set_parameter(
                            "from_builder",
                            config
                                .get(&Key::from("foo"))
                                .cloned()
                                .unwrap_or(Value::Null),
                        )?;
                    Ok(())
                }),
            None,
        ),
        _ => (subject, None),
    };
    let extension = AbstractExtension::new(class, subject);
    match alias {
        Some(alias) => extension.with_alias(alias),
        None => extension,
    }
}

pub fn container(env: &Json) -> ContainerBuilder {
    let mut parameters = PhpArray::new();
    if let Some(env) = env.as_str() {
        parameters.insert(Key::from("kernel.environment"), Value::from(env));
    }
    ContainerBuilder::with_parameter_bag(ParameterBag::new(&parameters).unwrap())
}

/// A PHP value as the recorder writes it, `root` written "{root}".
pub fn recorded(root: &str, value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
        Value::String(s) => json!(s.to_string_lossy().replace(root, "{root}")),
        Value::Array(a) => {
            let pairs: Vec<Json> = a
                .iter()
                .map(|(k, v)| {
                    let key = match k {
                        Key::Int(i) => json!(i),
                        Key::Str(s) => json!(s.to_string_lossy()),
                    };
                    json!([key, recorded(root, v)])
                })
                .collect();
            json!({ "array": pairs })
        }
        other => panic!("unexpected value: {other:?}"),
    }
}

pub fn list(root: &str, configs: Vec<Value>) -> Json {
    recorded(root, &Value::Array(PhpArray::list(configs)))
}

/// What the recorder's `state()` writes.
fn state(root: &str, container: &mut ContainerBuilder, record: &mut serde_json::Map<String, Json>) {
    record.insert(
        "third".into(),
        list(root, container.get_extension_config("third")),
    );
    let mut parameters: Vec<(Key, Value)> = container
        .get_parameter_bag()
        .all()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    parameters.sort_by_key(|(k, _)| match k {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    });
    let mut array = PhpArray::new();
    for (k, v) in parameters {
        array.insert(k, v);
    }
    record.insert("parameters".into(), recorded(root, &Value::Array(array)));
    let mut services: Vec<Json> = container
        .get_definitions()
        .iter()
        .map(|(id, definition)| json!([id, definition.class()]))
        .collect();
    services.sort_by_key(ToString::to_string);
    record.insert("services".into(), json!(services));
    let resources: Vec<Json> = container
        .get_resources()
        .iter()
        .map(|r| json!(String::from_utf8_lossy(&r.to_string()).replace(root, "{root}")))
        .collect();
    record.insert("resources".into(), json!(resources));
}

pub fn configs(scenario: &Json) -> Vec<Value> {
    match php(&scenario["configs"]) {
        Value::Array(a) => a.values().cloned().collect(),
        other => panic!("not a list: {other:?}"),
    }
}

pub fn php(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Int(n.as_i64().unwrap()),
        Json::String(s) => Value::from(s.as_str()),
        Json::Object(o) => {
            let mut array = PhpArray::new();
            for pair in o["array"].as_array().unwrap() {
                let key = match &pair[0] {
                    Json::Number(n) => Key::Int(n.as_i64().unwrap()),
                    Json::String(s) => Key::from(s.as_str()),
                    other => panic!("not a key: {other}"),
                };
                array.insert(key, php(&pair[1]));
            }
            Value::Array(array)
        }
        Json::Array(_) => panic!("not a recorded value: {json}"),
    }
}

#[test]
fn abstract_extensions_as_in_php() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let root = fixtures.strip_suffix("/Fixtures").unwrap().to_owned();
    for scenario in data().as_array().unwrap() {
        let name = scenario["name"].as_str().unwrap();
        let class = scenario["class"].as_str().unwrap();
        let extension = subclass(&root, class);
        let mut record = serde_json::Map::new();
        let result: php2rs_rustfony_dependency_injection::exception::Result<()> =
            match scenario["what"].as_str().unwrap() {
                "configuration" => {
                    // new Configuration($extension, null, 'micro')
                    let configuration =
                        Configuration::new(Arc::new(subject_of(&root, class)), None, "micro");
                    let processed = configuration
                        .get_config_tree_builder()
                        .and_then(|t| t.build_tree())
                        .and_then(|tree| Processor::new().process(&tree, &PhpArray::new()));
                    processed
                        .map(|config| {
                            record.insert("config".into(), recorded(&root, &Value::Array(config)));
                        })
                        .map_err(|e| from_config_error(&e))
                }
                "alias" => extension.alias().map(|alias| {
                    record.insert("alias".into(), json!(alias));
                    let mut container = container(&Json::Null);
                    record.insert(
                        "configuration_class".into(),
                        json!(extension.get_configuration_class(&[], &mut container)),
                    );
                }),
                "prepend" => {
                    let mut container = container(&scenario["env"]);
                    container.register_extension(Arc::new(subclass(&root, "ThirdExtension")));
                    let mut config = PhpArray::new();
                    config.insert(Key::from("foo"), Value::from("bar"));
                    container
                        .load_from_extension("third", Some(config))
                        .unwrap();
                    PrependExtensionInterface::prepend(&extension, &mut container).map(|()| {
                        state(&root, &mut container, &mut record);
                    })
                }
                _ => {
                    let mut container = container(&scenario["env"]);
                    extension
                        .load(&configs(scenario), &mut container)
                        .map(|()| {
                            state(&root, &mut container, &mut record);
                            record.insert(
                                "processed".into(),
                                list(
                                    &root,
                                    extension
                                        .base()
                                        .get_processed_configs()
                                        .into_iter()
                                        .map(Value::Array)
                                        .collect(),
                                ),
                            );
                        })
                }
            };
        if let Err(e) = result {
            assert_eq!(
                scenario["error"],
                json!(format!("{}: {}", e.class(), e.message()).replace(&root, "{root}")),
                "{name}"
            );
            continue;
        }
        assert!(
            scenario.get("error").is_none(),
            "{name}: PHP threw {}",
            scenario["error"]
        );
        for (key, value) in record {
            assert_eq!(scenario[&key], value, "{name}: {key}");
        }
    }
}

/// The subclass `class`, unwrapped (what `new Configuration($extension,
/// ...)` is given).
fn subject_of(root: &str, class: &str) -> TestSubject {
    let subject = TestSubject::new(root, &format!("Extension/{class}.php"));
    match class {
        "ConfigurationExtension" => subject.configure(|definition| {
            definition.import("../Fixtures/config/definition/foo.php", None, false)?;
            definition.import("../Fixtures/config/definition/multiple/*.php", None, false)?;
            scalar(&definition.root_node(), "ping", Some("inline"))
        }),
        _ => subject,
    }
}
