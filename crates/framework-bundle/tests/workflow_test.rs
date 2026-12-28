//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\WorkflowTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `Workflow`
//! test case (`functional_app`); the classes of `TestBundle`'s `Workflow`
//! directory are here: `Ticket` and `Article` are PHP objects,
//! `TicketWorkflow` is a Rust type with `WorkflowTrait`, and
//! `WorkflowController` is the program the kernel runs.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/WorkflowTest.php Tests/Functional/Bundle/TestBundle/Workflow/Article.php Tests/Functional/Bundle/TestBundle/Workflow/Ticket.php Tests/Functional/Bundle/TestBundle/Workflow/TicketStatus.php Tests/Functional/Bundle/TestBundle/Workflow/TicketWorkflow.php Tests/Functional/Bundle/TestBundle/Workflow/WorkflowController.php
#![allow(non_snake_case)]

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, PropertyStore};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Value, php_array};
use psr_log::{LogLevel, LoggerInterface};
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, Throwable, UndefinedMethod,
};
use symfony_expression_language::application_constants;
use symfony_http_kernel::controller::ControllerResult;
use symfony_http_kernel::controller_resolver::Class;
use symfony_http_kernel::exception::Throwable as KernelThrowable;
use symfony_workflow::dependency_injection::workflow_services::{
    listening_workflow_class_value, workflow_class_of, workflow_of,
};
use symfony_workflow::event::GuardEvent;
use symfony_workflow::metadata::MetadataSubject;
use symfony_workflow::{InjectedWorkflow, Marking, WorkflowInterface as _, WorkflowTrait};

use super::functional_app::{data, with_test_case};
use super::functional_controllers::{action, program, response, thrown};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\WorkflowTest";

const TICKET: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Workflow\\Ticket";
const ARTICLE: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Workflow\\Article";
const TICKET_STATUS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Workflow\\TicketStatus";
const TICKET_WORKFLOW: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Workflow\\TicketWorkflow";
const WORKFLOW_CONTROLLER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Workflow\\WorkflowController";

/// `TicketWorkflow::RESOLVE`.
const RESOLVE: &str = "resolve";
/// `TicketWorkflow::CLOSE`.
const CLOSE: &str = "close";

static TICKET_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    ClassInfo::new(TICKET)
        .property(PropertyInfo::new("status").typed(TICKET_STATUS))
        .property(PropertyInfo::new("locked").typed("bool"))
});

static ARTICLE_CLASS: LazyLock<ClassInfo> =
    LazyLock::new(|| ClassInfo::new(ARTICLE).property(PropertyInfo::new("marking").typed("array")));

/// The cases of `TicketStatus`.
fn ticket_statuses() -> Vec<EnumCase> {
    [
        ("Open", "open"),
        ("Resolved", "resolved"),
        ("Closed", "closed"),
    ]
    .map(|(name, value)| EnumCase::new(TICKET_STATUS, name, Some(Value::from(value))))
    .to_vec()
}

/// A `Ticket` or an `Article`.
#[derive(Debug)]
struct Subject {
    info: &'static ClassInfo,
    store: PropertyStore,
}

impl Subject {
    fn new(info: &'static ClassInfo, properties: Vec<(&str, Value)>) -> Arc<Self> {
        let store = PropertyStore::new(info);
        for (name, value) in properties {
            store.set(name, value);
        }
        Arc::new(Self { info, store })
    }

    fn get(&self, name: &str) -> Value {
        self.store.get(name).unwrap_or_default()
    }

    /// `$ticket->status->value`.
    fn status(&self) -> String {
        self.get("status")
            .as_object()
            .and_then(|case| case.property(b"value"))
            .and_then(|value| value.to_php_string())
            .map_or_default(|value| value.to_string_lossy().into_owned())
    }
}

impl PhpObject for Subject {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}

/// `TicketWorkflow`.
struct TicketWorkflow {
    workflow: InjectedWorkflow,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl WorkflowTrait for TicketWorkflow {
    fn workflow_class(&self) -> &'static str {
        TICKET_WORKFLOW
    }

    fn injected_workflow(&self) -> &InjectedWorkflow {
        &self.workflow
    }
}

impl TicketWorkflow {
    /// `resolve($ticket)`.
    fn resolve(&self, ticket: &Object) -> symfony_workflow::Result<Marking> {
        if let Some(logger) = &self.logger {
            logger.log(LogLevel::Info, "Resolving a ticket.", Vec::new());
        }
        self.apply(ticket, RESOLVE, PhpArray::new())
    }

    /// `guardClose($event)`.
    fn guard_close(event: &mut GuardEvent) {
        let locked = event
            .get_subject()
            .downcast_ref::<Subject>()
            .is_some_and(|ticket| ticket.get("locked").is_truthy());
        if locked {
            event.set_blocked(true, Some("The ticket is locked."));
        }
    }
}

