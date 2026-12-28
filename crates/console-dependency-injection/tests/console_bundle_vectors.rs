//! Replays `data/console_bundle.json` (`oracle/recorders/console_bundle.php`,
//! `scripts/record.sh console-bundle`): `ConsoleBundle` built and its
//! extension loaded with "kernel.debug" true and false (compiler passes,
//! with `AddEventAliasesPass`'s arguments; definitions; aliases;
//! autoconfigured classes and attribute autoconfigurators), and the tags
//! autoconfiguration gives commands and value resolvers.
//!
//! The recorder runs with symfony/event-dispatcher and symfony/dotenv
//! installed. Here the class registry stands in for them
//! (event-dispatcher's `register_classes` and dotenv's `DebugCommand`),
//! next to this crate's classes and the recorder's `App` fixtures. `AddEventAliasesPass`'s arguments are private; the
//! test reads them by running the pass on an empty container.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console_dependency_injection::console_config::DOTENV_DEBUG_COMMAND;
use php2rs_rustfony_console_dependency_injection::{
    AS_COMMAND, COMMAND, ConsoleBundle, VALUE_RESOLVER_INTERFACE, register_classes,
};
use serde_json::{Value as Json, json};
use symfony_dependency_injection::argument::AbstractArgument;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};
use symfony_dependency_injection::compiler::{
    AttributeAutoconfigurationPass, CompilerPassInterface, Pass, ResolveInstanceofConditionalsPass,
};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_dependency_injection::reference::Reference;

const AS_TARGETED_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Console\\Attribute\\AsTargetedValueResolver";
const ADD_EVENT_ALIASES_PASS: &str =
    "Symfony\\Component\\EventDispatcher\\DependencyInjection\\AddEventAliasesPass";

fn data() -> Json {
    serde_json::from_str(include_str!("data/console_bundle.json")).unwrap()
}

fn attribute(class: &str, arguments: &[(Key, Value)]) -> AttributeMetadata {
    let mut array = PhpArray::new();
    for (key, value) in arguments {
        array.insert(key.clone(), value.clone());
    }
    AttributeMetadata {
        class: class.to_string(),
        arguments: array,
    }
}

fn named(name: &str, value: &str) -> (Key, Value) {
    (Key::from(name), Value::from(value))
}

fn with_attribute(mut class: ClassMetadata, attribute: AttributeMetadata) -> ClassMetadata {
    class.attributes = vec![attribute];
    class
}

fn method(name: &str, attribute: AttributeMetadata) -> MethodMetadata {
    let mut method = MethodMetadata::public(name);
    method.attributes = vec![attribute];
    method
}

/// The recorder's autoloader: event-dispatcher, dotenv's debug command,
/// this package, and the `App` fixtures.
fn registry() -> Arc<ClassRegistry> {
    let mut r = ClassRegistry::new();
    symfony_event_dispatcher::dependency_injection::register_classes(&mut r);
    r.add_class(ClassMetadata::class(DOTENV_DEBUG_COMMAND).with_parent(COMMAND));
    register_classes(&mut r);

    r.add_class(ClassMetadata::class("App\\PlainCommand").with_parent(COMMAND));
    r.add_class(with_attribute(
        ClassMetadata::class("App\\DescribedCommand").with_parent(COMMAND),
        attribute(
            AS_COMMAND,
            &[
                named("name", "app:described"),
                named("description", "Describes"),
                named("help", "Helps"),
            ],
        ),
    ));
    r.add_class(with_attribute(
        ClassMetadata::class("App\\InvokableCommand")
            .with_method(MethodMetadata::public("__invoke")),
        attribute(AS_COMMAND, &[named("name", "app:invokable")]),
    ));
    r.add_class(
        ClassMetadata::class("App\\MethodCommands")
            .with_method(method(
                "one",
                attribute(
                    AS_COMMAND,
                    &[named("name", "app:one"), named("description", "One")],
                ),
            ))
            .with_method(method(
                "two",
                attribute(AS_COMMAND, &[named("name", "app:two")]),
            )),
    );
    r.add_class(
        ClassMetadata::class("App\\Resolver")
            .with_interfaces(&[VALUE_RESOLVER_INTERFACE])
            .with_method(MethodMetadata::public("resolve")),
    );
    r.add_class(with_attribute(
        ClassMetadata::class("App\\NamedTargetedResolver"),
        attribute(
            AS_TARGETED_VALUE_RESOLVER,
            &[(Key::Int(0), Value::from("named"))],
        ),
    ));
    r.add_class(with_attribute(
        ClassMetadata::class("App\\TargetedResolver"),
        attribute(AS_TARGETED_VALUE_RESOLVER, &[]),
    ));
    Arc::new(r)
}

