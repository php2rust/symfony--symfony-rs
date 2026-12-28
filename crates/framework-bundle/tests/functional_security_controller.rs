//! `FrameworkBundle`'s functional `TestBundle` controller
//! `SecurityController`: its container constructor (`new
//! SecurityController($container)`, a PHP object that keeps the container)
//! and its action as the program a kernel's controller resolver finds
//! (`symfony_http_kernel::program`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/Bundle/TestBundle/Controller/SecurityController.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::{Handle, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as DiRegistry};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;
use symfony_security_bundle::services::token_storage_of;

/// `SecurityController::class`.
pub const SECURITY_CONTROLLER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Controller\\SecurityController";

/// Declares the container constructor of `SecurityController`.
pub fn register_services(registry: &mut DiRegistry) {
    registry.add_implementation(ClassMetadata::class(SECURITY_CONTROLLER).with_constructor(
        |arguments| {
            let container = arguments
                .get(&0.into())
                .or_else(|| arguments.get(&"container".into()))
                .cloned()
                .unwrap_or_default();
            Ok(ServiceObject::new(SECURITY_CONTROLLER)
                .with_property("container", container)
                .into_value())
        },
    ));
}

fn error(message: impl Into<String>) -> Throwable {
    PhpException::new(PhpClass::Error, message.into()).throwable()
}

/// `profileAction()`: `'Welcome '.$this->container->get('security.token_storage')
/// ->getToken()->getUserIdentifier().'!'`.
fn profile_action(this: &Value, _: &[Value]) -> Result<ControllerResult, Throwable> {
    let container = match this {
        Value::Object(object) => object
            .properties()
            .get(&"container".into())
            .cloned()
            .unwrap_or_default(),
        _ => Value::Null,
    };
    let Value::Object(container) = container else {
        return Err(error("Call to a member function get() on null"));
    };
    let storage = match container.call_method("get", &[Value::from("security.token_storage")]) {
        Some(Ok(storage)) => storage,
        Some(Err(e)) => return Err(error(e.message.to_string_lossy())),
        None => return Err(error("Call to undefined method get()")),
    };
    let storage = token_storage_of(&storage)
        .ok_or_else(|| error("security.token_storage is not a token storage"))?;
    let token = storage
        .get_token()
        .map_err(|e| Arc::new(e) as Throwable)?
        .ok_or_else(|| error("Call to a member function getUserIdentifier() on null"))?;
    let content = format!("Welcome {}!", token.get_user_identifier());
    let response = Response::new(Some(content.as_str()), 200, ResponseHeaderBag::empty())
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// The program `SecurityController` is.
pub fn security_controller_program() -> Program {
    let name = format!("{SECURITY_CONTROLLER}::profileAction");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| Err(error(message.clone()))).with_name(&name);
    let mut classes = ClassRegistry::new();
    let declared = classes.declare_class(
        Class::new(SECURITY_CONTROLLER)
            .with_method(Method::new("profileAction", unbound).with_this(profile_action)),
    );
    if let Err(error) = declared {
        panic!("SecurityController: {error:?}");
    }
    Program::new(classes, Registry::default())
}
