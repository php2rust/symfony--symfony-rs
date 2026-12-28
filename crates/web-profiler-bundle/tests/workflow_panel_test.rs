//! Port of Symfony\Bundle\WebProfilerBundle\Tests\Resources\WorkflowPanelTest.php.
//!
//! The panel is the compiled `@WebProfiler/Collector/workflow.html.twig`
//! ([`ViewsLoader`]), rendered with `strict_variables` and the bundle's
//! Twig `WebProfilerExtension`; the collector is the one read back from
//! its serialized data, as the profiler stores it.
//!
//! Upstream: symfony/web-profiler-bundle Tests/Resources/WorkflowPanelTest.php

#![expect(
    clippy::disallowed_types,
    reason = "Twig environments and extensions are Rc"
)]

use std::rc::Rc;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, php_array};
use symfony_event_dispatcher::{Callable, EventDispatcher, EventDispatcherInterface, Listener};
use symfony_http_kernel::data_collector::LateDataCollectorInterface;
use symfony_http_kernel::profiler::ProfiledCollector;
use symfony_security_core::authentication::token::storage::token_storage::{
    TokenStorage, TokenStorageInterface,
};
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::authorization::authorization_checker::{
    AuthorizationCheckerInterface, AuthorizationCheckerObject,
};
use symfony_security_core::exception::Error as SecurityError;
use symfony_web_profiler_bundle::controller::profiler_controller::collector_value;
use symfony_web_profiler_bundle::twig::web_profiler_extension::WebProfilerExtension;
use symfony_web_profiler_bundle::views::ViewsLoader;
use symfony_workflow::data_collector::WorkflowDataCollector;
use symfony_workflow::event_listener::expression_language::{
    self, GuardValidator, GuardValidatorObject,
};
use symfony_workflow::event_listener::{Guard, GuardListener};
use symfony_workflow::metadata::in_memory_metadata_store::InMemoryMetadataStore;
use symfony_workflow::{Definition, Transition, Workflow, WorkflowInterface};
use twig::{Environment, EnvironmentOptions};

/// `$this->createStub(AuthorizationCheckerInterface::class)`.
struct Checker;

