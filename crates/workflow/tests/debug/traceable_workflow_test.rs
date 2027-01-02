//! Port of Tests/Debug/TraceableWorkflowTest.php.
//!
//! The inner workflow is a mock that answers one method with a value or
//! an exception. The test's `assertSame($exception, $calls[0]['exception'])`
//! compares the recorded class and message: the exception itself goes
//! back to the caller.
//!
//! Upstream: symfony/workflow Tests/Debug/TraceableWorkflowTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, php_array};
use php2rs_rustfony_workflow::debug::{CallError, CallReturn, TraceableWorkflow};
use php2rs_rustfony_workflow::marking_store::MarkingStoreInterface;
use php2rs_rustfony_workflow::metadata::MetadataStoreInterface;
use php2rs_rustfony_workflow::{
    Definition, Error, Marking, Result, Transition, TransitionBlockerList, Workflow,
    WorkflowInterface,
};
use rstest::{fixture, rstest};
use symfony_stopwatch::{Number, Stopwatch};

use crate::fixtures::Subject;
use crate::workflow_builder::create_simple_workflow_definition;

/// What the mocked method gives.
#[derive(Clone)]
enum Answer {
    Return(CallReturn),
    Throw(&'static str),
}

/// `$this->createMock(Workflow::class)`: `method` answers `answer` and
/// counts its calls; the other methods are the real workflow's.
struct MockWorkflow {
    inner: Arc<Workflow>,
    method: &'static str,
    answer: Answer,
    /// How long `method` takes.
    latency: Duration,
    calls: AtomicUsize,
    /// The contexts `getMarking()` got.
    contexts: Mutex<Vec<PhpArray>>,
}

impl MockWorkflow {
    /// The answer of `method`. Another method gives an exception (PHPUnit
    /// gives a default value; only `apply()` reads another one, the
    /// marking before it, and ignores what that throws).
    fn answer(&self, method: &str) -> Result<CallReturn> {
        if self.method != method {
            return Err(Error::thrown(Thrown::new("Exception", "not mocked", 0)));
        }
        self.calls.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(self.latency);
        match &self.answer {
            Answer::Return(value) => Ok(value.clone()),
            Answer::Throw(message) => Err(Error::thrown(Thrown::new("Exception", *message, 0))),
        }
    }
}

impl WorkflowInterface for MockWorkflow {
    fn class(&self) -> &'static str {
        "MockObject_Workflow"
    }

    fn get_marking(&self, _subject: &Object, context: &PhpArray) -> Result<Marking> {
        self.contexts.lock().unwrap().push(context.clone());
        match self.answer("getMarking")? {
            CallReturn::Marking(m) => Ok(m),
            _ => unreachable!(),
        }
    }

    fn can(&self, _subject: &Object, _transition_name: &str) -> Result<bool> {
        match self.answer("can")? {
            CallReturn::Bool(b) => Ok(b),
            _ => unreachable!(),
        }
    }

    fn build_transition_blocker_list(
        &self,
        _subject: &Object,
        _transition_name: &str,
    ) -> Result<TransitionBlockerList> {
        match self.answer("buildTransitionBlockerList")? {
            CallReturn::TransitionBlockerList(l) => Ok(l),
            _ => unreachable!(),
        }
    }

    fn apply(
        &self,
        _subject: &Object,
        _transition_name: &str,
        _context: PhpArray,
    ) -> Result<Marking> {
        match self.answer("apply")? {
            CallReturn::Marking(m) => Ok(m),
            _ => unreachable!(),
        }
    }

    fn get_enabled_transitions(&self, _subject: &Object) -> Result<Vec<Arc<Transition>>> {
        match self.answer("getEnabledTransitions")? {
            CallReturn::Transitions(t) => Ok(t),
            _ => unreachable!(),
        }
    }

    fn get_enabled_transition(
        &self,
        _subject: &Object,
        _name: &str,
    ) -> Result<Option<Arc<Transition>>> {
        match self.answer("getEnabledTransition")? {
            CallReturn::Transition(t) => Ok(t),
            _ => unreachable!(),
        }
    }

    fn get_name(&self) -> &str {
        self.inner.get_name()
    }

    fn get_definition(&self) -> &Arc<Definition> {
        self.inner.get_definition()
    }

    fn get_marking_store(&self) -> &Arc<dyn MarkingStoreInterface> {
        self.inner.get_marking_store()
    }

    fn get_metadata_store(&self) -> &Arc<dyn MetadataStoreInterface> {
        self.inner.get_metadata_store()
    }
}

/// `setUp()`, with the mock's expectation: the mock and the traceable
/// workflow over it.
fn set_up(method: &'static str, answer: Answer) -> (Arc<MockWorkflow>, TraceableWorkflow) {
    set_up_with(
        method,
        answer,
        Duration::ZERO,
        Arc::new(Stopwatch::new(false)),
    )
}

