//! Port of Symfony\Component\HttpKernel\Tests\Controller\TraceableArgumentResolverTest.php
//! and TraceableControllerResolverTest.php.
//!
//! The mocked stopwatch event is a real one: `stop()` called once is the
//! event no longer started, with one period.
//!
//! Upstream: symfony/http-kernel Tests/Controller/TraceableArgumentResolverTest.php Tests/Controller/TraceableControllerResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, Value};
use php2rs_rustfony_http_kernel::controller::{
    ArgumentResolverInterface, Controller, ControllerResolverInterface, ControllerResult, Parameter,
};
use php2rs_rustfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use php2rs_rustfony_http_kernel::traceable_argument_resolver::TraceableArgumentResolver;
use php2rs_rustfony_http_kernel::traceable_controller_resolver::TraceableControllerResolver;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_stopwatch::Stopwatch;

struct ThrowingResolver;

fn exception() -> Throwable {
    PhpException::new(PhpClass::Exception, "").throwable()
}

impl ArgumentResolverInterface for ThrowingResolver {
    fn get_arguments(
        &self,
        _: &RequestHandle,
        _: &Controller,
        _: &[Parameter],
    ) -> Result<Vec<Value>, Throwable> {
        Err(exception())
    }
}

impl ControllerResolverInterface for ThrowingResolver {
    fn get_controller(&self, _: &RequestHandle) -> Result<Option<Controller>, Throwable> {
        Err(exception())
    }
}

fn assert_stopped_once(stopwatch: &Stopwatch, name: &str) {
    let event = stopwatch.get_event(name).unwrap();
    assert!(!event.is_started());
    assert_eq!(1, event.get_periods().len());
}

mod traceable_argument_resolver_test {
    use super::*;

    #[test]
    fn testStopwatchEventIsStoppedWhenResolverThrows() {
        let stopwatch = Arc::new(Stopwatch::new(false));

        let traceable_resolver =
            TraceableArgumentResolver::new(Arc::new(ThrowingResolver), stopwatch.clone());

        let controller = Controller::new(|_| Ok(ControllerResult::Value(Value::Null)));
        let result =
            traceable_resolver.get_arguments(&Handle::new(Request::default()), &controller, &[]);
        assert!(result.is_err());

        assert_stopped_once(&stopwatch, "controller.get_arguments");
    }
}

mod traceable_controller_resolver_test {
    use super::*;

    #[test]
    fn testStopwatchEventIsStoppedWhenResolverThrows() {
        let stopwatch = Arc::new(Stopwatch::new(false));

        let traceable_resolver =
            TraceableControllerResolver::new(Arc::new(ThrowingResolver), stopwatch.clone());
        assert!(
            traceable_resolver
                .get_controller(&Handle::new(Request::default()))
                .is_err()
        );

        assert_stopped_once(&stopwatch, "controller.get_callable");
    }
}