fn container(debug: bool) -> ContainerBuilder {
    let mut parameters = PhpArray::new();
    parameters.insert(Key::from("kernel.debug"), Value::Bool(debug));
    parameters.insert(Key::from("kernel.environment"), Value::from("test"));
    parameters.insert(Key::from("kernel.project_dir"), Value::from("/app"));
    let mut container =
        ContainerBuilder::with_parameter_bag(ParameterBag::new(&parameters).unwrap());
    container.set_class_registry(registry());
    container
}

/// The recorder's `$value`.
fn value(v: &Value) -> Json {
    if let Some(reference) = Reference::from_value(v) {
        return json!(["ref", reference.id(), reference.invalid_behavior().as_int()]);
    }
    if let Some(argument) = AbstractArgument::from_value(v) {
        return json!(["abstract", argument.text()]);
    }
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
        Value::String(s) => json!(s.to_string_lossy()),
        Value::Array(a) => array(a),
        other => panic!("unexpected value: {other:?}"),
    }
}

fn array(a: &PhpArray) -> Json {
    let pairs: Vec<Json> = a
        .iter()
        .map(|(k, v)| {
            let key = match k {
                Key::Int(i) => json!(i),
                Key::Str(s) => json!(s.to_string_lossy()),
            };
            json!([key, value(v)])
        })
        .collect();
    json!(["array", pairs])
}

/// A PHP array as `json_encode()` gives it: a list as a JSON array, any
/// other array as an object.
fn plain(v: &Value) -> Json {
    match v {
        Value::Array(a) if a.is_list() => {
            json!(a.values().map(plain).collect::<Vec<_>>())
        }
        Value::Array(a) => Json::Object(
            a.iter()
                .map(|(k, v)| {
                    let key = match k {
                        Key::Int(i) => i.to_string(),
                        Key::Str(s) => s.to_string_lossy().into_owned(),
                    };
                    (key, plain(v))
                })
                .collect(),
        ),
        other => value(other),
    }
}

/// `AddEventAliasesPass`'s three arguments, read back from the
/// parameters the pass sets on an empty container.
fn event_aliases(pass: &Pass) -> Json {
    let mut c = ContainerBuilder::new();
    pass.process(&mut c).unwrap();
    let parameter = |name: &str| {
        if c.has_parameter(name) {
            plain(&c.get_parameter(name).unwrap())
        } else {
            json!([])
        }
    };
    json!({
        "eventAliases": parameter("event_dispatcher.event_aliases"),
        "hotPathEvents": parameter("event_dispatcher.hot_path_events"),
        "noPreloadEvents": parameter("event_dispatcher.no_preload_events"),
    })
}

fn classes(passes: &[Pass]) -> Json {
    json!(
        passes
            .iter()
            .map(|p| if p.class() == ADD_EVENT_ALIASES_PASS {
                json!([p.class(), event_aliases(p)])
            } else {
                json!(p.class())
            })
            .collect::<Vec<_>>()
    )
}

