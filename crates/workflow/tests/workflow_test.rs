//! Upstream: symfony/workflow Tests/WorkflowTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_rustfony_workflow::event::{EnteredEvent, GuardEvent, TransitionEvent, workflow_event};
use php2rs_rustfony_workflow::marking_store::{MarkingStoreInterface, MethodMarkingStore};
use php2rs_rustfony_workflow::workflow_interface::same_workflow;
use php2rs_rustfony_workflow::{
    Arc as WfArc, Class, Definition, InitialPlaces, Marking, TransitionBlocker,
    TransitionBlockerList, Workflow, WorkflowEvents, WorkflowInterface,
};
use rstest::rstest;
use symfony_event_dispatcher::{
    EventDispatcher, EventDispatcherInterface as _, EventObject, Listener, Throwable,
};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use crate::fixtures::{Subject, places_array};
use crate::workflow_builder::{
    create_complex_workflow_definition, create_simple_workflow_definition,
    create_workflow_with_same_name_back_transition, create_workflow_with_same_name_transition,
    definition, range, transition,
};

/// The recorded listener calls: event name and transition name.
type Calls = Arc<Mutex<Vec<(String, Option<String>)>>>;

const WORKFLOW_TEST: &str = "Symfony\\Component\\Workflow\\Tests\\WorkflowTest";

fn store() -> Arc<dyn MarkingStoreInterface> {
    Arc::new(MethodMarkingStore::default())
}

fn workflow(definition: Definition) -> Arc<Workflow> {
    Workflow::new(
        Arc::new(definition),
        Some(store()),
        None,
        Workflow::UNNAMED,
        None,
    )
    .unwrap()
}

fn workflow_with(
    definition: Definition,
    dispatcher: Arc<dyn EventDispatcherInterface>,
    name: &str,
) -> Arc<Workflow> {
    Workflow::new(
        Arc::new(definition),
        Some(store()),
        Some(dispatcher),
        name,
        None,
    )
    .unwrap()
}

fn none() -> PhpArray {
    PhpArray::new()
}

fn can(workflow: &Workflow, subject: &Subject, transition: &str) -> bool {
    workflow.can(&subject.object(), transition).unwrap()
}

/// `$this->assertPlaces($expected, $marking)`: the places, sorted by name.
fn assert_places(expected: &[(&str, i64)], marking: &Marking) {
    let mut places: Vec<(String, i64)> = marking.places().to_vec();
    places.sort();
    let expected: Vec<(String, i64)> = expected
        .iter()
        .map(|(p, c)| ((*p).to_owned(), *c))
        .collect();
    assert_eq!(expected, places);
}

/// `EventDispatcherMock`: records the names it dispatches.
#[derive(Default)]
struct EventDispatcherMock {
    dispatched_events: Mutex<Vec<String>>,
}

impl EventDispatcherInterface for EventDispatcherMock {
    fn dispatch(&self, _event: &mut dyn EventObject, name: Option<&str>) -> Result<(), Throwable> {
        self.dispatched_events
            .lock()
            .unwrap()
            .push(name.unwrap_or_default().to_owned());
        Ok(())
    }
}

impl EventDispatcherMock {
    fn events(&self) -> Vec<String> {
        self.dispatched_events.lock().unwrap().clone()
    }
}

fn listener(function: impl Fn(&mut dyn EventObject) + Send + Sync + 'static) -> Listener {
    Listener::closure(move |event, _, _| {
        function(event);
        Ok(())
    })
}

fn add(dispatcher: &EventDispatcher, name: &str, listener: Listener) {
    dispatcher.add_listener(name, listener, 0).unwrap();
}

fn block_guard() -> Listener {
    listener(|event| {
        event
            .downcast_mut::<GuardEvent>()
            .unwrap()
            .set_blocked_by(true, None, Some(WORKFLOW_TEST));
    })
}

#[test]
fn testGetMarkingWithEmptyDefinition() {
    let subject = Subject::new();
    let workflow = workflow(definition(&[], vec![]));
    let error = workflow
        .get_marking(&subject.object(), &none())
        .unwrap_err();
    assert_eq!(Class::Logic, error.class());
    assert_eq!(
        "The Marking is empty and there is no initial place for workflow \"unnamed\".",
        error.message()
    );
}

#[test]
fn testGetMarkingWithImpossiblePlace() {
    let subject = Subject::new();
    subject.set_marking(&[("nope", 1)]);
    let workflow = workflow(definition(&[], vec![]));
    let error = workflow
        .get_marking(&subject.object(), &none())
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Workflow\\Exception\\LogicException"));
    assert!(
        error
            .message()
            .contains("Place \"nope\" is not valid for workflow \"unnamed\".")
    );
}

#[test]
fn testGetMarkingWithEmptyInitialMarking() {
    let subject = Subject::new();
    let workflow = workflow(create_complex_workflow_definition());
    let marking = workflow.get_marking(&subject.object(), &none()).unwrap();
    assert!(marking.has("a"));
    assert_eq!(
        Value::Array(places_array(&[("a", 1)])),
        subject.get_marking()
    );
}

#[test]
fn testGetMarkingWithExistingMarking() {
    let subject = Subject::new();
    subject.set_marking(&[("b", 1), ("c", 1)]);
    let workflow = workflow(create_complex_workflow_definition());
    let marking = workflow.get_marking(&subject.object(), &none()).unwrap();
    assert!(marking.has("b"));
    assert!(marking.has("c"));
}

