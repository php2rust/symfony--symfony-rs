//! Port of Symfony\Component\Workflow\DataCollector\WorkflowDataCollector.php
//! (feature `data-collector`): the profiler's view of the workflows,
//! their Mermaid dump, the calls a `TraceableWorkflow` recorded and the
//! listeners of their events.
//!
//! A recorded call is cloned as PHP's array of the call: its subject and
//! arguments, and the markings, transitions and blocker lists as objects
//! of their classes (with their private properties), so the collector's
//! casters apply. A listener's `file` is always `null` (see
//! [`ListenerExtractor`]). `buildMermaidLiveLink()` compresses with
//! flate2's zlib stream: the link decodes to the same payload, but its
//! bytes may differ from PHP's zlib.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow DataCollector/WorkflowDataCollector.php

use std::io::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value, php_array};
use symfony_event_dispatcher::ListenerIntrospectionInterface;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{
    DataCollector, DataCollectorInterface, LateDataCollectorInterface,
};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::collector::ProfiledCollector;
use symfony_stopwatch::Number;
use symfony_var_dumper::caster::caster::Caster;
use symfony_var_dumper::{CasterFn, Data, caster};

use crate::debug::{Call, CallReturn, ListenerExtractor, TraceableWorkflow};
use crate::definition::Definition;
use crate::dumper::{DumperInterface, MermaidDumper};
use crate::exception::Result;
use crate::marking::Marking;
use crate::metadata::MetadataSubject;
use crate::transition::Transition;
use crate::transition_blocker::{Parameter, TransitionBlocker};
use crate::transition_blocker_list::TransitionBlockerList;
use crate::workflow_interface::WorkflowInterface;

/// What gives the collector its `iterable $workflows`.
pub type Workflows = Arc<dyn Fn() -> Vec<Arc<dyn WorkflowInterface>> + Send + Sync>;

/// `final class WorkflowDataCollector extends DataCollector implements
/// LateDataCollectorInterface`.
#[derive(Clone, Default)]
pub struct WorkflowDataCollector {
    base: DataCollector,
    /// `None` for a collector read back from a storage.
    workflows: Option<Workflows>,
    listener_extractor: ListenerExtractor,
}

impl std::fmt::Debug for WorkflowDataCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkflowDataCollector")
            .field("data", &self.base.data)
            .finish_non_exhaustive()
    }
}

/// A `Marking` as PHP's object: its private `places` and `context`.
#[derive(Debug)]
struct MarkingObject(Marking);

impl PhpObject for MarkingObject {
    fn class(&self) -> &str {
        Marking::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            Caster::private_key(Marking::CLASS, "places"),
            Value::Array(self.0.get_places()),
        );
        properties.insert(
            Caster::private_key(Marking::CLASS, "context"),
            self.0
                .get_context()
                .map_or(Value::Null, |context| Value::Array(context.clone())),
        );
        properties
    }
}

/// A PHP object of `class` with `properties`.
fn object(class: &'static str, properties: PhpArray) -> Value {
    Value::new_object(
        php2rs_compatibility_tools::value::object::GenericObject::new(class, properties),
    )
}

/// A `Transition` as PHP's object.
fn transition_object(transition: &Transition) -> Value {
    let arcs = |arcs: &[crate::arc::Arc]| {
        Value::Array(PhpArray::list(arcs.iter().map(|arc| {
            object(
                crate::arc::Arc::CLASS,
                php_array!["place" => arc.place.as_str(), "weight" => arc.weight],
            )
        })))
    };
    let mut properties = PhpArray::new();
    properties.insert(
        Caster::private_key(Transition::CLASS, "name"),
        Value::from(transition.get_name()),
    );
    properties.insert(
        Caster::private_key(Transition::CLASS, "fromArcs"),
        arcs(transition.froms()),
    );
    properties.insert(
        Caster::private_key(Transition::CLASS, "toArcs"),
        arcs(transition.tos()),
    );
    object(Transition::CLASS, properties)
}