#[test]
fn console_bundle_as_in_php() {
    let data = data();
    for debug in [true, false] {
        let name = format!("debug_{debug}");
        let recorded = &data[&name];
        let mut c = container(debug);
        let bundle = ConsoleBundle::bundle();
        bundle.build(&mut c).unwrap();
        bundle
            .get_container_extension()
            .unwrap()
            .unwrap()
            .load(&[], &mut c)
            .unwrap();

        let config = c.get_compiler_pass_config();
        let passes = json!({
            "beforeOptimization": classes(&config.get_before_optimization_passes()),
            "optimization": classes(&config.get_optimization_passes()),
            "beforeRemoving": classes(&config.get_before_removing_passes()),
            "removing": classes(&config.get_removing_passes()),
            "afterRemoving": classes(&config.get_after_removing_passes()),
        });
        assert_eq!(recorded["passes"], passes, "{name}: passes");

        let definitions: Vec<Json> = c
            .get_definitions()
            .iter()
            .map(|(id, d)| {
                json!({
                    "id": id,
                    "class": d.class(),
                    "public": d.is_public(),
                    "synthetic": d.is_synthetic(),
                    "abstract": d.is_abstract(),
                    "tags": array(&d.tags()),
                    "arguments": array(&d.arguments()),
                })
            })
            .collect();
        assert_eq!(
            recorded["definitions"],
            json!(definitions),
            "{name}: definitions"
        );

        let aliases: Vec<Json> = c
            .get_aliases()
            .iter()
            .map(|(id, a)| json!([id, a.id(), a.is_public()]))
            .collect();
        assert_eq!(recorded["aliases"], json!(aliases), "{name}: aliases");

        let instanceof: Vec<Json> = c
            .get_autoconfigured_instanceof()
            .iter()
            .map(|(interface, d)| json!([interface, array(&d.tags()), array(&d.method_calls())]))
            .collect();
        assert_eq!(
            recorded["instanceof"],
            json!(instanceof),
            "{name}: instanceof"
        );

        let attributes: Vec<Json> = c
            .get_attribute_autoconfigurators()
            .iter()
            .map(|(class, _)| json!(class))
            .collect();
        assert_eq!(
            recorded["attributes"],
            json!(attributes),
            "{name}: attributes"
        );
    }
}

#[test]
fn autoconfiguration_as_in_php() {
    for case in data()["autoconfigured"].as_array().unwrap() {
        let class = case["class"].as_str().unwrap();
        let mut c = container(true);
        ConsoleBundle::bundle()
            .get_container_extension()
            .unwrap()
            .unwrap()
            .load(&[], &mut c)
            .unwrap();
        c.register("foo", Some(class))
            .unwrap()
            .set_autoconfigured(true);
        let result = AttributeAutoconfigurationPass::new()
            .process(&mut c)
            .and_then(|()| ResolveInstanceofConditionalsPass::new().process(&mut c));
        match result {
            Ok(()) => assert_eq!(
                case["tags"],
                array(&c.get_definition("foo").unwrap().tags()),
                "{class}"
            ),
            Err(e) => assert_eq!(
                case["error"],
                json!(format!("{}: {}", e.class(), e.message())),
                "{class}"
            ),
        }
    }
}

/// Without symfony/dotenv and symfony/event-dispatcher (`class_exists()`
/// and `interface_exists()` false), the bundle removes the debug command
/// and the error listener, and adds no `AddEventAliasesPass`.
#[test]
fn optional_packages_missing() {
    let mut c = container(true);
    let mut r = ClassRegistry::new();
    register_classes(&mut r);
    c.set_class_registry(Arc::new(r));
    let bundle = ConsoleBundle::bundle();
    bundle.build(&mut c).unwrap();
    bundle
        .get_container_extension()
        .unwrap()
        .unwrap()
        .load(&[], &mut c)
        .unwrap();
    assert!(!c.has_definition("console.command.dotenv_debug"));
    assert!(!c.has_definition("console.error_listener"));
    assert!(c.has_definition("console.argument_resolver"));
    assert!(
        c.get_compiler_pass_config()
            .get_before_optimization_passes()
            .iter()
            .all(|p| p.class() != ADD_EVENT_ALIASES_PASS)
    );
}
