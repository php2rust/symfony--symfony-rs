//! Port of Symfony\Component\Runtime\Tests\SymfonyRuntimeTest.php.
//!
//! `$_SERVER` is the `Globals` each test gives its runtime, so
//! `tearDown()` has nothing to unset. PHPUnit's stub kernel is a kernel
//! that is never called; the anonymous runtime subclasses are
//! `SymfonyRuntimeSubclass`es.
//!
//! Upstream: symfony/runtime Tests/SymfonyRuntimeTest.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    non_snake_case,
    reason = "PHPUnit's test names; a panic is a test failure"
)]

use std::any::Any;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpString, Thrown, Value};
use php2rs_rustfony_runtime::frankenphp_worker_runner::FrankenPhpWorkerRunner;
use php2rs_rustfony_runtime::generic_runtime::Options;
use php2rs_rustfony_runtime::http_kernel_runner::RunnableKernel;
use php2rs_rustfony_runtime::runtime_interface::{
    AppCallable, Application, Argument, Parameter, Returned, RunnerInterface, RuntimeInterface,
    is_thrown,
};
use php2rs_rustfony_runtime::symfony_runtime::{
    INPUT_INTERFACE, RAW_INPUT_INTERFACE, SymfonyRuntime, SymfonyRuntimeSubclass,
};
use rstest::rstest;
use symfony_dotenv::Globals;
use symfony_error_handler::engine;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;

/// `$this->createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        unreachable!("a stub that is not called")
    }
}

impl RunnableKernel for StubKernel {}

fn globals() -> Arc<Mutex<Globals>> {
    Arc::new(Mutex::new(Globals::new()))
}

fn set_server(globals: &Arc<Mutex<Globals>>, name: &str, value: Value) {
    globals.lock().unwrap().server.insert(name, value);
}

/// The `finally` of each test.
fn restore_handlers() {
    engine::restore_error_handler();
    engine::restore_exception_handler();
}

fn is_frankenphp_runner(runner: &dyn RunnerInterface) -> bool {
    (runner as &dyn Any).is::<FrankenPhpWorkerRunner>()
}

/// The message of a throwable the runtime threw.
fn message(e: &Throwable) -> String {
    let thrown = e.downcast_ref::<Thrown>().expect("a PHP throwable");
    String::from_utf8_lossy(thrown.message.as_bytes()).into_owned()
}

#[test]
fn testGetRunner() {
    let globals = globals();
    let runtime = SymfonyRuntime::new(Options::default(), Arc::clone(&globals)).unwrap();

    let runner = RuntimeInterface::get_runner(&runtime, None).unwrap();
    assert!(!is_frankenphp_runner(runner.as_ref()));
    let runner =
        RuntimeInterface::get_runner(&runtime, Some(Application::Kernel(Arc::new(StubKernel))))
            .unwrap();
    assert!(!is_frankenphp_runner(runner.as_ref()));
    set_server(&globals, "FRANKENPHP_WORKER", Value::Int(1));
    let runner =
        RuntimeInterface::get_runner(&runtime, Some(Application::Kernel(Arc::new(StubKernel))))
            .unwrap();
    assert!(is_frankenphp_runner(runner.as_ref()));
    restore_handlers();
}

#[rstest]
#[case::zero("0")]
#[case::empty("")]
#[case::false_text("false")]
#[case::off("off")]
fn testFalsyFrankenPhpWorkerDoesNotEnableWorkerRunner(#[case] value: &str) {
    let globals = globals();
    set_server(&globals, "FRANKENPHP_WORKER", Value::from(value));

    let runtime = SymfonyRuntime::new(Options::default(), globals).unwrap();

    let runner =
        RuntimeInterface::get_runner(&runtime, Some(Application::Kernel(Arc::new(StubKernel))))
            .unwrap();
    assert!(!is_frankenphp_runner(runner.as_ref()));
    restore_handlers();
}

#[test]
fn testFrankenPhpLoopMaxEnvVarFallback() {
    let globals = globals();
    set_server(&globals, "FRANKENPHP_LOOP_MAX", Value::from("42"));

    let runtime = SymfonyRuntime::new(Options::default(), globals).unwrap();

    assert_eq!(Some(Value::Int(42)), runtime.options().worker_loop_max);
    restore_handlers();
}

#[test]
fn testFrankenPhpLoopMaxEnvVarInvalidThrows() {
    let globals = globals();
    set_server(&globals, "FRANKENPHP_LOOP_MAX", Value::from("not-a-number"));

    let e = SymfonyRuntime::new(Options::default(), globals)
        .err()
        .expect("a \\LogicException");

    assert!(is_thrown(&e, "LogicException"));
    assert_eq!(
        "The \"worker_loop_max\" runtime option must be an integer, \"string\" given.",
        message(&e)
    );
}

/// `new class extends SymfonyRuntime` whose `resolveType()` gives its
/// own instance for `InputInterface`.
struct CustomInputRuntime {
    custom_input: Arc<dyn Any + Send + Sync>,
}

impl SymfonyRuntimeSubclass for CustomInputRuntime {
    fn resolve_type(
        &self,
        runtime: &SymfonyRuntime,
        r#type: &str,
    ) -> Result<Option<Argument>, Throwable> {
        if r#type == INPUT_INTERFACE {
            return Ok(Some(Argument::Object(Arc::clone(&self.custom_input))));
        }
        runtime.resolve_type(r#type)
    }
}

