//! Port of Symfony\Component\Runtime\Tests\FrankenPhpWorkerRunnerTest.php.
//!
//! `frankenphp_handle_request()` is upstream's mock function as the hook
//! ([`Worker`]); the older tests use the runner's default, which calls the
//! handler once and returns `false`.
//! PHPUnit's mock kernels and responses count their calls; a response's
//! `send()` is seen as its content echoed once, and one that throws is a
//! `StreamedResponse` whose callback fails.
//!
//! Not applicable: `testEachRequestReportsItsOwnMemoryPeak`
//! (`memory_get_peak_usage()`), and the two tests of
//! `gc_collect_cycles()`.
//!
//! Upstream: symfony/runtime Tests/FrankenPhpWorkerRunnerTest.php Tests/frankenphp-function-mock.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    non_snake_case,
    reason = "PHPUnit's test names; a panic is a test failure"
)]

use std::sync::{Arc, Mutex, Weak};

use php2rs_compatibility_tools::value::{Handle, Key, PhpString, Value};
use php2rs_rustfony_runtime::frankenphp_worker_runner::{
    FrankenPhpWorkerRunner, Handler, WorkerApplication, set_handle_request_hook,
};
use php2rs_rustfony_runtime::http_kernel_runner::RunnableKernel;
use php2rs_rustfony_runtime::runtime_interface::{RunnerInterface, is_thrown, throwable};
use rstest::rstest;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::php::{OutputCall, with_globals, with_output};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::streamed_response::{self, CallbackOrChunks};
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, TerminableInterface};

type Check = Box<dyn Fn(&Request) + Send + Sync>;

/// A mock of `TestAppInterface` (`HttpKernelInterface` and
/// `TerminableInterface`): `handle()` runs `check` and returns a new
/// response; both methods are counted.
struct MockApp {
    check: Check,
    handled: Mutex<usize>,
    terminated: Mutex<usize>,
    on_handle: Option<OnHandle>,
    on_terminate: Option<OnTerminate>,
    on_shutdown: Option<OnShutdown>,
    terminable: bool,
}

/// `->method('shutdown')->willReturnCallback(...)`.
type OnShutdown = Box<dyn Fn() + Send + Sync>;

/// `->method('handle')->willReturnCallback(...)`.
type OnHandle = Box<dyn Fn(&RequestHandle) -> Result<ResponseHandle, Throwable> + Send + Sync>;

/// `->method('terminate')->willReturnCallback(...)`.
type OnTerminate =
    Box<dyn Fn(&RequestHandle, &ResponseHandle) -> Result<(), Throwable> + Send + Sync>;

impl MockApp {
    fn new(check: impl Fn(&Request) + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            check: Box::new(check),
            ..Self::mock()
        })
    }

    fn mock() -> Self {
        Self {
            check: Box::new(|_| {}),
            handled: Mutex::new(0),
            terminated: Mutex::new(0),
            on_handle: None,
            on_terminate: None,
            on_shutdown: None,
            terminable: true,
        }
    }

    fn handled(&self) -> usize {
        *self.handled.lock().unwrap()
    }

    fn terminated(&self) -> usize {
        *self.terminated.lock().unwrap()
    }
}

impl HttpKernelInterface for MockApp {
    fn handle(
        &self,
        request: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, Throwable> {
        *self.handled.lock().unwrap() += 1;
        request.with(|request| (self.check)(request));
        self.on_handle
            .as_ref()
            .map_or_else(|| Ok(new_response()), |on_handle| on_handle(request))
    }
}

impl TerminableInterface for MockApp {
    fn terminate(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<(), Throwable> {
        *self.terminated.lock().unwrap() += 1;
        self.on_terminate
            .as_ref()
            .map_or(Ok(()), |on_terminate| on_terminate(request, response))
    }
}

impl RunnableKernel for MockApp {
    fn as_terminable(&self) -> Option<&dyn TerminableInterface> {
        self.terminable.then_some(self as &dyn TerminableInterface)
    }