#[test]
fn testCanWithUnexistingTransition() {
    let subject = Subject::new();
    let workflow = workflow(create_complex_workflow_definition());
    assert!(!can(&workflow, &subject, "foobar"));
}

#[test]
fn testCan() {
    let subject = Subject::new();
    let workflow = workflow(create_complex_workflow_definition());

    assert!(can(&workflow, &subject, "t1"));
    assert!(!can(&workflow, &subject, "t2"));

    subject.set_marking(&[("b", 1)]);
    assert!(!can(&workflow, &subject, "t1"));
    // In a workflow net, all "from" places should contain a token to
    // enable the transition.
    assert!(!can(&workflow, &subject, "t2"));

    subject.set_marking(&[("b", 1), ("c", 1)]);
    assert!(!can(&workflow, &subject, "t1"));
    assert!(can(&workflow, &subject, "t2"));

    subject.set_marking(&[("f", 1)]);
    assert!(!can(&workflow, &subject, "t5"));
    assert!(can(&workflow, &subject, "t6"));
}

#[test]
fn testCanWithGuard() {
    let subject = Subject::new();
    let dispatcher = Arc::new(EventDispatcher::new());
    add(
        &dispatcher,
        "workflow.workflow_name.guard.t1",
        block_guard(),
    );
    let workflow = workflow_with(
        create_complex_workflow_definition(),
        dispatcher,
        "workflow_name",
    );
    assert!(!can(&workflow, &subject, "t1"));
}

#[test]
fn testCanDoesNotTriggerGuardEventsForNotEnabledTransitions() {
    let subject = Subject::new();
    let guarded = Arc::new(Mutex::new(Vec::new()));
    let dispatcher = Arc::new(EventDispatcher::new());
    let workflow = workflow_with(
        create_complex_workflow_definition(),
        dispatcher.clone(),
        "workflow_name",
    );
    workflow.apply(&subject.object(), "t1", none()).unwrap();
    workflow.apply(&subject.object(), "t2", none()).unwrap();

    for name in ["t3", "t4"] {
        let guarded = guarded.clone();
        add(
            &dispatcher,
            &format!("workflow.workflow_name.guard.{name}"),
            listener(move |_| {
                guarded
                    .lock()
                    .unwrap()
                    .push(format!("workflow_name.guard.{name}"));
            }),
        );
    }
    workflow.can(&subject.object(), "t3").unwrap();

    assert_eq!(
        vec!["workflow_name.guard.t3".to_owned()],
        *guarded.lock().unwrap()
    );
}

#[test]
fn testCanWithSameNameTransition() {
    let workflow = workflow(create_workflow_with_same_name_transition());
    let subject = Subject::new();
    assert!(can(&workflow, &subject, "a_to_bc"));
    assert!(!can(&workflow, &subject, "b_to_c"));
    assert!(!can(&workflow, &subject, "to_a"));

    subject.set_marking(&[("b", 1)]);
    assert!(!can(&workflow, &subject, "a_to_bc"));
    assert!(can(&workflow, &subject, "b_to_c"));
    assert!(can(&workflow, &subject, "to_a"));
}

#[test]
fn testBuildTransitionBlockerListReturnsUndefinedTransition() {
    let subject = Subject::new();
    let workflow = workflow(create_simple_workflow_definition());
    let error = workflow
        .build_transition_blocker_list(&subject.object(), "404 Not Found")
        .unwrap_err();
    assert_eq!(Class::UndefinedTransition, error.class());
    assert_eq!(
        "Transition \"404 Not Found\" is not defined for workflow \"unnamed\".",
        error.message()
    );
}

#[test]
fn testBuildTransitionBlockerList() {
    let subject = Subject::new();
    let workflow = workflow(create_complex_workflow_definition());
    let empty = |name: &str| {
        workflow
            .build_transition_blocker_list(&subject.object(), name)
            .unwrap()
            .is_empty()
    };

    assert!(empty("t1"));
    assert!(!empty("t2"));

    subject.set_marking(&[("b", 1)]);
    assert!(!empty("t1"));
    assert!(!empty("t2"));

    subject.set_marking(&[("b", 1), ("c", 1)]);
    assert!(!empty("t1"));
    assert!(empty("t2"));

    subject.set_marking(&[("f", 1)]);
    assert!(!empty("t5"));
    assert!(empty("t6"));
}

#[test]
fn testBuildTransitionBlockerListReturnsReasonsProvidedByMarking() {
    let subject = Subject::new();
    let workflow = workflow(create_complex_workflow_definition());
    let list = workflow
        .build_transition_blocker_list(&subject.object(), "t2")
        .unwrap();
    assert_eq!(1, list.count());
    let blockers: Vec<_> = list.iter().collect();
    assert_eq!(
        "The marking does not enable the transition.",
        blockers[0].get_message()
    );
    assert_eq!(
        "19beefc8-6b1e-4716-9d07-a39bd6d16e34",
        blockers[0].get_code()
    );
}

