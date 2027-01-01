//! The run-time constructors of what `WorkflowBundle` registers for a
//! workflow: the workflows and state machines, their marking store, the
//! registry and its support strategies, the audit trail and guard
//! listeners and the `workflow:dump` command; and the application's own
//! workflow classes ([`workflow_class_value`]).
//!
//! `MethodMarkingStore` reads the backed enums of the application from
//! [`symfony_expression_language::application_constants`].
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::bundle_support::Service;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_event_dispatcher::Callable;
use symfony_event_dispatcher::attribute::AsEventListener;
use symfony_event_dispatcher::dependency_injection::{
    CallableObject, callable_of, dispatcher_of, register_event_converter,
};
use symfony_expression_language::application_constants;

use super::event_object;
use super::services::{
    AS_EVENT_LISTENER, BUILD_EVENT_NAME_TRAIT, ServiceObject, WORKFLOW_TRAIT, add, argument,
    definition_of, text, to_container, type_error,
};
use super::workflow_object::{self, workflow_value};
use crate::attribute::{AsListener, Kind};
use crate::event_listener::AuditTrailListener;
use crate::marking_store::{MarkingStoreInterface, MethodMarkingStore};
use crate::registry::Registry;
use crate::support_strategy::{InstanceOfSupportStrategy, WorkflowSupportStrategyInterface};
use crate::workflow::Workflow;
use crate::workflow_interface::WorkflowInterface;
use crate::workflow_trait::WorkflowTrait;

/// `WorkflowInterface::class`.
pub const WORKFLOW_INTERFACE: &str = "Symfony\\Component\\Workflow\\WorkflowInterface";
/// `MarkingStoreInterface::class`.
pub const MARKING_STORE_INTERFACE: &str =
    "Symfony\\Component\\Workflow\\MarkingStore\\MarkingStoreInterface";
/// `WorkflowSupportStrategyInterface::class`.
pub const SUPPORT_STRATEGY_INTERFACE: &str =
    "Symfony\\Component\\Workflow\\SupportStrategy\\WorkflowSupportStrategyInterface";

const WORKFLOW_INTERFACES: &[&str] = &[WORKFLOW_INTERFACE];

/// The workflow a service value holds.
pub fn workflow_of(value: &Value) -> Option<Arc<dyn WorkflowInterface>> {
    ServiceObject::<dyn WorkflowInterface>::of(value)
}

/// The marking store a service value holds.
pub fn marking_store_of(value: &Value) -> Option<Arc<dyn MarkingStoreInterface>> {
    ServiceObject::<dyn MarkingStoreInterface>::of(value)
}

/// A marking store of an application's class, as a service value.
pub fn marking_store_value(
    class: impl Into<String>,
    store: Arc<dyn MarkingStoreInterface>,
) -> Value {
    ServiceObject::value(class, &[MARKING_STORE_INTERFACE], store)
}

/// The support strategy a service value holds.
pub fn support_strategy_of(value: &Value) -> Option<Arc<dyn WorkflowSupportStrategyInterface>> {
    ServiceObject::<dyn WorkflowSupportStrategyInterface>::of(value)
}

/// A support strategy of an application's class, as a service value.
pub fn support_strategy_value(
    class: impl Into<String>,
    strategy: Arc<dyn WorkflowSupportStrategyInterface>,
) -> Value {
    ServiceObject::value(class, &[SUPPORT_STRATEGY_INTERFACE], strategy)
}

/// The registry a service value holds.
pub fn registry_of(value: &Value) -> Option<Arc<Registry>> {
    Service::<Arc<Registry>>::of(value).cloned()
}

/// A workflow class of the application (`#[AsWorkflow]`, `use
/// WorkflowTrait`) as a service value: the container calls its
/// `setWorkflow()`.
pub fn workflow_class_value<T: WorkflowTrait>(workflow: Arc<T>) -> Value {
    Service::new(workflow.workflow_class().to_owned(), workflow)
        .implementing(WORKFLOW_INTERFACES)
        .with_methods(&["setWorkflow"], |workflow, _, arguments| {
            Some(set_workflow(workflow.as_ref(), arguments))
        })
        .into_value()
}

/// A workflow class of the application whose methods listen to the events
/// of its workflow (`#[AsGuardListener]` and the others) as a service
/// value: [`Callable::call`] calls the listener methods.
pub fn listening_workflow_class_value<T: WorkflowTrait + Callable>(workflow: Arc<T>) -> Value {
    let injected = Arc::clone(&workflow);
    CallableObject::new(workflow)
        .with_interfaces(WORKFLOW_INTERFACES)
        .with_methods(&["setWorkflow"], move |_, arguments| {
            Some(set_workflow(injected.as_ref(), arguments))
        })
        .into_value()
}

