//! Exceptions that an application declares, thrown by PHP-style code, as
//! the kernel and its error listener treat them, checked against
//! `tests/data/thrown.json`, recorded by
//! `oracle/recorders/http_kernel_thrown.php`
//! (`scripts/record.sh http-kernel-thrown`).
//!
//! Upstream: none

#![expect(
    clippy::unwrap_used,
    reason = "the helpers of the tests stop a test as a test does"
)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::value::new_object;
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, Thrown, Value, json};
use php2rs_rustfony_http_kernel::argument_resolver::ArgumentResolver;
use php2rs_rustfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use php2rs_rustfony_http_kernel::controller_resolver::{
    ClassRegistry, ClosureObject, ControllerResolver,
};
use php2rs_rustfony_http_kernel::error_listener::{ErrorListener, ExceptionMapping};
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernel, HttpKernelInterface, Options};
use php2rs_rustfony_http_kernel::throwable_object::{ErrorView, throwable_of};
use psr_log::{Context, LogLevel, LoggerInterface};
use rstest::rstest;
use serde::Deserialize;
use serde_json::{Value as Json, json};
use symfony_error_handler::FlattenException;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;

/// The settings of `framework.exceptions` for a class.
#[derive(Debug, Clone, Deserialize)]
struct Setting {
    status_code: i64,
    log_level: Option<String>,
}

/// A recorded case: what the exception answers, and the kernel's answer.
#[derive(Debug, Clone, Deserialize)]
struct Case {
    #[serde(rename = "case")]
    name: String,
    class: String,
    above: Vec<String>,
    message: String,
    code: i64,
    status_code: Option<i64>,
    headers: Json,
    previous: Option<String>,
    settings: Json,
    status: i64,
    sent: Json,
    page: Json,
    log: Json,
}

/// The exception object of an application's class.
#[derive(Debug)]
struct Own(Case);

impl PhpObject for Own {
    fn class(&self) -> &str {
        &self.0.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.0.above.iter().any(|above| above == class)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name {
            "getMessage" => self.0.message.as_str().into(),
            "getCode" => Value::Int(self.0.code),
            "getPrevious" => self.0.previous.as_ref().map_or(Value::Null, |class| {
                Value::new_object(Self(Case {
                    class: class.clone(),
                    above: vec!["Exception".to_owned(), "Throwable".to_owned()],
                    previous: None,
                    ..self.0.clone()
                }))
            }),
            "getStatusCode" => Value::Int(self.0.status_code?),
            "getHeaders" => {
                json::decode_assoc(self.0.headers.to_string().as_bytes(), 512, false).unwrap()
            }
            _ => return None,
        }))
    }
}

/// The messages with their levels, without the file and the line.
#[derive(Default)]
struct Log(Mutex<Vec<Json>>);

impl LoggerInterface for Log {
    fn log(&self, level: LogLevel, message: &str, _: Context) {
        let message = message.split(" at ").next().unwrap();
        self.0
            .lock()
            .unwrap()
            .push(json!([level.as_str(), message]));
    }
}

/// `$value->$name()`.
fn call(value: &Value, name: &str) -> Value {
    let object = value.as_object().unwrap();
    object.call_method(name, &[]).unwrap().unwrap()
}

/// The page of an error: the class of the exception, the status of its
/// `FlattenException`, and the class of the previous exception.
fn page(exception: &Value) -> ControllerResult {
    let throwable = throwable_of(exception).unwrap();
    let flatten = ErrorView(&*throwable);
    let flatten = FlattenException::create_from_throwable(&flatten, None, PhpArray::new());
    let previous = call(exception, "getPrevious");
    let content = json!([
        exception.as_object().unwrap().class(),
        flatten.get_status_code(),
        previous.as_object().map(|previous| previous.class()),
    ]);
    let content = content.to_string();
    let response = Response::new(Some(content.as_str()), 200, ResponseHeaderBag::empty());
    ControllerResult::Response(Handle::new(response.unwrap()))
}

fn closure(controller: Controller) -> Value {
    Value::new_object(ClosureObject::new(
        "{closure}",
        None,
        true,
        Vec::<String>::new(),
        controller,
    ))
}