#[test]
fn testBuildTransitionBlockerListReturnsReasonsProvidedInGuards() {
    let subject = Subject::new();
    let dispatcher = Arc::new(EventDispatcher::new());
    let workflow = workflow_with(
        create_simple_workflow_definition(),
        dispatcher.clone(),
        "unnamed",
    );

    let guard =
        |f: fn(&mut GuardEvent)| listener(move |e| f(e.downcast_mut::<GuardEvent>().unwrap()));
    add(
        &dispatcher,
        "workflow.guard",
        guard(|event| {
            event.add_transition_blocker(TransitionBlocker::new(
                "Transition blocker 1",
                "blocker_1",
            ));
            event.add_transition_blocker(TransitionBlocker::new(
                "Transition blocker 2",
                "blocker_2",
            ));
        }),
    );
    add(
        &dispatcher,
        "workflow.guard",
        guard(|event| {
            event.add_transition_blocker(TransitionBlocker::new(
                "Transition blocker 3",
                "blocker_3",
            ));
        }),
    );
    add(
        &dispatcher,
        "workflow.guard",
        guard(|event| event.set_blocked_by(true, None, Some(WORKFLOW_TEST))),
    );
    add(
        &dispatcher,
        "workflow.guard",
        guard(|event| {
            event.set_blocked_by(true, Some("You should not pass !!"), Some(WORKFLOW_TEST));
        }),
    );

    let list = workflow
        .build_transition_blocker_list(&subject.object(), "t1")
        .unwrap();
    assert_eq!(5, list.count());
    let blockers: Vec<_> = list.iter().collect();
    assert_eq!("Transition blocker 1", blockers[0].get_message());
    assert_eq!("blocker_1", blockers[0].get_code());
    assert_eq!("Transition blocker 2", blockers[1].get_message());
    assert_eq!("blocker_2", blockers[1].get_code());
    assert_eq!("Transition blocker 3", blockers[2].get_message());
    assert_eq!("blocker_3", blockers[2].get_code());
    assert_eq!(
        "The transition has been blocked by a guard (Symfony\\Component\\Workflow\\Tests\\WorkflowTest).",
        blockers[3].get_message()
    );
    assert_eq!(
        "e8b5bbb9-5913-4b98-bfa6-65dbd228a82a",
        blockers[3].get_code()
    );
    assert_eq!("You should not pass !!", blockers[4].get_message());
    assert_eq!(
        "e8b5bbb9-5913-4b98-bfa6-65dbd228a82a",
        blockers[4].get_code()
    );
}

#[test]
fn testApplyWithNotExisingTransition() {
    let subject = Subject::new();
    let workflow = workflow(create_complex_workflow_definition());
    let context = php_array!["lorem" => "ipsum"];
    let error = workflow
        .apply(&subject.object(), "404 Not Found", context.clone())
        .unwrap_err();
    assert_eq!(Class::UndefinedTransition, error.class());
    assert_eq!(
        "Transition \"404 Not Found\" is not defined for workflow \"unnamed\".",
        error.message()
    );
    assert_eq!(Some(&context), error.get_context());
}

#[test]
fn testApplyWithNotEnabledTransition() {
    let subject = Subject::new();
    let workflow = workflow(create_complex_workflow_definition());
    let context = php_array!["lorem" => "ipsum"];
    let error = workflow
        .apply(&subject.object(), "t2", context.clone())
        .unwrap_err();
    assert_eq!(Class::NotEnabledTransition, error.class());
    assert_eq!(
        "Cannot apply transition \"t2\" on workflow \"unnamed\".",
        error.message()
    );
    let list = error.get_transition_blocker_list().unwrap();
    assert_eq!(1, list.count());
    assert_eq!(
        "The marking does not enable the transition.",
        list.iter().next().unwrap().get_message()
    );
    let this: Arc<dyn WorkflowInterface> = workflow;
    assert!(same_workflow(error.get_workflow().unwrap(), &this));
    assert!(Arc::ptr_eq(error.get_subject().unwrap(), &subject.object()));
    assert_eq!(Some("t2"), error.get_transition_name());
    assert_eq!(Some(&context), error.get_context());
}

#[test]
fn testApply() {
    let subject = Subject::new();
    let workflow = workflow(create_complex_workflow_definition());
    let marking = workflow.apply(&subject.object(), "t1", none()).unwrap();
    assert!(!marking.has("a"));
    assert!(marking.has("b"));
    assert!(marking.has("c"));
}

#[test]
fn testApplyWithSameNameTransition() {
    let subject = Subject::new();
    let workflow = workflow(create_workflow_with_same_name_transition());
    let apply = |name: &str| workflow.apply(&subject.object(), name, none()).unwrap();

    assert_places(&[("b", 1), ("c", 1)], &apply("a_to_bc"));
    // Two tokens in "a".
    assert_places(&[("a", 2)], &apply("to_a"));
    apply("a_to_bc");
    assert_places(&[("a", 1), ("c", 2)], &apply("b_to_c"));
    assert_places(&[("a", 2), ("c", 1)], &apply("to_a"));
}

#[test]
fn testApplyWithSameNameTransition2() {
    let subject = Subject::new();
    subject.set_marking(&[("a", 1), ("b", 1)]);
    let workflow = workflow(definition(
        &range('a', 'd'),
        vec![transition("t", ["a"], ["c"]), transition("t", ["b"], ["d"])],
    ));
    let marking = workflow.apply(&subject.object(), "t", none()).unwrap();
    assert!(!marking.has("a"));
    assert!(!marking.has("b"));
    assert!(marking.has("c"));
    assert!(marking.has("d"));
}

