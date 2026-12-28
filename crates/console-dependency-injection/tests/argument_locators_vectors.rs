//! Replays `data/argument_locators.json`
//! (`oracle/recorders/console_di_locators.php`,
//! `scripts/record.sh console-di-locators`):
//! `RegisterCommandArgumentLocatorsPass` run on the recorder's containers,
//! compared definition by definition (class, factory, tags, arguments,
//! errors and bindings with their usage), or the exception.
//!
//! The recorder's fixture classes are class metadata here, their
//! parameters' attributes the metadata's attribute arguments.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console_dependency_injection::RegisterCommandArgumentLocatorsPass;
use serde_json::{Value as Json, json};
use symfony_dependency_injection::argument::{
    BoundArgument, ServiceClosureArgument, ServiceLocatorArgument,
};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::definition::Definition;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

const LOGGER: &str = "Psr\\Log\\LoggerInterface";
const MAILER: &str = "App\\Mailer";
const AUTOWIRE: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\Autowire";
const AUTOWIRE_CALLABLE: &str =
    "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireCallable";
const TARGET: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\Target";

fn data() -> Json {
    serde_json::from_str(include_str!("data/argument_locators.json")).unwrap()
}

fn s(v: &str) -> Value {
    Value::from(v)
}

fn attribute(class: &str, arguments: &[(Key, Value)]) -> AttributeMetadata {
    AttributeMetadata {
        class: class.to_string(),
        arguments: arguments.iter().cloned().collect(),
    }
}

fn named(name: &str, value: Value) -> (Key, Value) {
    (Key::from(name), value)
}

fn positional(value: Value) -> (Key, Value) {
    (Key::Int(0), value)
}

fn param(name: &str, type_: Option<&str>) -> ParameterMetadata {
    ParameterMetadata::new(name, type_)
}

fn with(mut p: ParameterMetadata, attribute: AttributeMetadata) -> ParameterMetadata {
    p.attributes.push(attribute);
    p
}

fn method(name: &str, parameters: Vec<ParameterMetadata>) -> MethodMetadata {
    MethodMetadata::public(name).with_parameters(parameters)
}

fn invokable(class: &str, parameters: Vec<ParameterMetadata>) -> ClassMetadata {
    ClassMetadata::class(class).with_method(method("__invoke", parameters))
}