/// The answer of the kernel when a controller throws the exception.
fn answer(case: &Case, thrown: Thrown) -> Json {
    let settings: BTreeMap<String, Setting> =
        serde_json::from_value(case.settings.clone()).unwrap_or_default();
    let settings = settings.into_iter().map(|(class, setting)| {
        let level = setting.log_level.and_then(|level| {
            let mut all = LogLevel::ALL.into_iter();
            all.find(|known| known.as_str() == level)
        });
        let mapping = ExceptionMapping {
            log_level: level,
            status_code: Some(setting.status_code),
            log_channel: None,
        };
        (class, mapping)
    });
    let controller = Controller::new(|arguments| Ok(page(&arguments[0])))
        .with_parameters([Parameter::new("exception").typed("Throwable")]);
    let log = Arc::new(Log::default());
    let listener = ErrorListener::new(
        closure(controller),
        Some(Arc::clone(&log) as Arc<dyn LoggerInterface>),
        false,
        settings.collect(),
        Vec::new(),
    );
    let dispatcher = Arc::new(EventDispatcher::new());
    dispatcher.add_subscriber(Arc::new(listener)).unwrap();
    let options = Options {
        request_stack: None,
        argument_resolver: Arc::new(ArgumentResolver::default()),
        handle_all_throwables: true,
    };
    let resolver = ControllerResolver::new(Arc::new(ClassRegistry::new()), None);
    let kernel = HttpKernel::new(dispatcher, Arc::new(resolver), options);
    let mut request = Request::create("/page").unwrap();
    let throwing = Controller::new(move |_| Err(Arc::new(thrown.clone())));
    let attributes = request.attributes_mut();
    attributes.set("_controller", closure(throwing));
    let main = <dyn HttpKernelInterface>::MAIN_REQUEST;
    let response = kernel.handle(&Handle::new(request), main, true).unwrap();
    response.with(|response| {
        let sent: serde_json::Map<String, Json> = ["x-a", "x-tea", "retry-after"]
            .into_iter()
            .filter_map(|name| {
                let value = response.headers().get(name, None)?;
                Some((name.to_owned(), json!([value.to_string_lossy()])))
            })
            .collect();
        let content = response.get_content().unwrap().to_string_lossy();
        json!({
            "status": response.get_status_code(),
            "sent": sent,
            "page": serde_json::from_str::<Json>(&content).unwrap(),
            "log": *log.0.lock().unwrap(),
        })
    })
}

fn recorded(name: &str) -> (Case, Json) {
    let all: Vec<Case> = serde_json::from_str(include_str!("data/thrown.json")).unwrap();
    let case = all.into_iter().find(|case| case.name == name).unwrap();
    let sent = match &case.sent {
        // PHP's empty array
        Json::Array(_) => json!({}),
        sent => sent.clone(),
    };
    let expected = json!({"status": case.status, "sent": sent, "page": case.page, "log": case.log});
    (case, expected)
}

/// The exception object of PHP-style code.
#[rstest]
#[case("an_own_not_found")]
#[case("an_own_unavailable")]
#[case("an_own_status")]
#[case("an_own_logic_exception")]
#[case("an_own_error")]
#[case("a_setting_for_the_parent")]
#[case("a_setting_for_the_interface")]
#[case("a_setting_with_the_same_status")]
#[case("a_previous_one")]
#[case("a_class_of_the_kernel")]
#[case("a_class_below_a_class_of_the_kernel")]
#[case("a_class_of_php")]
#[case("a_setting_for_a_parent_in_php")]
#[case("an_error_of_php")]
#[case("a_bad_request")]
#[case("a_missing_session")]
#[case("an_unexpected_value")]
#[case("a_setting_for_a_parent_of_a_file_exception")]
fn an_object_is_answered_as_in_php(#[case] name: &str) {
    let (case, expected) = recorded(name);
    let thrown = Thrown::from_object(new_object(Own(case.clone())));
    assert_eq!(answer(&case, thrown), expected);
}

/// A class of the kernel, of `HttpFoundation` or of PHP, without an object.
#[rstest]
#[case("a_class_of_the_kernel")]
#[case("a_class_below_a_class_of_the_kernel")]
#[case("a_class_of_php")]
#[case("a_setting_for_a_parent_in_php")]
#[case("an_error_of_php")]
#[case("a_bad_request")]
#[case("a_missing_session")]
#[case("an_unexpected_value")]
#[case("a_setting_for_a_parent_of_a_file_exception")]
fn a_name_is_answered_as_in_php(#[case] name: &str) {
    let (case, expected) = recorded(name);
    let thrown = Thrown::new(case.class.as_str(), case.message.as_str(), case.code);
    assert_eq!(answer(&case, thrown), expected);
}
