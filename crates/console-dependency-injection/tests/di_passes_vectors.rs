//! Replays `data/di_passes.json` (`oracle/recorders/console_di.php`,
//! `scripts/record.sh console-di`): `AddConsoleCommandPass`,
//! `ConsoleArgumentValueResolverPass` and
//! `RemoveEmptyCommandArgumentLocatorsPass` run on the recorder's
//! containers, compared definition by definition (class, public flag,
//! factory, tags, arguments, method calls), with the aliases, the
//! parameters the pass sets, the compiler log, or the exception.
//!
//! The recorder's fixture classes are class metadata here, their
//! `#[AsCommand]` attributes the metadata's attribute arguments.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_console_dependency_injection::{
    AddConsoleCommandPass, ConsoleArgumentValueResolverPass, RemoveEmptyCommandArgumentLocatorsPass,
};
use serde_json::{Value as Json, json};
use symfony_console::completion::suggestion::Suggestion;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input_option::{
    DEPRECATED, HIDDEN, InputOption, Shortcut, VALUE_IS_ARRAY, VALUE_NEGATABLE, VALUE_NONE,
    VALUE_OPTIONAL, VALUE_REQUIRED,
};
use symfony_dependency_injection::argument::{
    IteratorArgument, ServiceClosureArgument, ServiceLocatorArgument,
};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, Visibility,
};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::definition::Definition;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

const AS_COMMAND: &str = "Symfony\\Component\\Console\\Attribute\\AsCommand";
const COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";

fn data() -> Json {
    serde_json::from_str(include_str!("data/di_passes.json")).unwrap()
}

fn s(v: &str) -> Value {
    Value::from(v)
}

fn as_command(arguments: &[(&str, Value)]) -> AttributeMetadata {
    let mut array = PhpArray::new();
    for (name, value) in arguments {
        array.insert(Key::from(*name), value.clone());
    }
    AttributeMetadata {
        class: AS_COMMAND.to_string(),
        arguments: array,
    }
}

/// The options of `GroupedCommands`.
fn group_options() -> Value {
    let option = |name: &str,
                  shortcut: Shortcut<'_>,
                  mode: i64,
                  description: &str,
                  default: Value,
                  suggested: Vec<Value>| {
        Value::new_object(
            InputOption::new(
                name,
                shortcut,
                Some(mode),
                description,
                default,
                SuggestedValues::list(suggested),
            )
            .unwrap(),
        )
    };
    Value::Array(PhpArray::list([
        option(
            "context",
            Shortcut::One("c"),
            VALUE_REQUIRED,
            "The context",
            s("default"),
            vec![s("a"), Value::new_object(Suggestion::new("b", "B"))],
        ),
        option(
            "list",
            Shortcut::None,
            VALUE_OPTIONAL | VALUE_IS_ARRAY,
            "",
            list(&["x"]),
            Vec::new(),
        ),
        option(
            "ansi",
            Shortcut::None,
            VALUE_NEGATABLE | HIDDEN,
            "",
            Value::Bool(false),
            Vec::new(),
        ),
        option(
            "old",
            Shortcut::One("o|O"),
            VALUE_NONE | DEPRECATED,
            "Old",
            Value::Null,
            Vec::new(),
        ),
    ]))
}

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| s(v))))
}

fn command_class(name: &str, attribute: Option<AttributeMetadata>) -> ClassMetadata {
    let mut class = ClassMetadata::class(name).with_parent(COMMAND);
    class.attributes = attribute.into_iter().collect();
    class
}

fn plain_class(name: &str, attribute: Option<AttributeMetadata>) -> ClassMetadata {
    let mut class = ClassMetadata::class(name);
    class.attributes = attribute.into_iter().collect();
    class
}

fn method(name: &str, attribute: Option<AttributeMetadata>) -> MethodMetadata {
    let mut method = MethodMetadata::public(name);
    method.attributes = attribute.into_iter().collect();
    method
}