    fn shutdown_kernel(&self) -> Result<(), Throwable> {
        if let Some(on_shutdown) = &self.on_shutdown {
            on_shutdown();
        }
        Ok(())
    }
}

/// `new Response()`.
fn new_response() -> ResponseHandle {
    Handle::new(
        Response::new(
            None::<PhpString>,
            200,
            ResponseHeaderBag::new(Vec::<(&str, &str)>::new()).unwrap(),
        )
        .unwrap(),
    )
}

/// A response whose `send()` runs `callback`.
fn sending(callback: impl Fn() -> Result<(), Throwable> + Send + Sync + 'static) -> ResponseHandle {
    Handle::new(
        streamed_response::new(
            CallbackOrChunks::Callback(Arc::new(callback)),
            200,
            ResponseHeaderBag::new(Vec::<(&str, &str)>::new()).unwrap(),
        )
        .unwrap(),
    )
}

/// The static properties of upstream's test class, which its
/// `frankenphp_handle_request()` reads and changes.
#[derive(Default)]
struct WorkerState {
    requests: i64,
    handling_request: bool,
    completed_requests: usize,
    /// `null` when an exception escaping the handler is thrown again.
    reported_exceptions: Option<Vec<Throwable>>,
}

/// Upstream's mock of `frankenphp_handle_request()`, set for this test's
/// thread.
#[derive(Clone)]
struct Worker(Arc<Mutex<WorkerState>>);

impl Worker {
    fn new(requests: i64, reported_exceptions: Option<Vec<Throwable>>) -> Self {
        let worker = Self(Arc::new(Mutex::new(WorkerState {
            requests,
            reported_exceptions,
            ..WorkerState::default()
        })));
        let hook = worker.clone();
        set_handle_request_hook(Some(Box::new(move |handler| hook.handle_request(handler))));
        worker
    }

    fn handle_request(&self, handler: &mut Handler<'_>) -> Result<bool, Throwable> {
        // FrankenPHP returns false without calling the handler when the worker stops
        {
            let mut state = self.0.lock().unwrap();
            state.requests -= 1;
            if 0 > state.requests {
                return Ok(false);
            }
            state.handling_request = true;
        }
        let result = handler();
        let mut state = self.0.lock().unwrap();
        state.handling_request = false;
        match result {
            Ok(()) => state.completed_requests += 1,
            // FrankenPHP reports an exception escaping the handler and keeps the worker running
            Err(e) => state
                .reported_exceptions
                .as_mut()
                .ok_or_else(|| Arc::clone(&e))?
                .push(e),
        }
        Ok(true)
    }

    fn requests(&self) -> i64 {
        self.0.lock().unwrap().requests
    }

    fn handling_request(&self) -> bool {
        self.0.lock().unwrap().handling_request
    }

    fn completed_requests(&self) -> usize {
        self.0.lock().unwrap().completed_requests
    }

