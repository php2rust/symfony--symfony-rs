//! A workflow, its registry and its events, called by name on PHP values,
//! checked against `tests/data/objects_by_name.json`, recorded by
//! `oracle/recorders/objects_by_name.php` (`scripts/record.sh
//! objects-by-name`). Each case here makes the same calls as the recorder's
//! case of the same name.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::iteration::{Keys, foreach};
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_workflow::dependency_injection::services::register_classes;
use php2rs_rustfony_workflow::dependency_injection::workflow_object::workflow_value;
use php2rs_rustfony_workflow::dependency_injection::workflow_services::support_strategy_value;
use php2rs_rustfony_workflow::marking_store::MethodMarkingStore;
use php2rs_rustfony_workflow::metadata::InMemoryMetadataStore;
use php2rs_rustfony_workflow::support_strategy::InstanceOfSupportStrategy;
use php2rs_rustfony_workflow::{Definition, InitialPlaces, Registry, Workflow};
use rstest::rstest;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_event_dispatcher::dependency_injection::EventDispatcherObject;

use crate::fixtures::{SUBJECT, Subject};
use crate::workflow_builder::transition;

type Case = Result<Value, Thrown>;

fn call(object: &Value, method: &str, arguments: &[Value]) -> Case {
    let object = object.as_object().unwrap();
    object.call_method(method, arguments).unwrap()
}

fn list<const N: usize>(values: [Case; N]) -> Case {
    let values: Result<Vec<Value>, Thrown> = values.into_iter().collect();
    Ok(PhpArray::list(values?).into())
}

/// `array_map(fn ($object) => $object->$method(), $objects)`.
fn each(objects: &Value, method: &str) -> Case {
    let objects = objects.as_array().unwrap().values();
    let values: Result<Vec<Value>, Thrown> =
        objects.map(|object| call(object, method, &[])).collect();
    Ok(PhpArray::list(values?).into())
}

/// `WorkflowListener` of the recorder.
#[derive(Debug, Default)]
struct Listener(Mutex<PhpArray>);

impl Listener {
    fn log(&self) -> Value {
        self.0.lock().unwrap().clone().into()
    }

    fn add(&self, entry: Value) {
        self.0.lock().unwrap().push(entry).unwrap();
    }

    fn guard(&self, event: &Value) -> Case {
        let transition = call(&call(event, "getTransition", &[])?, "getName", &[])?;
        self.add(list([
            Ok(event.as_object().unwrap().class().into()),
            Ok(transition.clone()),
            call(event, "getWorkflowName", &[]),
            Ok(call(event, "getSubject", &[])?
                .as_object()
                .unwrap()
                .class()
                .into()),
            call(event, "getMetadata", &["color".into(), "draft".into()]),
            call(event, "isBlocked", &[]),
        ])?);
        if transition.identical(&"refuse".into()) {
            call(event, "setBlocked", &[true.into(), "Not today.".into()])?;
        }
        Ok(Value::Null)
    }

    fn completed(&self, event: &Value) -> Case {
        let places = call(&call(event, "getMarking", &[])?, "getPlaces", &[])?;
        let places = places
            .as_array()
            .unwrap()
            .iter()
            .map(|(place, _)| place.to_value());
        self.add(list([
            Ok(event.as_object().unwrap().class().into()),
            call(event, "getContext", &[]),
            Ok(PhpArray::list(places).into()),
        ])?);
        Ok(Value::Null)
    }
}

impl PhpObject for Listener {
    fn class(&self) -> &'static str {
        "WorkflowListener"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Case> {
        let event = &arguments[0];
        Some(match name {
            "guard" => self.guard(event),
            "completed" => self.completed(event),
            "transition" => call(event, "getContext", &[]).and_then(|context| {
                let mut context = context.as_array().unwrap().clone();
                context.insert("by", Value::from("listener"));
                call(event, "setContext", &[context.into()])
            }),
            _ => Err(Thrown::new("DomainException", "No transition.", 3)),
        })
    }
}