/// The recorder's fixture classes.
#[expect(clippy::too_many_lines, reason = "one class per fixture")]
fn registry() -> Arc<ClassRegistry> {
    let mut r = ClassRegistry::new();
    php2rs_rustfony_console_dependency_injection::register_classes(&mut r);
    r.add_class(ClassMetadata::class("SplObjectStorage"));
    r.add_class(command_class("MyCommand", None));
    r.add_class(command_class(
        "NamedCommand",
        Some(as_command(&[("name", s("default"))])),
    ));
    r.add_class(command_class(
        "EscapedDefaultsFromPhpCommand",
        Some(as_command(&[
            ("name", s("%cmd%|%cmdalias%")),
            ("description", s("Creates a 80% discount")),
            ("help", s("The %command.name% help content.")),
        ])),
    ));
    r.add_class(command_class(
        "DescribedCommand",
        Some(as_command(&[
            ("name", s("|cmdname|cmdalias")),
            ("description", s("Just testing")),
        ])),
    ));
    r.add_class(
        plain_class(
            "InvokableCommand",
            Some(as_command(&[
                ("name", s("invokable")),
                ("description", s("Just testing")),
                ("help", s("The %command.name% help content.")),
            ])),
        )
        .with_method(method("__invoke", None)),
    );
    r.add_class(command_class(
        "CommandWithUsages",
        Some(as_command(&[
            ("name", s("with-usages")),
            ("description", s("Just testing")),
            ("usages", list(&["usage1"])),
        ])),
    ));
    r.add_class(
        plain_class(
            "InvokableCommandWithUsages",
            Some(as_command(&[
                ("name", s("invokable-usages")),
                ("description", s("Just testing")),
                ("help", s("The %command.name% help content.")),
                ("usages", list(&["usage1", "usage2"])),
            ])),
        )
        .with_method(method("__invoke", None)),
    );
    r.add_class(
        plain_class(
            "DescriptionWithPercentageSignsCommand",
            Some(as_command(&[
                ("name", s("description-percentage-signs")),
                ("description", s("Just testing %percentage-signs%")),
            ])),
        )
        .with_method(method("__invoke", None)),
    );
    r.add_class(
        plain_class(
            "GroupedCommands",
            Some(as_command(&[
                ("name", s("group")),
                ("description", s("A group without code of its own")),
                ("options", group_options()),
            ])),
        )
        .with_method(method(
            "one",
            Some(as_command(&[
                ("name", s("one")),
                ("aliases", list(&["1"])),
                ("hidden", Value::Bool(true)),
            ])),
        ))
        .with_method(method(
            "two",
            Some(as_command(&[
                ("name", s("sub:two")),
                ("description", s("Sub two")),
            ])),
        ))
        .with_method(method("three", None)),
    );
    r.add_class(
        plain_class(
            "HiddenGroupCommands",
            Some(as_command(&[
                ("name", s("hidden-group")),
                ("hidden", Value::Bool(true)),
            ])),
        )
        .with_method(method("one", Some(as_command(&[("name", s("one"))]))))
        .with_method(method(
            "two",
            Some(as_command(&[
                ("name", s("two")),
                ("hidden", Value::Bool(true)),
            ])),
        )),
    );
    r.add_class(
        plain_class(
            "AttributeOnBothCommand",
            Some(as_command(&[("name", s("both"))])),
        )
        .with_method(method(
            "__invoke",
            Some(as_command(&[("name", s("both-invoke"))])),
        )),
    );
    r.add_class(
        plain_class(
            "RepeatedPrefixCommands",
            Some(as_command(&[("name", s("group"))])),
        )
        .with_method(method("one", Some(as_command(&[("name", s("group:one"))])))),
    );
    r.add_class(
        plain_class(
            "MethodBasedTestCommand",
            Some(as_command(&[("name", s("app:cmd0"))])),
        )
        .with_method(method("__invoke", None))
        .with_method(method("cmd1", Some(as_command(&[("name", s("cmd1"))]))))
        .with_method(method("cmd2", Some(as_command(&[("name", s("cmd2"))])))),
    );
    r.add_class(
        plain_class("MethodsWithoutAttributes", None)
            .with_method(method("run", None))
            .with_method(method("hidden", None).with_visibility(Visibility::Private))
            .with_method(method("statik", None).with_static(true)),
    );
    r.add_class(
        plain_class(
            "InvokeOnly",
            Some(as_command(&[("name", s("invoke-attr"))])),
        )
        .with_method(method("__invoke", None)),
    );
    r.add_class(plain_class("InvokeAttributeOnly", None).with_method(method(
        "__invoke",
        Some(as_command(&[
            ("name", s("on-invoke")),
            ("description", s("From __invoke")),
            ("usages", list(&["u1"])),
        ])),
    )));
    Arc::new(r)
}