/// A `TransitionBlocker` as PHP's object.
fn blocker_object(blocker: &TransitionBlocker) -> Value {
    let mut properties = PhpArray::new();
    properties.insert(
        Caster::private_key(TransitionBlocker::CLASS, "message"),
        Value::from(blocker.get_message()),
    );
    properties.insert(
        Caster::private_key(TransitionBlocker::CLASS, "code"),
        Value::from(blocker.get_code()),
    );
    properties.insert(
        Caster::private_key(TransitionBlocker::CLASS, "parameters"),
        Value::Array(
            blocker
                .get_parameters()
                .iter()
                .map(|(name, parameter)| {
                    let value = match parameter {
                        Parameter::Marking(marking) => {
                            Value::new_object(MarkingObject(marking.clone()))
                        }
                        Parameter::Value(value) => value.clone(),
                    };
                    (Key::from(name.as_str()), value)
                })
                .collect(),
        ),
    );
    object(TransitionBlocker::CLASS, properties)
}

/// A `TransitionBlockerList` as PHP's object.
fn blocker_list_object(list: &TransitionBlockerList) -> Value {
    let mut properties = PhpArray::new();
    properties.insert(
        Caster::private_key(TransitionBlockerList::CLASS, "blockers"),
        Value::Array(PhpArray::list(list.iter().map(blocker_object))),
    );
    object(TransitionBlockerList::CLASS, properties)
}

/// A call's `'duration'`.
fn number(duration: Number) -> Value {
    match duration {
        Number::Int(i) => Value::Int(i),
        Number::Float(f) => Value::Float(f),
    }
}

/// One entry of `getCalls()` as PHP's array.
fn call_value(call: &Call) -> Value {
    let mut entry = php_array![
        "method" => call.method,
        "duration" => number(call.duration),
        "args" => PhpArray::list(call.args.iter().cloned()),
        "previousMarking" => call
            .previous_marking
            .clone()
            .map_or(Value::Null, |m| Value::new_object(MarkingObject(m))),
    ];
    match &call.outcome {
        Ok(returned) => {
            let returned = match returned {
                CallReturn::Marking(m) => Value::new_object(MarkingObject(m.clone())),
                CallReturn::Bool(b) => Value::Bool(*b),
                CallReturn::TransitionBlockerList(l) => blocker_list_object(l),
                CallReturn::Transitions(t) => {
                    Value::Array(PhpArray::list(t.iter().map(|t| transition_object(t))))
                }
                CallReturn::Transition(t) => {
                    t.as_ref().map_or(Value::Null, |t| transition_object(t))
                }
            };
            entry.insert("return", returned);
        }
        Err(error) => {
            let mut exception = PhpArray::new();
            exception.insert(
                Key::from_bytes(format!("{}message", Caster::PREFIX_PROTECTED).as_bytes()),
                Value::from(error.message.as_str()),
            );
            entry.insert(
                "exception",
                Value::new_object(
                    php2rs_compatibility_tools::value::object::GenericObject::new(
                        error.class.clone(),
                        exception,
                    ),
                ),
            );
        }
    }
    Value::Array(entry)
}

/// `getDescriptions($definition)`: the descriptions of the places and
/// transitions, by the ids of their nodes.
fn get_descriptions(definition: &Definition) -> PhpArray {
    let metadata_store = definition.get_metadata_store();
    // An empty description is skipped, as Mermaid rejects an empty tooltip and would fail to render the whole diagram
    let description = |subject| match metadata_store.get_metadata("description", subject) {
        Value::String(description) if !description.is_empty() => Some(Value::String(description)),
        _ => None,
    };
    let mut descriptions = PhpArray::new();
    for (id, place) in definition.places().iter().enumerate() {
        if let Some(description) = description(MetadataSubject::Place(place)) {
            descriptions.insert(format!("place{id}").as_str(), description);
        }
    }
    for (id, transition) in definition.get_transitions().iter().enumerate() {
        if let Some(description) = description(MetadataSubject::Transition(transition)) {
            descriptions.insert(format!("transition{id}").as_str(), description);
        }
    }
    descriptions
}

impl WorkflowDataCollector {
    /// `WorkflowDataCollector::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Workflow\\DataCollector\\WorkflowDataCollector";

    /// `new WorkflowDataCollector($workflows, $eventDispatcher)`.
    pub fn new(
        workflows: Vec<Arc<dyn WorkflowInterface>>,
        event_dispatcher: Arc<dyn ListenerIntrospectionInterface>,
    ) -> Self {
        Self {
            base: DataCollector::new(),
            workflows: Some(Arc::new(move || workflows.clone())),
            listener_extractor: ListenerExtractor::new(Some(event_dispatcher)),
        }
    }

