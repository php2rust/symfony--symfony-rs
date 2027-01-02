//! Port of Symfony\Bundle\WebProfilerBundle\Tests\Resources\PanelCallerExcerptTest.php.
//!
//! The excerpt of a caller is highlighted PHP. The callers of the port are
//! Rust files, so the tests name a temporary PHP file with the line of
//! upstream's test as the caller.
//!
//! Upstream: symfony/web-profiler-bundle Tests/Resources/PanelCallerExcerptTest.php

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Value, php_array};
use symfony_dom_crawler::{Crawler, CrawlerInput};
use symfony_http_kernel::profiler::ProfiledCollector;
use symfony_http_kernel::profiler::collector::collector as shared_collector;
use symfony_serializer::data_collector::{
    ProfiledSerializerDataCollector, SerializerDataCollector, TraceCollector,
};
use symfony_validator::data_collector::ValidatorDataCollector;
use symfony_var_dumper::cloner::abstract_cloner::ClonerInterface;
use symfony_var_dumper::cloner::var_cloner::VarCloner;
use symfony_web_profiler_bundle::controller::profiler_controller::collector_value;

use crate::{collector_panels_test, messenger_panel_test};

/// A PHP file whose third line is the call; removed when dropped.
struct Caller(PathBuf);

impl Caller {
    const LINE: i64 = 3;

    fn new(call: &str) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "sf_panel_caller_{}_{}.php",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(&path, format!("<?php\n\n{call}\n")).unwrap();
        Self(path)
    }

    fn file(&self) -> Value {
        Value::from(self.0.to_string_lossy().into_owned())
    }
}

impl Drop for Caller {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `(new Crawler($html))->filter('.trace li.selected')->text()`.
fn selected_line(html: &str) -> String {
    Crawler::new(Some(CrawlerInput::Content(html.into())), None, None)
        .unwrap()
        .filter(".trace li.selected")
        .unwrap()
        .text(None, true)
        .unwrap()
}

/// `renderCallerLine($panel, $collector)`.
fn render_caller_line(panel: &str, collector: Box<dyn ProfiledCollector>) -> String {
    let twig = collector_panels_test::environment();
    let html = twig
        .load(format!("@WebProfiler/Collector/{panel}.html.twig").as_bytes())
        .unwrap()
        .render_block(
            &twig,
            b"panel",
            php_array!["collector" => collector_value(shared_collector(collector))],
        )
        .unwrap();
    selected_line(&String::from_utf8(html).unwrap())
}

#[test]
fn testMessengerPanelPreservesColorLiterals() {
    let caller = Caller::new("$bus->dispatch(new \\ArrayObject(['color' => '#DD0000']));");
    let bus = messenger_panel_test::dispatched();
    let html = messenger_panel_test::render_panel(bus, caller.file(), Value::Int(Caller::LINE));

    assert!(selected_line(&html).contains("'#DD0000'"));
}

#[test]
fn testValidatorPanelPreservesColorLiterals() {
    let caller = Caller::new("$validator->validate('#007700', new NotBlank());");
    let calls = Value::Array(php_array![php_array![
        "caller" => php_array![
            "name" => "caller.php",
            "file" => caller.file(),
            "line" => Caller::LINE,
        ],
        "context" => php_array![
            "value" => "#007700",
            "constraints" => Value::Null,
            "groups" => Value::Null,
        ],
        "violations" => php_array![],
    ]]);
    let collector = ValidatorDataCollector::from_serialized(&php_array![
        "data" => php_array![
            "calls" => VarCloner::default().clone_var(&calls).to_value(),
            "violations_count" => 0,
        ],
    ]);

    assert!(render_caller_line("validator", Box::new(collector)).contains("'#007700'"));
}

#[test]
fn testSerializerPanelPreservesColorLiterals() {
    let caller = Caller::new("$serializer->serialize('#0000BB', 'json');");
    let collector = SerializerDataCollector::new();
    collector.collect_serialize(
        "trace1",
        &Value::from("#0000BB"),
        "json",
        &php_array![],
        1.0,
        &php_array!["name" => "caller.php", "file" => caller.file(), "line" => Caller::LINE],
        "default",
    );
    let mut collector: Box<dyn ProfiledCollector> =
        Box::new(ProfiledSerializerDataCollector(Arc::new(collector)));
    collector.late_collect();

    assert!(render_caller_line("serializer", collector).contains("'#0000BB'"));
}
