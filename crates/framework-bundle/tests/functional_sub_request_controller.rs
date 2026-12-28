//! `FrameworkBundle`'s functional `TestBundle` controller
//! `SubRequestController`: its container constructor (`new
//! SubRequestController($container)`) and its actions as the program a
//! kernel's controller resolver finds (`symfony_http_kernel::program`).
//! `indexAction($handler)` gets `fragment.handler` (a
//! `FragmentHandlerObject`) and renders its fragments through it.
//! `SubRequestServiceResolutionController` handles a duplicate of the
//! current request as a sub-request of `http_kernel`.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/Bundle/TestBundle/Controller/SubRequestController.php Tests/Functional/Bundle/TestBundle/Controller/SubRequestServiceResolutionController.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as DiRegistry};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Duplicate;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter, as_request};
use symfony_http_kernel::controller_reference::ControllerReference;
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::HttpKernelObject;
use symfony_http_kernel::program::Program;

/// `SubRequestController::class`.
pub const SUB_REQUEST_CONTROLLER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Controller\\SubRequestController";

/// `Request::class`.
const REQUEST: &str = "Symfony\\Component\\HttpFoundation\\Request";

/// `SubRequestServiceResolutionController::class`.
pub const SUB_REQUEST_SERVICE_RESOLUTION_CONTROLLER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Controller\\SubRequestServiceResolutionController";

/// Declares the container constructors of `SubRequestController` and
/// `SubRequestServiceResolutionController` (`__construct($container)`).
pub fn register_services(registry: &mut DiRegistry) {
    for class in [
        SUB_REQUEST_CONTROLLER,
        SUB_REQUEST_SERVICE_RESOLUTION_CONTROLLER,
    ] {
        registry.add_implementation(ClassMetadata::class(class).with_constructor(
            move |arguments| {
                let container = arguments
                    .get(&0.into())
                    .or_else(|| arguments.get(&"container".into()))
                    .cloned()
                    .unwrap_or_default();
                Ok(ServiceObject::new(class)
                    .with_property("container", container)
                    .into_value())
            },
        ));
    }
}

fn thrown(error: impl std::error::Error + Send + Sync + 'static) -> Throwable {
    Arc::new(error)
}

/// `$object->$method(...$arguments)`; what it throws as is.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Throwable> {
    let Value::Object(o) = object else {
        return Err(PhpException::new(
            PhpClass::Error,
            format!(
                "Call to a member function {method}() on {}",
                object.debug_type()
            ),
        )
        .throwable());
    };
    match o.call_method(method, arguments) {
        Some(result) => result.map_err(thrown),
        None => Err(PhpException::new(
            PhpClass::Error,
            format!("Call to undefined method {}::{method}()", o.class()),
        )
        .throwable()),
    }
}

/// `$this->container->get($id)`.
fn service(this: &Value, id: &str) -> Result<Value, Throwable> {
    let container = match this {
        Value::Object(object) => object
            .properties()
            .get(&"container".into())
            .cloned()
            .unwrap_or_default(),
        _ => Value::Null,
    };
    call(&container, "get", &[Value::from(id)])
}

/// `generateUrl($name, $arguments)`:
/// `$this->container->get('router')->generate($name, $arguments)`.
fn generate_url(this: &Value, name: &str, arguments: PhpArray) -> Result<String, Throwable> {
    let router = service(this, "router")?;
    let url = call(
        &router,
        "generate",
        &[Value::from(name), Value::Array(arguments)],
    )?;
    Ok(url
        .to_php_string()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned())
}

/// `$handler->render(...)` as a string.
fn render(handler: &Value, arguments: &[Value]) -> Result<String, Throwable> {
    let content = call(handler, "render", arguments)?;
    Ok(content
        .to_php_string()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned())
}

