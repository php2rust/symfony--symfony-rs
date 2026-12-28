//! The controllers of the installed components as services:
//! `RedirectController` (its constructor and its actions) and
//! `WebhookController::handle()`, as the program that the controller
//! resolver finds (`symfony_http_kernel::controller_services`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::ErrorKind;
use symfony_dependency_injection::bundle_support::service::{Service, add_class, typed_argument};
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry as DiRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::Parameter;
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry};
use symfony_http_kernel::controller_services::{
    self, Action, ControllerObject, class, class_of, flag, given, int, is_true, optional, request,
    request_of, string,
};
use symfony_http_kernel::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};
use symfony_http_kernel::program;
use symfony_http_kernel::services::{arc_of, argument};
use symfony_routing::controller::redirect_controller::{
    self, IgnoreAttributes, RedirectController,
};
use symfony_webhook::bundle::services::{WEBHOOK_CONTROLLER, controller_of};
use symfony_webhook::controller::WebhookController;
use symfony_webhook::exception::ExceptionClass;

use super::abstract_controller::Error;
use super::controller_helper::{self, ControllerHelper};

fn throwable(error: Error) -> Throwable {
    match error {
        Error::Logic(message) => PhpException::new(PhpClass::LogicException, message).throwable(),
        Error::Runtime(message) => {
            PhpException::new(PhpClass::RuntimeException, message).throwable()
        }
        Error::DependencyInjection(error) => Arc::new(error),
        Error::Security(error) => Arc::new(error),
        Error::HttpFoundation(error) => Arc::new(error),
        Error::Http(error) => Arc::new(error),
        Error::Thrown(error) => error,
    }
}

fn redirect_class() -> Class {
    let actions = vec![
        Action {
            name: "redirectAction",
            parameters: vec![
                request(),
                Parameter::new("route").typed("string"),
                flag("permanent"),
                Parameter::new("ignoreAttributes")
                    .typed("array|bool")
                    .with_default(Value::Bool(false)),
                flag("keepRequestMethod"),
                flag("keepQueryParams"),
            ],
            run: |controller: &RedirectController, arguments| {
                controller
                    .redirect_action(
                        &request_of(arguments)?,
                        &string(arguments, 1).unwrap_or_default(),
                        is_true(arguments, 2),
                        &IgnoreAttributes::of(given(arguments, 3)),
                        is_true(arguments, 4),
                        is_true(arguments, 5),
                    )
                    .map(Response::from)
                    .map_err(|error| throwable(error.into()))
            },
        },
        Action {
            name: "urlRedirectAction",
            parameters: vec![
                request(),
                Parameter::new("path").typed("string"),
                flag("permanent"),
                optional("scheme", "string"),
                optional("httpPort", "int"),
                optional("httpsPort", "int"),
                flag("keepRequestMethod"),
            ],
            run: |controller, arguments| {
                controller
                    .url_redirect_action(
                        &request_of(arguments)?,
                        &string(arguments, 1).unwrap_or_default(),
                        is_true(arguments, 2),
                        string(arguments, 3).as_deref(),
                        int(arguments, 4),
                        int(arguments, 5),
                        is_true(arguments, 6),
                    )
                    .map(Response::from)
                    .map_err(|error| throwable(error.into()))
            },
        },
        Action {
            name: "__invoke",
            parameters: vec![request()],
            run: |controller, arguments| {
                controller
                    .invoke(&request_of(arguments)?)
                    .map(Response::from)
                    .map_err(|error| throwable(error.into()))
            },
        },
    ];
    class(redirect_controller::CLASS, actions)
}

/// What the webhook controller throws: a `RejectWebhookException` is an
/// `HttpException`, which the kernel answers with its status.
fn webhook_throwable(error: symfony_webhook::exception::Error) -> Throwable {
    let Some(rejected) = error
        .as_webhook()
        .filter(|e| e.class() == ExceptionClass::RejectWebhook)
    else {
        return Arc::new(error);
    };
    HttpException::subclass(
        rejected.class().name(),
        rejected.get_status_code(),
        HttpArgs {
            previous: rejected.previous().cloned(),
            headers: rejected.get_headers().clone(),
            ..HttpArgs::message(rejected.message())
        },
    )
    .throwable()
}