/// The recorder's fixture classes.
#[expect(clippy::too_many_lines, reason = "one class per fixture")]
fn registry() -> Arc<ClassRegistry> {
    let mut r = ClassRegistry::new();
    php2rs_rustfony_console_dependency_injection::register_classes(&mut r);
    r.add_class(ClassMetadata::interface(LOGGER));
    r.add_class(ClassMetadata::interface(MAILER));
    let mut suit = ClassMetadata::class("App\\Suit").with_interfaces(&["UnitEnum"]);
    suit.kind = ClassKind::Enum;
    r.add_class(suit);
    r.add_class(invokable(
        "App\\ServiceArguments",
        vec![param("logger", Some(LOGGER))],
    ));
    r.add_class(invokable(
        "App\\AutowireServices",
        vec![
            with(
                param("logger", Some(LOGGER)),
                attribute(AUTOWIRE, &[named("service", s("logger"))]),
            ),
            with(
                param("mailer", Some("?App\\Mailer")).with_default(Value::Null),
                attribute(AUTOWIRE, &[named("service", s("maybe"))]),
            ),
            with(
                param("untyped", None).with_default(Value::Null),
                attribute(AUTOWIRE, &[positional(s("@mailer"))]),
            ),
        ],
    ));
    let mut list = PhpArray::new();
    list.insert("a", Value::Int(1));
    list.insert("b", s("%app.name%"));
    r.add_class(invokable(
        "App\\AutowireValues",
        vec![
            with(
                param("flag", Some("bool")),
                attribute(AUTOWIRE, &[positional(s("%app.flag%"))]),
            ),
            with(
                param("text", Some("string")),
                attribute(AUTOWIRE, &[named("value", s("plain"))]),
            ),
            with(
                param("list", Some("array")),
                attribute(AUTOWIRE, &[positional(Value::Array(list))]),
            ),
            with(
                param("name", None),
                attribute(AUTOWIRE, &[named("param", s("app.name"))]),
            ),
            with(
                param("escaped", Some("string")),
                attribute(AUTOWIRE, &[positional(s("@@escaped"))]),
            ),
        ],
    ));
    r.add_class(invokable(
        "App\\AutowireCallables",
        vec![with(
            param("send", Some("Closure")),
            attribute(
                AUTOWIRE_CALLABLE,
                &[named("service", s("mailer")), named("method", s("send"))],
            ),
        )],
    ));
    r.add_class(invokable(
        "App\\TargetCommand",
        vec![
            with(
                param("logger", Some(LOGGER)),
                attribute(TARGET, &[positional(s("request.logger"))]),
            ),
            with(
                param("other", Some(LOGGER)),
                attribute(TARGET, &[positional(s("simple"))]),
            ),
        ],
    ));
    r.add_class(invokable(
        "App\\InputOutput",
        vec![
            param(
                "input",
                Some("Symfony\\Component\\Console\\Input\\InputInterface"),
            ),
            param(
                "output",
                Some("Symfony\\Component\\Console\\Output\\OutputInterface"),
            ),
            param(
                "raw",
                Some("Symfony\\Component\\Console\\Input\\RawInputInterface"),
            ),
        ],
    ));
    r.add_class(
        ClassMetadata::class("App\\MultiMethod")
            .with_method(method("cmd1", vec![param("logger", Some(LOGGER))]))
            .with_method(method("cmd2", vec![param("mailer", Some(MAILER))]))
            .with_method(method("cmd3", vec![])),
    );
    let mut mailers = param("mailers", Some(MAILER));
    mailers.is_optional = true;
    mailers.is_variadic = true;
    r.add_class(invokable(
        "App\\Kinds",
        vec![
            param("name", Some("string")),
            param("union", Some("Psr\\Log\\LoggerInterface|App\\Mailer")),
            param("suit", Some("App\\Suit")),
            param("untyped", None),
            param("nullable", Some("?Psr\\Log\\LoggerInterface")),
            param("missing", Some("App\\Missing")),
            param("other", Some("Other\\Missing")),
            param("count", Some("int")).with_default(Value::Int(1)),
            param("optional", Some("?Psr\\Log\\LoggerInterface")).with_default(Value::Null),
            mailers,
        ],
    ));
    r.add_class(invokable(
        "App\\OnlyMissing",
        vec![param("missing", Some("App\\Missing"))],
    ));
    r.add_class(invokable(
        "App\\Bound",
        vec![
            param("logger", Some(LOGGER)),
            param("mailer", Some(MAILER)),
            param("name", Some("string")),
            param("audit", Some(LOGGER)),
            param("spare", Some("?App\\Mailer")),
        ],
    ));
    r.add_class(invokable(
        "App\\TargetBound",
        vec![
            with(
                param("logger", Some(LOGGER)),
                attribute(TARGET, &[positional(s("request.logger"))]),
            ),
            with(
                param("mailer", Some(MAILER)),
                attribute(TARGET, &[positional(s("plain"))]),
            ),
        ],
    ));
    Arc::new(r)
}

fn tag(entries: &[(&str, &str)]) -> PhpArray {
    entries.iter().map(|(k, v)| (Key::from(*k), s(v))).collect()
}

fn r(id: &str) -> Value {
    Value::from(Reference::new(id))
}

/// The recorder's `$command`.
fn command(
    c: &mut ContainerBuilder,
    class: &str,
    command_tags: &[PhpArray],
    argument_tags: &[PhpArray],
    autowired: bool,
) {
    c.register("console.argument_resolver.service", None)
        .unwrap()
        .add_argument(Value::Null);
    let d = c.register("test.command", Some(class)).unwrap();
    d.set_autowired(autowired);
    for t in command_tags {
        d.add_tag("console.command", t.clone());
    }
    for t in argument_tags {
        d.add_tag("console.command.service_arguments", t.clone());
    }
}

fn bindings(entries: Vec<(&str, Value)>) -> PhpArray {
    entries
        .into_iter()
        .map(|(k, v)| (Key::from(k), v))
        .collect()
}

