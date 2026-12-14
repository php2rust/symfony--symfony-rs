//! Port of Symfony\Component\HttpKernel\Tests\Profiler\ProfilerTest.php.
//!
//! Upstream: symfony/http-kernel Tests/Profiler/ProfilerTest.php

use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::{Handle, PhpArray, PhpString, Value};
use rstest::rstest;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{DataCollectorInterface, RequestDataCollector};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::collector::collector;
use symfony_http_kernel::profiler::{Find, ProfiledCollector, Profiler};
use symfony_var_dumper::Data;

use crate::file_profiler_storage_test::{Storage, storage};

fn profiler(storage: &Storage) -> Profiler {
    let storage = Arc::new(
        symfony_http_kernel::profiler::FileProfilerStorage::new(&format!(
            "file:{}",
            storage.tmp_dir.to_string_lossy()
        ))
        .unwrap(),
    );
    Profiler::new(storage, None, true)
}

/// The mocked `DataCollectorInterface`: `getName()` is `mock`, and
/// `reset()` calls are counted.
#[derive(Clone)]
struct MockCollector {
    resets: Arc<AtomicUsize>,
}

impl DataCollectorInterface for MockCollector {
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
    }

    fn get_name(&self) -> String {
        "mock".to_owned()
    }

    fn reset(&mut self) {
        self.resets.fetch_add(1, Ordering::SeqCst);
    }
}

impl ProfiledCollector for MockCollector {
    fn class(&self) -> &'static str {
        "Mock_DataCollectorInterface"
    }

    fn serialize(&self) -> PhpArray {
        PhpArray::new()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[rstest]
fn testCollect(storage: Storage) {
    let mut request = Request::default();
    request
        .query_mut()
        .set("foo", Value::string("bar"))
        .unwrap();
    request
        .server_mut()
        .set("REMOTE_ADDR", Value::string("127.0.0.1"));
    let request = Handle::new(request);
    let mut response = Response::new(Some(""), 204, ResponseHeaderBag::empty()).unwrap();
    let request_data = collector(Box::new(RequestDataCollector::default()));

    let mut profiler = profiler(&storage);
    profiler.add(request_data);
    let profile = profiler
        .collect(&request, &mut response, None)
        .unwrap()
        .unwrap();
    profiler.save_profile(&profile).unwrap();

    let request_collector = profile.get_collector("request").unwrap();
    let foo = request_collector
        .lock()
        .unwrap()
        .as_any()
        .downcast_ref::<RequestDataCollector>()
        .map(|c| c.get_request_query().get("foo", Value::Null));
    let foo = foo
        .as_ref()
        .and_then(Data::from_value)
        .map(|d| d.get_value(false));

    assert_eq!(
        (
            Some(204),
            Some(PhpString::from("GET")),
            Some(Value::string("bar"))
        ),
        (profile.get_status_code(), profile.get_method(), foo)
    );
}

#[rstest]
fn testReset(storage: Storage) {
    let resets = Arc::new(AtomicUsize::new(0));
    let mut profiler = profiler(&storage);
    profiler.add(collector(Box::new(MockCollector {
        resets: Arc::clone(&resets),
    })));
    profiler.reset();
    assert_eq!(1, resets.load(Ordering::SeqCst));
}

fn find(
    profiler: &Profiler,
    start: Option<&str>,
    end: Option<&str>,
    status: Option<&str>,
) -> usize {
    profiler
        .find(
            &Find::new(None, None, None, None).status_code(status),
            start,
            end,
        )
        .unwrap()
        .len()
}

#[rstest]
fn testFindWorksWithDates(storage: Storage) {
    let profiler = profiler(&storage);

    assert_eq!(
        0,
        find(
            &profiler,
            Some("7th April 2014"),
            Some("9th April 2014"),
            None
        )
    );
}

#[rstest]
fn testFindWorksWithTimestamps(storage: Storage) {
    let profiler = profiler(&storage);

    assert_eq!(
        0,
        find(&profiler, Some("1396828800"), Some("1397001600"), None)
    );
}

#[rstest]
fn testFindWorksWithInvalidDates(storage: Storage) {
    let profiler = profiler(&storage);

    assert_eq!(0, find(&profiler, Some("some string"), Some(""), None));
}

#[rstest]
fn testFindWorksWithStatusCode(storage: Storage) {
    let profiler = profiler(&storage);

    assert_eq!(0, find(&profiler, None, None, Some("204")));
}

#[rstest]
fn testIsInitiallyEnabled(storage: Storage) {
    assert!(profiler(&storage).is_enabled());
}

#[rstest]
fn testDisable(storage: Storage) {
    let mut profiler = profiler(&storage);
    profiler.disable();

    assert!(!profiler.is_enabled());
}

#[rstest]
fn testEnable(storage: Storage) {
    let mut profiler = profiler(&storage);
    profiler.disable();
    profiler.enable();

    assert!(profiler.is_enabled());
}
