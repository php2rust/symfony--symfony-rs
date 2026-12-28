//! Replays `data/services_bundle.json` (`oracle/recorders/di_services_bundle.php`,
//! `scripts/record.sh di-services-bundle`): `Kernel\ServicesBundle` built
//! and its extension loaded with "kernel.debug" true and false (compiler
//! passes, definitions, aliases, autoconfigured interfaces and attribute
//! autoconfigurators), and the tags `#[AsEventListener]` gives a class and
//! its methods.
//!
//! The recorder runs with symfony/event-dispatcher and symfony/clock
//! installed. Here the class registry stands in for them: the dispatcher
//! and clock interfaces, a `RegisterListenersPass` whose constructor gives
//! a pass of that class, and an `AsEventListener` whose constructor gives
//! the attribute object (event, method, priority, dispatcher).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_dependency_injection::argument::{IteratorArgument, ServiceLocatorArgument};
use php2rs_rustfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};
use php2rs_rustfony_dependency_injection::closure::Closure;
use php2rs_rustfony_dependency_injection::compiler::{
    AttributeAutoconfigurationPass, CompilerPassInterface, Pass, ResolveInstanceofConditionalsPass,
};
use php2rs_rustfony_dependency_injection::container_builder::ContainerBuilder;
use php2rs_rustfony_dependency_injection::exception::Result;
use php2rs_rustfony_dependency_injection::kernel::{BundleInterface, ServicesBundle};
use php2rs_rustfony_dependency_injection::parameter_bag::ParameterBag;
use php2rs_rustfony_dependency_injection::reference::Reference;
use serde_json::{Value as Json, json};

const AS_EVENT_LISTENER: &str = "Symfony\\Component\\EventDispatcher\\Attribute\\AsEventListener";
const REGISTER_LISTENERS_PASS: &str =
    "Symfony\\Component\\EventDispatcher\\DependencyInjection\\RegisterListenersPass";
const COMPILE_LISTENERS_PASS: &str =
    "Symfony\\Component\\EventDispatcher\\DependencyInjection\\CompileListenersPass";
const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";

fn data() -> Json {
    serde_json::from_str(include_str!("data/services_bundle.json")).unwrap()
}

/// A pass of this class, for the pass list.
struct ListenersPass(&'static str);

impl CompilerPassInterface for ListenersPass {
    fn class(&self) -> &str {
        self.0
    }

    fn process(&mut self, _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }
}

fn attribute(class: &str, arguments: &[(&str, Value)]) -> AttributeMetadata {
    let mut array = PhpArray::new();
    for (name, value) in arguments {
        array.insert(Key::from(*name), value.clone());
    }
    AttributeMetadata {
        class: class.to_string(),
        arguments: array,
    }
}

fn registry() -> Arc<ClassRegistry> {
    let mut r = ClassRegistry::new();
    for interface in [
        "Psr\\EventDispatcher\\EventDispatcherInterface",
        "Symfony\\Contracts\\EventDispatcher\\EventDispatcherInterface",
        "Symfony\\Component\\EventDispatcher\\EventDispatcherInterface",
        "Psr\\Clock\\ClockInterface",
        "Symfony\\Component\\Clock\\ClockInterface",
        COMPILER_PASS_INTERFACE,
    ] {
        r.add_class(ClassMetadata::interface(interface));
    }
    for pass in [REGISTER_LISTENERS_PASS, COMPILE_LISTENERS_PASS] {
        r.add_class(
            ClassMetadata::class(pass)
                .with_interfaces(&[COMPILER_PASS_INTERFACE])
                .with_constructor(move |_| Ok(Pass::new(ListenersPass(pass)).to_value())),
        );
    }
    // public function __construct(public ?string $event = null, public
    // ?string $method = null, public ?int $priority = null, public ?string
    // $dispatcher = null, public string|array|null $before = null, public
    // string|array|null $after = null)
    r.add_class(
        ClassMetadata::class(AS_EVENT_LISTENER).with_constructor(|arguments| {
            let mut vars = PhpArray::new();
            for (name, default) in [
                ("event", Value::Null),
                ("method", Value::Null),
                ("priority", Value::Null),
                ("dispatcher", Value::Null),
                ("before", Value::Null),
                ("after", Value::Null),
            ] {
                let value = arguments.get(&Key::from(name)).cloned().unwrap_or(default);
                vars.insert(Key::from(name), value);
            }
            Ok(Value::new_object(GenericObject::new(
                AS_EVENT_LISTENER,
                vars,
            )))
        }),
    );
    let mut with_attributes = ClassMetadata::class("ListenerWithAttributes");
    with_attributes.attributes = vec![attribute(
        AS_EVENT_LISTENER,
        &[
            ("event", Value::from("on_class")),
            ("priority", Value::Int(3)),
        ],
    )];
    let mut on_method = MethodMetadata::public("onMethod");
    on_method.attributes = vec![attribute(
        AS_EVENT_LISTENER,
        &[
            ("event", Value::from("on_method")),
            ("dispatcher", Value::from("other")),
        ],
    )];
    r.add_class(with_attributes.with_method(on_method));
    let mut on_e = MethodMetadata::public("onE");
    on_e.attributes = vec![attribute(
        AS_EVENT_LISTENER,
        &[
            ("event", Value::from("e")),
            ("method", Value::from("other")),
        ],
    )];
    r.add_class(ClassMetadata::class("ListenerWithMethodInAttribute").with_method(on_e));
    Arc::new(r)
}

fn container(debug: bool) -> ContainerBuilder {
    let mut parameters = PhpArray::new();
    parameters.insert(Key::from("kernel.debug"), Value::Bool(debug));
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
    if let Some(tagged) = IteratorArgument::from_value(v) {
        return json!(["tagged", tagged.tag()]);
    }
    if let Some(locator) = ServiceLocatorArgument::from_value(v) {
        return json!(["locator", locator.values().len()]);
    }
    // json_encode() of a closure
    if Closure::from_value(v).is_some() {
        return json!({});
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

fn classes(passes: &[Pass]) -> Json {
    json!(passes.iter().map(Pass::class).collect::<Vec<_>>())
}

#[test]
fn services_bundle_as_in_php() {
    let data = data();
    for debug in [true, false] {
        let name = format!("debug_{debug}");
        let recorded = &data[&name];
        let mut c = container(debug);
        let bundle = ServicesBundle::bundle();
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
fn as_event_listener_as_in_php() {
    for case in data()["as_event_listener"].as_array().unwrap() {
        let class = case["class"].as_str().unwrap();
        let mut c = container(true);
        ServicesBundle::bundle()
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
