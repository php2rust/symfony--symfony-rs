//! `RedirectController` and `TemplateController` as a booted application
//! uses them: the container makes the service, and the controller
//! resolver finds the action that a route names.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Handle, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::container::Container;
use symfony_framework_bundle::controller::{
    controller_resolver, redirect_controller, template_controller,
};
use symfony_framework_bundle::run_time_classes;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{
    Controller, ControllerResolverInterface as _, ControllerResult, request_value,
};
use symfony_http_kernel::exception::to_thrown;
use symfony_http_kernel::services::{ControllerResolverObject, arc_of};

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
    let container = Value::Object(container as php_value::Object);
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

#[rstest]
#[case("templateAction")]
#[case("__invoke")]
fn a_template_needs_twig(#[case] method: &str) {
    let (controller, _) = controller(template_controller::CLASS, method, &PhpArray::new());

    let error = controller.call(&["a.html.twig".into()]).unwrap_err();

    let error = to_thrown(&*Arc::clone(&error));
    assert_eq!("LogicException", error.class);
    assert_eq!(
        "You cannot use the TemplateController if the Twig Bundle is not available. Try running \"composer require symfony/twig-bundle\".",
        error.message.to_string_lossy()
    );
}