impl AuthorizationCheckerInterface for Checker {
    fn is_granted(
        &self,
        _attribute: &Value,
        _subject: &Value,
        _access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, SecurityError> {
        Ok(false)
    }
}

/// The guard listener's validator: never called here.
struct Validator;

impl GuardValidator for Validator {
    fn violation_count(&self, _object: &Value, _groups: &Value) -> Result<usize, Thrown> {
        Ok(0)
    }
}

/// `renderPanel($workflow, $dispatcher)`.
fn render_panel(workflow: Arc<Workflow>, dispatcher: Arc<EventDispatcher>) -> String {
    let mut collector =
        WorkflowDataCollector::new(vec![workflow as Arc<dyn WorkflowInterface>], dispatcher);
    LateDataCollectorInterface::late_collect(&mut collector);
    render_collector(WorkflowDataCollector::from_serialized(
        &collector.serialize(),
    ))
}

/// `renderCollector($collector)`.
fn render_collector(collector: WorkflowDataCollector) -> String {
    let twig = Environment::with_options(
        vec![Rc::new(WebProfilerExtension::new(None))],
        EnvironmentOptions {
            strict_variables: true,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();
    twig.set_loader(Rc::new(ViewsLoader));

    let collector = collector_value(collector_of(collector));
    let panel = twig
        .load(b"@WebProfiler/Collector/workflow.html.twig")
        .unwrap()
        .render_block(&twig, b"panel", php_array!["collector" => collector])
        .unwrap();
    String::from_utf8(panel).unwrap()
}

fn collector_of(collector: WorkflowDataCollector) -> symfony_http_kernel::profiler::Collector {
    let boxed: Box<dyn ProfiledCollector> = Box::new(collector);
    symfony_http_kernel::profiler::collector::collector(boxed)
}

#[test]
fn testPanelEscapesTheDiagramSource() {
    let submit = Arc::new(Transition::new("submit", ["draft"], ["review"]).unwrap());
    let metadata = InMemoryMetadataStore::new(
        PhpArray::new(),
        php_array!["review" => php_array!["label" => "Amount<limit"]],
        Vec::new(),
    );
    let definition = Definition::new(
        ["draft", "review"],
        [submit],
        symfony_workflow::definition::InitialPlaces::None,
        Some(Arc::new(metadata)),
    )
    .unwrap();

    let panel = render_panel(
        Workflow::new(Arc::new(definition), None, None, "blog", None).unwrap(),
        Arc::new(EventDispatcher::new()),
    );

    assert!(panel.contains("place1((&quot;Amount&lt;limit&quot;))"));
}

#[test]
fn testPanelEscapesTagsInTheListenerMap() {
    let guard_listener: Arc<dyn Callable> = Arc::new(GuardListener::new(
        vec![(
            "workflow.blog.guard.publish".to_owned(),
            vec![Guard::from(
                r#"not (subject.body matches "/<!--|<script>/")"#,
            )],
        )],
        Arc::new(expression_language::new().unwrap()),
        Arc::new(TokenStorage::new()) as Arc<dyn TokenStorageInterface>,
        AuthorizationCheckerObject::value("Mock_AuthorizationCheckerInterface", Arc::new(Checker)),
        Value::Null,
        None,
        GuardValidatorObject::value(Arc::new(Validator)),
    ));
    let dispatcher = Arc::new(EventDispatcher::new());
    dispatcher
        .add_listener(
            "workflow.blog.guard.publish",
            Listener::method(&guard_listener, "onTransition"),
            0,
        )
        .unwrap();
    let publish = Arc::new(Transition::new("publish", ["draft"], ["published"]).unwrap());
    let definition = Definition::new(
        ["draft", "published"],
        [publish],
        symfony_workflow::definition::InitialPlaces::None,
        None,
    )
    .unwrap();

    let panel = render_panel(
        Workflow::new(
            Arc::new(definition),
            None,
            Some(dispatcher.clone()),
            "blog",
            None,
        )
        .unwrap(),
        dispatcher,
    );

    assert!(panel.contains(r"\u003C!--|\u003Cscript\u003E"));
}

/// A workflow `blog` with the places `draft` and `review` and the
/// transition `submit`.
fn blog(
    metadata: impl FnOnce(&Arc<Transition>) -> InMemoryMetadataStore,
    dispatcher: Option<Arc<EventDispatcher>>,
) -> Arc<Workflow> {
    let submit = Arc::new(Transition::new("submit", ["draft"], ["review"]).unwrap());
    let metadata = metadata(&submit);
    let definition = Definition::new(
        ["draft", "review"],
        [submit],
        symfony_workflow::definition::InitialPlaces::None,
        Some(Arc::new(metadata)),
    )
    .unwrap();
    Workflow::new(
        Arc::new(definition),
        None,
        dispatcher.map(|dispatcher| dispatcher as _),
        "blog",
        None,
    )
    .unwrap()
}

#[test]
fn testPanelShowsTheDescriptionsAsTooltips() {
    let dispatcher = Arc::new(EventDispatcher::new());
    for event in ["workflow.blog.leave.draft", "workflow.blog.guard.submit"] {
        dispatcher
            .add_listener(event, Listener::closure(|_, _, _| Ok(())), 0)
            .unwrap();
    }
    let workflow = blog(
        |submit| {
            InMemoryMetadataStore::new(
                PhpArray::new(),
                php_array!["review" => php_array![
                    "description" => "Waiting for a \"go\" & <b>#1</b>\non Monday",
                ]],
                vec![(
                    submit.clone(),
                    php_array!["description" => "Ask for a review"],
                )],
            )
        },
        Some(dispatcher.clone()),
    );

    let panel = render_panel(workflow, dispatcher);

    // 'showNodeDetails'.hash('xxh128', 'blog')
    let start = panel.find("showNodeDetails").unwrap();
    let callback = &panel[start..start + "showNodeDetails".len() + 32];
    assert!(panel.contains(&format!("click place0 {callback}\n")));
    assert!(panel.contains(&format!(
        "click place1 {callback} \"Waiting for a #quot;go#quot; #amp; #lt;b#gt;#35;1#lt;/b#gt;\non Monday\"\n"
    )));
    assert!(panel.contains(&format!(
        "click transition0 {callback} \"Ask for a review\"\n"
    )));
    assert_eq!(1, panel.matches("click transition0 ").count());
}

#[test]
fn testPanelShowsTheWorkflowDescription() {
    let workflow = blog(
        |_| {
            InMemoryMetadataStore::new(
                php_array!["description" => "Review \"posts\" & <b>#1</b>\nbefore publishing"],
                PhpArray::new(),
                Vec::new(),
            )
        },
        None,
    );

    let panel = render_panel(workflow, Arc::new(EventDispatcher::new()));

    assert!(panel.contains(
        "<p class=\"text-muted\">Review &quot;posts&quot; &amp; &lt;b&gt;#1&lt;/b&gt;<br />\nbefore publishing</p>"
    ));
}

#[test]
fn testPanelRendersProfilesWithoutDescriptions() {
    let workflow = blog(
        |_| {
            InMemoryMetadataStore::new(
                php_array!["description" => "The blog workflow"],
                php_array!["review" => php_array!["description" => "Waiting for a review"]],
                Vec::new(),
            )
        },
        None,
    );
    let mut collector = WorkflowDataCollector::new(
        vec![workflow as Arc<dyn WorkflowInterface>],
        Arc::new(EventDispatcher::new()),
    );
    LateDataCollectorInterface::late_collect(&mut collector);

    let mut data = collector.serialize();
    let blog = ["data", "workflows", "blog"]
        .into_iter()
        .try_fold(&mut data, |array, key| {
            match array.get_mut(&Key::from(key)) {
                Some(Value::Array(array)) => Some(array),
                _ => None,
            }
        })
        .expect("the workflow's data");
    assert!(blog.remove(&Key::from("description")).is_some());
    assert!(blog.remove(&Key::from("descriptions")).is_some());

    let panel = render_collector(WorkflowDataCollector::from_serialized(&data));

    assert!(panel.contains("<h3>Definition</h3>"));
    assert!(!panel.contains("The blog workflow"));
    assert!(!panel.contains("Waiting for a review"));
}
