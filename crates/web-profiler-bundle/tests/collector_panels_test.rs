//! The panels and toolbar blocks of the collectors that upstream has no
//! panel test for, rendered with `strict_variables`, each from a collector
//! that a `FileProfilerStorage` wrote and read back.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "Twig environments, extensions and profiles are Rc"
)]

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, php_array};
use psr_cache::CacheItemPoolInterface;
use symfony_cache::data_collector::CacheDataCollector;
use symfony_cache::{ArrayAdapter, TraceableAdapter};
use symfony_error_handler::error_renderer::file_link_formatter::FileLinkFormatter;
use symfony_http_client::data_collector::HttpClientDataCollector;
use symfony_http_client::{
    HttpClientInterface, MockHttpClient, ResponseFactory, TraceableHttpClient,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{
    ConfigDataCollector, DataCollectorInterface, EventDataCollector, ExceptionDataCollector,
    LateDataCollectorInterface, LoggerDataCollector, MemoryDataCollector, TimeDataCollector,
};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::collector::{ProfiledCollector, collector as shared_collector};
use symfony_http_kernel::profiler::file_profiler_storage::{CollectorFactory, FileProfilerStorage};
use symfony_http_kernel::profiler::services::ProfileObject;
use symfony_http_kernel::profiler::{Profile, ProfilerStorageInterface};
use symfony_notifier::data_collector::NotificationDataCollector;
use symfony_notifier::event::MessageEvent;
use symfony_notifier::event_listener::NotificationLoggerListener;
use symfony_notifier::message::ChatMessage;
use symfony_notifier::notification::Notification;
use symfony_routing::request_context::RequestContext;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;
use symfony_routing::url_generator::UrlGenerator;
use symfony_security_bundle::data_collector::SecurityDataCollector;
use symfony_security_core::authentication::token::UsernamePasswordToken;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::user::InMemoryUser;
use symfony_serializer::data_collector::{
    ProfiledSerializerDataCollector, SerializerDataCollector, TraceCollector,
};
use symfony_stopwatch::Stopwatch;
use symfony_twig_bridge::data_collector::TwigDataCollector;
use symfony_twig_bridge::extension::RoutingExtension;
use symfony_validator::constraint::ConstraintRef;
use symfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use symfony_validator::data_collector::ValidatorDataCollector;
use symfony_validator::validation::create_validator;
use symfony_validator::validator::traceable_validator::TraceableValidator;
use symfony_validator::validator::{Constraints, ValidatorInterface};
use symfony_web_profiler_bundle::controller::profiler_controller::collector_value;
use symfony_web_profiler_bundle::profiler::code_extension::{CodeExtension, FileLinkFormat};
use symfony_web_profiler_bundle::twig::web_profiler_extension::WebProfilerExtension;
use symfony_web_profiler_bundle::views::{ViewsLoader, declare_constants};
use twig::profiler::Profile as TwigProfile;
use twig::{Environment, EnvironmentOptions};

/// A storage folder, removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        Self(std::env::temp_dir().join(format!(
            "sf_panels_{}_{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        )))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn environment() -> Environment {
    let mut routes = RouteCollection::default();
    for (name, path) in [
        ("_profiler", "/_profiler/{token}"),
        ("_profiler_phpinfo", "/_profiler/phpinfo"),
        ("_profiler_xdebug", "/_profiler/xdebug"),
    ] {
        routes.add(name, Route::new(path).unwrap(), 0);
    }
    let generator = UrlGenerator::new(routes, RequestContext::default(), None, None);
    let twig = Environment::with_options(
        vec![
            Rc::new(WebProfilerExtension::new(None)),
            Rc::new(CodeExtension::new(
                FileLinkFormat::Formatter(Mutex::new(FileLinkFormatter::new(None))),
                b"",
                "UTF-8",
            )),
            Rc::new(RoutingExtension::new(Box::new(generator))),
        ],
        EnvironmentOptions {
            strict_variables: true,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();
    declare_constants(&twig);
    twig.set_loader(Rc::new(ViewsLoader));
    twig
}

/// The current time. A storage removes the profiles that are older than two
/// days, now and then, when it writes.
fn now() -> i64 {
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    i64::try_from(time.as_secs()).unwrap()
}

/// The `toolbar`, `menu` and `panel` blocks of `template` for `collector`,
/// after a storage wrote it and `from_serialized` read it back. A block
/// that the template does not have is empty.
fn render(
    template: &str,
    collector: Box<dyn ProfiledCollector>,
    from_serialized: CollectorFactory,
) -> [String; 3] {
    let folder = Folder::new();
    let (class, name) = (collector.class().to_owned(), collector.get_name());
    let storage = FileProfilerStorage::new(&format!("file:{}", folder.0.display()))
        .unwrap()
        .with_collector_class(&class, from_serialized)
        .with_collector_class(
            MemoryDataCollector::default().class(),
            Arc::new(|data| Box::new(MemoryDataCollector::from_serialized(data))),
        );
    let profile = Profile::new("token1");
    profile.set_url(Some(PhpString::from("http://localhost/")));
    profile.set_method(PhpString::from("GET"));
    profile.set_time(now());
    profile.set_status_code(200);
    let mut collectors = vec![shared_collector(collector)];
    if name == "time" {
        // The time panel reads the memory collector of the profile.
        let mut memory = MemoryDataCollector::with_memory_limit("128M");
        memory.late_collect();
        collectors.push(shared_collector(Box::new(memory)));
    }
    profile.set_collectors(collectors);
    assert!(storage.write(&profile).unwrap());
    let profile = storage.read("token1").unwrap().unwrap();

    let twig = environment();
    let template = twig.load(template.as_bytes()).unwrap();
    ["toolbar", "menu", "panel"].map(|block| {
        let context = php_array![
            "collector" => collector_value(profile.get_collector(&name).unwrap()),
            "profile" => Value::new_object(ProfileObject(Arc::clone(&profile))),
            "profile_type" => "request",
            "profiler_url" => "/_profiler/token1",
            "profiler_markup_version" => 3,
            "token" => "token1",
            "name" => name.as_str(),
        ];
        if !template
            .has_block(&twig, block.as_bytes(), context.clone())
            .unwrap()
        {
            return String::new();
        }
        let html = template
            .render_block(&twig, block.as_bytes(), context)
            .unwrap_or_else(|e| panic!("{name}, {block}: {e}"));
        String::from_utf8(html).unwrap()
    })
}

#[test]
fn the_memory_blocks_have_the_peak_usage() {
    let mut collector = MemoryDataCollector::with_memory_limit("128M");
    collector.late_collect();
    let [toolbar, ..] = render(
        "@WebProfiler/Collector/memory.html.twig",
        Box::new(collector),
        Arc::new(|data| Box::new(MemoryDataCollector::from_serialized(data))),
    );
    assert!(toolbar.contains("128 MiB"), "{toolbar}");
}

#[test]
fn the_config_panel_has_the_versions() {
    let mut collector = ConfigDataCollector::new();
    collector.collect(&Request::default(), &Response::default(), None);
    ProfiledCollector::late_collect(&mut collector);
    let [_, _, panel] = render(
        "@WebProfiler/Collector/config.html.twig",
        Box::new(collector),
        Arc::new(|data| Box::new(ConfigDataCollector::from_serialized(data))),
    );
    assert!(panel.contains("Symfony Configuration"), "{panel}");
}

#[test]
fn the_time_panel_has_the_stored_events() {
    let stopwatch = Arc::new(Stopwatch::new(true));
    stopwatch.open_section(None).unwrap();
    stopwatch.start("controller", Some("section"));
    stopwatch.stop("controller").unwrap();
    stopwatch.stop_section("token1").unwrap();
    let mut collector = TimeDataCollector::new(None, Some(stopwatch));
    let mut request = Request::default();
    request
        .attributes_mut()
        .set("_stopwatch_token", Value::from("token1"));
    collector.collect(&request, &Response::default(), None);
    LateDataCollectorInterface::late_collect(&mut collector);
    assert!(!collector.get_events().is_empty());

    let [_, _, panel] = render(
        "@WebProfiler/Collector/time.html.twig",
        Box::new(collector),
        Arc::new(|data| Box::new(TimeDataCollector::from_serialized(data))),
    );
    assert!(panel.contains("name: \"controller\""), "{panel}");
}

#[test]
fn a_stored_exception_is_an_exception_again() {
    let previous = Thrown::new("LogicException", "the cause", 0);
    let error = Thrown::new("RuntimeException", "the failure", 5).append_previous(previous);
    let mut collector = ExceptionDataCollector::new();
    collector.collect(
        &Request::default(),
        &Response::default(),
        Some(&(Arc::new(error) as Throwable)),
    );
    let folder = Folder::new();
    let storage = FileProfilerStorage::new(&format!("file:{}", folder.0.display()))
        .unwrap()
        .with_collector_class(
            collector.class(),
            Arc::new(|data| Box::new(ExceptionDataCollector::from_serialized(data))),
        );
    let profile = Profile::new("token1");
    profile.set_method(PhpString::from("GET"));
    profile.set_time(now());
    profile.set_status_code(200);
    profile.set_collectors(vec![shared_collector(Box::new(collector.clone()))]);
    storage.write(&profile).unwrap();
    let profile = storage.read("token1").unwrap().unwrap();
    let stored = profile.get_collector("exception").unwrap();
    let stored = stored.lock().unwrap();
    let stored = stored
        .as_any()
        .downcast_ref::<ExceptionDataCollector>()
        .unwrap();
    assert!(stored.has_exception());
    assert_eq!(collector.get_exception(), stored.get_exception());
}

#[test]
fn the_events_and_logs_panels_render_without_data() {
    let mut events = EventDataCollector::default();
    events.collect(&Request::default(), &Response::default(), None);
    LateDataCollectorInterface::late_collect(&mut events);
    let [_, _, panel] = render(
        "@WebProfiler/Collector/events.html.twig",
        Box::new(events),
        Arc::new(|data| Box::new(EventDataCollector::from_serialized(data))),
    );
    assert!(panel.contains("Dispatched Events"), "{panel}");

    let mut logs = LoggerDataCollector::new(None, None, None);
    LateDataCollectorInterface::late_collect(&mut logs);
    let [_, _, panel] = render(
        "@WebProfiler/Collector/logger.html.twig",
        Box::new(logs),
        Arc::new(|data| Box::new(LoggerDataCollector::from_serialized(data))),
    );
    assert!(panel.contains("No log messages available."), "{panel}");
}

#[test]
fn the_cache_panel_has_the_calls_of_a_pool() {
    let pool = Arc::new(TraceableAdapter::new(Arc::new(ArrayAdapter::new()), None));
    pool.get_item(b"article").unwrap();
    let mut collector = CacheDataCollector::new();
    collector.add_instance("app", pool);
    collector.collect(&Request::default(), &Response::default(), None);
    LateDataCollectorInterface::late_collect(&mut collector);
    let [toolbar, _, panel] = render(
        "@WebProfiler/Collector/cache.html.twig",
        Box::new(collector),
        Arc::new(|data| Box::new(CacheDataCollector::from_serialized(data))),
    );
    assert!(toolbar.contains("Cache Calls"), "{toolbar}");
    assert!(panel.contains("getItem"), "{panel}");
}

#[test]
fn the_http_client_panel_has_the_requests() {
    let client = Arc::new(TraceableHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::None),
        None,
        None,
    ));
    client
        .request("GET", b"/articles", PhpArray::new())
        .unwrap()
        .get_content(false)
        .unwrap();
    let mut collector = HttpClientDataCollector::new();
    collector.register_client("articles_client", client);
    collector.collect(&Request::default(), &Response::default(), None);
    LateDataCollectorInterface::late_collect(&mut collector);
    let [toolbar, _, panel] = render(
        "@WebProfiler/Collector/http_client.html.twig",
        Box::new(collector),
        Arc::new(|data| Box::new(HttpClientDataCollector::from_serialized(data))),
    );
    assert!(toolbar.contains("Total requests"), "{toolbar}");
    assert!(panel.contains("articles_client"), "{panel}");
    assert!(panel.contains("https://example.com/articles"), "{panel}");
}