    /// The messages of the reported exceptions.
    fn reported(&self) -> Vec<String> {
        let state = self.0.lock().unwrap();
        let reported = state.reported_exceptions.iter().flatten();
        reported.map(ToString::to_string).collect()
    }
}

/// `new \LogicException($message)`.
fn logic_exception(message: &str) -> Throwable {
    throwable("LogicException", message)
}

fn run(application: &Arc<MockApp>, loop_max: i64) -> Result<i64, Throwable> {
    FrankenPhpWorkerRunner::new(
        WorkerApplication::Kernel(Arc::clone(application) as Arc<dyn RunnableKernel>),
        loop_max,
    )
    .run()
}

/// `$request->server->get($name)`.
fn server(request: &Request, name: &str) -> Value {
    request.server().get(name, Value::Null)
}

/// `tearDown()`: `$_SERVER` as each test starts.
fn set_server(name: &str, value: Option<&str>) {
    with_globals(|g| match value {
        Some(value) => g.server.insert(name, Value::from(value)),
        None => {
            g.server.remove(&Key::from(name));
        }
    });
}

/// A response mock whose `send()` is counted: its content is echoed once
/// per call.
fn response_mock() -> ResponseHandle {
    with_output(|o| o.calls.clear());
    Handle::new(
        Response::new(
            Some("sent"),
            200,
            ResponseHeaderBag::new(Vec::<(&str, &str)>::new()).unwrap(),
        )
        .unwrap(),
    )
}

fn sends() -> usize {
    with_output(|o| {
        o.calls
            .iter()
            .filter(|call| matches!(call, OutputCall::Echo(text) if text.as_bytes() == b"sent"))
            .count()
    })
}

#[test]
fn testRun() {
    let application = MockApp::new(|request| {
        assert_eq!(Value::from("bar"), server(request, "FOO"));
    });

    set_server("FOO", Some("bar"));
    let mut runner =
        FrankenPhpWorkerRunner::new(WorkerApplication::Kernel(application.clone()), 500);
    assert_eq!(0, runner.run().unwrap());
    set_server("FOO", None);

    assert_eq!(1, application.handled());
    assert_eq!(1, application.terminated());
}

#[test]
fn testRunWithResponse() {
    let response = response_mock();

    let mut runner = FrankenPhpWorkerRunner::new(WorkerApplication::Response(response), 500);
    assert_eq!(0, runner.run().unwrap());

    assert_eq!(1, sends());
}

#[test]
fn testRunWithResetKernelTagsRuntimeMode() {
    let application = MockApp::new(|request| {
        assert_eq!(
            Value::from("web=1&worker=2"),
            server(request, "APP_RUNTIME_MODE")
        );
    });

    set_server("FRANKENPHP_RESET_KERNEL", Some("1"));

    let mut runner =
        FrankenPhpWorkerRunner::new(WorkerApplication::Kernel(application.clone()), 500);
    assert_eq!(0, runner.run().unwrap());
    set_server("FRANKENPHP_RESET_KERNEL", None);
    set_server("APP_RUNTIME_MODE", None);

    assert_eq!(1, application.handled());
}

#[test]
fn testRunWithoutResetKernelTagsRuntimeMode() {
    let application = MockApp::new(|request| {
        assert_eq!(
            Value::from("web=1&worker=1"),
            server(request, "APP_RUNTIME_MODE")
        );
    });

    set_server("FRANKENPHP_RESET_KERNEL", None);

    let mut runner =
        FrankenPhpWorkerRunner::new(WorkerApplication::Kernel(application.clone()), 500);
    assert_eq!(0, runner.run().unwrap());
    set_server("APP_RUNTIME_MODE", None);

    assert_eq!(1, application.handled());
}

#[test]
fn testRunWithResponseIgnoresResetKernel() {
    let response = response_mock();

    set_server("FRANKENPHP_RESET_KERNEL", Some("1"));

    let mut runner = FrankenPhpWorkerRunner::new(WorkerApplication::Response(response), 500);
    assert_eq!(0, runner.run().unwrap());
    set_server("FRANKENPHP_RESET_KERNEL", None);

    assert_eq!(1, sends());
}

#[test]
fn testRunWithZeroLoopMaxLoopsAtLeastOnce() {
    let application = MockApp::new(|_| {});

    let mut runner = FrankenPhpWorkerRunner::new(WorkerApplication::Kernel(application.clone()), 0);
    assert_eq!(0, runner.run().unwrap());

    assert_eq!(1, application.handled());
}

#[test]
fn testRunWithNegativeLoopMaxLoopsAtLeastOnce() {
    let application = MockApp::new(|_| {});

    let mut runner =
        FrankenPhpWorkerRunner::new(WorkerApplication::Kernel(application.clone()), -1);
    assert_eq!(0, runner.run().unwrap());

    assert_eq!(1, application.handled());
}

#[test]
fn testRunWithResetKernelShutsTheKernelDownAfterTerminatingIt() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let (terminate, shutdown) = (Arc::clone(&calls), Arc::clone(&calls));
    let kernel = Arc::new(MockApp {
        on_terminate: Some(Box::new(move |_, _| {
            terminate.lock().unwrap().push("terminate");
            Ok(())
        })),
        on_shutdown: Some(Box::new(move || shutdown.lock().unwrap().push("shutdown"))),
        ..MockApp::mock()
    });