#[test]
fn testApplyWithSameNameTransition3() {
    let subject = Subject::new();
    subject.set_marking(&[("a", 1)]);
    let workflow = workflow(definition(
        &range('a', 'd'),
        vec![
            transition("t", ["a"], ["b"]),
            transition("t", ["b"], ["c"]),
            transition("t", ["c"], ["d"]),
        ],
    ));
    let marking = workflow.apply(&subject.object(), "t", none()).unwrap();
    // We want to make sure we do not end up in "d".
    assert!(marking.has("b"));
    assert!(!marking.has("d"));
}

#[test]
fn testApplyWithEventDispatcher() {
    let subject = Subject::new();
    let dispatcher = Arc::new(EventDispatcherMock::default());
    let workflow = workflow_with(
        create_complex_workflow_definition(),
        dispatcher.clone(),
        "workflow_name",
    );
    let expected = [
        "workflow.entered",
        "workflow.workflow_name.entered",
        "workflow.workflow_name.entered.a",
        "workflow.guard",
        "workflow.workflow_name.guard",
        "workflow.workflow_name.guard.t1",
        "workflow.leave",
        "workflow.workflow_name.leave",
        "workflow.workflow_name.leave.a",
        "workflow.transition",
        "workflow.workflow_name.transition",
        "workflow.workflow_name.transition.t1",
        "workflow.enter",
        "workflow.workflow_name.enter",
        "workflow.workflow_name.enter.b",
        "workflow.workflow_name.enter.c",
        "workflow.entered",
        "workflow.workflow_name.entered",
        "workflow.workflow_name.entered.b",
        "workflow.workflow_name.entered.c",
        "workflow.completed",
        "workflow.workflow_name.completed",
        "workflow.workflow_name.completed.t1",
        // Following events are fired because of announce() method.
        "workflow.announce",
        "workflow.workflow_name.announce",
        "workflow.guard",
        "workflow.workflow_name.guard",
        "workflow.workflow_name.guard.t2",
        "workflow.workflow_name.announce.t2",
    ];
    workflow.apply(&subject.object(), "t1", none()).unwrap();
    assert_eq!(expected.to_vec(), dispatcher.events());
}

#[rstest]
#[case::disabled(false, php_array![Workflow::DISABLE_ANNOUNCE_EVENT => true])]
#[case::enabled(true, php_array![Workflow::DISABLE_ANNOUNCE_EVENT => false])]
#[case::default(true, php_array![])]
fn testApplyWithEventDispatcherForAnnounce(#[case] fired: bool, #[case] context: PhpArray) {
    let subject = Subject::new();
    let dispatcher = Arc::new(EventDispatcherMock::default());
    let workflow = workflow_with(
        create_complex_workflow_definition(),
        dispatcher.clone(),
        "workflow_name",
    );
    workflow.apply(&subject.object(), "t1", context).unwrap();
    assert_eq!(
        fired,
        dispatcher
            .events()
            .iter()
            .any(|e| e == "workflow.workflow_name.announce")
    );
}

fn a_b_c_definition() -> Definition {
    definition(
        &["a".to_owned(), "b".to_owned(), "c".to_owned()],
        vec![
            transition("a-b", ["a"], ["b"]),
            transition("a-c", ["a"], ["c"]),
        ],
    )
}

#[test]
fn testApplyDispatchesWithDisableEventInContext() {
    let subject = Subject::new();
    let dispatcher = Arc::new(EventDispatcherMock::default());
    let workflow = workflow_with(a_b_c_definition(), dispatcher.clone(), "workflow_name");
    let expected = [
        "workflow.guard",
        "workflow.workflow_name.guard",
        "workflow.workflow_name.guard.a-b",
        "workflow.transition",
        "workflow.workflow_name.transition",
        "workflow.workflow_name.transition.a-b",
    ];
    workflow
        .apply(
            &subject.object(),
            "a-b",
            php_array![
                Workflow::DISABLE_LEAVE_EVENT => true,
                Workflow::DISABLE_ENTER_EVENT => true,
                Workflow::DISABLE_ENTERED_EVENT => true,
                Workflow::DISABLE_COMPLETED_EVENT => true,
                Workflow::DISABLE_ANNOUNCE_EVENT => true,
            ],
        )
        .unwrap();
    assert_eq!(expected.to_vec(), dispatcher.events());
}

#[test]
fn testApplyDispatchesNoEventsWhenSpecifiedByDefinition() {
    let subject = Subject::new();
    let dispatcher = Arc::new(EventDispatcherMock::default());
    let workflow = Workflow::new(
        Arc::new(a_b_c_definition()),
        Some(store()),
        Some(dispatcher.clone()),
        "workflow_name",
        Some(vec![]),
    )
    .unwrap();
    let expected = [
        "workflow.guard",
        "workflow.workflow_name.guard",
        "workflow.workflow_name.guard.a-b",
    ];
    workflow.apply(&subject.object(), "a-b", none()).unwrap();
    assert_eq!(expected.to_vec(), dispatcher.events());
}

