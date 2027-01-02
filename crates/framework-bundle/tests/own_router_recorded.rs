//! The router of an application, which is not the Router of Symfony, as the
//! matcher of `RouterListener` and of `HttpUtils`, and the controller
//! services called by name, checked against `tests/data/own_router.json`,
//! recorded by `oracle/recorders/own_router.php` (`scripts/record.sh
//! own-router`). The classes here are those of the recorder.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_framework_bundle::request_services;
use rstest::rstest;
use symfony_dependency_injection::Container;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_error_handler::error_renderer::html_error_renderer::{Debug, HtmlErrorRenderer};
use symfony_event_dispatcher::EventDispatcher;
use symfony_event_dispatcher::dependency_injection::subscriber_of;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::error_controller::ErrorController;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::{Throwable, from_box, to_thrown};
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::router_listener;
use symfony_http_kernel::services::ErrorControllerObject;
use symfony_http_kernel::throwable_object::ThrowableObject;
use symfony_routing::request_context::RequestContext;
use symfony_routing::request_context_object::RequestContextObject;

type Case = Result<Value, Thrown>;

const CONTROLLER_RESOLVER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Controller\\ControllerResolver";
const HTTP_UTILS: &str = "Symfony\\Component\\Security\\Http\\HttpUtils";

/// `ShopRouter` of the recorder, and its parent `PathRouter`.
#[derive(Debug)]
struct ShopRouter {
    matches_requests: bool,
    context: Mutex<Value>,
}

impl ShopRouter {
    fn value(matches_requests: bool) -> Value {
        let context = RequestContextObject::new(RequestContext::default());
        Value::new_object(Self {
            matches_requests,
            context: Mutex::new(Value::Object(context)),
        })
    }

    fn find(path: &str, by: &str) -> Case {
        let routing = |class: &str| format!("Symfony\\Component\\Routing\\Exception\\{class}");
        match path {
            "/shop" => Ok(php_array![
                "_route" => "shop", "_controller" => "shop.controller", "by" => by
            ]
            .into()),
            "/post" => Err(
                Thrown::new(routing("MethodNotAllowedException"), "Not so.", 0)
                    .with_property("allowedMethods", php_array!["POST", "PUT"].into()),
            ),
            "/broken" => Err(Thrown::new("LogicException", "The router is broken.", 0)),
            _ => Err(Thrown::new(
                routing("ResourceNotFoundException"),
                "Nothing here.",
                0,
            )),
        }
    }
}

impl PhpObject for ShopRouter {
    fn class(&self) -> &'static str {
        "ShopRouter"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        match class.strip_prefix("Symfony\\Component\\Routing\\") {
            Some("Matcher\\RequestMatcherInterface") => self.matches_requests,
            Some(name) => [
                "Matcher\\UrlMatcherInterface",
                "Generator\\UrlGeneratorInterface",
                "RequestContextAwareInterface",
            ]
            .contains(&name),
            None => class == "ShopRouter",
        }
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Case> {
        Some(match name {
            "match" => Self::find(&text(&arguments[0]), "path"),
            "matchRequest" if self.matches_requests => {
                let request = RequestObject::handle(&arguments[0]).unwrap();
                let (path, method) = request.with_mut(|request| {
                    let path = request.get_path_info().unwrap();
                    (path.to_string(), request.get_method().unwrap())
                });
                Self::find(&path, &format!("request {method}"))
            }
            "generate" => {
                let (name, kind) = (text(&arguments[0]), text(&arguments[2]));
                Ok(format!("http://localhost/made/{name}/{kind}")
                    .as_str()
                    .into())
            }
            "getContext" => Ok(self.context.lock().unwrap().clone()),
            "setContext" => {
                *self.context.lock().unwrap() = arguments[0].clone();
                Ok(Value::Null)
            }
            _ => return None,
        })
    }
}

/// `EchoKernel` of the recorder.
struct EchoKernel;

impl HttpKernelInterface for EchoKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        request_type: i64,
        _: bool,
    ) -> Result<Handle<Response>, Throwable> {
        let attribute =
            |name: &str| request.with(|request| request.attributes().get(name, Value::Null));
        let code = call(&attribute("exception"), "getStatusCode", &[])
            .map_err(|thrown| Arc::new(thrown) as Throwable)?;
        let controller = text(&attribute("_controller"));
        Ok(Handle::new(response(&format!(
            "{controller} {} {request_type}",
            text(&code)
        ))))
    }
}