    /// `new WorkflowDataCollector($workflows, $eventDispatcher)` with an
    /// iterator of `$workflows` walked when the collector collects.
    pub fn with_lazy_workflows(
        workflows: Workflows,
        event_dispatcher: Arc<dyn ListenerIntrospectionInterface>,
    ) -> Self {
        Self {
            base: DataCollector::new(),
            workflows: Some(workflows),
            listener_extractor: ListenerExtractor::new(Some(event_dispatcher)),
        }
    }

    /// A collector made again from its `__serialize()` data (a profile
    /// read back from a storage).
    pub fn from_serialized(data: &PhpArray) -> Self {
        let mut collector = Self::default();
        collector.base.unserialize(data);
        collector
    }

    /// `lateCollect()`, with what the listener extraction throws.
    ///
    /// # Errors
    ///
    /// The `\LogicException` of a `GuardListener` that listens to a
    /// place event.
    pub fn try_late_collect(&mut self) -> Result<()> {
        let mut workflows_data = match self.data().get(&Key::from("workflows")) {
            Some(Value::Array(workflows)) => workflows.clone(),
            _ => PhpArray::new(),
        };
        for workflow in self
            .workflows
            .as_ref()
            .map_or_default(|workflows| workflows())
        {
            let calls = match workflow.as_ref().downcast_ref::<TraceableWorkflow>() {
                Some(traceable) => {
                    let calls =
                        Value::Array(PhpArray::list(traceable.get_calls().iter().map(call_value)));
                    self.base
                        .clone_var_with(&calls, Self::get_casters())
                        .to_value()
                }
                None => Value::Array(PhpArray::new()),
            };

            // We always use a workflow type because we want to mermaid to
            // create a node for transitions
            let dumper = MermaidDumper::new(
                MermaidDumper::TRANSITION_TYPE_WORKFLOW,
                MermaidDumper::DIRECTION_LEFT_TO_RIGHT,
            )?;
            let dump = dumper.dump(workflow.get_definition(), None, &PhpArray::new());
            let listeners = self.get_event_listeners(workflow.as_ref())?;
            let description = match workflow
                .get_definition()
                .get_metadata_store()
                .get_metadata("description", MetadataSubject::Workflow)
            {
                description @ Value::String(_) => description,
                _ => Value::Null,
            };
            workflows_data.insert(
                Key::from(workflow.get_name()),
                Value::Array(php_array![
                    "dump" => dump,
                    "calls" => calls,
                    "listeners" => listeners,
                    "description" => description,
                    "descriptions" => get_descriptions(workflow.get_definition()),
                ]),
            );
            let mut data = self.data();
            data.insert("workflows", Value::Array(workflows_data.clone()));
            self.base.data = Value::Array(data);
        }
        Ok(())
    }

    /// `$this->data`.
    fn data(&self) -> PhpArray {
        match &self.base.data {
            Value::Array(data) => data.clone(),
            _ => PhpArray::new(),
        }
    }

    /// `getWorkflows()`.
    pub fn get_workflows(&self) -> PhpArray {
        match self.data().get(&Key::from("workflows")) {
            Some(Value::Array(workflows)) => workflows.clone(),
            _ => PhpArray::new(),
        }
    }

    /// `getCallsCount()`.
    pub fn get_calls_count(&self) -> i64 {
        self.get_workflows()
            .values()
            .map(|workflow| match workflow {
                Value::Array(workflow) => match workflow.get(&Key::from("calls")) {
                    Some(Value::Array(calls)) => i64::try_from(calls.len()).unwrap_or(i64::MAX),
                    Some(calls) => Data::from_value(calls)
                        .and_then(|data| data.count().ok())
                        .unwrap_or(0),
                    None => 0,
                },
                _ => 0,
            })
            .sum()
    }

    /// `hash($string)`: `hash('xxh128', $string)`.
    pub fn hash(string: &str) -> String {
        format!(
            "{:032x}",
            twox_hash::XxHash3_128::oneshot(string.as_bytes())
        )
    }