/// `new Workflow(<complex definition>, ..., $name, $eventsToDispatch)`.
fn with_events_to_dispatch(
    dispatcher: &Arc<EventDispatcherMock>,
    name: &str,
    events_to_dispatch: &[&str],
) -> php2rs_rustfony_workflow::Result<Arc<Workflow>> {
    Workflow::new(
        Arc::new(create_complex_workflow_definition()),
        Some(store()),
        Some(dispatcher.clone()),
        name,
        Some(events_to_dispatch.iter().map(|&e| e.to_owned()).collect()),
    )
}

#[test]
fn testApplyDoesNotDispatchEventsBlockListedInEventsToDispatch() {
    let subject = Subject::new();
    let dispatcher = Arc::new(EventDispatcherMock::default());
    // `!workflow.announce` = fire every event except `workflow.announce`.
    let workflow =
        with_events_to_dispatch(&dispatcher, "workflow_name", &["!workflow.announce"]).unwrap();
    workflow.apply(&subject.object(), "t1", none()).unwrap();
    workflow.apply(&subject.object(), "t2", none()).unwrap();

    let events = dispatcher.events();
    assert!(
        events
            .iter()
            .any(|event| event == "workflow.workflow_name.transition"),
        "{events:?}"
    );
    assert!(
        !events.iter().any(|event| event.contains("announce")),
        "{events:?}"
    );
}

/// The class and message of the exception of the constructor.
fn events_to_dispatch_error(name: &str, events_to_dispatch: &[&str]) -> (String, String) {
    let dispatcher = Arc::new(EventDispatcherMock::default());
    let error = with_events_to_dispatch(&dispatcher, name, events_to_dispatch)
        .err()
        .unwrap();
    (error.class_name().to_owned(), error.message().to_owned())
}

#[test]
fn testBlockListingGuardEventThrows() {
    assert_eq!(
        (
            "Symfony\\Component\\Workflow\\Exception\\InvalidArgumentException".to_owned(),
            "The \"workflow.guard\" event cannot be disabled in $eventsToDispatch for workflow \"workflow_name\": it is always dispatched.".to_owned()
        ),
        events_to_dispatch_error("workflow_name", &["!workflow.guard"])
    );
}

#[test]
fn testMixingAllowListAndBlockListInEventsToDispatchThrows() {
    assert_eq!(
        (
            "Symfony\\Component\\Workflow\\Exception\\InvalidArgumentException".to_owned(),
            "Cannot mix allow-list and block-list entries in $eventsToDispatch for workflow \"mixed\": every entry must start with \"!\" (block-list mode) or none of them must (allow-list mode).".to_owned()
        ),
        events_to_dispatch_error("mixed", &["workflow.completed", "!workflow.announce"])
    );
}

#[test]
fn testApplyOnlyDispatchesEventsThatHaveBeenSpecifiedByDefinition() {
    let subject = Subject::new();
    let dispatcher = Arc::new(EventDispatcherMock::default());
    let workflow = Workflow::new(
        Arc::new(a_b_c_definition()),
        Some(store()),
        Some(dispatcher.clone()),
        "workflow_name",
        Some(vec![WorkflowEvents::COMPLETED.to_owned()]),
    )
    .unwrap();
    let expected = [
        "workflow.guard",
        "workflow.workflow_name.guard",
        "workflow.workflow_name.guard.a-b",
        "workflow.completed",
        "workflow.workflow_name.completed",
        "workflow.workflow_name.completed.a-b",
    ];
    workflow.apply(&subject.object(), "a-b", none()).unwrap();
    assert_eq!(expected.to_vec(), dispatcher.events());
}

#[test]
fn testApplyDoesNotTriggerExtraGuardWithEventDispatcher() {
    let subject = Subject::new();
    let dispatcher = Arc::new(EventDispatcherMock::default());
    let workflow = workflow_with(a_b_c_definition(), dispatcher.clone(), "workflow_name");
    let expected = [
        "workflow.entered",
        "workflow.workflow_name.entered",
        "workflow.workflow_name.entered.a",
        "workflow.guard",
        "workflow.workflow_name.guard",
        "workflow.workflow_name.guard.a-b",
        "workflow.leave",
        "workflow.workflow_name.leave",
        "workflow.workflow_name.leave.a",
        "workflow.transition",
        "workflow.workflow_name.transition",
        "workflow.workflow_name.transition.a-b",
        "workflow.enter",
        "workflow.workflow_name.enter",
        "workflow.workflow_name.enter.b",
        "workflow.entered",
        "workflow.workflow_name.entered",
        "workflow.workflow_name.entered.b",
        "workflow.completed",
        "workflow.workflow_name.completed",
        "workflow.workflow_name.completed.a-b",
        "workflow.announce",
        "workflow.workflow_name.announce",
    ];
    workflow.apply(&subject.object(), "a-b", none()).unwrap();
    assert_eq!(expected.to_vec(), dispatcher.events());
}

#[test]
fn testApplyWithContext() {
    let subject = Subject::new();
    let dispatcher = Arc::new(EventDispatcher::new());
    add(
        &dispatcher,
        "workflow.transition",
        listener(|event| {
            let event = event.downcast_mut::<TransitionEvent>().unwrap();
            let mut context = event.get_context().clone();
            context.insert("user", Value::string("admin"));
            event.set_context(context);
        }),
    );
    let workflow = workflow_with(create_complex_workflow_definition(), dispatcher, "unnamed");
    workflow
        .apply(&subject.object(), "t1", php_array!["foo" => "bar"])
        .unwrap();
    assert_eq!(
        Value::Array(php_array!["foo" => "bar", "user" => "admin"]),
        subject.get_context()
    );
}

