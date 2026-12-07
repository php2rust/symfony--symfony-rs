//! Replays `data/passes.json` (`oracle/recorders/framework_bundle_passes.php`,
//! `scripts/record.sh framework-bundle-passes`): each case builds the same
//! container as the recorder, runs `FrameworkBundle`'s passes (or compiles),
//! and compares the definitions, aliases, named parameters, compiler log
//! and deprecations, or the exception.
//!
//! The recorder's `App` classes and the framework and translation
//! interfaces they implement are in the class registry, which stands in
//! for PHP's autoloader.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::array::Key;
use php_value::{PhpArray, Value, php_array};
use serde_json::{Value as Json, json};
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, Pass, PassType, ResolveInstanceofConditionalsPass,
};
use symfony_dependency_injection::definition::DefinitionError;
use symfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, Reference, Result,
};
use symfony_framework_bundle::dependency_injection::VirtualRequestStackPass;
use symfony_framework_bundle::dependency_injection::compiler::{
    AddDebugLogProcessorPass, AssetsContextPass, DeprecateJsonStreamerValueTransformerTagPass,
    ErrorLoggerCompilerPass, ProfilerPass, RemoveUnusedSessionMarshallingHandlerPass,
    TEMPLATE_AWARE_DATA_COLLECTOR_INTERFACE, TestServiceContainerRealRefPass,
    TestServiceContainerWeakRefPass, TranslationLintCommandPass, TranslationUpdateCommandPass,
    UnusedTagsPass,
};

const DATA_COLLECTOR_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\DataCollector\\DataCollectorInterface";
const DATA_COLLECTOR: &str = "Symfony\\Component\\HttpKernel\\DataCollector\\DataCollector";
const ABSTRACT_DATA_COLLECTOR: &str =
    "Symfony\\Bundle\\FrameworkBundle\\DataCollector\\AbstractDataCollector";
const TRANSLATOR_INTERFACE: &str = "Symfony\\Contracts\\Translation\\TranslatorInterface";
const TRANSLATOR_BAG_INTERFACE: &str = "Symfony\\Component\\Translation\\TranslatorBagInterface";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";
const TEST_CONTAINER: &str = "Symfony\\Bundle\\FrameworkBundle\\Test\\TestContainer";

fn template(value: &str) -> MethodMetadata {
    MethodMetadata::public("getTemplate")
        .with_static(true)
        .with_returns(Value::from(value))
}

/// The recorder's autoloader: the classes its cases name.
fn registry() -> Arc<ClassRegistry> {
    let mut r = ClassRegistry::new();
    r.add_class(ClassMetadata::interface(DATA_COLLECTOR_INTERFACE));
    r.add_class(
        ClassMetadata::interface(TEMPLATE_AWARE_DATA_COLLECTOR_INTERFACE)
            .with_interfaces(&[DATA_COLLECTOR_INTERFACE]),
    );
    r.add_class(ClassMetadata::class(DATA_COLLECTOR).with_interfaces(&[DATA_COLLECTOR_INTERFACE]));
    r.add_class(
        ClassMetadata::class(ABSTRACT_DATA_COLLECTOR)
            .with_parent(DATA_COLLECTOR)
            .with_interfaces(&[TEMPLATE_AWARE_DATA_COLLECTOR_INTERFACE])
            .with_method(template("@WebProfiler/Profiler/collector.html.twig")),
    );
    r.add_class(
        ClassMetadata::class("App\\TemplateAwareCollector")
            .with_interfaces(&[TEMPLATE_AWARE_DATA_COLLECTOR_INTERFACE])
            .with_method(template("aware.html.twig")),
    );
    r.add_class(
        ClassMetadata::class("App\\AbstractCollector")
            .with_parent(ABSTRACT_DATA_COLLECTOR)
            .with_method(template("abstract.html.twig")),
    );
    r.add_class(ClassMetadata::class("App\\PlainCollector"));
    r.add_class(
        ClassMetadata::class("App\\WriterWithFormats")
            .with_method(MethodMetadata::public("getFormats")),
    );
    r.add_class(ClassMetadata::class("App\\WriterWithoutFormats"));
    r.add_class(ClassMetadata::interface(TRANSLATOR_INTERFACE));
    r.add_class(ClassMetadata::interface(TRANSLATOR_BAG_INTERFACE));
    r.add_class(
        ClassMetadata::class("App\\BagTranslator")
            .with_interfaces(&[TRANSLATOR_INTERFACE, TRANSLATOR_BAG_INTERFACE]),
    );
    r.add_class(
        ClassMetadata::class("App\\PlainTranslator").with_interfaces(&[TRANSLATOR_INTERFACE]),
    );
    Arc::new(r)
}

