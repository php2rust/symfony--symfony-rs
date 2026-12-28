//! `JsonLoginBundle` (`Tests/Functional/Bundle/JsonLoginBundle`): the
//! `TestController` the `JsonLogin` test case routes to, and the JSON
//! success and failure handlers of its `custom_handlers.yml`.
//!
//! Upstream: symfony/security-bundle Tests/Functional/Bundle/JsonLoginBundle/JsonLoginBundle.php Tests/Functional/Bundle/JsonLoginBundle/Controller/TestController.php Tests/Functional/Bundle/JsonLoginBundle/Security/Http/JsonAuthenticationSuccessHandler.php Tests/Functional/Bundle/JsonLoginBundle/Security/Http/JsonAuthenticationFailureHandler.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::services::object::ServiceObject;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as Classes};
use symfony_http_foundation::json_response::JsonResponse;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter, ResponseHandle};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;
use symfony_security_core::Error as SecurityError;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::user::user_interface::user_of;
use symfony_security_http::authentication::{
    AuthenticationFailureHandlerInterface, AuthenticationSuccessHandlerInterface,
};

/// `TestController::class`.
const TEST_CONTROLLER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\JsonLoginBundle\\Controller\\TestController";

/// `JsonAuthenticationSuccessHandler::class`.
const SUCCESS_HANDLER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\JsonLoginBundle\\Security\\Http\\JsonAuthenticationSuccessHandler";

/// `JsonAuthenticationFailureHandler::class`.
const FAILURE_HANDLER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\JsonLoginBundle\\Security\\Http\\JsonAuthenticationFailureHandler";

/// `UserInterface::class`.
const USER_INTERFACE: &str = "Symfony\\Component\\Security\\Core\\User\\UserInterface";

/// The bundle's class, under the test bundles' namespace.
pub const BUNDLE: &str = "JsonLoginBundle\\JsonLoginBundle";

/// `new JsonResponse($data, $status)`.
fn json(data: PhpArray, status: i64) -> Result<Response, Throwable> {
    JsonResponse::new(
        Value::Array(data),
        status,
        Vec::<(&str, &str)>::new(),
        false,
    )
    .map(Response::from)
    .map_err(|e| Arc::new(e) as Throwable)
}

/// The program `TestController` is: `loginCheckAction(UserInterface
/// $user)` answers `{"message": "Welcome @<user>!"}`.
pub fn program() -> Program {
    let mut classes = ClassRegistry::new();
    let name = format!("{TEST_CONTROLLER}::loginCheckAction");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&name)
    .with_parameters(vec![Parameter::new("user").typed(USER_INTERFACE)]);
    let method = Method::new("loginCheckAction", unbound).with_this(|_, arguments| {
        let user = arguments
            .first()
            .and_then(user_of)
            .map_or_default(|user| user.get_user_identifier());
        let response = json(php_array!["message" => format!("Welcome @{user}!")], 200)?;
        Ok(ControllerResult::Response(Handle::new(response)))
    });
    if let Err(error) = classes.declare_class(Class::new(TEST_CONTROLLER).with_method(method)) {
        panic!("TestController: {error:?}");
    }
    Program::new(classes, Registry::default())
}

/// `class JsonAuthenticationSuccessHandler`.
struct JsonAuthenticationSuccessHandler;

impl AuthenticationSuccessHandlerInterface for JsonAuthenticationSuccessHandler {
    /// `new JsonResponse(['message' => sprintf('Good game @%s!',
    /// $token->getUserIdentifier())])`.
    fn on_authentication_success(
        &self,
        _request: &RequestHandle,
        token: &TokenRef,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let message = format!("Good game @{}!", token.get_user_identifier());
        Ok(Some(Handle::new(json(
            php_array!["message" => message],
            200,
        )?)))
    }
}

/// `class JsonAuthenticationFailureHandler`.
struct JsonAuthenticationFailureHandler;

impl AuthenticationFailureHandlerInterface for JsonAuthenticationFailureHandler {
    /// `new JsonResponse(['message' => 'Something went wrong'], 500)`.
    fn on_authentication_failure(
        &self,
        _request: &RequestHandle,
        _exception: &SecurityError,
    ) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(json(
            php_array!["message" => "Something went wrong"],
            500,
        )?))
    }
}

/// Declares the constructors of the bundle's services.
pub fn register_services(registry: &mut Classes) {
    register_handlers(registry, SUCCESS_HANDLER, FAILURE_HANDLER);
}

/// Declares the JSON success and failure handlers under the classes
/// `success` and `failure` (`AccessTokenBundle` has the same two
/// classes).
pub fn register_handlers(registry: &mut Classes, success: &'static str, failure: &'static str) {
    registry.add_implementation(ClassMetadata::class(success).with_constructor(move |_| {
        let handler: Arc<dyn AuthenticationSuccessHandlerInterface> =
            Arc::new(JsonAuthenticationSuccessHandler);
        Ok(ServiceObject::value(
            success,
            &["Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationSuccessHandlerInterface"],
            handler,
        ))
    }));
    registry.add_implementation(ClassMetadata::class(failure).with_constructor(move |_| {
        let handler: Arc<dyn AuthenticationFailureHandlerInterface> =
            Arc::new(JsonAuthenticationFailureHandler);
        Ok(ServiceObject::value(
            failure,
            &["Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationFailureHandlerInterface"],
            handler,
        ))
    }));
}