/// Builds the case's container.
#[expect(clippy::too_many_lines, reason = "one arm per recorded case")]
fn setup(name: &str, c: &mut ContainerBuilder) {
    let cmd = [tag(&[("command", "test:command")])];
    let bare = [PhpArray::new()];
    match name {
        "no_resolver" => {
            c.register("test.command", Some("App\\ServiceArguments"))
                .unwrap()
                .add_tag("console.command", cmd[0].clone())
                .add_tag("console.command.service_arguments", PhpArray::new());
        }
        "no_commands" => {
            c.register("console.argument_resolver.service", None)
                .unwrap()
                .add_argument(Value::Null);
        }
        "service_arguments" => command(c, "App\\ServiceArguments", &cmd, &bare, true),
        "bare_tag_autowires" => command(c, "App\\ServiceArguments", &cmd, &bare, false),
        "not_autowired_manual_only" => command(
            c,
            "App\\Kinds",
            &cmd,
            &[tag(&[("argument", "nullable"), ("id", "my.logger")])],
            false,
        ),
        "manual_mapping" => command(
            c,
            "App\\ServiceArguments",
            &cmd,
            &[tag(&[("argument", "logger"), ("id", "my.logger")])],
            false,
        ),
        "manual_optional_nullable" => command(
            c,
            "App\\Kinds",
            &cmd,
            &[
                tag(&[("argument", "nullable"), ("id", "?my.logger")]),
                tag(&[("argument", "name"), ("id", "?name.service")]),
                tag(&[("argument", "optional"), ("id", "?opt")]),
            ],
            false,
        ),
        "manual_empty_optional_id" => command(
            c,
            "App\\ServiceArguments",
            &cmd,
            &[tag(&[("argument", "logger"), ("id", "?")])],
            true,
        ),
        "missing_id" => command(
            c,
            "App\\ServiceArguments",
            &cmd,
            &[tag(&[("argument", "logger")])],
            true,
        ),
        "missing_argument" => command(
            c,
            "App\\ServiceArguments",
            &cmd,
            &[tag(&[("id", "my.logger")])],
            true,
        ),
        "empty_argument" => command(
            c,
            "App\\ServiceArguments",
            &cmd,
            &[tag(&[("argument", ""), ("id", "x"), ("other", "é/")])],
            true,
        ),
        "autowire_services" => command(c, "App\\AutowireServices", &cmd, &bare, false),
        "autowire_values" => {
            c.set_parameter("app.flag", Value::Bool(true)).unwrap();
            c.set_parameter("app.name", s("Fabien")).unwrap();
            command(c, "App\\AutowireValues", &cmd, &bare, true);
        }
        "autowire_callable" => command(c, "App\\AutowireCallables", &cmd, &bare, true),
        "target" => command(c, "App\\TargetCommand", &cmd, &bare, true),
        "input_output" => command(c, "App\\InputOutput", &cmd, &bare, true),
        "multiple_methods" => command(
            c,
            "App\\MultiMethod",
            &[
                tag(&[("command", "test:cmd1"), ("method", "cmd1")]),
                tag(&[("command", "test:cmd2"), ("method", "cmd2")]),
                tag(&[("command", "test:cmd3"), ("method", "cmd3")]),
                tag(&[("command", "test:nope"), ("method", "nope")]),
                tag(&[("method", "cmd1")]),
                tag(&[("command", ""), ("method", "cmd2")]),
            ],
            &bare,
            true,
        ),
        "kinds" => command(c, "App\\Kinds", &cmd, &bare, true),
        "only_missing" => command(c, "App\\OnlyMissing", &cmd, &bare, true),
        "two_commands" => {
            command(c, "App\\ServiceArguments", &cmd, &bare, true);
            let d = c.register("second", Some("App\\MultiMethod")).unwrap();
            d.set_autowired(true)
                .add_tag(
                    "console.command",
                    tag(&[("command", "a:cmd2"), ("method", "cmd2")]),
                )
                .add_tag("console.command.service_arguments", PhpArray::new());
        }
        "bindings" => {
            command(c, "App\\Bound", &cmd, &bare, true);
            c.get_definition("test.command")
                .unwrap()
                .set_bindings(&bindings(vec![
                    ("$name", s("bob")),
                    ("App\\Mailer", r("mailer")),
                    ("Psr\\Log\\LoggerInterface $audit", r("audit.logger")),
                    ("$unused", s("x")),
                    ("?App\\Mailer $spare", r("spare")),
                ]));
        }
        "parent_bindings" => {
            c.register("console.argument_resolver.service", None)
                .unwrap()
                .add_argument(Value::Null);
            c.register("parent.command", Some("App\\Bound"))
                .unwrap()
                .set_abstract(true)
                .set_bindings(&bindings(vec![
                    ("$logger", r("parent.logger")),
                    ("$name", s("parent")),
                ]));
            let child = Definition::child("parent.command");
            child
                .set_autowired(true)
                .set_bindings(&bindings(vec![("$name", s("child"))]))
                .add_tag("console.command", cmd[0].clone())
                .add_tag("console.command.service_arguments", PhpArray::new());
            c.set_definition("test.command", child).unwrap();
        }
        "target_bindings" => {
            command(c, "App\\TargetBound", &cmd, &bare, true);
            c.get_definition("test.command")
                .unwrap()
                .set_bindings(&bindings(vec![
                    (
                        "Psr\\Log\\LoggerInterface $requestLogger",
                        r("request.logger"),
                    ),
                    ("App\\Mailer $mailer", r("mailer.by.name")),
                ]));
        }
        "class_parameter" => {
            c.set_parameter("command.class", s("App\\ServiceArguments"))
                .unwrap();
            command(c, "%command.class%", &cmd, &bare, true);
        }
        "child_class_from_parent" => {
            c.register("console.argument_resolver.service", None)
                .unwrap()
                .add_argument(Value::Null);
            c.register("parent.command", Some("App\\ServiceArguments"))
                .unwrap()
                .set_abstract(true);
            let child = Definition::child("parent.command");
            child
                .set_autowired(true)
                .add_tag("console.command", cmd[0].clone())
                .add_tag("console.command.service_arguments", PhpArray::new());
            c.set_definition("test.command", child).unwrap();
        }
        "missing_class" => command(c, "App\\Nope", &cmd, &bare, true),
        "no_command_tag" => command(c, "App\\ServiceArguments", &[], &bare, true),
        other => panic!("no setup for {other}"),
    }
}