fn workflow(listeners: &[(&str, &str)]) -> (Value, Arc<Listener>) {
    register_classes(&mut ClassRegistry::new());
    let listener = Arc::new(Listener::default());
    let dispatcher = EventDispatcherObject::event_dispatcher();
    for (event, method) in listeners {
        let object = Value::Object(Arc::clone(&listener) as _);
        let callable = php_array![0 => object, 1 => *method];
        let arguments = [(*event).into(), callable.into()];
        dispatcher
            .call_method("addListener", &arguments)
            .unwrap()
            .unwrap();
    }
    let metadata = InMemoryMetadataStore::new(
        php_array!["title" => "Articles"],
        php_array!["draft" => php_array!["color" => "red"]],
        Vec::new(),
    );
    let definition = Definition::new(
        ["draft", "review", "published"].map(str::to_owned),
        vec![
            transition("send", ["draft"], ["review"]),
            transition("refuse", ["draft"], ["published"]),
        ],
        InitialPlaces::None,
        Some(Arc::new(metadata)),
    );
    let workflow = Workflow::new(
        Arc::new(definition.unwrap()),
        Some(Arc::new(MethodMarkingStore::new(true, "marking"))),
        Some(Arc::clone(dispatcher.dispatcher())),
        "article",
        None,
    );
    (workflow_value(workflow.unwrap()), listener)
}

fn subject() -> Value {
    Value::Object(Subject::new().object())
}

fn the_questions_of_a_page() -> Case {
    let (workflow, _) = workflow(&[]);
    let subject = subject();
    let ask = |method: &str, name: &str| call(&workflow, method, &[subject.clone(), name.into()]);
    let enabled = call(
        &workflow,
        "getEnabledTransitions",
        std::slice::from_ref(&subject),
    )?;
    list([
        call(&workflow, "getName", &[]),
        ask("can", "send"),
        ask("can", "none"),
        each(&enabled, "getName"),
        call(&ask("getEnabledTransition", "send")?, "getTos", &[]),
        ask("getEnabledTransition", "none"),
        call(
            &call(&workflow, "getMarking", std::slice::from_ref(&subject))?,
            "getPlaces",
            &[],
        ),
    ])
}

fn an_applied_transition() -> Case {
    let (workflow, _) = workflow(&[]);
    let subject = subject();
    let context = php_array!["by" => "editor"];
    let arguments = [subject.clone(), "send".into(), context.into()];
    let marking = call(&workflow, "apply", &arguments)?;
    list([
        call(&marking, "getPlaces", &[]),
        call(&marking, "getContext", &[]),
        call(&subject, "getMarking", &[]),
        call(&workflow, "can", &arguments[..2]),
    ])
}

fn a_guard_that_refuses() -> Case {
    let (workflow, listener) = workflow(&[("workflow.guard", "guard")]);
    let subject = subject();
    let arguments = |name: &str| [subject.clone(), name.into()];
    let blockers = call(
        &workflow,
        "buildTransitionBlockerList",
        &arguments("refuse"),
    )?;
    let blockers = foreach(&**blockers.as_object().unwrap(), Keys::With).unwrap()?;
    let blockers = PhpArray::list(blockers.map(|pair| pair.unwrap().1));
    list([
        each(&blockers.into(), "getMessage"),
        call(&workflow, "can", &arguments("refuse")),
        call(&workflow, "can", &arguments("send")),
        Ok(listener.log()),
    ])
}

fn apply(listeners: &[(&str, &str)], transitions: &[&str]) -> Case {
    let (workflow, _) = workflow(listeners);
    let subject = subject();
    for transition in transitions {
        call(&workflow, "apply", &[subject.clone(), (*transition).into()])?;
    }
    Ok(Value::Null)
}

fn the_context_of_a_listener() -> Case {
    let (workflow, listener) = workflow(&[
        ("workflow.transition", "transition"),
        ("workflow.completed", "completed"),
    ]);
    let context = php_array!["by" => "editor", "note" => "x"];
    let marking = call(
        &workflow,
        "apply",
        &[subject(), "send".into(), context.into()],
    )?;
    list([call(&marking, "getContext", &[]), Ok(listener.log())])
}