fn new_container() -> ContainerBuilder {
    let mut c = ContainerBuilder::new();
    c.set_class_registry(registry());
    c
}

fn reg(c: &mut ContainerBuilder, id: &str, class: Option<&str>) -> Definition {
    c.register(id, class).unwrap()
}

fn tag(d: &Definition, name: &str) {
    d.add_tag(name, PhpArray::new());
}

fn run(pass: impl CompilerPassInterface, c: &mut ContainerBuilder) -> Result<()> {
    let mut pass = pass;
    pass.process(c)
}

fn nulls(n: usize) -> PhpArray {
    PhpArray::list(std::iter::repeat_n(Value::Null, n))
}

/// The container passes of the `TestServiceContainer` cases.
fn add_test_container_passes(c: &mut ContainerBuilder) {
    c.add_compiler_pass(
        Pass::new(TestServiceContainerWeakRefPass::new()),
        PassType::BeforeRemoving,
        -32,
    )
    .unwrap();
    c.add_compiler_pass(
        Pass::new(TestServiceContainerRealRefPass::new()),
        PassType::AfterRemoving,
        0,
    )
    .unwrap();
}

fn private_services_locator(c: &mut ContainerBuilder) {
    reg(c, "test.private_services_locator", Some(SERVICE_LOCATOR))
        .set_public(true)
        .add_argument(Value::Array(PhpArray::new()));
}