#[test]
fn testEventName() {
    let subject = Subject::new();
    let dispatcher = Arc::new(EventDispatcher::new());
    let name = "workflow_name";
    let workflow = workflow_with(
        create_complex_workflow_definition(),
        dispatcher.clone(),
        name,
    );
    let calls = Arc::new(Mutex::new(0));
    for event_name in [
        "workflow.guard",
        "workflow.leave",
        "workflow.transition",
        "workflow.enter",
        "workflow.entered",
        "workflow.announce",
    ] {
        let calls = calls.clone();
        add(
            &dispatcher,
            event_name,
            listener(move |event| {
                assert_eq!(name, workflow_event(event).unwrap().get_workflow_name());
                *calls.lock().unwrap() += 1;
            }),
        );
    }
    workflow.apply(&subject.object(), "t1", none()).unwrap();
    assert!(*calls.lock().unwrap() > 0);
}

#[test]
fn testEventContext() {
    let subject = Subject::new();
    let dispatcher = Arc::new(EventDispatcher::new());
    let context = php_array![0 => "context"];
    let workflow = workflow_with(
        create_complex_workflow_definition(),
        dispatcher.clone(),
        "workflow_name",
    );
    for event_name in [
        "workflow.leave",
        "workflow.transition",
        "workflow.enter",
        "workflow.entered",
        "workflow.announce",
    ] {
        let expected = context.clone();
        add(
            &dispatcher,
            event_name,
            listener(move |event| {
                assert_eq!(&expected, workflow_event(event).unwrap().get_context());
            }),
        );
    }
    let marking = workflow
        .apply(&subject.object(), "t1", context.clone())
        .unwrap();
    assert_eq!(Some(&context), marking.get_context());
}

#[test]
fn testEventContextUpdated() {
    let subject = Subject::new();
    let dispatcher = Arc::new(EventDispatcher::new());
    let workflow = workflow_with(
        create_complex_workflow_definition(),
        dispatcher.clone(),
        "unnamed",
    );
    add(
        &dispatcher,
        "workflow.transition",
        listener(|event| {
            event
                .downcast_mut::<TransitionEvent>()
                .unwrap()
                .set_context(php_array!["foo" => "bar"]);
        }),
    );
    let marking = workflow
        .apply(&subject.object(), "t1", php_array![0 => "initial"])
        .unwrap();
    assert_eq!(Some(&php_array!["foo" => "bar"]), marking.get_context());
}

#[test]
fn testEventDefaultInitialContext() {
    let subject = Subject::new();
    let dispatcher = Arc::new(EventDispatcher::new());
    let workflow = workflow_with(
        create_complex_workflow_definition(),
        dispatcher.clone(),
        "workflow_name",
    );
    let calls = Arc::new(Mutex::new(0));
    let counted = calls.clone();
    add(
        &dispatcher,
        "workflow.workflow_name.entered.a",
        listener(move |event| {
            assert_eq!(
                &Workflow::default_initial_context(),
                workflow_event(event).unwrap().get_context()
            );
            *counted.lock().unwrap() += 1;
        }),
    );
    workflow.apply(&subject.object(), "t1", none()).unwrap();
    assert_eq!(1, *calls.lock().unwrap());
}

#[test]
fn testEventWhenAlreadyInThisPlace() {
    let definition = Definition::new(
        ["init", "A", "B", "C"],
        vec![
            transition("from_init_to_a_and_b", ["init"], ["A", "B"]),
            transition("from_b_to_c", ["B"], ["C"]),
        ],
        InitialPlaces::None,
        None,
    )
    .unwrap();
    let subject = Subject::new();
    let dispatcher = Arc::new(EventDispatcher::new());
    let name = "workflow_name";
    let workflow = workflow_with(definition, dispatcher.clone(), name);

    let calls: Calls = Arc::new(Mutex::new(Vec::new()));
    let recorded = calls.clone();
    add(
        &dispatcher,
        &format!("workflow.{name}.entered.A"),
        listener(move |event| {
            let class = event.class().to_owned();
            let transition = workflow_event(event)
                .unwrap()
                .get_transition()
                .map(|t| t.get_name().to_owned());
            recorded.lock().unwrap().push((class, transition));
        }),
    );
    workflow
        .apply(&subject.object(), "from_init_to_a_and_b", none())
        .unwrap();
    workflow
        .apply(&subject.object(), "from_b_to_c", none())
        .unwrap();

    let calls = calls.lock().unwrap();
    assert_eq!(1, calls.len());
    assert_eq!(EnteredEvent::CLASS, calls[0].0);
    assert_eq!(Some("from_init_to_a_and_b"), calls[0].1.as_deref());
}

