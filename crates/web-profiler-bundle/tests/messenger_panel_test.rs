//! Port of Symfony\Bundle\WebProfilerBundle\Tests\Resources\MessengerPanelTest.php.
//!
//! The panel is the compiled `@WebProfiler/Collector/messenger.html.twig`
//! ([`ViewsLoader`]), rendered with `strict_variables`; the collector is
//! the one read back from its serialized data, as the profiler stores it.
//!
//! The port knows the caller of `dispatch()` from the compiler
//! (`#[track_caller]`): the file relative to the workspace, and never no
//! file. So the tests write the caller they need into the stored data:
//! this file's whole path, and the `null` file and line that PHP finds
//! when `array_map()` calls `array_map()`.
//!
//! Upstream: symfony/web-profiler-bundle Tests/Resources/MessengerPanelTest.php

#![expect(
    clippy::disallowed_types,
    reason = "Twig environments and extensions are Rc"
)]

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dom_crawler::{Crawler, CrawlerInput};
use symfony_error_handler::FileLinkFormatter;
use symfony_http_kernel::data_collector::LateDataCollectorInterface;
use symfony_http_kernel::profiler::ProfiledCollector;
use symfony_http_kernel::profiler::collector::collector as shared_collector;
use symfony_messenger::data_collector::MessengerDataCollector;
use symfony_messenger::{MessageBus, MessageBusInterface, TraceableMessageBus};
use symfony_var_dumper::Data;
use symfony_var_dumper::caster::class_stub;
use symfony_var_dumper::cloner::abstract_cloner::ClonerInterface;
use symfony_var_dumper::cloner::var_cloner::VarCloner;
use symfony_web_profiler_bundle::controller::profiler_controller::collector_value;
use symfony_web_profiler_bundle::profiler::CodeExtension;
use symfony_web_profiler_bundle::profiler::code_extension::FileLinkFormat;
use symfony_web_profiler_bundle::twig::web_profiler_extension::WebProfilerExtension;
use symfony_web_profiler_bundle::views::ViewsLoader;
use twig::{Environment, EnvironmentOptions};

/// `__FILE__`.
const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/messenger_panel_test.rs");

/// `new TraceableMessageBus(new MessageBus())`, with one dispatched
/// `\stdClass`.
pub fn dispatched() -> Arc<TraceableMessageBus> {
    let bus = Arc::new(TraceableMessageBus::new(
        Arc::new(MessageBus::new(Vec::new())),
        None,
    ));
    let Value::Object(message) = StdClass::object(PhpArray::new()) else {
        panic!("not an object");
    };
    bus.dispatch(message, Vec::new()).unwrap();
    bus
}

/// `renderPanel($bus)`, with `file` and `line` as the caller's.
pub fn render_panel(bus: Arc<TraceableMessageBus>, file: Value, line: Value) -> String {
    let mut collector = MessengerDataCollector::new();
    collector.register_bus("messenger.bus.default", bus);
    LateDataCollectorInterface::late_collect(&mut collector);

    let messages = collector.get_messages(None);
    let message = Data::from_value(messages.get(&Key::Int(0)).unwrap()).unwrap();
    let Value::Array(mut message) = message.get_value(true) else {
        panic!("not an array");
    };
    let mut caller = message
        .get(&Key::from("caller"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap();
    caller.insert("file", file);
    caller.insert("line", line);
    message.insert("caller", Value::Array(caller));
    message.insert(
        "message",
        Value::Array(php_array![
            "type" => class_stub::new("stdClass").to_value(),
            "value" => StdClass::object(PhpArray::new()),
        ]),
    );
    let message = VarCloner::default().clone_var(&Value::Array(message));
    let collector = MessengerDataCollector::from_serialized(&php_array![
        "data" => php_array![
            "messages" => php_array![message.to_value()],
            "buses" => Value::Array(collector.get_buses()),
        ],
    ]);

    let twig = Environment::with_options(
        vec![
            Rc::new(WebProfilerExtension::new(None)),
            Rc::new(CodeExtension::new(
                FileLinkFormat::Formatter(Mutex::new(FileLinkFormatter::new(None))),
                b"",
                "UTF-8",
            )),
        ],
        EnvironmentOptions {
            strict_variables: true,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();
    twig.set_loader(Rc::new(ViewsLoader));

    let boxed: Box<dyn ProfiledCollector> = Box::new(collector);
    let panel = twig
        .load(b"@WebProfiler/Collector/messenger.html.twig")
        .unwrap()
        .render_block(
            &twig,
            b"panel",
            php_array!["collector" => collector_value(shared_collector(boxed))],
        )
        .unwrap();
    String::from_utf8(panel).unwrap()
}

/// `(new Crawler($panel))->filter('.message-bus-dispatch-caller')`.
fn caller_cell(panel: &str) -> Crawler {
    Crawler::new(Some(CrawlerInput::Content(panel.into())), None, None)
        .unwrap()
        .filter(".message-bus-dispatch-caller")
        .unwrap()
}

#[test]
fn testPanelRendersTheCallerExcerpt() {
    let bus = dispatched();
    let caller = bus.get_dispatched_messages()[0].caller.clone();
    assert_eq!("messenger_panel_test.rs", caller.name);

    let line = Value::Int(caller.line.unwrap().into());
    let panel = render_panel(bus, Value::from(FILE), line);

    let caller = caller_cell(&panel);
    let file = caller.filter("[title]").unwrap();

    assert_eq!(Some(FILE.to_owned()), file.attr("title", None).unwrap());
    assert_eq!("messenger_panel_test.rs", file.text(None, true).unwrap());
    let selected = caller.filter(".trace .selected").unwrap();
    assert!(selected.text(None, true).unwrap().contains("bus.dispatch("));
}

#[test]
fn testPanelRendersACallerWithoutFile() {
    let panel = render_panel(dispatched(), Value::Null, Value::Null);

    let trace = caller_cell(&panel).filter(".trace").unwrap();

    assert_eq!("", trace.text(None, true).unwrap());
}