/// The recorder's `$command`: a service named after its class, with
/// these `console.command` tags.
fn command(c: &mut ContainerBuilder, class: &str, tags: &[PhpArray]) {
    let d = c.register(class, Some(class)).unwrap();
    for tag in tags {
        d.add_tag("console.command", tag.clone());
    }
}

fn tag(pairs: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (k, v) in pairs {
        array.insert(Key::from(*k), v.clone());
    }
    array
}

/// The recorder's `$resolvers`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the recorder's closure parameters"
)]
fn resolvers(
    c: &mut ContainerBuilder,
    debug: bool,
    stopwatch: bool,
    services: &[(&str, PhpArray)],
    targeted: &[(&str, PhpArray)],
) {
    c.set_parameter("kernel.debug", Value::Bool(debug)).unwrap();
    if stopwatch {
        c.register(
            "debug.stopwatch",
            Some("Symfony\\Component\\Stopwatch\\Stopwatch"),
        )
        .unwrap();
    }
    c.register(
        "console.argument_resolver",
        Some("Symfony\\Component\\Console\\ArgumentResolver\\ArgumentResolver"),
    )
    .unwrap()
    .set_arguments(PhpArray::list([Value::Array(PhpArray::new()), Value::Null]));
    for (id, tag) in services {
        c.register(id, None)
            .unwrap()
            .add_tag("console.argument_value_resolver", tag.clone());
    }
    for (id, tag) in targeted {
        c.get_definition(id)
            .unwrap()
            .add_tag("console.targeted_value_resolver", tag.clone());
    }
}

fn prioritized() -> Vec<(&'static str, PhpArray)> {
    vec![
        ("n3", PhpArray::new()),
        ("n1", php_array!["priority" => 200]),
        ("n2", php_array!["priority" => 100]),
    ]
}

/// The recorder's `$locators`.
fn locators(c: &mut ContainerBuilder, factory: bool, commands: &[(&str, PhpArray)]) {
    let mut map = PhpArray::new();
    for (name, services) in commands {
        let mut id = format!("locator.{name}");
        c.register(&id, Some(SERVICE_LOCATOR))
            .unwrap()
            .set_arguments(PhpArray::list([Value::Array(services.clone())]));
        if factory {
            c.register(&format!("{id}.wrapper"), Some(SERVICE_LOCATOR))
                .unwrap()
                .set_factory(Value::Array(PhpArray::list([
                    Value::from(Reference::new(id.as_str())),
                    s("getInstance"),
                ])));
            id.push_str(".wrapper");
        }
        map.insert(
            Key::from(*name),
            ServiceClosureArgument::new(Value::from(Reference::new(id.as_str()))).to_value(),
        );
    }
    c.register("command_locator", Some(SERVICE_LOCATOR))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Array(map)]));
    let mut id = "command_locator".to_string();
    if factory {
        c.register("command_locator.wrapper", Some(SERVICE_LOCATOR))
            .unwrap()
            .set_factory(Value::Array(PhpArray::list([
                Value::from(Reference::new(id.as_str())),
                s("getInstance"),
            ])));
        id = "command_locator.wrapper".to_string();
    }
    c.register("console.argument_resolver.service", Some("stdClass"))
        .unwrap()
        .set_arguments(PhpArray::list([Value::from(Reference::new(id))]));
}

fn r(id: &str) -> Value {
    Value::from(Reference::new(id))
}