    /// `buildMermaidLiveLink($name)`.
    pub fn build_mermaid_live_link(&self, name: &str) -> String {
        let dump = match self.get_workflows().get(&Key::from(name)) {
            Some(Value::Array(workflow)) => workflow
                .get(&Key::from("dump"))
                .cloned()
                .unwrap_or(Value::Null),
            _ => Value::Null,
        };
        let payload = php_array![
            "code" => dump,
            "mermaid" => "{\"theme\": \"default\"}",
            "autoSync" => false,
        ];
        let json = php2rs_compatibility_tools::value::json::encode(&Value::Array(payload), 0, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default();

        let mut encoder =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        let compressed = encoder
            .write_all(json.as_bytes())
            .and_then(|()| encoder.finish())
            .unwrap_or_default();

        let suffix: String = php2rs_compatibility_tools::value::base64::encode(&compressed)
            .chars()
            .map(|c| match c {
                '+' => '-',
                '/' => '_',
                c => c,
            })
            .collect::<String>()
            .trim_end_matches('=')
            .to_owned();

        format!("https://mermaid.live/edit#pako:{suffix}")
    }

    /// `getCasters()`: the parent's, and those of `TransitionBlocker`
    /// (its code and parameters cut) and `Marking` (its places' names).
    pub fn get_casters() -> Vec<(String, CasterFn)> {
        let mut casters = DataCollector::get_casters();
        casters.push((
            TransitionBlocker::CLASS.to_owned(),
            caster(|_v, mut a, s, _is_nested, _filter| {
                a.remove(&Caster::private_key(TransitionBlocker::CLASS, "code"));
                a.remove(&Caster::private_key(TransitionBlocker::CLASS, "parameters"));

                s.cut += 2;

                Ok(a)
            }),
        ));
        casters.push((
            Marking::CLASS.to_owned(),
            caster(|v, mut a, _s, _is_nested, _filter| {
                if let Some(marking) = v
                    .as_object()
                    .and_then(|o| o.downcast_ref::<MarkingObject>())
                {
                    let places: Vec<Value> = marking
                        .0
                        .get_places()
                        .keys()
                        .map(|key| match key {
                            Key::Int(i) => Value::Int(*i),
                            Key::Str(s) => Value::String(s.clone()),
                        })
                        .collect();
                    a.insert(
                        Key::from(format!("{}.places", Caster::PREFIX_VIRTUAL).as_str()),
                        Value::Array(PhpArray::list(places)),
                    );
                }
                Ok(a)
            }),
        ));
        casters
    }

    /// `getEventListeners($workflow)`.
    fn get_event_listeners(&self, workflow: &dyn WorkflowInterface) -> Result<PhpArray> {
        let definition = workflow.get_definition();
        let listeners = self
            .listener_extractor
            .extract_listeners(workflow.get_name(), definition)?;
        let mut normalized_listeners = PhpArray::new();
        for (place_id, place) in definition.places().iter().enumerate() {
            if let Some(place_listeners) =
                listeners.get(&Key::from(format!("place__{place}").as_str()))
            {
                normalized_listeners.insert(
                    Key::from(format!("place{place_id}").as_str()),
                    place_listeners.clone(),
                );
            }
        }
        for k in 0..definition.get_transitions().len() {
            if let Some(transition_listeners) =
                listeners.get(&Key::from(format!("transition__{k}").as_str()))
            {
                normalized_listeners.insert(
                    Key::from(format!("transition{k}").as_str()),
                    transition_listeners.clone(),
                );
            }
        }

        Ok(normalized_listeners)
    }
}

impl DataCollectorInterface for WorkflowDataCollector {
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
    }

    fn get_name(&self) -> String {
        "workflow".to_owned()
    }

    fn reset(&mut self) {
        self.base.data = Value::Array(PhpArray::new());
    }
}

impl LateDataCollectorInterface for WorkflowDataCollector {
    /// `lateCollect()`. What the listener extraction throws stops the
    /// collection here (the profiler cannot pass it on).
    fn late_collect(&mut self) {
        let _ = self.try_late_collect();
    }
}

impl ProfiledCollector for WorkflowDataCollector {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn template_methods(&self) -> Vec<&'static str> {
        vec![
            "getWorkflows",
            "getCallsCount",
            "hash",
            "buildMermaidLiveLink",
        ]
    }

    fn call_template_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        let string = || {
            arguments
                .first()
                .and_then(Value::to_php_string)
                .map_or_default(|s| s.to_string_lossy().into_owned())
        };
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getworkflows" => Value::Array(self.get_workflows()),
            "getcallscount" => Value::Int(self.get_calls_count()),
            "hash" => Value::from(Self::hash(&string()).as_str()),
            "buildmermaidlivelink" => Value::from(self.build_mermaid_live_link(&string()).as_str()),
            _ => return None,
        }))
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
