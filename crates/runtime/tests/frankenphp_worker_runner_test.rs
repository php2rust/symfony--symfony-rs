//! Port of Symfony\Component\Runtime\Tests\FrankenPhpWorkerRunnerTest.php.
//!
//! `frankenphp_handle_request()` is the runner's default, which calls the
//! handler once and returns `false`, as upstream's mock function.
//! PHPUnit's mock kernels and responses count their calls; a response's
//! `send()` is seen as its content echoed once.
//!
//! Upstream: symfony/runtime Tests/FrankenPhpWorkerRunnerTest.php Tests/frankenphp-function-mock.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    non_snake_case,
    reason = "PHPUnit's test names; a panic is a test failure"
)]

use std::sync::{Arc, Mutex};

use php_value::{Handle, Key, PhpString, Value};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::php::{OutputCall, with_globals, with_output};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, TerminableInterface};
use symfony_runtime::frankenphp_worker_runner::{FrankenPhpWorkerRunner, WorkerApplication};
use symfony_runtime::http_kernel_runner::RunnableKernel;
use symfony_runtime::runtime_interface::RunnerInterface;

type Check = Box<dyn Fn(&Request) + Send + Sync>;

/// A mock of `TestAppInterface` (`HttpKernelInterface` and
/// `TerminableInterface`): `handle()` runs `check` and returns a new
/// response; both methods are counted.
struct MockApp {
    check: Check,
    handled: Mutex<usize>,
    terminated: Mutex<usize>,
}

impl MockApp {
    fn new(check: impl Fn(&Request) + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            check: Box::new(check),
            handled: Mutex::new(0),
            terminated: Mutex::new(0),
        })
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
        Ok(Handle::new(
            Response::new(
                None::<PhpString>,
                200,
                ResponseHeaderBag::new(Vec::<(&str, &str)>::new()).unwrap(),
            )
            .unwrap(),
        ))
    }
}

impl TerminableInterface for MockApp {
    fn terminate(&self, _: &RequestHandle, _: &ResponseHandle) -> Result<(), Throwable> {
        *self.terminated.lock().unwrap() += 1;
        Ok(())
    }
}

impl RunnableKernel for MockApp {
    fn as_terminable(&self) -> Option<&dyn TerminableInterface> {
        Some(self)
    }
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