#[test]
fn testMarkingStateOnApplyWithEventDispatcher() {
    let definition = definition(
        &range('a', 'f'),
        vec![transition("t", range('a', 'c'), range('d', 'f'))],
    );
    let subject = Subject::new();
    subject.set_marking(&[("a", 1), ("b", 1), ("c", 1)]);
    let dispatcher = Arc::new(EventDispatcher::new());
    let workflow = workflow_with(definition, dispatcher.clone(), "test");

    let initial = || {
        listener(|event| {
            assert_eq!(
                &Marking::from_places([("a", 1), ("b", 1), ("c", 1)]).unwrap(),
                workflow_event(event).unwrap().get_marking()
            );
        })
    };
    let during = || {
        listener(|event| {
            assert_eq!(
                &Marking::new(),
                workflow_event(event).unwrap().get_marking()
            );
        })
    };
    for name in [
        "workflow.leave",
        "workflow.test.leave",
        "workflow.test.leave.a",
        "workflow.test.leave.b",
        "workflow.test.leave.c",
    ] {
        add(&dispatcher, name, initial());
    }
    for name in [
        "workflow.transition",
        "workflow.test.transition",
        "workflow.test.transition.t",
        "workflow.enter",
        "workflow.test.enter",
        "workflow.test.enter.d",
        "workflow.test.enter.e",
        "workflow.test.enter.f",
    ] {
        add(&dispatcher, name, during());
    }
    workflow.apply(&subject.object(), "t", none()).unwrap();
}

fn names(transitions: &[Arc<php2rs_rustfony_workflow::Transition>]) -> Vec<&str> {
    transitions.iter().map(|t| t.get_name()).collect()
}

#[test]
fn testGetEnabledTransitions() {
    let subject = Subject::new();
    let dispatcher = Arc::new(EventDispatcher::new());
    add(
        &dispatcher,
        "workflow.workflow_name.guard.t1",
        block_guard(),
    );
    let workflow = workflow_with(
        create_complex_workflow_definition(),
        dispatcher,
        "workflow_name",
    );

    let transitions = workflow.get_enabled_transitions(&subject.object()).unwrap();
    assert_eq!(names(&transitions), Vec::<&str>::new());

    subject.set_marking(&[("d", 1)]);
    let transitions = workflow.get_enabled_transitions(&subject.object()).unwrap();
    assert_eq!(vec!["t3", "t4"], names(&transitions));

    subject.set_marking(&[("c", 1), ("e", 1)]);
    let transitions = workflow.get_enabled_transitions(&subject.object()).unwrap();
    assert_eq!(vec!["t5"], names(&transitions));
}

#[test]
fn testGetEnabledTransition() {
    let subject = Subject::new();
    let workflow = workflow(create_complex_workflow_definition());
    subject.set_marking(&[("d", 1)]);
    let transition = workflow
        .get_enabled_transition(&subject.object(), "t3")
        .unwrap()
        .unwrap();
    assert_eq!("t3", transition.get_name());
    assert!(
        workflow
            .get_enabled_transition(&subject.object(), "does_not_exist")
            .unwrap()
            .is_none()
    );
}

#[test]
fn testGetEnabledTransitionsWithSameNameTransition() {
    let subject = Subject::new();
    let workflow = workflow(create_workflow_with_same_name_transition());
    let transitions = workflow.get_enabled_transitions(&subject.object()).unwrap();
    assert_eq!(vec!["a_to_bc"], names(&transitions));

    subject.set_marking(&[("b", 1), ("c", 1)]);
    let transitions = workflow.get_enabled_transitions(&subject.object()).unwrap();
    assert_eq!(vec!["b_to_c", "to_a", "to_a"], names(&transitions));
}