impl Callable for TicketWorkflow {
    fn class(&self) -> &'static str {
        TICKET_WORKFLOW
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        match (method, event.downcast_mut::<GuardEvent>()) {
            ("guardClose", Some(event)) => {
                Self::guard_close(event);
                Ok(())
            }
            _ => Err(UndefinedMethod::error(TICKET_WORKFLOW, method)),
        }
    }
}

/// Declares the container constructors of `TicketWorkflow` and
/// `WorkflowController`.
pub fn register_services(registry: &mut ClassRegistry) {
    registry.add_implementation(ClassMetadata::class(TICKET_WORKFLOW).with_constructor(
        |arguments| {
            Ok(listening_workflow_class_value(Arc::new(TicketWorkflow {
                workflow: InjectedWorkflow::default(),
                logger: arguments.values().next().and_then(logger_of),
            })))
        },
    ));
    registry.add_implementation(ClassMetadata::class(WORKFLOW_CONTROLLER).with_constructor(
        |arguments| {
            let mut arguments = arguments.values().cloned();
            Ok(ServiceObject::new(WORKFLOW_CONTROLLER)
                .with_property("ticketWorkflow", arguments.next().unwrap_or_default())
                .with_property("articleWorkflow", arguments.next().unwrap_or_default())
                .into_value())
        },
    ));
}

/// `WorkflowController::__invoke()`.
fn invoke(this: &Value, _: &[Value]) -> Result<ControllerResult, KernelThrowable> {
    let property = |name: &str| {
        symfony_dependency_injection::object::downcast::<ServiceObject>(this)
            .and_then(|object| object.property(name))
            .unwrap_or_default()
    };
    let ticket_workflow = workflow_class_of::<TicketWorkflow>(&property("ticketWorkflow"))
        .ok_or_else(|| thrown("The ticket workflow is missing."))?;
    let article_workflow = workflow_of(&property("articleWorkflow"))
        .ok_or_else(|| thrown("The article workflow is missing."))?;

    let open = ticket_statuses()
        .into_iter()
        .next()
        .map_or(Value::Null, |case| Value::Object(case.object()));
    let ticket = Subject::new(
        &TICKET_CLASS,
        vec![("status", open), ("locked", Value::Bool(false))],
    );
    let subject = Arc::clone(&ticket) as Object;
    let mut steps = vec![ticket.status()];

    ticket_workflow.resolve(&subject).map_err(thrown)?;
    steps.push(ticket.status());

    let can = |otherwise: &str| -> Result<String, KernelThrowable> {
        let can = ticket_workflow.can(&subject, CLOSE).map_err(thrown)?;
        Ok(if can { "closable" } else { otherwise }.to_owned())
    };
    steps.push(can("not-closable")?);
    ticket.store.set("locked", Value::Bool(true));
    steps.push(can("locked")?);

    let label = ticket_workflow
        .get_metadata_store()
        .get_metadata("label", MetadataSubject::Place(&ticket.status()));
    steps.push(
        label
            .to_php_string()
            .map_or_default(|label| label.to_string_lossy().into_owned()),
    );

    let article = Subject::new(
        &ARTICLE_CLASS,
        vec![("marking", Value::Array(PhpArray::new()))],
    );
    article_workflow
        .apply(
            &(Arc::clone(&article) as Object),
            "publish",
            PhpArray::new(),
        )
        .map_err(thrown)?;
    let marking = article.get("marking");
    let places: Vec<String> = marking.as_array().map_or_default(|marking| {
        marking
            .keys()
            .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
            .collect()
    });

    response(&format!("{};{}", steps.join("|"), places.join(",")), 200)
}

#[test]
fn testWorkflowsDefinedWithAttributesAndConfigurationAreInjected() {
    application_constants::define(|constants| {
        constants.define_enum(TICKET_STATUS, ticket_statuses());
    });
    symfony_http_kernel::program::declare(program([Class::new(WORKFLOW_CONTROLLER).with_method(
        action(
            WORKFLOW_CONTROLLER,
            "__invoke",
            Vec::new(),
            Vec::new(),
            invoke,
        ),
    )]));
    with_test_case(CLASS, "testWorkflowsAreInjected", |case| {
        let client = case
            .create_client(
                &php_array!["test_case" => "Workflow", "root_config" => "config.yml"],
                &PhpArray::new(),
            )
            .expect("createClient");
        let (status, content) = client.with_mut(|browser| {
            browser
                .request("GET", "/workflow", RequestOptions::default())
                .expect("request");
            browser.get_response().expect("getResponse").with(|r| {
                (
                    r.get_status_code(),
                    r.get_content()
                        .map_or_default(|c| c.to_string_lossy().into_owned()),
                )
            })
        });

        assert_eq!(200, status, "{content}");
        assert_eq!("open|resolved|closable|locked|Resolved;published", content);
        let recorded = &data("Workflow").expect("recorded")["kernels"]["config.yml"]["responses"];
        assert_eq!(recorded["/workflow"][1], content.as_str());
    });
}