fn webhook_class() -> Class {
    let handle = Action {
        name: "handle",
        parameters: vec![Parameter::new("type").typed("string"), request()],
        run: |controller: &WebhookController, arguments| {
            let request = request_of(arguments.get(1..).unwrap_or_default())?;
            let r#type = string(arguments, 0).unwrap_or_default();
            request
                .with_mut(|request| controller.handle(&r#type, request))
                .map_err(webhook_throwable)
        },
    };
    class_of(WEBHOOK_CONTROLLER, vec![handle], controller_of)
}

/// The declared program with the controllers of the installed packages; a
/// class that the program declares itself stays.
pub fn program_classes() -> Arc<ClassRegistry> {
    controller_services::with_installed(program::current().classes)
}

/// A constructor argument that is not null.
fn service_argument(arguments: &PhpArray, position: i64, name: &str) -> Option<Value> {
    Some(argument(arguments, position, name)).filter(|value| !value.is_null())
}

/// Declares to `registry` the constructor of `RedirectController`, and
/// installs the classes of the controllers.
pub fn register_classes(registry: &mut DiRegistry) {
    controller_services::install(redirect_controller::CLASS, redirect_class);
    controller_services::install(WEBHOOK_CONTROLLER, webhook_class);
    let metadata = registry
        .class(redirect_controller::CLASS)
        .map_or_else(
            || ClassMetadata::class(redirect_controller::CLASS),
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| {
            let port = |position, name| {
                let port = service_argument(arguments, position, name);
                port.map(|port| php2rs_compatibility_tools::value::ops::to_int(&port))
            };
            Ok(Value::new_object(ControllerObject {
                class: redirect_controller::CLASS,
                controller: RedirectController::new(
                    service_argument(arguments, 0, "router"),
                    port(1, "httpPort"),
                    port(2, "httpsPort"),
                ),
            }))
        });
    registry.add_class(metadata);
    register_controller_helper(registry);
}

/// The `controller.helper` service, which holds its [`ControllerHelper`]:
/// Rust code reads it with [`controller_helper_of`].
fn register_controller_helper(registry: &mut DiRegistry) {
    let class = controller_helper::CLASS;
    let container = "Psr\\Container\\ContainerInterface";
    let interface = "Symfony\\Contracts\\Service\\ServiceSubscriberInterface";
    add_class(registry, class, &[interface], move |arguments| {
        let locator = typed_argument(
            arguments,
            class,
            (0, "container"),
            container,
            arc_of::<ServiceLocator>,
        )?;
        Ok(
            Service::new(class, ControllerHelper::new(controller_container(locator)))
                .implementing(&["Symfony\\Contracts\\Service\\ServiceSubscriberInterface"])
                .into_value(),
        )
    });
    let Some(metadata) = registry.class(class) else {
        return;
    };
    if metadata.declared_method("__construct").is_some() {
        return;
    }
    let services = ControllerHelper::get_subscribed_services()
        .into_iter()
        .map(|(id, service)| (Key::from(id), Value::from(service)))
        .collect::<PhpArray>();
    registry.add_class(
        (*metadata)
            .clone()
            .with_method(
                MethodMetadata::public("__construct")
                    .with_parameters(vec![ParameterMetadata::new("container", Some(container))]),
            )
            .with_method(
                MethodMetadata::public("getSubscribedServices")
                    .with_static(true)
                    .with_return_type("array")
                    .with_returns(Value::Array(services)),
            ),
    );
}

/// The service locator of a controller, as the container that
/// `AbstractController::set_container()` takes: PHP's property is a PSR-11
/// container, so only `get()` and `has()` do something.
struct LocatorContainer(Arc<ServiceLocator>);

/// The container of a controller whose services are in `locator`.
#[must_use]
pub fn controller_container(locator: Arc<ServiceLocator>) -> Arc<dyn ContainerInterface> {
    Arc::new(LocatorContainer(locator))
}

fn undefined(method: &str) -> symfony_dependency_injection::Error {
    symfony_dependency_injection::Error::new(
        ErrorKind::Other("Error".to_owned()),
        format!(
            "Call to undefined method Symfony\\Component\\DependencyInjection\\ServiceLocator::{method}()"
        ),
    )
}

impl ContainerInterface for LocatorContainer {
    fn set(&self, _id: &str, _service: Option<Value>) -> symfony_dependency_injection::Result<()> {
        Err(undefined("set"))
    }

    fn get(
        &self,
        id: &str,
        _invalid_behavior: InvalidBehavior,
    ) -> symfony_dependency_injection::Result<Option<Value>> {
        self.0.get(id).map(Some)
    }

    fn has(&self, id: &str) -> bool {
        self.0.has(id)
    }

    fn initialized(&self, _id: &str) -> bool {
        false
    }

    fn get_parameter(&self, _name: &str) -> symfony_dependency_injection::Result<Value> {
        Err(undefined("getParameter"))
    }

    fn has_parameter(&self, _name: &str) -> bool {
        false
    }

    fn set_parameter(
        &self,
        _name: &str,
        _value: Value,
    ) -> symfony_dependency_injection::Result<()> {
        Err(undefined("setParameter"))
    }
}

/// The helper that a `controller.helper` service value holds.
#[must_use]
pub fn controller_helper_of(value: &Value) -> Option<ControllerHelper> {
    Service::<ControllerHelper>::of(value).cloned()
}