    set_server("FRANKENPHP_RESET_KERNEL", Some("1"));

    let mut runner = FrankenPhpWorkerRunner::new(WorkerApplication::Kernel(kernel.clone()), 1);
    assert_eq!(0, runner.run().unwrap());
    set_server("FRANKENPHP_RESET_KERNEL", None);
    set_server("APP_RUNTIME_MODE", None);

    assert_eq!((1, 1), (kernel.handled(), kernel.terminated()));
    assert_eq!(vec!["terminate", "shutdown"], *calls.lock().unwrap());
}

#[test]
fn testKernelTerminatesBeforeTheRequestEnds() {
    let worker = Worker::new(1, None);
    let sent = Arc::new(Mutex::new(false));
    let handled = Arc::new(Mutex::new(None));
    let termination = Arc::new(Mutex::new(None));

    let flag = Arc::clone(&sent);
    let response = sending(move || {
        *flag.lock().unwrap() = true;
        Ok(())
    });
    let (state, seen, seen_response) = (worker.clone(), Arc::clone(&handled), response.clone());
    let (done, was_sent) = (Arc::clone(&termination), Arc::clone(&sent));
    let application = Arc::new(MockApp {
        on_handle: Some(Box::new(move |request| {
            *seen.lock().unwrap() = Some(request.clone());
            Ok(seen_response.clone())
        })),
        on_terminate: Some(Box::new(move |request, response| {
            *done.lock().unwrap() = Some((
                state.handling_request(),
                *was_sent.lock().unwrap(),
                request.clone(),
                response.clone(),
            ));
            Ok(())
        })),
        ..MockApp::mock()
    });

    assert_eq!(0, run(&application, 1).unwrap());

    assert_eq!((1, 1), (application.handled(), application.terminated()));
    let termination = termination.lock().unwrap().take().unwrap();
    assert!(termination.0, "in the request");
    assert!(termination.1, "after the response was sent");
    assert!(
        termination
            .2
            .same(handled.lock().unwrap().as_ref().unwrap())
    );
    assert!(termination.3.same(&response));
    assert!(!worker.handling_request());
}

/// `provideTerminationFailures()`.
#[rstest]
#[case::exception_next_request_pending("LogicException", 500)]
#[case::exception_request_limit_reached("LogicException", 1)]
#[case::error_next_request_pending("Error", 500)]
#[case::error_request_limit_reached("Error", 1)]
fn testTerminationFailureIsRethrownAfterTheRequestCompletesAndStopsTheWorker(
    #[case] class: &'static str,
    #[case] loop_max: i64,
) {
    let worker = Worker::new(2, None);
    let application = Arc::new(MockApp {
        on_terminate: Some(Box::new(move |_, _| {
            Err(throwable(class, "Termination failed"))
        })),
        ..MockApp::mock()
    });

    let caught =
        run(&application, loop_max).expect_err("The termination failure must be rethrown.");

    assert!(is_thrown(&caught, class));
    assert_eq!(format!("{class}: Termination failed"), caught.to_string());
    assert_eq!(1, worker.completed_requests());
    assert_eq!((1, 1), (application.handled(), application.terminated()));
}

#[test]
fn testKernelTerminatesWhenSendingTheResponseFails() {
    let worker = Worker::new(1, Some(Vec::new()));
    let termination = Arc::new(Mutex::new(None));
    let response = sending(|| Err(logic_exception("Sending failed")));

    let (state, done, given) = (worker.clone(), Arc::clone(&termination), response.clone());
    let application = Arc::new(MockApp {
        on_handle: Some(Box::new(move |_| Ok(given.clone()))),
        on_terminate: Some(Box::new(move |_, response| {
            *done.lock().unwrap() = Some((state.handling_request(), response.clone()));
            Ok(())
        })),
        ..MockApp::mock()
    });

    assert_eq!(0, run(&application, 1).unwrap());

    assert_eq!(vec!["LogicException: Sending failed"], worker.reported());
    assert_eq!(0, worker.completed_requests());
    let (handling_request, terminated) = termination.lock().unwrap().take().unwrap();
    assert!(handling_request);
    assert!(terminated.same(&response));
    assert!(!worker.handling_request());
}

#[test]
fn testRunHandlesTheNextRequestWhenSendingTheResponseFails() {
    let worker = Worker::new(2, Some(Vec::new()));
    let calls = Mutex::new(0);
    let application = Arc::new(MockApp {
        on_handle: Some(Box::new(move |_| {
            let mut calls = calls.lock().unwrap();
            *calls += 1;
            Ok(if *calls == 1 {
                sending(|| Err(logic_exception("Sending failed")))
            } else {
                new_response()
            })
        })),
        ..MockApp::mock()
    });

    assert_eq!(0, run(&application, 500).unwrap());

    assert_eq!(vec!["LogicException: Sending failed"], worker.reported());
    assert_eq!(1, worker.completed_requests());
    assert_eq!((2, 2), (application.handled(), application.terminated()));
}

#[test]
fn testKernelDoesNotTerminateWhenHandlingTheRequestFails() {
    let worker = Worker::new(2, Some(Vec::new()));
    let calls = Mutex::new(0);
    let application = Arc::new(MockApp {
        on_handle: Some(Box::new(move |_| {
            let mut calls = calls.lock().unwrap();
            *calls += 1;
            if *calls == 1 {
                Err(logic_exception("Handling failed"))
            } else {
                Ok(new_response())
            }
        })),
        ..MockApp::mock()
    });

    assert_eq!(0, run(&application, 500).unwrap());

    assert_eq!(vec!["LogicException: Handling failed"], worker.reported());
    assert_eq!(1, worker.completed_requests());
    assert_eq!((2, 1), (application.handled(), application.terminated()));
}

#[test]
fn testTerminationErrorIsRethrownWhenSendingTheResponseAlsoFails() {
    let worker = Worker::new(2, Some(Vec::new()));
    let application = Arc::new(MockApp {
        on_handle: Some(Box::new(|_| {
            Ok(sending(|| Err(logic_exception("Sending failed"))))
        })),
        on_terminate: Some(Box::new(|_, _| {
            Err(throwable("Error", "Termination failed"))
        })),
        ..MockApp::mock()
    });

    let caught = run(&application, 500).expect_err("The termination error must be rethrown.");

    assert_eq!("Error: Termination failed", caught.to_string());
    assert_eq!(vec!["LogicException: Sending failed"], worker.reported());
    assert_eq!((1, 1), (application.handled(), application.terminated()));
}

#[test]
fn testRunWithoutATerminableKernelStopsAtTheRequestLimit() {
    let worker = Worker::new(2, None);
    let application = Arc::new(MockApp {
        terminable: false,
        ..MockApp::mock()
    });

    assert_eq!(0, run(&application, 1).unwrap());

    assert_eq!(1, worker.requests());
    assert_eq!(1, application.handled());
}

#[test]
fn testRunDoesNotTerminateTheLastRequestAgainWhenTheWorkerStops() {
    let worker = Worker::new(2, None);
    let application = Arc::new(MockApp::mock());

    assert_eq!(0, run(&application, 500).unwrap());

    assert_eq!(-1, worker.requests());
    assert_eq!((2, 2), (application.handled(), application.terminated()));
}

#[test]
fn testResponseIsReleasedBeforeTheNextRequest() {
    let _worker = Worker::new(2, None);
    // \WeakReference::create($response): what the response's callback holds
    let previous = Mutex::new(Weak::<()>::new());
    let application = Arc::new(MockApp {
        on_handle: Some(Box::new(move |_| {
            let mut previous = previous.lock().unwrap();
            assert!(previous.upgrade().is_none());
            let held = Arc::new(());
            *previous = Arc::downgrade(&held);
            Ok(sending(move || {
                let _ = &held;
                Ok(())
            }))
        })),
        terminable: false,
        ..MockApp::mock()
    });

    assert_eq!(0, run(&application, 500).unwrap());
    assert_eq!(2, application.handled());
}