#[rstest]
#[case::back1("back1")]
#[case::back2("back2")]
fn testApplyWithSameNameBackTransition(#[case] transition: &str) {
    let workflow = workflow(create_workflow_with_same_name_back_transition());
    let subject = Subject::new();
    let apply = |name: &str| workflow.apply(&subject.object(), name, none()).unwrap();

    assert_places(&[("b", 1), ("c", 1)], &apply("a_to_bc"));
    assert_places(&[("a", 1), ("b", 1)], &apply(transition));
    assert_places(&[("a", 2)], &apply(transition));
    assert_places(&[("a", 1), ("b", 1), ("c", 1)], &apply("a_to_bc"));
    assert_places(&[("a", 1), ("b", 2), ("c", 1)], &apply("c_to_cb"));
    assert_places(&[("a", 1), ("b", 3), ("c", 1)], &apply("c_to_cb"));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one upstream test, kept in one piece"
)]
fn testWithArcAndWeight() {
    let definition = Definition::new(
        Vec::<String>::new(),
        vec![
            Arc::new(
                php2rs_rustfony_workflow::Transition::new(
                    "start",
                    ["init"],
                    [
                        WfArc::new("prepare_leg", 4).unwrap().into(),
                        "prepare_top".into(),
                        "stopwatch_running".into(),
                    ] as [php2rs_rustfony_workflow::ArcArg; 3],
                )
                .unwrap(),
            ),
            transition("build_leg", ["prepare_leg"], ["leg_created"]),
            transition("build_top", ["prepare_top"], ["top_created"]),
            Arc::new(
                php2rs_rustfony_workflow::Transition::new(
                    "join",
                    [
                        WfArc::new("leg_created", 4).unwrap().into(),
                        "top_created".into(),
                        "stopwatch_running".into(),
                    ] as [php2rs_rustfony_workflow::ArcArg; 3],
                    ["finished"],
                )
                .unwrap(),
            ),
        ],
        InitialPlaces::None,
        None,
    )
    .unwrap();
    let subject = Subject::new();
    let workflow =
        Workflow::new(Arc::new(definition), None, None, Workflow::UNNAMED, None).unwrap();
    let object: Object = subject.object();
    let can = |name: &str| workflow.can(&object, name).unwrap();
    let apply = |name: &str| {
        workflow.apply(&object, name, none()).unwrap();
    };
    let marking = |places: &[(&str, i64)]| Value::Array(places_array(places));

    assert!(can("start"));
    assert!(!can("build_leg"));
    assert!(!can("build_top"));
    assert!(!can("join"));

    apply("start");
    assert_eq!(
        marking(&[
            ("prepare_leg", 4),
            ("prepare_top", 1),
            ("stopwatch_running", 1)
        ]),
        subject.get_marking()
    );
    assert!(can("build_leg"));
    assert!(can("build_top"));
    assert!(!can("join"));

    apply("build_leg");
    assert_eq!(
        marking(&[
            ("prepare_leg", 3),
            ("prepare_top", 1),
            ("stopwatch_running", 1),
            ("leg_created", 1),
        ]),
        subject.get_marking()
    );
    assert!(can("build_leg"));
    assert!(can("build_top"));
    assert!(!can("join"));

    apply("build_top");
    assert_eq!(
        marking(&[
            ("prepare_leg", 3),
            ("stopwatch_running", 1),
            ("leg_created", 1),
            ("top_created", 1),
        ]),
        subject.get_marking()
    );
    assert!(can("build_leg"));
    assert!(!can("build_top"));
    assert!(!can("join"));

    apply("build_leg");
    assert_eq!(
        marking(&[
            ("prepare_leg", 2),
            ("stopwatch_running", 1),
            ("leg_created", 2),
            ("top_created", 1),
        ]),
        subject.get_marking()
    );
    assert!(can("build_leg"));
    assert!(!can("build_top"));
    assert!(!can("join"));

    apply("build_leg");
    apply("build_leg");
    assert_eq!(
        marking(&[
            ("stopwatch_running", 1),
            ("leg_created", 4),
            ("top_created", 1)
        ]),
        subject.get_marking()
    );
    assert!(!can("build_leg"));
    assert!(!can("build_top"));
    assert!(can("join"));

    apply("join");
    assert_eq!(marking(&[("finished", 1)]), subject.get_marking());
}

#[test]
fn testBuildTransitionBlockerListChecksAllSameNamedTransitions() {
    let message = |blockers: &TransitionBlockerList| {
        let blocker = blockers.iter().next().unwrap();
        blocker.get_message().to_owned()
    };
    let named = |names: &[&str]| names.iter().map(|&n| n.to_owned()).collect::<Vec<_>>();

    let blocked = transition("publish", ["review"], ["live"]);
    let allowed = transition("publish", ["approved"], ["live"]);
    let marking_blocked = transition("publish", ["draft"], ["live"]);
    let definition1 = definition(
        &named(&["review", "approved", "draft", "live"]),
        vec![blocked.clone(), allowed, marking_blocked],
    );
    let dispatcher = Arc::new(EventDispatcher::new());
    add(
        &dispatcher,
        "workflow.guard",
        listener(move |event| {
            let event = event.downcast_mut::<GuardEvent>().unwrap();
            if event
                .get_transition()
                .is_some_and(|t| Arc::ptr_eq(t, &blocked))
            {
                event.set_blocked_by(true, Some("Review required."), Some(WORKFLOW_TEST));
            }
        }),
    );
    let workflow = workflow_with(definition1, dispatcher, Workflow::UNNAMED);
    let subject = Subject::with(Value::Array(places_array(&[
        ("review", 1),
        ("approved", 1),
    ])));

    assert!(can(&workflow, &subject, "publish"));
    let list = workflow
        .build_transition_blocker_list(&subject.object(), "publish")
        .unwrap();
    assert!(list.is_empty());

    subject.set_marking(&[("review", 1)]);
    let blockers = workflow
        .build_transition_blocker_list(&subject.object(), "publish")
        .unwrap();
    assert_eq!(1, blockers.iter().count());
    assert_eq!("Review required.", message(&blockers));

    let first_blocked = transition("go", ["a"], ["x"]);
    let second_blocked = transition("go", ["b"], ["y"]);
    let definition2 = definition(
        &named(&["a", "b", "x", "y"]),
        vec![first_blocked.clone(), second_blocked],
    );
    let dispatcher = Arc::new(EventDispatcher::new());
    add(
        &dispatcher,
        "workflow.guard",
        listener(move |event| {
            let event = event.downcast_mut::<GuardEvent>().unwrap();
            let first = event
                .get_transition()
                .is_some_and(|t| Arc::ptr_eq(t, &first_blocked));
            let text = if first { "Blocked A." } else { "Blocked B." };
            event.set_blocked_by(true, Some(text), Some(WORKFLOW_TEST));
        }),
    );
    let workflow = workflow_with(definition2, dispatcher, Workflow::UNNAMED);
    let subject = Subject::with(Value::Array(places_array(&[("a", 1), ("b", 1)])));
    let list = workflow
        .build_transition_blocker_list(&subject.object(), "go")
        .unwrap();
    assert_eq!("Blocked B.", message(&list));

    let error = workflow.apply(&subject.object(), "go", none()).unwrap_err();
    let apply_list = error.get_transition_blocker_list().unwrap();
    assert_eq!(message(&list), message(apply_list));
}