#[test]
fn the_validator_panel_has_the_violations() {
    let validator = Arc::new(TraceableValidator::new(create_validator(), None));
    let constraint: ConstraintRef = Arc::new(NotBlank::new(NotBlankOptions::default()));
    validator
        .validate(&Value::from(""), Some(Constraints::One(constraint)), None)
        .unwrap();
    let mut collector = ValidatorDataCollector::new(validator);
    LateDataCollectorInterface::late_collect(&mut collector);
    let [toolbar, _, panel] = render(
        "@WebProfiler/Collector/validator.html.twig",
        Box::new(collector),
        Arc::new(|data| Box::new(ValidatorDataCollector::from_serialized(data))),
    );
    assert!(toolbar.contains("Number of violations"), "{toolbar}");
    assert!(panel.contains("This value should not be blank."), "{panel}");
}

#[test]
fn the_serializer_panel_has_the_calls_of_a_serializer() {
    let collector = SerializerDataCollector::new();
    let caller = php_array!["name" => "Foo.php", "file" => "src/Foo.php", "line" => 123];
    collector.collect_serialize(
        "trace1",
        &StdClass::object(PhpArray::new()),
        "json",
        &php_array!["groups" => "list"],
        1.0,
        &caller,
        "api",
    );
    let collector = ProfiledSerializerDataCollector(Arc::new(collector));
    let mut collector: Box<dyn ProfiledCollector> = Box::new(collector);
    collector.late_collect();
    let [toolbar, _, panel] = render(
        "@WebProfiler/Collector/serializer.html.twig",
        collector,
        Arc::new(|data| {
            Box::new(ProfiledSerializerDataCollector(Arc::new(
                SerializerDataCollector::from_serialized(data),
            )))
        }),
    );
    assert!(toolbar.contains("Total calls"), "{toolbar}");
    assert!(panel.contains("api"), "{panel}");
    assert!(panel.contains("json"), "{panel}");
}

