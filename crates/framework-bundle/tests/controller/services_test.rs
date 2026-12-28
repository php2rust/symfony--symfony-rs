//! `RedirectController` as a booted application
//! uses it: the container makes the service, and the controller
//! resolver finds the action that a route names.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::controller::controller_resolver;
use php2rs_rustfony_framework_bundle::run_time_classes;
use rstest::rstest;
use symfony_dependency_injection::container::Container;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{
    Controller, ControllerResolverInterface as _, ControllerResult, request_value,
};
use symfony_http_kernel::services::{ControllerResolverObject, arc_of};
use symfony_routing::controller::redirect_controller;

/// The controller that the resolver gives for `$class::$method`, with
/// the service `$class` in the container.
fn controller(class: &str, method: &str, arguments: &PhpArray) -> (Controller, RequestHandle) {
    let service = run_time_classes()
        .class(class)
        .unwrap()
        .constructor
        .as_ref()
        .unwrap()
        .call(arguments)
        .unwrap();
    let container = Container::new(None);
    container.set(class, Some(service)).unwrap();
    let container = Value::Object(container as php2rs_compatibility_tools::value::Object);
    let resolver = controller_resolver::constructor(&php_array![container]).unwrap();
    let resolver = arc_of::<ControllerResolverObject>(&resolver).unwrap();

    let request = Handle::new(Request::create("http://localhost/audit/?a=b").unwrap());
    let callable = match method {
        "__invoke" => class.to_owned(),
        method => format!("{class}::{method}"),
    };
    request.with_mut(|request| {
        let attributes = request.attributes_mut();
        attributes.set("_controller", Value::from(callable));
        attributes.set(
            "_route_params",
            Value::from(php_array!["path" => "/invoked"]),
        );
    });
    (resolver.get_controller(&request).unwrap().unwrap(), request)
}

fn response(result: ControllerResult) -> Handle<Response> {
    match result {
        ControllerResult::Response(response) => response,
        ControllerResult::Value(value) => panic!("a response, not {}", value.debug_type()),
    }
}

#[rstest]
#[case::path("urlRedirectAction", vec!["/audit".into(), true.into()], 301, "http://localhost/audit?a=b")]
#[case::path_and_ports(
    "urlRedirectAction",
    vec!["/audit".into(), false.into(), "https".into(), Value::Null, 8443.into(), true.into()],
    307,
    "https://localhost:8443/audit?a=b"
)]
#[case::invoke("__invoke", vec![], 302, "http://localhost/invoked?a=b")]
fn a_route_redirects(
    #[case] method: &str,
    #[case] arguments: Vec<Value>,
    #[case] status: i64,
    #[case] location: &str,
) {
    let services = php_array![Value::Null, 80, 443];
    let (controller, request) = controller(redirect_controller::CLASS, method, &services);
    let arguments = [vec![request_value(&request)], arguments].concat();

    let response = response(controller.call(&arguments).unwrap());

    response.with(|response| {
        assert_eq!(status, response.get_status_code());
        let found = response.headers().get("location", None).unwrap();
        assert_eq!(location, found.to_string_lossy());
    });
}

#[test]
fn the_parameters_are_those_of_php() {
    let (controller, _) = controller(
        redirect_controller::CLASS,
        "urlRedirectAction",
        &PhpArray::new(),
    );
    let names: Vec<_> = controller.parameters().iter().map(|p| &*p.name).collect();
    let expected = [
        "request",
        "path",
        "permanent",
        "scheme",
        "httpPort",
        "httpsPort",
        "keepRequestMethod",
    ];
    assert_eq!(expected, names.as_slice());
}