#[expect(clippy::too_many_lines, reason = "one arm per recorded case")]
fn build(name: &str, c: &mut ContainerBuilder) -> Result<()> {
    match name {
        "unused_tags_typo" => {
            tag(&reg(c, "foo", None), "kenrel.event_subscriber");
            tag(&reg(c, "bar", None), "kenrel.event_subscriber");
            run(UnusedTagsPass::new(), c)
        }
        "unused_tags_mixed" => {
            let a = reg(c, "a", None);
            for t in [
                "kernel.event_listener",
                "my.custom_tag",
                "cache",
                "twig.extensions",
            ] {
                tag(&a, t);
            }
            let b = reg(c, "b", None);
            tag(&b, "my.custom_tags");
            tag(&b, "x");
            let d = reg(c, "c", None);
            for t in ["console.command", "workflows", ""] {
                tag(&d, t);
            }
            c.find_tagged_service_ids("my.custom_tag", false)?;
            run(UnusedTagsPass::new(), c)
        }
        "profiler_no_profiler" => {
            reg(c, "collector", None).add_tag("data_collector", php_array!["template" => "foo"]);
            run(ProfilerPass::new(), c)
        }
        "profiler_template_without_id" => {
            reg(c, "profiler", Some("ProfilerClass"));
            reg(c, "my_collector_service", None)
                .add_tag("data_collector", php_array!["template" => "foo"]);
            run(ProfilerPass::new(), c)
        }
        "profiler_priorities" => {
            reg(c, "profiler", Some("ProfilerClass"));
            let plain = Some("App\\PlainCollector");
            tag(&reg(c, "first", plain), "data_collector");
            reg(c, "high", plain).add_tag(
                "data_collector",
                php_array!["priority" => 10, "template" => "high.twig", "id" => "h"],
            );
            reg(c, "second", plain).add_tag("data_collector", php_array!["priority" => 0]);
            reg(c, "low", plain).add_tag(
                "data_collector",
                php_array!["priority" => -5, "template" => "low.twig", "id" => "l"],
            );
            reg(c, "twice", plain)
                .add_tag("data_collector", php_array!["priority" => 3])
                .add_tag("data_collector", php_array!["priority" => 100]);
            tag(
                &reg(c, "aware", Some("App\\TemplateAwareCollector")),
                "data_collector",
            );
            reg(c, "abstract", Some("App\\AbstractCollector")).add_tag(
                "data_collector",
                php_array!["id" => "abs", "priority" => 10],
            );
            reg(
                c,
                "aware_with_template",
                Some("App\\TemplateAwareCollector"),
            )
            .add_tag("data_collector", php_array!["template" => "own.twig"]);
            run(ProfilerPass::new(), c)
        }
        "profiler_autoconfigured" => {
            reg(c, "profiler", Some("ProfilerClass"));
            tag(
                &c.register_for_autoconfiguration(DATA_COLLECTOR_INTERFACE),
                "data_collector",
            );
            reg(c, "mydatacollector", Some("App\\AbstractCollector")).set_autoconfigured(true);
            run(ResolveInstanceofConditionalsPass::new(), c)?;
            run(ProfilerPass::new(), c)
        }
        "test_service_container_upstream" => {
            private_services_locator(c);
            add_test_container_passes(c);
            reg(c, "test.public_service", Some("stdClass"))
                .set_public(true)
                .add_argument(Reference::new("test.private_used_shared_service"))
                .add_argument(Reference::new("test.private_used_non_shared_service"))
                .add_argument(Reference::new("test.soon_private_service"));
            let private_tag = php_array!["package" => "foo/bar", "version" => "1.42"];
            reg(c, "test.soon_private_service", Some("stdClass"))
                .set_public(true)
                .add_tag("container.private", private_tag.clone());
            reg(c, "test.soon_private_service_decorated", Some("stdClass"))
                .set_public(true)
                .add_tag("container.private", private_tag);
            reg(c, "test.soon_private_service_decorator", Some("stdClass"))
                .set_decorated_service(
                    Some("test.soon_private_service_decorated"),
                    None,
                    0,
                    InvalidBehavior::Exception,
                )?
                .set_arguments(php_array!["test.soon_private_service_decorator.inner"]);
            reg(c, "test.private_used_shared_service", Some("stdClass"));
            reg(c, "test.private_unused_shared_service", Some("stdClass"));
            reg(c, "test.private_used_non_shared_service", Some("stdClass")).set_shared(false);
            reg(
                c,
                "test.private_unused_non_shared_service",
                Some("stdClass"),
            )
            .set_shared(false);
            reg(c, "kernel", Some("stdClass"));
            reg(c, "test.service_container", Some(TEST_CONTAINER))
                .set_public(true)
                .add_argument(Reference::new("kernel"))
                .add_argument("id")
                .add_argument(Value::Array(PhpArray::new()));
            c.compile(false)
        }
        "test_service_container_aliases" => {
            private_services_locator(c);
            add_test_container_passes(c);
            reg(c, "app.public", Some("stdClass"))
                .set_public(true)
                .add_argument(Reference::new("app.private_alias"))
                .add_argument(Reference::new("app.chain"))
                .add_argument(Reference::new(".hidden"));
            reg(c, "app.target", Some("stdClass"));
            reg(c, ".hidden", Some("stdClass"));
            reg(c, "app.abstract", Some("stdClass")).set_abstract(true);
            c.set_alias("app.private_alias", "app.target")?;
            c.set_alias("app.chain", "app.private_alias")?;
            c.set_alias("app.public_alias", "app.target")?
                .set_public(true);
            reg(c, "test.service_container", Some(TEST_CONTAINER))
                .set_public(true)
                .add_argument(Reference::new("app.public"))
                .add_argument("id")
                .add_argument(Value::Array(PhpArray::new()));
            c.compile(false)
        }
        "test_service_container_no_locator" => {
            reg(c, "a", Some("stdClass"));
            run(TestServiceContainerWeakRefPass::new(), c)?;
            run(TestServiceContainerRealRefPass::new(), c)
        }
        "test_service_container_weak_only" => {
            private_services_locator(c);
            reg(c, "private", Some("stdClass"));
            reg(c, "public", Some("stdClass")).set_public(true);
            reg(c, ".dot", Some("stdClass"));
            reg(c, "errored", Some("stdClass"))
                .add_error(DefinitionError::Text("broken".to_string()));
            tag(
                reg(c, "marked", Some("stdClass")).set_public(true),
                "container.private",
            );
            reg(c, "decorating", Some("stdClass")).add_tag(
                "container.decorator",
                php_array!["id" => "x", "inner" => "x.inner"],
            );
            c.set_alias("alias", "private")?;
            c.set_alias("alias_to_missing", "nothing")?;
            run(TestServiceContainerWeakRefPass::new(), c)
        }
        "assets_no_context" => run(AssetsContextPass::new(), c),
        "assets_no_router" | "assets_no_router_set" => {
            reg(c, "assets.context", None).set_arguments(nulls(3));
            let set = name == "assets_no_router_set";
            c.set_parameter(
                "asset.request_context.base_path",
                if set {
                    Value::from("/base")
                } else {
                    Value::Null
                },
            )?;
            c.set_parameter(
                "asset.request_context.secure",
                if set { Value::Bool(true) } else { Value::Null },
            )?;
            run(AssetsContextPass::new(), c)
        }
        "assets_router" | "assets_router_set" => {
            reg(c, "assets.context", None).set_arguments(PhpArray::list([
                Value::from(Reference::new("request_stack")),
                Value::from("%asset.request_context.base_path%"),
                Value::from("%asset.request_context.secure%"),
            ]));
            reg(c, "router.request_context", None);
            let set = name == "assets_router_set";
            c.set_parameter(
                "asset.request_context.base_path",
                if set { Value::from("") } else { Value::Null },
            )?;
            c.set_parameter(
                "asset.request_context.secure",
                if set { Value::Bool(false) } else { Value::Null },
            )?;
            run(AssetsContextPass::new(), c)
        }
        "assets_no_router_missing_parameter" => {
            reg(c, "assets.context", None).set_arguments(nulls(3));
            run(AssetsContextPass::new(), c)
        }
        "error_logger_monolog"
        | "error_logger_disabled"
        | "error_logger_no_php_channel"
        | "error_logger_no_monolog" => {
            let (php, deprecation, logger) = match name {
                "error_logger_monolog" => (
                    true,
                    true,
                    Value::from(Reference::with_behavior("logger", InvalidBehavior::Null)),
                ),
                "error_logger_disabled" => (true, true, Value::Null),
                "error_logger_no_php_channel" => {
                    (false, true, Value::from(Reference::new("logger")))
                }
                _ => (false, false, Value::from(Reference::new("logger"))),
            };
            if php {
                reg(c, "monolog.logger.php", None);
            }
            if deprecation {
                reg(c, "monolog.logger.deprecation", None);
            }
            reg(
                c,
                "debug.error_handler_configurator",
                Some("ErrorHandlerConfigurator"),
            )
            .set_arguments(PhpArray::list([
                logger,
                Value::Null,
                Value::Null,
                Value::Bool(true),
                Value::Bool(true),
                Value::Null,
            ]));
            run(ErrorLoggerCompilerPass::new(), c)
        }
        "error_logger_no_configurator" => {
            reg(c, "monolog.logger.php", None);
            run(ErrorLoggerCompilerPass::new(), c)
        }
        "debug_log_processor_all"
        | "debug_log_processor_no_profiler"
        | "debug_log_processor_no_prototype"
        | "debug_log_processor_no_processor" => {
            let ids: &[&str] = match name {
                "debug_log_processor_all" => &[
                    "profiler",
                    "monolog.logger_prototype",
                    "debug.log_processor",
                ],
                "debug_log_processor_no_profiler" => {
                    &["monolog.logger_prototype", "debug.log_processor"]
                }
                "debug_log_processor_no_prototype" => &["profiler", "debug.log_processor"],
                _ => &["profiler", "monolog.logger_prototype"],
            };
            for id in ids {
                reg(c, id, None);
            }
            run(AddDebugLogProcessorPass::new(), c)
        }
        "virtual_request_stack" | "virtual_request_stack_present" => {
            if name == "virtual_request_stack_present" {
                reg(c, ".virtual_request_stack", None);
            }
            reg(c, "debug.event_dispatcher", None).set_arguments(nulls(4));
            reg(c, "debug.log_processor", None).set_arguments(nulls(1));
            run(VirtualRequestStackPass::new(), c)
        }
        "virtual_request_stack_alias" => {
            reg(c, "stack", None);
            c.set_alias(".virtual_request_stack", "stack")?;
            reg(c, "debug.log_processor", None).set_arguments(nulls(1));
            run(VirtualRequestStackPass::new(), c)
        }
        "virtual_request_stack_missing_argument" => {
            reg(c, "debug.event_dispatcher", None).set_arguments(nulls(1));
            run(VirtualRequestStackPass::new(), c)
        }
        "session_marshalling_unused" | "session_marshalling_decorated" => {
            reg(c, "session.marshalling_handler", None);
            reg(c, "session.marshaller", None);
            if name == "session_marshalling_decorated" {
                reg(c, "my.marshaller", None).set_decorated_service(
                    Some("session.marshaller"),
                    None,
                    0,
                    InvalidBehavior::Exception,
                )?;
            }
            run(RemoveUnusedSessionMarshallingHandlerPass::new(), c)
        }
        "translation_update_with_formats"
        | "translation_update_without_formats"
        | "translation_update_parameter_class" => {
            let class = match name {
                "translation_update_with_formats" => "App\\WriterWithFormats",
                "translation_update_without_formats" => "App\\WriterWithoutFormats",
                _ => "%writer.class%",
            };
            c.set_parameter("writer.class", "App\\WriterWithFormats")?;
            reg(c, "console.command.translation_extract", None);
            reg(c, "translation.writer", Some(class));
            run(TranslationUpdateCommandPass::new(), c)
        }
        "translation_update_no_command" => run(TranslationUpdateCommandPass::new(), c),
        "translation_update_no_writer" => {
            reg(c, "console.command.translation_extract", None);
            run(TranslationUpdateCommandPass::new(), c)
        }
        "translation_lint_bag" | "translation_lint_plain" | "translation_lint_parameter_class" => {
            let class = match name {
                "translation_lint_bag" => "App\\BagTranslator",
                "translation_lint_plain" => "App\\PlainTranslator",
                _ => "%translator.class%",
            };
            c.set_parameter("translator.class", "App\\PlainTranslator")?;
            reg(c, "console.command.translation_lint", None);
            reg(c, "translator.default", Some(class));
            c.set_alias("translator", "translator.default")?;
            run(TranslationLintCommandPass::new(), c)
        }
        "translation_lint_no_translator" => {
            reg(c, "console.command.translation_lint", None);
            run(TranslationLintCommandPass::new(), c)
        }
        "json_streamer_tags" => {
            reg(c, "json_streamer.stream_writer", None).set_arguments(nulls(1));
            tag(
                &reg(c, "deprecated_tag_service", None),
                "json_streamer.value_transformer",
            );
            let both = reg(c, "deprecated_and_new_tag_service", None);
            tag(&both, "json_streamer.value_transformer");
            tag(&both, "json_streamer.property_value_transformer");
            reg(c, "second_deprecated", None).add_tag(
                "json_streamer.value_transformer",
                php_array!["priority" => 3],
            );
            run(DeprecateJsonStreamerValueTransformerTagPass::new(), c)
        }
        "json_streamer_abstract" => {
            reg(c, "json_streamer.stream_writer", None).set_arguments(nulls(1));
            tag(
                &reg(c, "deprecated_tag_service", None),
                "json_streamer.value_transformer",
            );
            tag(
                reg(c, "abstract_service", None).set_abstract(true),
                "json_streamer.value_transformer",
            );
            run(DeprecateJsonStreamerValueTransformerTagPass::new(), c)
        }
        "json_streamer_no_writer" => {
            tag(
                &reg(c, "deprecated_tag_service", None),
                "json_streamer.value_transformer",
            );
            run(DeprecateJsonStreamerValueTransformerTagPass::new(), c)
        }
        other => panic!("unknown case {other}"),
    }
}