/// The recorder's `$value`.
fn value(v: &Value) -> Json {
    if let Some(reference) = Reference::from_value(v) {
        return json!([
            "ref",
            reference.id(),
            reference.invalid_behavior().as_int(),
            reference.type_(),
            reference.name(),
            array(&reference.attributes().cloned().unwrap_or_default())
        ]);
    }
    if let Some(closure) = ServiceClosureArgument::from_value(v) {
        return json!(["closure", value(&closure.value())]);
    }
    if let Some(locator) = ServiceLocatorArgument::from_value(v) {
        return json!(["locator", array(&locator.values())]);
    }
    if let Some(d) = Definition::from_value(v) {
        return json!([
            "definition",
            d.class(),
            value(&d.factory()),
            array(&d.arguments()),
            array(&d.method_calls())
        ]);
    }
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
        Value::String(s) => json!(s.to_string_lossy()),
        Value::Array(a) => array(a),
        Value::Object(o) => json!(["object", o.class(), array(&o.properties())]),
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

/// The recorder's `$state`.
fn state(c: &ContainerBuilder) -> Json {
    let definitions: Vec<Json> = c
        .get_definitions()
        .iter()
        .filter(|(id, _)| *id != "service_container")
        .map(|(id, d)| {
            let bindings: Vec<Json> = d
                .bindings()
                .iter()
                .map(|(k, b)| {
                    let key = match k {
                        Key::Int(i) => json!(i),
                        Key::Str(s) => json!(s.to_string_lossy()),
                    };
                    let values = BoundArgument::from_value(b).unwrap().values();
                    let at = |i: i64| values.get(&Key::Int(i)).cloned().unwrap_or_default();
                    json!([key, value(&at(0)), value(&at(2))])
                })
                .collect();
            json!({
                "id": id,
                "class": d.class(),
                "factory": value(&d.factory()),
                "tags": array(&d.tags()),
                "arguments": array(&d.arguments()),
                "errors": d.errors(),
                "bindings": bindings,
            })
        })
        .collect();
    json!(definitions)
}

#[test]
fn locators_as_in_php() {
    let registry = registry();
    for case in data().as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let mut c = ContainerBuilder::new();
        c.set_resource_tracking(false);
        c.set_class_registry(registry.clone());
        setup(name, &mut c);
        let result: Result<()> = RegisterCommandArgumentLocatorsPass::new().process(&mut c);
        if let Err(e) = result {
            assert_eq!(
                case["error"],
                json!(format!("{}: {}", e.class(), e.message())),
                "{name}"
            );
        } else {
            assert!(
                case.get("error").is_none(),
                "{name}: PHP threw {}",
                case["error"]
            );
            let recorded = state(&c);
            let expected = case["definitions"].as_array().unwrap();
            let actual = recorded.as_array().unwrap();
            for (i, e) in expected.iter().enumerate() {
                assert_eq!(Some(e), actual.get(i), "{name}: definition {i}");
            }
            assert_eq!(expected.len(), actual.len(), "{name}: definition count");
        }
    }
}
