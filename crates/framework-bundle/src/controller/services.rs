//! The controllers of the installed components as services:
//! `RedirectController` (its constructor and its actions) and
//! `WebhookController::handle()`, as the program that the controller
//! resolver finds (`symfony_http_kernel::controller_services`).
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as DiRegistry};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::Parameter;
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry};
use symfony_http_kernel::controller_services::{
    self, Action, ControllerObject, class, class_of, flag, given, int, is_true, optional, request,
    request_of, string,
};
use symfony_http_kernel::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};
use symfony_http_kernel::program;
use symfony_http_kernel::services::argument;
use symfony_routing::controller::redirect_controller::{
    self, IgnoreAttributes, RedirectController,
};
use symfony_webhook::bundle::services::{WEBHOOK_CONTROLLER, controller_of};
use symfony_webhook::controller::WebhookController;
use symfony_webhook::exception::ExceptionClass;

use super::abstract_controller::Error;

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
                port.map(|port| php_value::ops::to_int(&port))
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
}
