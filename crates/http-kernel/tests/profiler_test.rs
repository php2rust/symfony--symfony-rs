//! Port of Symfony\Component\HttpKernel\Tests\Profiler\ProfilerTest.php.
//!
//! Upstream: symfony/http-kernel Tests/Profiler/ProfilerTest.php

use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_http_kernel::data_collector::{DataCollectorInterface, RequestDataCollector};
use php2rs_rustfony_http_kernel::exception::Throwable;
use php2rs_rustfony_http_kernel::profiler::collector::{CollectorObject, collector};
use php2rs_rustfony_http_kernel::profiler::services::ProfileObject;
use php2rs_rustfony_http_kernel::profiler::{Find, Profile, ProfiledCollector, Profiler};
use rstest::rstest;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_var_dumper::Data;

use crate::file_profiler_storage_test::{Storage, storage};

fn profiler(storage: &Storage) -> Profiler {
    let storage = Arc::new(
        php2rs_rustfony_http_kernel::profiler::FileProfilerStorage::new(&format!(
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

/// The profile as the profiler's templates read it (`profile.token`,
/// `profile.getcollector('request')`). Not upstream's.
#[test]
fn a_profile_object_has_the_getters_of_the_templates() {
    let profile = Profile::new("foo");
    let object = Value::new_object(ProfileObject(Arc::clone(&profile)));
    let object = object.as_object().unwrap();
    let call = |name: &str, arguments: &[Value]| object.call_method(name, arguments).unwrap();
    let get = |name: &str| call(name, &[]).unwrap();

    for name in ["getIp", "getMethod", "getUrl", "getStatusCode", "getParent"] {
        assert_eq!(Value::Null, get(name), "{name}");
    }
    assert_eq!(Value::Int(0), get("getTime"));

    profile.set_ip(Some("127.0.0.1".into()));
    profile.set_method("GET");
    profile.set_url(Some("http://localhost/".into()));
    profile.set_time(12);
    profile.set_status_code(200);
    assert_eq!(Value::string("foo"), get("getToken"));
    assert_eq!(Value::string("127.0.0.1"), get("getIp"));
    assert_eq!(Value::string("GET"), get("getMethod"));
    assert_eq!(Value::string("http://localhost/"), get("getUrl"));
    assert_eq!(Value::Int(12), get("getTime"));
    assert_eq!(Value::Int(200), get("getStatusCode"));

    let child = Profile::new("bar");
    profile.add_child(&child);
    let token = |value: &Value| ProfileObject::of(value).map(|p| p.get_token());
    let children = get("getChildren");
    let children: Vec<_> = children.as_array().unwrap().values().map(token).collect();
    assert_eq!(vec![Some("bar".to_owned())], children);
    let found = call("getChildByToken", &[Value::string("bar")]).unwrap();
    assert_eq!(Some("bar".to_owned()), token(&found));
    let missing = call("getChildByToken", &[Value::string("baz")]).unwrap();
    assert_eq!(Value::Null, missing);
    let child = ProfileObject(child).call_method("getParent", &[]);
    assert_eq!(Some("foo".to_owned()), token(&child.unwrap().unwrap()));

    let mock = MockCollector {
        resets: Arc::default(),
    };
    profile.add_collector(collector(Box::new(mock)));
    let collectors = get("getCollectors");
    let collectors = collectors.as_array().unwrap();
    assert_eq!(1, collectors.len());
    assert!(
        collectors
            .get(&"mock".into())
            .is_some_and(|c| CollectorObject::of(c).is_some())
    );
    // Twig calls `profile.getcollector(name)` in lower case.
    let mock = call("getcollector", &[Value::string("mock")]).unwrap();
    let name = mock.as_object().unwrap().call_method("getName", &[]);
    assert_eq!(Value::string("mock"), name.unwrap().unwrap());
    let error = call("getCollector", &[Value::string("none")]).unwrap_err();
    assert_eq!("InvalidArgumentException", error.class);
    assert_eq!(
        "Collector \"none\" does not exist.",
        error.message.to_string_lossy()
    );

    for name in object.methods() {
        assert!(object.call_method(&name, &[]).is_some(), "{name}");
    }
    assert!(object.call_method("missing", &[]).is_none());
}