/// `static fn (InputInterface $input) => $input` and the like.
fn identity(parameter: Parameter) -> AppCallable {
    AppCallable::new(vec![parameter], |_| Ok(Returned::Value(Value::Null)))
}

#[test]
fn testResolveTypeOverrideCanInjectCustomInstances() {
    let custom_input: Arc<dyn Any + Send + Sync> = Arc::new(PhpString::from("stdClass"));
    let runtime = Arc::new(
        SymfonyRuntime::with_subclass(
            Options::default(),
            globals(),
            Box::new(CustomInputRuntime {
                custom_input: Arc::clone(&custom_input),
            }),
        )
        .unwrap(),
    );

    let resolver = runtime.get_resolver(identity(Parameter::typed("input", INPUT_INTERFACE)));
    let (_, args) = resolver.resolve().unwrap();
    restore_handlers();

    assert_eq!(vec![Argument::Object(custom_input)], args);
}

/// `new class extends SymfonyRuntime` whose `resolveType()` returns
/// `null`.
struct NullResolvingRuntime;

impl SymfonyRuntimeSubclass for NullResolvingRuntime {
    fn resolve_type(&self, _: &SymfonyRuntime, _: &str) -> Result<Option<Argument>, Throwable> {
        Ok(None)
    }
}

#[test]
fn testResolveTypeReturningNullDelegatesToParent() {
    let runtime = Arc::new(
        SymfonyRuntime::with_subclass(
            Options::default(),
            globals(),
            Box::new(NullResolvingRuntime),
        )
        .unwrap(),
    );

    let resolver = runtime.get_resolver(identity(Parameter::typed("input", RAW_INPUT_INTERFACE)));
    let e = resolver
        .resolve()
        .expect_err("an \\InvalidArgumentException");
    restore_handlers();

    assert!(is_thrown(&e, "InvalidArgumentException"));
}

#[test]
fn testRawInputInterfaceIsResolved() {
    let runtime = Arc::new(SymfonyRuntime::new(Options::default(), globals()).unwrap());

    let resolver = runtime.get_resolver(identity(Parameter::typed("input", RAW_INPUT_INTERFACE)));
    let (_, args) = resolver.resolve().unwrap();
    restore_handlers();

    assert_eq!(1, args.len());
    assert!(matches!(args[0], Argument::Input(_)));
}

#[test]
fn testUntypedRequiredArgumentMessageMentionsUntyped() {
    let runtime = Arc::new(SymfonyRuntime::new(Options::default(), globals()).unwrap());

    let resolver = runtime.get_resolver(identity(Parameter::untyped("untyped")));
    let e = resolver
        .resolve()
        .expect_err("an \\InvalidArgumentException");
    restore_handlers();

    assert!(is_thrown(&e, "InvalidArgumentException"));
    assert!(message(&e).contains("Cannot resolve untyped argument \"$untyped\""));
}

#[test]
fn testStringWorkerMaxLoopThrows() {
    let options = Options {
        worker_loop_max: Some(Value::from("foo")),
        ..Options::default()
    };

    let e = SymfonyRuntime::new(options, globals())
        .err()
        .expect("a \\LogicException");

    assert!(is_thrown(&e, "LogicException"));
    assert_eq!(
        "The \"worker_loop_max\" runtime option must be an integer, \"string\" given.",
        message(&e)
    );
}

#[test]
fn testBoolWorkerMaxLoopThrows() {
    let options = Options {
        worker_loop_max: Some(Value::Bool(false)),
        ..Options::default()
    };

    let e = SymfonyRuntime::new(options, globals())
        .err()
        .expect("a \\LogicException");

    assert!(is_thrown(&e, "LogicException"));
    assert_eq!(
        "The \"worker_loop_max\" runtime option must be an integer, \"bool\" given.",
        message(&e)
    );
}

#[test]
fn testUntypedOptionalArgumentDoesNotCrash() {
    let runtime = Arc::new(SymfonyRuntime::new(Options::default(), globals()).unwrap());
    let captured: Arc<Mutex<Option<Value>>> = Arc::new(Mutex::new(None));

    let sink = Arc::clone(&captured);
    let resolver = runtime.get_resolver(AppCallable::new(
        vec![Parameter::untyped("untyped").optional()],
        move |args| {
            let untyped = args
                .into_iter()
                .next()
                .map_or_else(|| Value::from("default"), |_| Value::from("resolved"));
            *sink.lock().unwrap() = Some(untyped);
            Ok(Returned::Value(Value::Null))
        },
    ));
    let (callable, args) = resolver.resolve().unwrap();
    callable.call(args.clone()).unwrap();
    restore_handlers();

    assert_eq!(Vec::<Argument>::new(), args);
    assert_eq!(Some(Value::from("default")), *captured.lock().unwrap());
}

#[test]
fn testUntypedRequiredArgumentThrowsInvalidArgument() {
    let runtime = Arc::new(SymfonyRuntime::new(Options::default(), globals()).unwrap());

    let resolver = runtime.get_resolver(identity(Parameter::untyped("untyped")));
    let e = resolver
        .resolve()
        .expect_err("an \\InvalidArgumentException");
    restore_handlers();

    assert!(is_thrown(&e, "InvalidArgumentException"));
}
