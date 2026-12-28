//! `FrameworkBundle`'s functional `TestBundle` controller
//! `SessionController`: its container constructor (`new
//! SessionController($container)`, a PHP object that keeps the container)
//! and its actions as the program a kernel's controller resolver finds
//! (`symfony_http_kernel::program`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/Bundle/TestBundle/Controller/SessionController.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as DiRegistry};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter, as_request};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;

/// `SessionController::class`.
pub const SESSION_CONTROLLER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Controller\\SessionController";

/// `Request::class`.
const REQUEST: &str = "Symfony\\Component\\HttpFoundation\\Request";

/// Declares the container constructor of `SessionController`.
pub fn register_services(registry: &mut DiRegistry) {
    registry.add_implementation(ClassMetadata::class(SESSION_CONTROLLER).with_constructor(
        |arguments| {
            let container = arguments
                .get(&0.into())
                .or_else(|| arguments.get(&"container".into()))
                .cloned()
                .unwrap_or_default();
            Ok(ServiceObject::new(SESSION_CONTROLLER)
                .with_property("container", container)
                .into_value())
        },
    ));
}

fn thrown(error: impl std::error::Error + Send + Sync + 'static) -> Throwable {
    Arc::new(error)
}

/// `new Response($content)`.
fn response(content: &str) -> Result<ControllerResult, Throwable> {
    let response = Response::new(Some(content), 200, ResponseHeaderBag::empty()).map_err(thrown)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// `$request->getSession()` of the first argument.
fn session(arguments: &[Value]) -> Result<Arc<dyn SessionInterface>, Throwable> {
    let request = arguments.first().and_then(as_request).ok_or_else(|| {
        PhpException::new(PhpClass::Error, "The request argument is missing.").throwable()
    })?;
    request
        .with_mut(symfony_http_foundation::request::Request::get_session)
        .map_err(thrown)
}

/// `$this->container->get($id)->$method(...$arguments)`.
fn call_service(
    this: &Value,
    id: &str,
    method: &str,
    arguments: &[Value],
) -> Result<Value, Throwable> {
    let call = |object: &Value, method: &str, arguments: &[Value]| {
        let Value::Object(object) = object else {
            return Err(PhpException::new(
                PhpClass::Error,
                format!(
                    "Call to a member function {method}() on {}",
                    object.debug_type()
                ),
            )
            .throwable());
        };
        match object.call_method(method, arguments) {
            Some(Ok(value)) => Ok(value),
            Some(Err(e)) => Err(PhpException::new(PhpClass::Error, e.message).throwable()),
            None => Err(PhpException::new(
                PhpClass::Error,
                format!("Call to undefined method {}::{method}()", object.class()),
            )
            .throwable()),
        }
    };
    let container = match this {
        Value::Object(object) => object
            .properties()
            .get(&"container".into())
            .cloned()
            .unwrap_or_default(),
        _ => Value::Null,
    };
    let service = call(&container, "get", &[Value::from(id)])?;
    call(&service, method, arguments)
}

/// The action `method` with its parameters, whose body is `body(this,
/// arguments)`.
fn action(
    method: &str,
    parameters: Vec<Parameter>,
    body: impl Fn(&Value, &[Value]) -> Result<ControllerResult, Throwable> + Send + Sync + 'static,
) -> Method {
    let name = format!("{SESSION_CONTROLLER}::{method}");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&name)
    .with_parameters(parameters);
    Method::new(method, unbound).with_this(move |this, arguments| body(this, arguments))
}

fn request_parameter() -> Parameter {
    Parameter::new("request").typed(REQUEST)
}

/// `welcomeAction(Request $request, $name = null)`.
fn welcome_action(_: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let session = session(arguments)?;
    let name = arguments.get(1).cloned().unwrap_or_default();

    // new session case
    if !session.has("name").map_err(thrown)? {
        if !name.is_truthy() {
            return response("<html><body>You are new here and gave no name.</body></html>");
        }

        // remember name
        session.set("name", name.clone()).map_err(thrown)?;

        let name = name.to_php_string().unwrap_or_default();
        return response(&format!(
            "<html><body>Hello {}, nice to meet you.</body></html>",
            name.to_string_lossy()
        ));
    }

    // existing session
    let name = session.get("name", Value::Null).map_err(thrown)?;
    let name = name.to_php_string().unwrap_or_default();
    response(&format!(
        "<html><body>Welcome back {}, nice to meet you.</body></html>",
        name.to_string_lossy()
    ))
}

/// `cacheableAction()`.
fn cacheable_action(_: &Value, _: &[Value]) -> Result<ControllerResult, Throwable> {
    let mut response =
        Response::new(Some("all good"), 200, ResponseHeaderBag::empty()).map_err(thrown)?;
    response.set_shared_max_age(100).map_err(thrown)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// `logoutAction(Request $request)`.
fn logout_action(_: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    session(arguments)?.invalidate(None).map_err(thrown)?;
    response("<html><body>Session cleared.</body></html>")
}

/// The session's flash bag (`$session->getFlashBag()`).
fn flash_bag(
    session: &Arc<dyn SessionInterface>,
) -> Result<
    Arc<dyn symfony_http_foundation::session::flash::flash_bag_interface::FlashBagInterface>,
    Throwable,
> {
    session
        .get_bag("flashes")
        .map_err(thrown)?
        .into_flash_bag()
        .ok_or_else(|| PhpException::new(PhpClass::Error, "No flash bag.").throwable())
}

/// `setFlashAction(Request $request, $message)`.
fn set_flash_action(this: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let session = session(arguments)?;
    let message = arguments.get(1).cloned().unwrap_or_default();
    flash_bag(&session)?
        .set("notice", message)
        .map_err(thrown)?;

    let url = call_service(
        this,
        "router",
        "generate",
        &[Value::from("session_showflash")],
    )?;
    let url = url.to_php_string().unwrap_or_default();
    let redirect = RedirectResponse::new(url, 302, Vec::<(&str, &str)>::new()).map_err(thrown)?;
    Ok(ControllerResult::Response(Handle::new(redirect.into())))
}

/// `showFlashAction(Request $request)`.
fn show_flash_action(_: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let session = session(arguments)?;
    let flashes = flash_bag(&session)?;

    let output = if flashes.has("notice").map_err(thrown)? {
        let notices = flashes.get("notice", PhpArray::new()).map_err(thrown)?;
        notices
            .values()
            .next()
            .and_then(Value::to_php_string)
            .unwrap_or_default()
    } else {
        PhpString::from("No flash was set.")
    };

    response(&format!(
        "<html><body>{}</body></html>",
        output.to_string_lossy()
    ))
}

/// The program `SessionController` is.
pub fn session_controller_program() -> Program {
    let mut classes = ClassRegistry::new();
    let declared = classes.declare_class(
        Class::new(SESSION_CONTROLLER)
            .with_method(action(
                "welcomeAction",
                vec![
                    request_parameter(),
                    Parameter::new("name").with_default(Value::Null),
                ],
                welcome_action,
            ))
            .with_method(action("cacheableAction", Vec::new(), cacheable_action))
            .with_method(action(
                "logoutAction",
                vec![request_parameter()],
                logout_action,
            ))
            .with_method(action(
                "setFlashAction",
                vec![request_parameter(), Parameter::new("message")],
                set_flash_action,
            ))
            .with_method(action(
                "showFlashAction",
                vec![request_parameter()],
                show_flash_action,
            )),
    );
    if let Err(error) = declared {
        panic!("SessionController: {error:?}");
    }
    Program::new(classes, Registry::default())
}