/// The workflow class of a value that [`workflow_class_value`] or
/// [`listening_workflow_class_value`] made.
pub fn workflow_class_of<T: WorkflowTrait>(value: &Value) -> Option<Arc<T>> {
    if let Some(workflow) = Service::<Arc<T>>::of(value) {
        return Some(Arc::clone(workflow));
    }
    let listener: Arc<dyn std::any::Any + Send + Sync> = callable_of(value)?;
    listener.downcast().ok()
}

/// PHP's `TypeError` of a method argument, for the caller of the method.
fn method_type_error(
    method: &str,
    position: usize,
    name: &str,
    expected: &str,
    given: &Value,
) -> Thrown {
    Thrown::new(
        "TypeError",
        format!(
            "{method}(): Argument #{position} (${name}) must be of type {expected}, {} given",
            given.debug_type()
        ),
        0,
    )
}

/// `setWorkflow($workflow)`.
fn set_workflow<T: WorkflowTrait>(object: &T, arguments: &[Value]) -> Result<Value, Thrown> {
    let given = arguments.first().cloned().unwrap_or_default();
    let workflow = workflow_of(&given).ok_or_else(|| {
        method_type_error(
            &format!("{}::setWorkflow", object.workflow_class()),
            1,
            "workflow",
            WORKFLOW_INTERFACE,
            &given,
        )
    })?;
    object
        .set_workflow(workflow)
        .map(|()| Value::Null)
        .map_err(|error| Thrown::new(error.class_name(), error.message(), 0))
}

/// `new Registry()`: its `addWorkflow()` is a method the container calls.
#[expect(clippy::unnecessary_wraps, reason = "a constructor of the registry")]
fn new_registry(_: &PhpArray) -> DiResult<Value> {
    Ok(Service::new(Registry::CLASS, Arc::new(Registry::new()))
        .with_methods(
            &["addWorkflow", "has", "get", "all"],
            |registry, name, arguments| {
                Some(if name.eq_ignore_ascii_case("addWorkflow") {
                    add_workflow(registry, arguments)
                } else {
                    workflow_object::call_registry(registry, name, arguments)
                })
            },
        )
        .into_value())
}

/// `addWorkflow($workflow, $supportStrategy)`.
fn add_workflow(registry: &Registry, arguments: &[Value]) -> Result<Value, Thrown> {
    const METHOD: &str = "Symfony\\Component\\Workflow\\Registry::addWorkflow";
    let given = |position: usize| arguments.get(position).cloned().unwrap_or_default();
    let workflow = workflow_of(&given(0))
        .ok_or_else(|| method_type_error(METHOD, 1, "workflow", WORKFLOW_INTERFACE, &given(0)))?;
    let strategy = support_strategy_of(&given(1)).ok_or_else(|| {
        method_type_error(
            METHOD,
            2,
            "supportStrategy",
            SUPPORT_STRATEGY_INTERFACE,
            &given(1),
        )
    })?;
    registry.add_workflow(workflow, strategy);
    Ok(Value::Null)
}

/// `new Workflow($definition, $markingStore, $dispatcher, $name,
/// $eventsToDispatch)`, or `new StateMachine(...)`.
fn new_workflow(class: &'static str, arguments: &PhpArray) -> DiResult<Value> {
    let method = format!("{class}::__construct");
    let given = argument(arguments, 0, "definition");
    let definition = definition_of(&given).ok_or_else(|| {
        type_error(
            &method,
            0,
            "definition",
            crate::definition::Definition::CLASS,
            &given,
        )
    })?;
    let store = match argument(arguments, 1, "markingStore") {
        Value::Null => None,
        given => Some(marking_store_of(&given).ok_or_else(|| {
            type_error(
                &method,
                1,
                "markingStore",
                &format!("?{MARKING_STORE_INTERFACE}"),
                &given,
            )
        })?),
    };
    let dispatcher = match argument(arguments, 2, "dispatcher") {
        Value::Null => None,
        given => Some(dispatcher_of(&given).ok_or_else(|| {
            type_error(
                &method,
                2,
                "dispatcher",
                "?Symfony\\Contracts\\EventDispatcher\\EventDispatcherInterface",
                &given,
            )
        })?),
    };
    let name = match argument(arguments, 3, "name") {
        Value::Null => Workflow::UNNAMED.to_owned(),
        name => text(&name),
    };
    let events = argument(arguments, 4, "eventsToDispatch")
        .as_array()
        .map(|events| events.values().map(text).collect());
    let is_state_machine = class == Workflow::STATE_MACHINE_CLASS;
    let make = if is_state_machine {
        Workflow::state_machine
    } else {
        Workflow::new
    };
    let workflow: Arc<dyn WorkflowInterface> =
        make(definition, store, dispatcher, name, events).map_err(|e| to_container(&e))?;
    Ok(workflow_value(workflow))
}

