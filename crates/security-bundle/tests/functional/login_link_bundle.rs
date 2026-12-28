//! The `LoginLink` test bundle (`Tests/Functional/Bundle/LoginLink`):
//! the success handler that the `LoginLink` test case's `config.yml`
//! declares as a service.
//!
//! Upstream: symfony/security-bundle Tests/Functional/Bundle/LoginLink/TestCustomLoginLinkSuccessHandler.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, Value, php_array};
use php2rs_rustfony_security_bundle::services::object::ServiceObject;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_http_foundation::json_response::JsonResponse;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_http::authentication::AuthenticationSuccessHandlerInterface;

/// `TestCustomLoginLinkSuccessHandler::class`.
const SUCCESS_HANDLER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\LoginLink\\TestCustomLoginLinkSuccessHandler";

/// `class TestCustomLoginLinkSuccessHandler`.
struct TestCustomLoginLinkSuccessHandler;

impl AuthenticationSuccessHandlerInterface for TestCustomLoginLinkSuccessHandler {
    /// `new JsonResponse(['message' => sprintf('Welcome %s!',
    /// $token->getUserIdentifier())])`.
    fn on_authentication_success(
        &self,
        _request: &RequestHandle,
        token: &TokenRef,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let message = format!("Welcome {}!", token.get_user_identifier());
        let response = JsonResponse::new(
            Value::Array(php_array!["message" => message]),
            200,
            Vec::<(&str, &str)>::new(),
            false,
        )
        .map(Response::from)
        .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(Some(Handle::new(response)))
    }
}

/// Declares the constructor of the success handler.
pub fn register_services(registry: &mut ClassRegistry) {
    registry.add_implementation(ClassMetadata::class(SUCCESS_HANDLER).with_constructor(|_| {
        let handler: Arc<dyn AuthenticationSuccessHandlerInterface> =
            Arc::new(TestCustomLoginLinkSuccessHandler);
        Ok(ServiceObject::value(
            SUCCESS_HANDLER,
            &["Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationSuccessHandlerInterface"],
            handler,
        ))
    }));
}
