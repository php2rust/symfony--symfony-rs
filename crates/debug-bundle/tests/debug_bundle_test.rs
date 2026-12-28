//! `DebugBundle`: the compiler pass `build()` adds, and the `dump()`
//! handler `boot()` sets in debug mode, against PHP's output
//! (`tests/data/boot.json`, from `oracle/recorders/debug_bundle_boot.php`).
//! Upstream has no test of its own.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_debug_bundle::DebugBundle;
use php2rs_rustfony_debug_bundle::dependency_injection::DebugExtension;
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::extension::ExtensionInterface as _;
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::{
    ContainerBuilder, ContainerInterface, InvalidBehavior, ParameterBag,
};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::request_stack_object::{self, RequestStackObject};
use symfony_http_kernel::data_collector::DumpDataCollector;
use symfony_http_kernel::profiler::services::collector_of;
use symfony_var_dumper::var_dumper;

static RECORDED: LazyLock<Json> =
    LazyLock::new(|| serde_json::from_str(include_str!("data/boot.json")).unwrap());

/// The `dump()` handler is per thread; the cases share it with no other
/// test of this binary, but rstest may run them on one thread.
static HANDLER: Mutex<()> = Mutex::new(());

/// The recorder's `$cases`: `kernel.debug` and the bundle configuration.
fn case(name: &str) -> (bool, PhpArray) {
    match name {
        "debug" => (true, PhpArray::new()),
        "debug_max_string" => (true, php_array!["max_string_length" => 3, "max_items" => 1]),
        _ => (false, PhpArray::new()),
    }
}

/// A container with the kernel parameters and `request_stack`.
fn container(debug: bool) -> ContainerBuilder {
    symfony_config::composer::set_installed_versions([("symfony/debug-bundle", Some("8.1.0.0"))]);
    let parameters = php_array![
        "kernel.cache_dir" => "/tmp",
        "kernel.build_dir" => "/tmp",
        "kernel.charset" => "UTF-8",
        "kernel.debug" => debug,
        "kernel.project_dir" => "/tmp",
        "kernel.bundles" => php_array!["DebugBundle" => DebugBundle::CLASS],
    ];
    let mut container =
        ContainerBuilder::with_parameter_bag(ParameterBag::new(&parameters).unwrap());
    let mut registry = ClassRegistry::new();
    registry.add_class(
        ClassMetadata::class(request_stack_object::CLASS)
            .with_constructor(|_| Ok(RequestStackObject::value(RequestStack::default()))),
    );
    container.set_class_registry(Arc::new(registry));
    container
        .register("request_stack", Some(request_stack_object::CLASS))
        .unwrap();
    container
}

/// What the recorder gives for one case.
fn run(name: &str) -> Json {
    let (debug, config) = case(name);
    let mut container = container(debug);
    let bundle = DebugBundle::new();
    let classes = |container: &mut ContainerBuilder| -> Vec<String> {
        container
            .get_compiler_pass_config()
            .get_passes()
            .iter()
            .map(symfony_dependency_injection::compiler::Pass::class)
            .collect()
    };
    let passes_before = classes(&mut container);
    bundle.build(&mut container).unwrap();
    let passes: Vec<String> = classes(&mut container)
        .into_iter()
        .filter(|class| !passes_before.contains(class))
        .collect();
    // `build()` first gives the container the constructors of the
    // services; the recorder loads the extension before it.
    DebugExtension::new()
        .load(&[config.into()], &mut container)
        .unwrap();
    container
        .get_definition("data_collector.dump")
        .unwrap()
        .set_public(true);
    container.compile(false).unwrap();
    let container: Arc<dyn ContainerInterface> = Arc::new(Mutex::new(container));
    bundle.set_container(Some(Arc::clone(&container)));
    bundle.boot().unwrap();

    let handler = var_dumper::set_handler(None);
    let mut entry = json!({ "handler_set": handler.is_some(), "passes": passes });
    if let Some(handler) = handler {
        var_dumper::set_handler(Some(handler));
        var_dumper::dump(&Value::Array(php_array![0 => "abcdef", "x" => 2]), None).unwrap();
        var_dumper::dump(&Value::from("label me"), Some("my label")).unwrap();

        let collector = container
            .get("data_collector.dump", InvalidBehavior::Exception)
            .unwrap()
            .unwrap();
        let collector = collector_of(&collector).unwrap();
        let mut collector = collector.lock().unwrap();
        let collector = collector
            .as_any_mut()
            .downcast_mut::<DumpDataCollector>()
            .unwrap();
        let dumps: Vec<Json> = collector
            .get_dumps("html", -1, -1)
            .unwrap()
            .into_iter()
            .map(|dump| {
                let html = dump.data.to_string_lossy();
                let html = &html[html.find("<pre class=sf-dump").unwrap()..];
                json!({
                    "label": dump.label.to_string_lossy(),
                    "data": sf_dump_id(html),
                })
            })
            .collect();
        entry["dumps_count"] = json!(collector.get_dumps_count());
        entry["dumps"] = Json::Array(dumps);
    }
    var_dumper::set_handler(None);
    entry
}

/// `preg_replace('/sf-dump-\d+/', 'sf-dump-ID', $html)`.
fn sf_dump_id(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(at) = rest.find("sf-dump-") {
        let (head, tail) = rest.split_at(at + "sf-dump-".len());
        out.push_str(head);
        let digits = tail.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            out.push_str("ID");
        }
        rest = &tail[digits..];
    }
    out.push_str(rest);
    out
}

#[rstest]
#[case::debug("debug")]
#[case::debug_max_string("debug_max_string")]
#[case::no_debug("no_debug")]
fn boot_and_build_as_php(#[case] name: &str) {
    let _guard = HANDLER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    assert_eq!(run(name), RECORDED[name]);
}
