//! The methods of a workflow, its definition, its metadata store and the
//! registry, for code that calls them by name on a PHP value.
//!
//! `getMarkingStore()` gives the store without methods.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};

use super::services::{METADATA_STORE_INTERFACE, Methods, ServiceObject, text};
use super::workflow_services::{WORKFLOW_INTERFACE, marking_store_value};
use crate::definition::Definition;
use crate::metadata::{InMemoryMetadataStore, MetadataStoreInterface, MetadataSubject};
use crate::php_object::{marking_value, transition_of, transition_value};
use crate::registry::Registry;
use crate::transition::Transition;
use crate::workflow::Workflow;
use crate::workflow_interface::WorkflowInterface;

/// The arguments of a method, with PHP's errors for a wrong one.
struct Arguments<'a> {
    method: String,
    given: &'a [Value],
}

impl Arguments<'_> {
    fn get(&self, index: usize) -> &Value {
        self.given.get(index).unwrap_or(&Value::Null)
    }

    fn type_error(&self, index: usize, name: &str, expected: &str) -> Thrown {
        Thrown::new(
            "TypeError",
            format!(
                "{}(): Argument #{} (${name}) must be of type {expected}, {} given",
                self.method,
                index + 1,
                self.get(index).debug_type()
            ),
            0,
        )
    }

    /// `object $subject`, the first argument.
    fn subject(&self) -> Result<&Object, Thrown> {
        self.get(0)
            .as_object()
            .ok_or_else(|| self.type_error(0, "subject", "object"))
    }

    /// A `string` argument.
    fn string(&self, index: usize, name: &str) -> Result<String, Thrown> {
        match self.get(index) {
            Value::Null | Value::Array(_) | Value::Object(_) => {
                Err(self.type_error(index, name, "string"))
            }
            value => Ok(text(value)),
        }
    }

    /// A `?string` argument.
    fn optional_string(&self, index: usize, name: &str) -> Result<Option<String>, Thrown> {
        match self.get(index) {
            Value::Null => Ok(None),
            Value::Array(_) | Value::Object(_) => Err(self.type_error(index, name, "?string")),
            value => Ok(Some(text(value))),
        }
    }

    /// `array $context = []`.
    fn context(&self, index: usize) -> Result<PhpArray, Thrown> {
        match self.get(index) {
            Value::Null if self.given.len() <= index => Ok(PhpArray::new()),
            Value::Array(context) => Ok(context.clone()),
            _ => Err(self.type_error(index, "context", "array")),
        }
    }
}

/// A workflow as a PHP value.
pub fn workflow_value(workflow: Arc<dyn WorkflowInterface>) -> Value {
    let class = workflow.class().to_owned();
    let interfaces: &[&str] = if class == Workflow::STATE_MACHINE_CLASS {
        &[WORKFLOW_INTERFACE, Workflow::CLASS]
    } else {
        &[WORKFLOW_INTERFACE]
    };
    ServiceObject::with_methods(
        class,
        interfaces,
        workflow,
        Methods {
            names: &[
                "getMarking",
                "can",
                "buildTransitionBlockerList",
                "apply",
                "getEnabledTransitions",
                "getEnabledTransition",
                "getName",
                "getDefinition",
                "getMarkingStore",
                "getMetadataStore",
            ],
            call: call_workflow,
        },
    )
}

fn transitions(transitions: &[Arc<Transition>]) -> Value {
    PhpArray::list(transitions.iter().map(transition_value)).into()
}

fn call_workflow(
    workflow: &Arc<dyn WorkflowInterface>,
    name: &str,
    given: &[Value],
) -> Result<Value, Thrown> {
    let arguments = Arguments {
        method: format!("{}::{name}", workflow.class()),
        given,
    };
    let result = match name {
        "getName" => return Ok(workflow.get_name().into()),
        "getDefinition" => return Ok(definition_value(workflow.get_definition())),
        "getMetadataStore" => return Ok(metadata_store_value(workflow.get_metadata_store())),
        "getMarkingStore" => {
            return Ok(marking_store_value(
                crate::marking_store::MethodMarkingStore::CLASS,
                Arc::clone(workflow.get_marking_store()),
            ));
        }
        "getMarking" => workflow
            .get_marking(arguments.subject()?, &arguments.context(1)?)
            .map(marking_value),
        "getEnabledTransitions" => workflow
            .get_enabled_transitions(arguments.subject()?)
            .map(|enabled| transitions(&enabled)),
        "getEnabledTransition" => workflow
            .get_enabled_transition(arguments.subject()?, &arguments.string(1, "name")?)
            .map(|found| found.as_ref().map_or(Value::Null, transition_value)),
        "can" => workflow
            .can(
                arguments.subject()?,
                &arguments.string(1, "transitionName")?,
            )
            .map(Value::from),
        "buildTransitionBlockerList" => workflow
            .build_transition_blocker_list(
                arguments.subject()?,
                &arguments.string(1, "transitionName")?,
            )
            .map(Value::new_object),
        _ => workflow
            .apply(
                arguments.subject()?,
                &arguments.string(1, "transitionName")?,
                arguments.context(2)?,
            )
            .map(marking_value),
    };
    result.map_err(crate::exception::Error::into_thrown)
}