fn the_definition() -> Case {
    let (workflow, _) = workflow(&[]);
    let definition = call(&workflow, "getDefinition", &[])?;
    let store = call(&workflow, "getMetadataStore", &[])?;
    let transitions = call(&definition, "getTransitions", &[])?;
    let send = transitions.as_array().unwrap().values().next().unwrap();
    list([
        call(&definition, "getInitialPlaces", &[]),
        call(&definition, "getPlaces", &[]),
        call(send, "getName", &[]),
        call(&store, "getWorkflowMetadata", &[]),
        call(&store, "getPlaceMetadata", &["draft".into()]),
        call(&store, "getTransitionMetadata", std::slice::from_ref(send)),
        call(&store, "getMetadata", &["title".into()]),
        call(&store, "getMetadata", &["color".into(), "draft".into()]),
        call(&store, "getMetadata", &["color".into(), send.clone()]),
        call(
            &call(&definition, "getMetadataStore", &[])?,
            "getMetadata",
            &["title".into()],
        ),
    ])
}

/// `new Registry()`, as the container makes it.
fn registry() -> Value {
    let mut classes = ClassRegistry::new();
    register_classes(&mut classes);
    let class = classes.class(Registry::CLASS).unwrap();
    let constructor = class.constructor.clone().unwrap();
    constructor.call(&PhpArray::new()).unwrap()
}

fn the_registry() -> Case {
    let registry = registry();
    let strategy = Arc::new(InstanceOfSupportStrategy::new(SUBJECT));
    let arguments = [
        workflow(&[]).0,
        support_strategy_value(InstanceOfSupportStrategy::CLASS, strategy),
    ];
    call(&registry, "addWorkflow", &arguments)?;
    let subject = subject();
    let named = |method: &str, name: &str| call(&registry, method, &[subject.clone(), name.into()]);
    let all = call(&registry, "all", std::slice::from_ref(&subject))?;
    list([
        call(&registry, "has", std::slice::from_ref(&subject)),
        named("has", "article"),
        named("has", "other"),
        call(&registry, "has", &[StdClass::object(PhpArray::new())]),
        call(
            &call(&registry, "get", std::slice::from_ref(&subject))?,
            "getName",
            &[],
        ),
        call(&named("get", "article")?, "getName", &[]),
        Ok(i64::try_from(all.as_array().unwrap().len()).unwrap().into()),
    ])
}

fn recorded(name: &str) -> Outcome {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("data/objects_by_name.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    outcome(&case["outcome"]).unwrap()
}

#[rstest]
#[case::the_questions_of_a_page("the_questions_of_a_page", the_questions_of_a_page())]
#[case::an_applied_transition("an_applied_transition", an_applied_transition())]
#[case::a_guard_that_refuses("a_guard_that_refuses", a_guard_that_refuses())]
#[case::a_refused_transition(
    "a_refused_transition",
    apply(&[("workflow.guard", "guard")], &["refuse"])
)]
#[case::the_context_of_a_listener("the_context_of_a_listener", the_context_of_a_listener())]
#[case::a_listener_that_throws(
    "a_listener_that_throws",
    apply(&[("workflow.enter", "fail")], &["send"])
)]
#[case::an_unknown_transition("an_unknown_transition", apply(&[], &["none"]))]
#[case::a_transition_of_another_place(
    "a_transition_of_another_place",
    apply(&[], &["send", "send"])
)]
#[case::the_definition("the_definition", the_definition())]
#[case::the_registry("the_registry", the_registry())]
#[case::no_workflow_for_the_object(
    "no_workflow_for_the_object",
    call(&registry(), "get", &[subject()])
)]
fn the_workflow_does_what_php_does(#[case] name: &str, #[case] actual: Case) {
    let actual = match actual {
        Ok(value) => Outcome::Value(value),
        Err(thrown) => Outcome::Throws {
            class: thrown.class,
            message: thrown.message.to_string(),
        },
    };
    assert_eq!(actual, recorded(name));
}