/// The recorder's `$value`.
fn value(v: &Value) -> Json {
    if let Some(reference) = Reference::from_value(v) {
        return json!(["ref", reference.id(), reference.invalid_behavior().as_int()]);
    }
    if let Some(definition) = Definition::from_value(v) {
        return json!(["def", definition.class(), value(&definition.factory())]);
    }
    if let Some(closure) = ServiceClosureArgument::from_value(v) {
        return json!(["closure", value(&closure.value())]);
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

fn dump(c: &mut ContainerBuilder, parameters: &[String]) -> Json {
    let definitions: Vec<Json> = c
        .get_definitions()
        .iter()
        .filter(|(id, _)| *id != "service_container")
        .map(|(id, d)| {
            json!({
                "id": id,
                "class": d.class(),
                "public": d.is_public(),
                "shared": d.is_shared(),
                "arguments": array(&d.arguments()),
                "tags": array(&d.tags()),
                "calls": array(&d.method_calls()),
                "configurator": value(&d.configurator()),
                "factory": value(&d.factory()),
            })
        })
        .collect();
    let aliases: Vec<Json> = c
        .get_aliases()
        .iter()
        .map(|(id, a)| json!([id, a.id()]))
        .collect();
    let values: serde_json::Map<String, Json> = parameters
        .iter()
        .map(|name| {
            let v = if c.has_parameter(name) {
                value(&c.get_parameter(name).unwrap())
            } else {
                json!(["missing"])
            };
            (name.clone(), v)
        })
        .collect();
    let values = if values.is_empty() {
        json!([])
    } else {
        Json::Object(values)
    };
    json!({
        "definitions": definitions,
        "aliases": aliases,
        "parameters": values,
        "log": c.get_compiler().get_log(),
    })
}

#[test]
fn passes_as_in_php() {
    let data: Json = serde_json::from_str(include_str!("data/passes.json")).unwrap();
    let cases = data.as_array().unwrap();
    assert_eq!(43, cases.len());
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let parameters: Vec<String> = case["parameters"]
            .as_object()
            .map_or_default(|o| o.keys().cloned().collect());
        let mut c = new_container();
        let (result, deprecations) = symfony_deprecation_contracts::collect(|| build(name, &mut c));
        let mut out = match result {
            Ok(()) => dump(&mut c, &parameters),
            Err(e) => json!({ "error": format!("{}: {}", e.class(), e.message()) }),
        };
        out["deprecations"] = json!(
            deprecations
                .iter()
                .map(|d| String::from_utf8_lossy(&d.message).into_owned())
                .collect::<Vec<_>>()
        );
        out["name"] = json!(name);
        assert_eq!(*case, out, "{name}");
    }
}