/// Builds the case's container; gives the pass to run.
#[expect(clippy::too_many_lines, reason = "one arm per recorded case")]
fn setup(name: &str, c: &mut ContainerBuilder) -> Box<dyn CompilerPassInterface> {
    let acp: Box<dyn CompilerPassInterface> = Box::new(AddConsoleCommandPass::new());
    let empty = PhpArray::new();
    let method = |m: &str| tag(&[("method", s(m))]);
    match name {
        "public_parameter_class" | "private_parameter_class" => {
            c.set_parameter("my-command.class", s("MyCommand")).unwrap();
            let d = c
                .register("my-command", Some("%my-command.class%"))
                .unwrap();
            if name == "public_parameter_class" {
                d.set_public(true);
            }
            d.add_tag("console.command", PhpArray::new());
        }
        "container_private_tag" => {
            c.register("my-command", Some("MyCommand"))
                .unwrap()
                .set_public(true)
                .add_tag("console.command", PhpArray::new())
                .add_tag(
                    "container.private",
                    php_array!["package" => "p", "version" => "1"],
                );
        }
        "lazy_commands" => {
            c.register("my-command", Some("MyCommand"))
                .unwrap()
                .add_tag("console.command", php_array!["command" => "my:command"])
                .add_tag("console.command", php_array!["command" => "my:alias"]);
        }
        "default_name" => command(c, "NamedCommand", &[empty]),
        "tag_name_over_default" => {
            command(c, "NamedCommand", &[php_array!["command" => "new-name"]]);
        }
        "default_description" => command(c, "DescribedCommand", &[empty]),
        "escapes_defaults" => command(c, "EscapedDefaultsFromPhpCommand", &[empty]),
        "abstract_not_checked" => {
            c.register("my-command", Some("MyCommand"))
                .unwrap()
                .set_abstract(true)
                .add_tag("console.command", PhpArray::new());
        }
        "missing_class" => {
            c.register("my-command", Some("Missing\\Command"))
                .unwrap()
                .add_tag("console.command", PhpArray::new());
        }
        "not_a_command" => {
            c.register("my-command", Some("SplObjectStorage"))
                .unwrap()
                .add_tag("console.command", PhpArray::new());
        }
        "private_same_command" => {
            for id in ["my-command1", "my-command2"] {
                c.register(id, Some("MyCommand"))
                    .unwrap()
                    .add_tag("console.command", PhpArray::new());
            }
        }
        "multi_command_same_class" => command(
            c,
            "MethodBasedTestCommand",
            &[empty, method("cmd1"), method("cmd2")],
        ),
        "prefixes_method_commands" => command(
            c,
            "GroupedCommands",
            &[
                empty,
                method("one"),
                method("two"),
                tag(&[("method", s("three")), ("command", s("tagged|t"))]),
            ],
        ),
        "hidden_group" => command(
            c,
            "HiddenGroupCommands",
            &[empty, method("one"), method("two")],
        ),
        "attribute_on_both" => command(c, "AttributeOnBothCommand", &[empty, method("__invoke")]),
        "repeated_prefix" => command(c, "RepeatedPrefixCommands", &[empty, method("one")]),
        "child_with_class" => {
            c.register("my-parent-command", None)
                .unwrap()
                .set_abstract(true);
            let child = Definition::child("my-parent-command");
            child
                .set_class(Some("MyCommand"))
                .set_public(true)
                .add_tag("console.command", PhpArray::new());
            c.set_definition("my-child-command", child).unwrap();
        }
        "invokable" => {
            c.register("invokable_command", Some("InvokableCommand"))
                .unwrap()
                .add_tag(
                    "console.command",
                    tag(&[
                        ("command", s("invokable")),
                        ("description", s("The command description")),
                        ("usages", list(&["usage1", "usage2"])),
                        ("help", s("The %command.name% command help content.")),
                    ]),
                );
        }
        "invokable_attribute_usages" => {
            c.register("invokable_command", Some("InvokableCommandWithUsages"))
                .unwrap()
                .add_tag(
                    "console.command",
                    php_array!["command" => "invokable-usages", "description" => "Just testing"],
                );
        }
        "subclass_usages_once" => {
            c.register("command_with_usages", Some("CommandWithUsages"))
                .unwrap()
                .add_tag(
                    "console.command",
                    php_array!["command" => "with-usages", "description" => "Just testing"],
                );
        }
        "description_percent" => command(c, "DescriptionWithPercentageSignsCommand", &[empty]),
        "method_on_subclass" => command(
            c,
            "MyCommand",
            &[php_array!["method" => "run", "command" => "x"]],
        ),
        "missing_method" => command(
            c,
            "MethodsWithoutAttributes",
            &[php_array!["method" => "nope", "command" => "x"]],
        ),
        "missing_invoke" => command(
            c,
            "MethodsWithoutAttributes",
            &[php_array!["command" => "x"]],
        ),
        "private_method" => command(
            c,
            "MethodsWithoutAttributes",
            &[php_array!["method" => "hidden", "command" => "x"]],
        ),
        "static_method" => command(
            c,
            "MethodsWithoutAttributes",
            &[php_array!["method" => "statik", "command" => "x"]],
        ),
        "method_without_name" => command(c, "MethodsWithoutAttributes", &[method("run")]),
        "method_with_tag_name" => command(
            c,
            "MethodsWithoutAttributes",
            &[tag(&[
                ("method", s("run")),
                ("command", s("run|r")),
                ("description", s("50%")),
                ("help", s("h%")),
                ("usages", list(&["a", "b"])),
            ])],
        ),
        "invoke_only" => command(c, "InvokeOnly", &[empty]),
        "invoke_attribute_only" => command(c, "InvokeAttributeOnly", &[empty]),
        "later_tags" => command(
            c,
            "MyCommand",
            &[
                php_array!["command" => "a"],
                php_array!["command" => "b", "description" => "from b", "help" => "help b"],
                tag(&[("description", s("from c")), ("usages", list(&["u"]))]),
                php_array!["command" => "c"],
            ],
        ),
        "hidden_tag_name" => command(c, "MyCommand", &[php_array!["command" => "|hidden|h"]]),
        "empty_tag_name" => command(c, "NamedCommand", &[php_array!["command" => ""]]),
        "two_services" => {
            c.register("b", Some("NamedCommand"))
                .unwrap()
                .add_tag("console.command", PhpArray::new());
            c.register("a", Some("DescribedCommand"))
                .unwrap()
                .add_tag("console.command", PhpArray::new());
            c.register("m", Some("MyCommand"))
                .unwrap()
                .set_public(true)
                .add_tag("console.command", PhpArray::new());
        }
        "no_commands" => {}
        "resolvers_no_definition" => {
            c.register("n1", None)
                .unwrap()
                .add_tag("console.argument_value_resolver", PhpArray::new());
            return Box::new(ConsoleArgumentValueResolverPass::new());
        }
        "resolvers_by_priority" => {
            resolvers(c, false, false, &prioritized(), &[]);
            return Box::new(ConsoleArgumentValueResolverPass::new());
        }
        "resolvers_debug_without_stopwatch" => {
            resolvers(c, true, false, &prioritized(), &[]);
            return Box::new(ConsoleArgumentValueResolverPass::new());
        }
        "resolvers_debug_with_stopwatch" => {
            resolvers(c, true, true, &prioritized(), &[]);
            return Box::new(ConsoleArgumentValueResolverPass::new());
        }
        "resolvers_named_and_targeted" => {
            resolvers(
                c,
                true,
                true,
                &[
                    ("a", php_array!["name" => "alpha"]),
                    ("b", PhpArray::new()),
                    ("t", php_array!["name" => "tee", "priority" => 5]),
                ],
                &[("t", php_array!["name" => "tee"])],
            );
            return Box::new(ConsoleArgumentValueResolverPass::new());
        }
        "resolvers_targeted_only" => {
            c.set_parameter("kernel.debug", Value::Bool(false)).unwrap();
            c.register("console.argument_resolver", None)
                .unwrap()
                .set_arguments(PhpArray::list([Value::Array(PhpArray::new())]));
            c.register("x", None).unwrap().add_tag(
                "console.targeted_value_resolver",
                php_array!["name" => "ex"],
            );
            c.register("y", None)
                .unwrap()
                .add_tag("console.targeted_value_resolver", PhpArray::new());
            return Box::new(ConsoleArgumentValueResolverPass::new());
        }
        "remove_no_resolver" => return Box::new(RemoveEmptyCommandArgumentLocatorsPass::new()),
        "remove_null_argument" => {
            c.register("console.argument_resolver.service", None)
                .unwrap()
                .add_argument(Value::Null);
            return Box::new(RemoveEmptyCommandArgumentLocatorsPass::new());
        }
        "remove_empty" => {
            locators(
                c,
                false,
                &[
                    ("empty:command", PhpArray::new()),
                    (
                        "non-empty:command",
                        PhpArray::from_iter([(Key::from("service"), r("some.service"))]),
                    ),
                ],
            );
            return Box::new(RemoveEmptyCommandArgumentLocatorsPass::new());
        }
        "remove_with_factory" => {
            locators(
                c,
                true,
                &[
                    ("empty:command", PhpArray::new()),
                    (
                        "kept",
                        PhpArray::from_iter([(Key::from("logger"), r("logger"))]),
                    ),
                ],
            );
            return Box::new(RemoveEmptyCommandArgumentLocatorsPass::new());
        }
        other => panic!("no setup for {other}"),
    }
    acp
}