fn response(content: &str) -> Response {
    Response::new(Some(content), 200, ResponseHeaderBag::empty()).unwrap()
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn call(object: &Value, method: &str, arguments: &[Value]) -> Case {
    let object = object.as_object().unwrap();
    object.call_method(method, arguments).unwrap()
}

/// `new $class(...$arguments)` as the container makes it.
fn construct(class: &str, arguments: &PhpArray) -> Value {
    let mut registry = ClassRegistry::new();
    request_services::register_classes(&mut registry);
    symfony_security_bundle::services::register_classes(&mut registry);
    let class = registry.class(class).unwrap();
    let constructor = class.constructor.as_ref().unwrap();
    constructor.call(arguments).unwrap()
}

fn request(path: &str) -> RequestHandle {
    Handle::new(Request::create(path).unwrap())
}

/// The attributes that the listener gives the request, or its exception.
fn listen(router: Value, path: &str) -> Case {
    let stack = Value::new_object(RequestStackObject::default());
    let listener = construct(router_listener::CLASS, &php_array![router, stack]);
    let listener = subscriber_of(&listener).unwrap();
    let request = request(path);
    let mut event = RequestEvent::new(Arc::new(EchoKernel), request.clone(), Some(1));
    let dispatcher = EventDispatcher::new();
    let answer = listener.call("onKernelRequest", &mut event, "kernel.request", &dispatcher);
    let Err(error) = answer else {
        return Ok(request.with(|request| request.attributes().all().clone().into()));
    };
    let error = from_box(error);
    let thrown = to_thrown(error.as_ref());
    let error = ThrowableObject::value(error);
    let status = error.as_object().unwrap();
    let http = match status.call_method("getStatusCode", &[]) {
        Some(code) => php_array![code?, call(&error, "getHeaders", &[])?].into(),
        None => Value::Null,
    };
    Ok(php_array![thrown.class, thrown.message, http].into())
}

/// `(new HttpUtils($router, $router))->$method($request, ...$arguments)`.
fn utils(router: &Value, method: &str, path: &str, arguments: &[Value]) -> Case {
    let utils = construct(HTTP_UTILS, &php_array![router.clone(), router.clone()]);
    let request = RequestObject::value(request(path));
    call(&utils, method, &[&[request], arguments].concat())
}

fn redirect(arguments: &[Value]) -> Case {
    let router = ShopRouter::value(true);
    let response = utils(&router, "createRedirectResponse", "/a", arguments)?;
    Ok(php_array![
        call(&response, "getStatusCode", &[])?,
        call(&response, "getTargetUrl", &[])?
    ]
    .into())
}

fn controller(controller: Option<Value>) -> Case {
    let container = Value::Object(Container::new(None));
    let resolver = construct(CONTROLLER_RESOLVER, &php_array![container]);
    let request = request("/a");
    if let Some(controller) = controller {
        request.with_mut(|request| request.attributes_mut().set("_controller", controller));
    }
    call(&resolver, "getController", &[RequestObject::value(request)])
}

fn error_controller(method: &str, arguments: &[Value]) -> Case {
    let renderer = HtmlErrorRenderer::new(Debug::Bool(false));
    let controller = ErrorController::new(
        Arc::new(EchoKernel),
        "shop.error".into(),
        Arc::new(renderer),
    );
    call(
        &Value::new_object(ErrorControllerObject(controller)),
        method,
        arguments,
    )
}

fn recorded(name: &str) -> Outcome {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("data/own_router.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    outcome(&case["outcome"]).unwrap()
}

/// The result of a case, as the recorder writes it.
fn told(actual: Case) -> Outcome {
    match actual {
        Ok(value) => Outcome::Value(value),
        Err(thrown) => Outcome::Throws {
            class: thrown.class,
            message: thrown.message.to_string(),
        },
    }
}

#[rstest]
fn the_router_listener_uses_an_own_router(
    #[values("request", "path")] kind: &str,
    #[values("shop", "post", "other", "broken")] path: &str,
) {
    let router = ShopRouter::value(kind == "request");

    let found = listen(router, &format!("/{path}"));

    assert_eq!(
        told(found),
        recorded(&format!("{kind}_router_listener_{path}"))
    );
}

#[rstest]
fn http_utils_ask_an_own_router(
    #[values("request", "path")] kind: &str,
    #[values("shop", "post", "other", "broken")] path: &str,
) {
    let router = ShopRouter::value(kind == "request");

    let found = utils(
        &router,
        "checkRequestPath",
        &format!("/{path}"),
        &["shop".into()],
    );

    assert_eq!(
        told(found),
        recorded(&format!("{kind}_router_check_{path}"))
    );
}

#[rstest]
#[case::redirect_to_a_route("redirect_to_a_route", redirect(&["shop".into(), 301.into()]))]
#[case::redirect_to_a_path("redirect_to_a_path", redirect(&["/b".into()]))]
#[case::request_of_a_path(
    "request_of_a_path",
    utils(&ShopRouter::value(true), "createRequest", "/a", &["/b".into()])
        .and_then(|request| call(&request, "getPathInfo", &[]))
)]
#[case::uri_of_a_route(
    "uri_of_a_route",
    utils(&ShopRouter::value(true), "generateUri", "/a", &["shop".into()])
)]
#[case::path_of_a_request(
    "path_of_a_request",
    utils(&ShopRouter::value(true), "checkRequestPath", "/a%20b", &["/a b".into()])
)]
#[case::no_controller("no_controller", controller(None))]
#[case::preview_of_an_error(
    "preview_of_an_error",
    error_controller("preview", &[RequestObject::value(request("/a")), 404.into()])
        .and_then(|response| call(&response, "getContent", &[]))
)]
#[case::page_of_an_error(
    "page_of_an_error",
    error_controller("__invoke", &[ThrowableObject::value(Arc::new(Thrown::new("LogicException", "No.", 0)))])
        .and_then(|response| call(&response, "getStatusCode", &[]))
)]
fn a_service_called_by_name_answers_as_in_php(#[case] name: &str, #[case] actual: Case) {
    assert_eq!(told(actual), recorded(name));
}

#[rstest]
fn the_resolver_gives_the_closure_of_the_request() {
    let closure = Value::new_object(Closure::new(|_| 1.into()));

    let found = controller(Some(closure.clone())).unwrap();

    assert_eq!(
        told(Ok(found.identical(&closure).into())),
        recorded("a_controller")
    );
}