fn set_up_with(
    method: &'static str,
    answer: Answer,
    latency: Duration,
    stopwatch: Arc<Stopwatch>,
) -> (Arc<MockWorkflow>, TraceableWorkflow) {
    let inner = Workflow::new(
        Arc::new(create_simple_workflow_definition()),
        None,
        None,
        "unnamed",
        None,
    )
    .unwrap();
    let mock = Arc::new(MockWorkflow {
        inner,
        method,
        answer,
        latency,
        calls: AtomicUsize::new(0),
        contexts: Mutex::default(),
    });
    let traceable = TraceableWorkflow::new(mock.clone(), stopwatch, None);
    (mock, traceable)
}

/// `$this->traceableWorkflow->{$function}(...$args)`.
fn call(traceable: &TraceableWorkflow, function: &str, subject: &Object) -> Result<CallReturn> {
    Ok(match function {
        "getMarking" => CallReturn::Marking(traceable.get_marking(subject, &PhpArray::new())?),
        "can" => CallReturn::Bool(traceable.can(subject, "foo")?),
        "buildTransitionBlockerList" => CallReturn::TransitionBlockerList(
            traceable.build_transition_blocker_list(subject, "foo")?,
        ),
        "apply" => CallReturn::Marking(traceable.apply(subject, "foo", PhpArray::new())?),
        "getEnabledTransitions" => {
            CallReturn::Transitions(traceable.get_enabled_transitions(subject)?)
        }
        "getEnabledTransition" => {
            CallReturn::Transition(traceable.get_enabled_transition(subject, "foo")?)
        }
        other => panic!("{other}"),
    })
}

/// `new Marking(['place' => 1])`.
fn marking() -> Marking {
    Marking::from_places([("place", 1)]).unwrap()
}

/// `provideFunctionNames()`.
#[rstest]
#[case::getMarking("getMarking", CallReturn::Marking(marking()))]
#[case::can("can", CallReturn::Bool(true))]
#[case::buildTransitionBlockerList(
    "buildTransitionBlockerList",
    CallReturn::TransitionBlockerList(TransitionBlockerList::default())
)]
#[case::apply("apply", CallReturn::Marking(marking()))]
#[case::getEnabledTransitions("getEnabledTransitions", CallReturn::Transitions(vec![]))]
#[case::getEnabledTransition("getEnabledTransition", CallReturn::Transition(None))]
fn testCallsInner(#[case] function: &'static str, #[case] return_value: CallReturn) {
    let (mock, traceable) = set_up(function, Answer::Return(return_value.clone()));
    let subject = Subject::new().object();

    let returned = call(&traceable, function, &subject).unwrap();

    let calls = traceable.get_calls();
    assert_eq!(
        (
            returned,
            calls.len(),
            calls[0].method,
            calls[0].outcome.clone(),
            mock.calls.load(Ordering::SeqCst),
        ),
        (return_value.clone(), 1, function, Ok(return_value), 1,)
    );
}

#[test]
fn testApplyPassesTheContextToGetMarking() {
    let (mock, traceable) = set_up("apply", Answer::Return(CallReturn::Marking(marking())));
    let context = php_array!["foo" => "bar"];

    let result = traceable
        .apply(&Subject::new().object(), "foo", context.clone())
        .unwrap();

    assert_eq!(marking(), result);
    assert_eq!(1, mock.calls.load(Ordering::SeqCst));
    assert_eq!(vec![context], *mock.contexts.lock().unwrap());
}

#[fixture]
fn throwing() -> (Arc<MockWorkflow>, TraceableWorkflow) {
    set_up("can", Answer::Throw("foo"))
}

#[rstest]
fn testCallsInnerCatchesException(throwing: (Arc<MockWorkflow>, TraceableWorkflow)) {
    let (mock, traceable) = throwing;

    let Err(e) = traceable.can(&Subject::new().object(), "foo") else {
        panic!("An exception should have been thrown.");
    };

    let calls = traceable.get_calls();
    assert_eq!(
        (
            (e.class_name().to_owned(), e.message().to_owned()),
            calls.len(),
            calls[0].method,
            calls[0].outcome.clone(),
            mock.calls.load(Ordering::SeqCst),
        ),
        (
            ("Exception".to_owned(), "foo".to_owned()),
            1,
            "can",
            Err(CallError {
                class: "Exception".to_owned(),
                message: "foo".to_owned(),
            }),
            1,
        )
    );
}

#[test]
fn testReset() {
    let (_mock, traceable) = set_up("can", Answer::Return(CallReturn::Bool(true)));
    traceable.can(&Subject::new().object(), "foo").unwrap();
    assert_eq!(1, traceable.get_calls().len());

    traceable.reset();
    assert_eq!(0, traceable.get_calls().len());
}

#[test]
fn testEachCallHasItsOwnDuration() {
    let stopwatch = Arc::new(Stopwatch::new(false));
    let (mock, traceable) = set_up_with(
        "can",
        Answer::Return(CallReturn::Bool(true)),
        Duration::from_millis(2),
        stopwatch.clone(),
    );

    for _ in 0..3 {
        traceable.can(&Subject::new().object(), "foo").unwrap();
    }

    assert_eq!(3, mock.calls.load(Ordering::SeqCst));
    let event = stopwatch.get_event("MockObject_Workflow::can").unwrap();
    let sum = traceable
        .get_calls()
        .iter()
        .fold(Number::Int(0), |sum, call| sum + call.duration);
    assert_eq!(event.get_duration(), sum);
}
