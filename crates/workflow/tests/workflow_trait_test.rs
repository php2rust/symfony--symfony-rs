//! Port of Tests/WorkflowTraitTest.php.
//!
//! Upstream: symfony/workflow Tests/WorkflowTraitTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_rustfony_workflow::event::EnteredEvent;
use php2rs_rustfony_workflow::marking_store::{MarkingStoreInterface, MethodMarkingStore};
use php2rs_rustfony_workflow::metadata::{InMemoryMetadataStore, MetadataStoreInterface};
use php2rs_rustfony_workflow::{
    Definition, InitialPlaces, InjectedWorkflow, Marking, Transition, TransitionBlockerList,
    Workflow, WorkflowInterface, WorkflowTrait,
};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener};

use crate::fixtures::{Subject, places_array};
use crate::workflow_builder::transition;

/// `new class { use WorkflowTrait; }`.
#[derive(Debug, Default)]
struct Facade(InjectedWorkflow);

impl WorkflowTrait for Facade {
    fn workflow_class(&self) -> &'static str {
        "class@anonymous"
    }

    fn injected_workflow(&self) -> &InjectedWorkflow {
        &self.0
    }
}

/// `new Definition(['a', 'b'], [new Transition('go', 'a', 'b')], null, $metadataStore)`.
fn definition(metadata_store: Option<Arc<dyn MetadataStoreInterface>>) -> Arc<Definition> {
    Arc::new(
        Definition::new(
            vec!["a".to_owned(), "b".to_owned()],
            vec![transition("go", ["a"], ["b"])],
            InitialPlaces::None,
            metadata_store,
        )
        .unwrap(),
    )
}

/// Every public method of the `Workflow` class, by its Rust signature.
/// The compiler checks that `T` has each of them.
#[expect(
    clippy::type_complexity,
    reason = "the signatures of the methods, as the test compares them"
)]
fn methods<T: WorkflowInterface>() -> (
    fn(&T, &Object, &PhpArray) -> php2rs_rustfony_workflow::Result<Marking>,
    fn(&T, &Object, &str) -> php2rs_rustfony_workflow::Result<bool>,
    fn(&T, &Object, &str) -> php2rs_rustfony_workflow::Result<TransitionBlockerList>,
    fn(&T, &Object, &str, PhpArray) -> php2rs_rustfony_workflow::Result<Marking>,
    fn(&T, &Object) -> php2rs_rustfony_workflow::Result<Vec<Arc<Transition>>>,
    fn(&T, &Object, &str) -> php2rs_rustfony_workflow::Result<Option<Arc<Transition>>>,
    fn(&T) -> &str,
    fn(&T) -> &Arc<Definition>,
    fn(&T) -> &Arc<dyn MarkingStoreInterface>,
    fn(&T) -> &Arc<dyn MetadataStoreInterface>,
) {
    (
        T::get_marking,
        T::can,
        T::build_transition_blocker_list,
        T::apply,
        T::get_enabled_transitions,
        T::get_enabled_transition,
        T::get_name,
        T::get_definition,
        T::get_marking_store,
        T::get_metadata_store,
    )
}

#[test]
fn testTheTraitExposesEveryMethodOfTheWorkflowClass() {
    let _ = methods::<Workflow>();
    let _ = methods::<Facade>();
}

#[test]
fn testTheTraitDelegatesToTheWorkflow() {
    let metadata_store: Arc<dyn MetadataStoreInterface> = Arc::new(InMemoryMetadataStore::new(
        php_array!["title" => "My workflow"],
        PhpArray::new(),
        Vec::new(),
    ));
    let definition = definition(Some(metadata_store.clone()));
    let marking_store: Arc<dyn MarkingStoreInterface> =
        Arc::new(MethodMarkingStore::new(true, "marking"));
    let workflow = Workflow::new(
        definition.clone(),
        Some(marking_store.clone()),
        None,
        "my_workflow",
        None,
    )
    .unwrap();

    let facade = Facade::default();
    facade.set_workflow(workflow).unwrap();
    let subject = Subject::new();
    let object = subject.object();

    assert_eq!("my_workflow", facade.get_name());
    assert!(Arc::ptr_eq(&definition, facade.get_definition()));
    assert!(std::ptr::addr_eq(
        Arc::as_ptr(&marking_store),
        Arc::as_ptr(facade.get_marking_store())
    ));
    assert!(std::ptr::addr_eq(
        Arc::as_ptr(&metadata_store),
        Arc::as_ptr(facade.get_metadata_store())
    ));
    assert_eq!(
        places_array(&[("a", 1)]),
        facade
            .get_marking(&object, &PhpArray::new())
            .unwrap()
            .get_places()
    );
    assert!(facade.can(&object, "go").unwrap());
    assert!(
        facade
            .build_transition_blocker_list(&object, "go")
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        "go",
        facade
            .get_enabled_transition(&object, "go")
            .unwrap()
            .unwrap()
            .get_name()
    );
    assert_eq!(1, facade.get_enabled_transitions(&object).unwrap().len());
    assert_eq!(
        places_array(&[("b", 1)]),
        facade
            .apply(&object, "go", php_array!["foo" => "bar"])
            .unwrap()
            .get_places()
    );
    assert_eq!(
        Value::Array(php_array!["foo" => "bar"]),
        subject.get_context()
    );
    assert!(!facade.can(&object, "go").unwrap());
}

#[test]
fn testTheTraitForwardsTheContextOfGetMarking() {
    let dispatcher = Arc::new(EventDispatcher::new());
    let context = Arc::new(Mutex::new(None));
    let seen = context.clone();
    dispatcher
        .add_listener(
            "workflow.entered",
            Listener::closure(move |event, _, _| {
                let event = event.downcast_ref::<EnteredEvent>().unwrap();
                *seen.lock().unwrap() = Some(event.get_context().clone());
                Ok(())
            }),
            0,
        )
        .unwrap();
    let facade = Facade::default();
    facade
        .set_workflow(
            Workflow::new(
                definition(None),
                Some(Arc::new(MethodMarkingStore::new(true, "marking"))),
                Some(dispatcher),
                Workflow::UNNAMED,
                None,
            )
            .unwrap(),
        )
        .unwrap();

    facade
        .get_marking(&Subject::new().object(), &php_array!["foo" => "bar"])
        .unwrap();

    assert_eq!(Some(php_array!["foo" => "bar"]), *context.lock().unwrap());
}

#[test]
fn testTheClassCanImplementTheWorkflowInterface() {
    let facade = Arc::new(Facade::default());
    facade
        .set_workflow(
            Workflow::new(
                Arc::new(
                    Definition::new(vec!["a".to_owned()], Vec::new(), InitialPlaces::None, None)
                        .unwrap(),
                ),
                None,
                None,
                "my_workflow",
                None,
            )
            .unwrap(),
        )
        .unwrap();
    let facade: Arc<dyn WorkflowInterface> = facade;

    assert_eq!("my_workflow", facade.get_name());
}

/// The trait's property is `readonly`.
#[test]
fn the_workflow_is_set_once() {
    let facade = Facade::default();
    let workflow = Workflow::new(definition(None), None, None, "first", None).unwrap();
    facade.set_workflow(workflow.clone()).unwrap();

    let error = facade.set_workflow(workflow).unwrap_err();

    assert_eq!(
        (
            "Error",
            "Cannot modify readonly property class@anonymous::$workflow"
        ),
        (error.class_name(), error.message())
    );
}
