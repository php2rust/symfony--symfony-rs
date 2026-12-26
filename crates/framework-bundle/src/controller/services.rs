//! `RedirectController` and `TemplateController` as services: their
//! constructors, and their actions as the program that the controller
//! resolver finds (`symfony_http_kernel::program`).
//!
//! Upstream: none

use std::fmt::Debug;
use std::sync::Arc;

use php_value::{Handle, PhpArray, PhpObject, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as DiRegistry};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter, as_request};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program;
use symfony_http_kernel::services::{arc_of, argument};

use super::abstract_controller::{Error, Result};
use super::redirect_controller::RedirectController;
use super::template_controller::{TemplateController, TemplateOptions};
use super::{IgnoreAttributes, redirect_controller, template_controller};

const REQUEST: &str = "Symfony\\Component\\HttpFoundation\\Request";

/// A controller as a PHP object.
#[derive(Debug)]
struct ControllerObject<T> {
    class: &'static str,
    controller: T,
}

impl<T: Debug + Send + Sync + 'static> PhpObject for ControllerObject<T> {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// An action of the controller `T`.
struct Action<T> {
    name: &'static str,
    parameters: Vec<Parameter>,
    run: fn(&T, &[Value]) -> Result<Response>,
}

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

fn class<T: Debug + Send + Sync + 'static>(name: &'static str, actions: Vec<Action<T>>) -> Class {
    actions.into_iter().fold(Class::new(name), |class, action| {
        let method = format!("{name}::{}", action.name);
        let message = format!("Non-static method {method}() cannot be called statically");
        let without_object = Controller::new(move |_| {
            Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
        })
        .with_name(&method)
        .with_parameters(action.parameters);
        let run = action.run;
        class.with_method(Method::new(action.name, without_object).with_this(
            move |this, arguments| {
                let object = arc_of::<ControllerObject<T>>(this).ok_or_else(|| {
                    let message = format!("Call to undefined method {method}()");
                    PhpException::new(PhpClass::Error, message).throwable()
                })?;
                let response = run(&object.controller, arguments).map_err(throwable)?;
                Ok(ControllerResult::Response(Handle::new(response)))
            },
        ))
    })
}

fn request() -> Parameter {
    Parameter::new("request").typed(REQUEST)
}

fn flag(name: &str) -> Parameter {
    Parameter::new(name)
        .typed("bool")
        .with_default(Value::Bool(false))
}

fn optional(name: &str, ty: &str) -> Parameter {
    Parameter::new(name)
        .typed(ty)
        .nullable()
        .with_default(Value::Null)
}

/// An argument that is not null.
fn given(arguments: &[Value], position: usize) -> Option<&Value> {
    arguments.get(position).filter(|value| !value.is_null())
}

fn is_true(arguments: &[Value], position: usize) -> bool {
    given(arguments, position).is_some_and(Value::is_truthy)
}

fn int(arguments: &[Value], position: usize) -> Option<i64> {
    given(arguments, position).map(php_value::ops::to_int)
}

fn string(arguments: &[Value], position: usize) -> Option<String> {
    let value = given(arguments, position)?.to_php_string()?;
    Some(value.to_string_lossy().into_owned())
}

fn array(arguments: &[Value], position: usize) -> PhpArray {
    given(arguments, position)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn request_of(
    arguments: &[Value],
) -> Result<symfony_http_foundation::request_stack::RequestHandle> {
    arguments.first().and_then(as_request).ok_or_else(|| {
        let message = format!("Argument #1 ($request) must be of type {REQUEST}");
        Error::Thrown(PhpException::new(PhpClass::TypeError, message).throwable())
    })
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
                    .map_err(Error::from)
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
                    .map_err(Error::from)
            },
        },
        Action {
            name: "__invoke",
            parameters: vec![request()],
            run: |controller, arguments| {
                controller
                    .invoke(&request_of(arguments)?)
                    .map(Response::from)
                    .map_err(Error::from)
            },
        },
    ];
    class(redirect_controller::CLASS, actions)
}

fn template_class() -> Class {
    let actions = ["templateAction", "__invoke"].map(|name| Action {
        name,
        parameters: vec![
            Parameter::new("template").typed("string"),
            optional("maxAge", "int"),
            optional("sharedAge", "int"),
            optional("private", "bool"),
            Parameter::new("context")
                .typed("array")
                .with_default(PhpArray::new().into()),
            Parameter::new("statusCode")
                .typed("int")
                .with_default(Value::Int(200)),
            Parameter::new("headers")
                .typed("array")
                .with_default(PhpArray::new().into()),
        ],
        run: |controller: &TemplateController, arguments| {
            let options = TemplateOptions {
                max_age: int(arguments, 1),
                shared_age: int(arguments, 2),
                private: given(arguments, 3).map(Value::is_truthy),
                context: array(arguments, 4),
                status_code: int(arguments, 5).unwrap_or(200),
                headers: array(arguments, 6),
            };
            controller.template_action(&string(arguments, 0).unwrap_or_default(), options)
        },
    });
    class(template_controller::CLASS, actions.into())
}

/// The declared program with the controllers of the bundle; a class that
/// the program declares itself stays.
pub fn program_classes() -> Arc<ClassRegistry> {
    let mut classes = program::current().classes;
    for class in [redirect_class(), template_class()] {
        if classes.class(class.name().as_bytes()).is_none() {
            // The class has no parent and no interface that could miss.
            let _ = Arc::make_mut(&mut classes).declare_class(class);
        }
    }
    classes
}

/// A constructor argument that is not null.
fn service_argument(arguments: &PhpArray, position: i64, name: &str) -> Option<Value> {
    Some(argument(arguments, position, name)).filter(|value| !value.is_null())
}

/// Declares to `registry` the constructors of the two controllers.
pub fn register_classes(registry: &mut DiRegistry) {
    let mut add = |class: &str, new: fn(&PhpArray) -> Value| {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(move |arguments| Ok(new(arguments)));
        registry.add_class(metadata);
    };
    add(redirect_controller::CLASS, |arguments| {
        let port = |position, name| {
            let port = service_argument(arguments, position, name);
            port.map(|port| php_value::ops::to_int(&port))
        };
        Value::new_object(ControllerObject {
            class: redirect_controller::CLASS,
            controller: RedirectController::new(
                service_argument(arguments, 0, "router"),
                port(1, "httpPort"),
                port(2, "httpsPort"),
            ),
        })
    });
    add(template_controller::CLASS, |arguments| {
        Value::new_object(ControllerObject {
            class: template_controller::CLASS,
            controller: TemplateController::new(service_argument(arguments, 0, "twig")),
        })
    });
}