/// `new MethodMarkingStore($singleState = false, $property = 'marking')`.
#[expect(clippy::unnecessary_wraps, reason = "a constructor of the registry")]
fn new_marking_store(arguments: &PhpArray) -> DiResult<Value> {
    let single_state = argument(arguments, 0, "singleState").is_truthy();
    let property = match argument(arguments, 1, "property") {
        Value::Null => "marking".to_owned(),
        property => text(&property),
    };
    Ok(marking_store_value(
        MethodMarkingStore::CLASS,
        Arc::new(
            MethodMarkingStore::new(single_state, property)
                .with_enums(Arc::new(application_constants::current())),
        ),
    ))
}

/// `new InstanceOfSupportStrategy($className)`.
#[expect(clippy::unnecessary_wraps, reason = "a constructor of the registry")]
fn new_support_strategy(arguments: &PhpArray) -> DiResult<Value> {
    let class = text(&argument(arguments, 0, "className"));
    Ok(support_strategy_value(
        InstanceOfSupportStrategy::CLASS,
        Arc::new(InstanceOfSupportStrategy::new(class)),
    ))
}

/// `new AuditTrailListener($logger)`.
fn new_audit_trail_listener(arguments: &PhpArray) -> DiResult<Value> {
    let given = argument(arguments, 0, "logger");
    let logger = logger_of(&given).ok_or_else(|| {
        type_error(
            &format!("{}::__construct", AuditTrailListener::CLASS),
            0,
            "logger",
            "Psr\\Log\\LoggerInterface",
            &given,
        )
    })?;
    Ok(CallableObject::subscriber(Arc::new(AuditTrailListener::new(logger))).into_value())
}

/// `new As*Listener($workflow, $transitionOrPlace, $method, $priority,
/// $dispatcher, $before, $after)`: an `AsEventListener` of the event's
/// name.
fn new_listener_attribute(kind: Kind, node: &str, arguments: &PhpArray) -> DiResult<Value> {
    let string = |position, name| match argument(arguments, position, name) {
        Value::Null => None,
        value => Some(text(&value)),
    };
    let listener = AsListener::new(
        kind,
        string(0, "workflow").as_deref(),
        string(1, node).as_deref(),
    );
    let given = PhpArray::from_iter(
        [
            ("event", Value::from(listener.event)),
            ("method", argument(arguments, 2, "method")),
            ("priority", argument(arguments, 3, "priority")),
            ("dispatcher", argument(arguments, 4, "dispatcher")),
            ("before", argument(arguments, 5, "before")),
            ("after", argument(arguments, 6, "after")),
        ]
        .map(|(name, value)| (php2rs_compatibility_tools::value::Key::from(name), value)),
    );
    let attribute = AsEventListener::from_attribute(&AttributeMetadata {
        class: AsEventListener::CLASS.to_owned(),
        arguments: given,
    })?;
    Ok(Value::new_object(
        php2rs_compatibility_tools::value::object::GenericObject::new(
            kind.class(),
            attribute.to_vars(),
        ),
    ))
}

/// The listener attributes: subclasses of `AsEventListener`, which
/// `ServicesBundle` makes a listener tag of.
fn register_listener_attributes(registry: &mut ClassRegistry) {
    for name in [BUILD_EVENT_NAME_TRAIT, WORKFLOW_TRAIT] {
        if registry.class(name).is_none() {
            let mut metadata = ClassMetadata::class(name);
            metadata.kind = ClassKind::Trait;
            if name == WORKFLOW_TRAIT {
                metadata = metadata.with_method(
                    MethodMetadata::public("setWorkflow")
                        .with_parameters(vec![ParameterMetadata::new(
                            "workflow",
                            Some(WORKFLOW_INTERFACE),
                        )])
                        .with_return_type("void"),
                );
            }
            registry.add_class(metadata);
        }
    }
    if registry.class(AS_EVENT_LISTENER).is_none() {
        registry.add_class(ClassMetadata::class(AS_EVENT_LISTENER));
    }
    for kind in Kind::ALL {
        let node = match kind {
            Kind::Enter | Kind::Entered | Kind::Leave => "place",
            Kind::Announce | Kind::Completed | Kind::Guard | Kind::Transition => "transition",
        };
        let mut metadata = ClassMetadata::class(kind.class())
            .with_parent(AS_EVENT_LISTENER)
            .with_constructor(move |arguments| new_listener_attribute(kind, node, arguments));
        metadata.traits = vec![BUILD_EVENT_NAME_TRAIT.to_owned()];
        registry.add_class(metadata);
    }
}