pub(super) fn definition_value(definition: &Arc<Definition>) -> Value {
    ServiceObject::with_methods(
        Definition::CLASS,
        &[],
        Arc::clone(definition),
        Methods {
            names: &[
                "getInitialPlaces",
                "getPlaces",
                "getTransitions",
                "getMetadataStore",
            ],
            call: |definition, name, _| {
                Ok(match name {
                    "getInitialPlaces" => {
                        let places = definition.get_initial_places();
                        PhpArray::list(places.iter().map(|place| Value::from(place.as_str())))
                            .into()
                    }
                    "getPlaces" => definition.get_places().into(),
                    "getTransitions" => transitions(definition.get_transitions()),
                    _ => metadata_store_value(definition.get_metadata_store()),
                })
            },
        },
    )
}

/// The subject of `getMetadata($key, $subject)`: a place, a transition or
/// the workflow.
pub(super) fn metadata(
    store: &dyn MetadataStoreInterface,
    key: &str,
    subject: &Value,
) -> Result<Value, Thrown> {
    if let Some(transition) = transition_of(subject) {
        return Ok(store.get_metadata(key, MetadataSubject::Transition(&transition)));
    }
    match subject {
        Value::Null => Ok(store.get_metadata(key, MetadataSubject::Workflow)),
        Value::Array(_) | Value::Object(_) => Err(Thrown::new(
            "TypeError",
            format!(
                "{METADATA_STORE_INTERFACE}::getMetadata(): Argument #2 ($subject) must be of type {}|string|null, {} given",
                Transition::CLASS,
                subject.debug_type()
            ),
            0,
        )),
        place => Ok(store.get_metadata(key, MetadataSubject::Place(&text(place)))),
    }
}

fn metadata_store_value(store: &Arc<dyn MetadataStoreInterface>) -> Value {
    ServiceObject::with_methods(
        InMemoryMetadataStore::CLASS,
        &[METADATA_STORE_INTERFACE],
        Arc::clone(store),
        Methods {
            names: &[
                "getWorkflowMetadata",
                "getPlaceMetadata",
                "getTransitionMetadata",
                "getMetadata",
            ],
            call: call_metadata_store,
        },
    )
}

fn call_metadata_store(
    store: &Arc<dyn MetadataStoreInterface>,
    name: &str,
    given: &[Value],
) -> Result<Value, Thrown> {
    let arguments = Arguments {
        method: format!("{}::{name}", InMemoryMetadataStore::CLASS),
        given,
    };
    Ok(match name {
        "getWorkflowMetadata" => store.get_workflow_metadata().into(),
        "getPlaceMetadata" => store
            .get_place_metadata(&arguments.string(0, "place")?)
            .into(),
        "getTransitionMetadata" => {
            let transition = transition_of(arguments.get(0))
                .ok_or_else(|| arguments.type_error(0, "transition", Transition::CLASS))?;
            store.get_transition_metadata(&transition).into()
        }
        _ => metadata(
            store.as_ref(),
            &arguments.string(0, "key")?,
            arguments.get(1),
        )?,
    })
}

/// `has()`, `get()` and `all()` of the registry.
pub(super) fn call_registry(
    registry: &Registry,
    name: &str,
    given: &[Value],
) -> Result<Value, Thrown> {
    let arguments = Arguments {
        method: format!("{}::{name}", Registry::CLASS),
        given,
    };
    let subject = arguments.subject()?;
    let result = if name.eq_ignore_ascii_case("all") {
        registry
            .all(subject)
            .map(|workflows| PhpArray::list(workflows.into_iter().map(workflow_value)).into())
    } else {
        let workflow = arguments.optional_string(1, "workflowName")?;
        if name.eq_ignore_ascii_case("has") {
            registry.has(subject, workflow.as_deref()).map(Value::from)
        } else {
            registry
                .get(subject, workflow.as_deref())
                .map(workflow_value)
        }
    };
    result.map_err(crate::exception::Error::into_thrown)
}
