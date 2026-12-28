//! Port of TraceableValueResolverTest.php: the stopwatch event of a
//! generator resolver stays started while the caller reads its values.
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolver/TraceableValueResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, Value};
use php2rs_rustfony_http_kernel::argument_resolver::ValueResolverInterface;
use php2rs_rustfony_http_kernel::controller_metadata::ArgumentMetadata;
use php2rs_rustfony_http_kernel::exception::Throwable;
use php2rs_rustfony_http_kernel::traceable_value_resolver::TraceableValueResolver;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_stopwatch::Stopwatch;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const RESOLVER_STUB: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Controller\\ArgumentResolver\\ResolverStub";

/// `ResolverStub`: `yield 'first'; yield 'second';`.
struct ResolverStub;

impl ValueResolverInterface for ResolverStub {
    fn class(&self) -> &'static str {
        RESOLVER_STUB
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        self.resolve_lazily(request, argument).collect()
    }

    fn resolve_lazily<'a>(
        &'a self,
        _request: &'a RequestHandle,
        _argument: &'a ArgumentMetadata,
    ) -> Box<dyn Iterator<Item = Result<Value, Throwable>> + 'a> {
        Box::new(["first", "second"].into_iter().map(|v| Ok(Value::from(v))))
    }
}

#[test]
fn testTimingsInResolve() -> TestResult {
    let stopwatch = Arc::new(Stopwatch::new(false));
    let resolver = TraceableValueResolver::new(Arc::new(ResolverStub), Arc::clone(&stopwatch));
    let argument = ArgumentMetadata::simple("dummy", Some("string"), false, false, Value::Null);
    let request: RequestHandle = Handle::new(Request::new(Parameters::default())?);

    let iterable = resolver.resolve_lazily(&request, &argument);

    for (index, item) in iterable.enumerate() {
        let value = item.map_err(|e| format!("{e:?}"))?;
        let event = stopwatch.get_event(&format!("{RESOLVER_STUB}::resolve"))?;
        assert!(event.is_started());
        assert_eq!(0, event.get_periods().len());
        match index {
            0 => assert_eq!(Value::from("first"), value),
            1 => assert_eq!(Value::from("second"), value),
            _ => {}
        }
    }

    let event = stopwatch.get_event(&format!("{RESOLVER_STUB}::resolve"))?;
    assert_eq!(1, event.get_periods().len());
    Ok(())
}