#[test]
fn the_notifier_panel_has_the_messages_of_a_transport() {
    let logger = Arc::new(NotificationLoggerListener::new(None));
    let notification = Notification::new("New article", &[]);
    notification.content("It is about panels.");
    let message = ChatMessage::from_notification(&Arc::new(notification));
    message.set_transport(Some("slack"));
    logger.on_notification(&MessageEvent::new(Arc::new(message), true));
    let mut collector = NotificationDataCollector::new(logger);
    collector.collect(&Request::default(), &Response::default(), None);
    let [toolbar, menu, panel] = render(
        "@WebProfiler/Collector/notifier.html.twig",
        Box::new(collector),
        Arc::new(|data| Box::new(NotificationDataCollector::from_serialized(data))),
    );
    assert!(toolbar.contains("slack"), "{toolbar}");
    assert!(menu.contains("<span>1</span>"), "{menu}");
    assert!(panel.contains("(queued)"), "{panel}");
    assert!(panel.contains("It is about panels."), "{panel}");
}

#[test]
fn the_twig_panel_has_the_templates_and_the_call_graph() {
    let source = || {
        let root = TwigProfile::root();
        let page = TwigProfile::new(b"page.html.twig", b"template", b"page.html.twig");
        page.enter();
        page.leave();
        root.add_profile(Rc::new(page));
        Rc::new(root)
    };
    let mut collector = TwigDataCollector::new(Arc::new(source), None);
    LateDataCollectorInterface::late_collect(&mut collector);
    let [_, _, panel] = render(
        "@WebProfiler/Collector/twig.html.twig",
        Box::new(collector),
        Arc::new(|data| Box::new(TwigDataCollector::unserialized(data))),
    );
    assert!(panel.contains("page.html.twig"), "{panel}");
    assert!(
        panel.contains("<span class=\"status-warning\">page.html.twig</span>"),
        "{panel}"
    );
}

#[test]
fn the_security_panel_has_the_token() {
    let storage = Arc::new(TokenStorage::default());
    let user = InMemoryUser::new(Some("ada"), None, vec!["ROLE_USER".to_owned()], true).unwrap();
    let token =
        UsernamePasswordToken::new(Arc::new(user), "main", vec!["ROLE_USER".to_owned()]).unwrap();
    storage.set_token(Some(Arc::new(token))).unwrap();
    let mut collector = SecurityDataCollector::new(Some(storage), None, None, None, None, None);
    collector.collect(&Request::default(), &Response::default(), None);
    LateDataCollectorInterface::late_collect(&mut collector);
    let [toolbar, _, panel] = render(
        "@Security/Collector/security.html.twig",
        Box::new(collector),
        Arc::new(|data| Box::new(SecurityDataCollector::unserialized(data))),
    );
    // The toolbar block needs the firewall of the request.
    assert_eq!("", toolbar.trim());
    assert!(panel.contains("ada"), "{panel}");
    assert!(panel.contains("ROLE_USER"), "{panel}");
}