/// The recorder's `$value`.
fn value(v: &Value) -> Json {
    if let Some(reference) = Reference::from_value(v) {
        return json!([
            "ref",
            reference.id(),
            reference.invalid_behavior().as_int(),
            reference.type_(),
            reference.name()
        ]);
    }
    if let Some(closure) = ServiceClosureArgument::from_value(v) {
        return json!(["closure", value(&closure.value())]);
    }
    if let Some(locator) = ServiceLocatorArgument::from_value(v) {
        return json!(["locator", array(&locator.values())]);
    }
    if let Some(iterator) = IteratorArgument::from_value(v) {
        return json!(["iterator", array(&iterator.values())]);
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
fn state(c: &mut ContainerBuilder, parameters: &[&str]) -> serde_json::Map<String, Json> {
    let definitions: Vec<Json> = c
        .get_definitions()
        .iter()
        .filter(|(id, _)| *id != "service_container")
        .map(|(id, d)| {
            json!({
                "id": id,
                "class": d.class(),
                "public": d.is_public(),
                "factory": value(&d.factory()),
                "tags": array(&d.tags()),
                "arguments": array(&d.arguments()),
                "calls": array(&d.method_calls()),
            })
        })
        .collect();
    let aliases: Vec<Json> = c
        .get_aliases()
        .iter()
        .map(|(id, a)| json!([id, a.id(), a.is_public()]))
        .collect();
    let mut params = serde_json::Map::new();
    for name in parameters {
        let recorded = if c.has_parameter(name) {
            value(&c.get_parameter(name).unwrap())
        } else {
            json!("unset")
        };
        params.insert((*name).to_string(), recorded);
    }
    let params = if params.is_empty() {
        json!([])
    } else {
        Json::Object(params)
    };
    let log = c.get_compiler().get_log().to_vec();
    let mut record = serde_json::Map::new();
    record.insert("definitions".into(), json!(definitions));
    record.insert("aliases".into(), json!(aliases));
    record.insert("parameters".into(), params);
    record.insert("log".into(), json!(log));
    record
}

#[test]
fn passes_as_in_php() {
    let registry = registry();
    for case in data().as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let mut c = ContainerBuilder::new();
        c.set_resource_tracking(false);
        c.set_class_registry(registry.clone());
        let mut pass = setup(name, &mut c);
        let parameters: &[&str] = if pass.class() == AddConsoleCommandPass::CLASS {
            &["console.command.ids"]
        } else {
            &[]
        };
        let result: Result<()> = pass.process(&mut c);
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
            for (key, recorded) in state(&mut c, parameters) {
                assert_eq!(case[&key], recorded, "{name}: {key}");
            }
        }
    }
}