/// `indexAction($handler)`.
fn index_action(this: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let handler = arguments.first().cloned().unwrap_or_default();
    let error_url = generate_url(
        this,
        "subrequest_fragment_error",
        php_array!["_locale" => "fr", "_format" => "json"],
    )?;
    let alt_url = generate_url(
        this,
        "subrequest_fragment",
        php_array!["_locale" => "fr", "_format" => "json"],
    )?;

    // simulates a failure during the rendering of a fragment...
    // should render fr/json
    let mut content = render(
        &handler,
        &[
            Value::from(error_url.as_str()),
            Value::from("inline"),
            Value::Array(php_array!["alt" => alt_url.as_str()]),
        ],
    )?;

    // ...to check that the FragmentListener still references the right Request
    // when rendering another fragment after the error occurred
    // should render en/html instead of fr/json
    let reference = ControllerReference::new(
        format!("{SUB_REQUEST_CONTROLLER}::fragmentAction"),
        PhpArray::new(),
        PhpArray::new(),
    );
    content.push_str(&render(&handler, &[reference.into_value()])?);

    // forces the LocaleListener to set fr for the locale...
    // should render fr/json
    content.push_str(&render(&handler, &[Value::from(alt_url.as_str())])?);

    // ...and check that after the rendering, the original Request is back
    // and en is used as a locale
    // should use en/html instead of fr/json
    content.push_str("--");
    content.push_str(&generate_url(this, "subrequest_fragment", PhpArray::new())?);

    // The RouterListener is also tested as if it does not keep the right
    // Request in the context, a 301 would be generated
    let response =
        Response::new(Some(content.as_str()), 200, ResponseHeaderBag::empty()).map_err(thrown)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// `fragmentAction(Request $request)`.
fn fragment_action(_: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let request = arguments.first().and_then(as_request).ok_or_else(|| {
        PhpException::new(PhpClass::Error, "The request argument is missing.").throwable()
    })?;
    let (locale, format) = request
        .with_mut(|r| {
            let locale = r.get_locale();
            r.get_request_format(Some("html"))
                .map(|format| (locale, format.unwrap_or_default()))
        })
        .map_err(thrown)?;
    let content = format!(
        "--{}/{}",
        locale.to_string_lossy(),
        format.to_string_lossy()
    );
    let response =
        Response::new(Some(content.as_str()), 200, ResponseHeaderBag::empty()).map_err(thrown)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// `fragmentErrorAction()`.
fn fragment_error_action(_: &Value, _: &[Value]) -> Result<ControllerResult, Throwable> {
    Err(PhpException::new(PhpClass::RuntimeException, "error").throwable())
}

/// The action `method` with its parameters, whose body is `body(this,
/// arguments)`.
fn action(
    method: &str,
    parameters: Vec<Parameter>,
    body: impl Fn(&Value, &[Value]) -> Result<ControllerResult, Throwable> + Send + Sync + 'static,
) -> Method {
    let name = format!("{SUB_REQUEST_CONTROLLER}::{method}");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&name)
    .with_parameters(parameters);
    Method::new(method, unbound).with_this(move |this, arguments| body(this, arguments))
}

/// The program `SubRequestController` is.
pub fn sub_request_controller_program() -> Program {
    let mut classes = ClassRegistry::new();
    let declared = classes.declare_class(
        Class::new(SUB_REQUEST_CONTROLLER)
            .with_method(action(
                "indexAction",
                vec![Parameter::new("handler")],
                index_action,
            ))
            .with_method(action(
                "fragmentAction",
                vec![Parameter::new("request").typed(REQUEST)],
                fragment_action,
            ))
            .with_method(action(
                "fragmentErrorAction",
                Vec::new(),
                fragment_error_action,
            )),
    );
    if let Err(error) = declared {
        panic!("SubRequestController: {error:?}");
    }
    Program::new(classes, Registry::default())
}

/// `SubRequestServiceResolutionController::indexAction()`.
fn resolution_index_action(this: &Value, _: &[Value]) -> Result<ControllerResult, Throwable> {
    let stack = service(this, "request_stack")?;
    let request = RequestStackObject::stack(&stack)
        .and_then(|stack| stack.get_current_request())
        .ok_or_else(|| {
            PhpException::new(
                PhpClass::Error,
                "Call to a member function duplicate() on null",
            )
            .throwable()
        })?;
    let path = php_array![
        "_controller" => format!("{SUB_REQUEST_SERVICE_RESOLUTION_CONTROLLER}::fragmentAction")
    ];
    let sub_request = request
        .with_mut(|r| {
            r.duplicate(Duplicate {
                query: Some(PhpArray::new()),
                attributes: Some(path),
                ..Duplicate::default()
            })
        })
        .map_err(thrown)?;

    let kernel_value = service(this, "http_kernel")?;
    let kernel = HttpKernelObject::from_value(&kernel_value).ok_or_else(|| {
        PhpException::new(
            PhpClass::Error,
            "http_kernel is not an HttpKernelInterface.",
        )
        .throwable()
    })?;
    let response = kernel.http_kernel().handle(
        &Handle::new(sub_request),
        <dyn HttpKernelInterface>::SUB_REQUEST,
        true,
    )?;
    Ok(ControllerResult::Response(response))
}

/// `SubRequestServiceResolutionController::fragmentAction(LoggerInterface
/// $logger)`.
fn resolution_fragment_action(_: &Value, _: &[Value]) -> Result<ControllerResult, Throwable> {
    let response = Response::new(Some("---"), 200, ResponseHeaderBag::empty()).map_err(thrown)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// The program `SubRequestServiceResolutionController` is.
pub fn sub_request_service_resolution_controller_program() -> Program {
    let name = |method: &str| format!("{SUB_REQUEST_SERVICE_RESOLUTION_CONTROLLER}::{method}");
    let method =
        |method: &str,
         parameters: Vec<Parameter>,
         body: fn(&Value, &[Value]) -> Result<ControllerResult, Throwable>| {
            let message = format!(
                "Non-static method {}() cannot be called statically",
                name(method)
            );
            let unbound = Controller::new(move |_| {
                Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
            })
            .with_name(name(method))
            .with_parameters(parameters);
            Method::new(method, unbound).with_this(body)
        };
    let mut classes = ClassRegistry::new();
    let declared = classes.declare_class(
        Class::new(SUB_REQUEST_SERVICE_RESOLUTION_CONTROLLER)
            .with_method(method("indexAction", Vec::new(), resolution_index_action))
            .with_method(method(
                "fragmentAction",
                vec![Parameter::new("logger").typed("Psr\\Log\\LoggerInterface")],
                resolution_fragment_action,
            )),
    );
    if let Err(error) = declared {
        panic!("SubRequestServiceResolutionController: {error:?}");
    }
    Program::new(classes, Registry::default())
}