/// Declares the classes to `registry`.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    for interface in [
        WORKFLOW_INTERFACE,
        MARKING_STORE_INTERFACE,
        SUPPORT_STRATEGY_INTERFACE,
    ] {
        if registry.class(interface).is_none() {
            registry.add_class(ClassMetadata::interface(interface));
        }
    }
    register_listener_attributes(registry);
    register_event_converter(event_object::with_value);
    add(
        registry,
        Workflow::CLASS,
        WORKFLOW_INTERFACES,
        |arguments| new_workflow(Workflow::CLASS, arguments),
    );
    add(
        registry,
        Workflow::STATE_MACHINE_CLASS,
        WORKFLOW_INTERFACES,
        |arguments| new_workflow(Workflow::STATE_MACHINE_CLASS, arguments),
    );
    add(registry, Registry::CLASS, &[], new_registry);
    add(
        registry,
        MethodMarkingStore::CLASS,
        &[MARKING_STORE_INTERFACE],
        new_marking_store,
    );
    add(
        registry,
        InstanceOfSupportStrategy::CLASS,
        &[SUPPORT_STRATEGY_INTERFACE],
        new_support_strategy,
    );
    add(
        registry,
        AuditTrailListener::CLASS,
        &[],
        new_audit_trail_listener,
    );
    #[cfg(feature = "console")]
    dump_command::register_classes(registry);
    #[cfg(feature = "security")]
    super::guard_services::register_classes(registry);
}

#[cfg(feature = "console")]
mod dump_command {
    //! `console.command.workflow_dump`.

    use std::sync::Arc;

    use php2rs_compatibility_tools::value::{PhpArray, Value};
    use symfony_console::application::SharedCommand;
    use symfony_dependency_injection::class_metadata::ClassRegistry;
    use symfony_dependency_injection::object::downcast;
    use symfony_dependency_injection::service_locator::ServiceLocator;
    use symfony_dependency_injection::{Error, ErrorKind, Result};
    use symfony_event_dispatcher::dependency_injection::full_dispatcher_of;

    use super::super::services::{add, argument, type_error};
    use super::{WORKFLOW_INTERFACE, workflow_of};
    use crate::command::{WorkflowDumpCommand, Workflows};

    /// `new WorkflowDumpCommand($workflows, $dispatcher)`. The workflows of
    /// the locator are made with the command.
    fn new_dump_command(arguments: &PhpArray) -> Result<Value> {
        let method = format!("{}::__construct", WorkflowDumpCommand::CLASS);
        let given = argument(arguments, 0, "workflows");
        let locator = downcast::<ServiceLocator>(&given).ok_or_else(|| {
            type_error(
                &method,
                0,
                "workflows",
                "Symfony\\Contracts\\Service\\ServiceProviderInterface",
                &given,
            )
        })?;
        let mut workflows = Workflows::new();
        for (name, _) in locator.get_provided_services() {
            let service = locator.get(&name)?;
            let workflow = workflow_of(&service).ok_or_else(|| {
                Error::runtime(format!(
                    "The workflow \"{name}\" must be of type {WORKFLOW_INTERFACE}, {} given.",
                    service.debug_type()
                ))
            })?;
            workflows.push((name, Arc::new(move || Arc::clone(&workflow))));
        }
        let dispatcher = full_dispatcher_of(&argument(arguments, 1, "dispatcher"));
        let command = WorkflowDumpCommand::command(workflows, dispatcher.map(|d| d as _))
            .map_err(|e| Error::new(ErrorKind::Other(e.class().to_owned()), e.message()))?;
        Ok(SharedCommand::new(command).to_value())
    }

    pub(super) fn register_classes(registry: &mut ClassRegistry) {
        add(registry, WorkflowDumpCommand::CLASS, &[], new_dump_command);
    }
}
