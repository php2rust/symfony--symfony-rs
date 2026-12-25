//! `AccessTokenBundle` (`Tests/Functional/Bundle/AccessTokenBundle`): the
//! `FooController` and `BarController` the `AccessToken` test case routes
//! to, its `AccessTokenHandler`, and its JSON success and failure
//! handlers (the same code as `JsonLoginBundle`'s, see
//! `json_login_bundle::register_handlers()`).
//!
//! Upstream: symfony/security-bundle Tests/Functional/Bundle/AccessTokenBundle/AccessTokenBundle.php Tests/Functional/Bundle/AccessTokenBundle/Controller/FooController.php Tests/Functional/Bundle/AccessTokenBundle/Controller/BarController.php Tests/Functional/Bundle/AccessTokenBundle/Security/Handler/AccessTokenHandler.php Tests/Functional/Bundle/AccessTokenBundle/Security/Http/JsonAuthenticationSuccessHandler.php Tests/Functional/Bundle/AccessTokenBundle/Security/Http/JsonAuthenticationFailureHandler.php Tests/Functional/Bundle/AccessTokenBundle/Security/Http/OidcDiscoveryResponseFactory.php

use std::sync::Arc;

use php_value::constants::Registry;
use php_value::{Handle, PhpArray, Value, php_array};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as Classes};
use symfony_dependency_injection::service_object::ServiceObject as ContainerObject;
use symfony_http_client::contracts::ResponseInterface;
use symfony_http_client::dependency_injection::services::{
    MOCK_HTTP_CLIENT, ResponseObject, SharedClient,
};
use symfony_http_client::mock_http_client::{FactoryItem, MockHttpClient, ResponseFactory};
use symfony_http_client::response::MockResponse;
use symfony_http_foundation::json_response::JsonResponse;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;
use symfony_security_bundle::services::access_token::handler_value;
use symfony_security_core::exception::{Class as SecurityClass, Error as SecurityError};
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::user_interface::{USER_INTERFACE, UserRef, user_of};
use symfony_security_http::access_token::AccessTokenHandlerInterface;
use symfony_security_http::authenticator::passport::badge::user_badge::UserBadge;

/// The bundle's class, under the test bundles' namespace.
pub const BUNDLE: &str = "AccessTokenBundle\\AccessTokenBundle";

/// The bundle's namespace.
const NAMESPACE: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\AccessTokenBundle\\";

/// `AccessTokenHandler::class`.
const ACCESS_TOKEN_HANDLER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\AccessTokenBundle\\Security\\Handler\\AccessTokenHandler";

/// `JsonAuthenticationSuccessHandler::class`.
const SUCCESS_HANDLER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\AccessTokenBundle\\Security\\Http\\JsonAuthenticationSuccessHandler";

/// `JsonAuthenticationFailureHandler::class`.
const FAILURE_HANDLER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\AccessTokenBundle\\Security\\Http\\JsonAuthenticationFailureHandler";

/// `OidcDiscoveryResponseFactory::class`.
const OIDC_DISCOVERY_RESPONSE_FACTORY: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\AccessTokenBundle\\Security\\Http\\OidcDiscoveryResponseFactory";

/// `OidcDiscoveryResponseFactory::__invoke($method, $url)`: the discovery
/// document and the keys of the issuer.
fn oidc_discovery_response(url: &str) -> Arc<dyn ResponseInterface> {
    let json = |body: &str| -> Arc<dyn ResponseInterface> {
        MockResponse::new(
            body,
            php_array!["response_headers" => php_array!["content-type" => "application/json"]],
        )
    };
    match url {
        "https://www.example.com/.well-known/openid-configuration" => json(
            r#"{"issuer":"https://www.example.com","jwks_uri":"https://www.example.com/jwks"}"#,
        ),
        "https://www.example.com/jwks" => json(
            r#"{"keys":[{"kty":"EC","use":"sig","crv":"P-256","x":"0QEAsI1wGI-dmYatdUZoWSRWggLEpyzopuhwk-YUnA4","y":"KYl-qyZ26HobuYwlQh-r0iHX61thfP82qqEku7i0woo"}]}"#,
        ),
        _ => MockResponse::new("", php_array!["http_code" => 404_i64]),
    }
}

/// `class AccessTokenHandler implements AccessTokenHandlerInterface`.
struct AccessTokenHandler;

impl AccessTokenHandlerInterface for AccessTokenHandler {
    /// `VALID_ACCESS_TOKEN` is `dunglas`; `SELF_CONTAINED_ACCESS_TOKEN`
    /// loads its own user (`ROLE_USER`); any other token throws
    /// `BadCredentialsException`.
    fn get_user_badge_from(&self, access_token: &str) -> Result<UserBadge, SecurityError> {
        match access_token {
            "VALID_ACCESS_TOKEN" => UserBadge::new("dunglas", None, None, None),
            "SELF_CONTAINED_ACCESS_TOKEN" => UserBadge::with_loader("dunglas", |_, _| {
                let user: UserRef = Arc::new(InMemoryUser::new(
                    Some("dunglas"),
                    None,
                    vec!["ROLE_USER".to_owned()],
                    true,
                )?);
                Ok(Some(user))
            }),
            _ => Err(SecurityError::new(
                SecurityClass::BadCredentials,
                "Invalid credentials.",
            )),
        }
    }
}

/// `new JsonResponse($data)`.
fn json(data: PhpArray) -> Result<ControllerResult, Throwable> {
    let response = JsonResponse::new(Value::Array(data), 200, Vec::<(&str, &str)>::new(), false)
        .map(Response::from)
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// `__invoke()` of the controller `name`, with its parameters.
fn invoke(
    name: &str,
    parameters: Vec<Parameter>,
    body: fn(&[Value]) -> Result<ControllerResult, Throwable>,
) -> Class {
    let class = format!("{NAMESPACE}Controller\\{name}");
    let full = format!("{class}::__invoke");
    let message = format!("Non-static method {full}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&full)
    .with_parameters(parameters);
    Class::new(&class).with_method(
        Method::new("__invoke", unbound).with_this(move |_, arguments| body(arguments)),
    )
}

/// The program the controllers are.
pub fn program() -> Program {
    let mut classes = ClassRegistry::new();
    // `FooController::__invoke(UserInterface $user)`.
    let foo_controller = invoke(
        "FooController",
        vec![Parameter::new("user").typed(USER_INTERFACE)],
        |arguments| {
            let user = arguments
                .first()
                .and_then(user_of)
                .map_or_default(|user| user.get_user_identifier());
            json(php_array!["message" => format!("Welcome @{user}!")])
        },
    );
    // `BarController::__invoke()`.
    let bar_controller = invoke("BarController", Vec::new(), |_| {
        json(php_array!["message" => "Welcome anonymous!"])
    });
    for declared in [foo_controller, bar_controller] {
        if let Err(error) = classes.declare_class(declared) {
            panic!("AccessTokenBundle: {error:?}");
        }
    }
    Program::new(classes, Registry::default())
}

/// Declares the constructors of the bundle's services.
pub fn register_services(registry: &mut Classes) {
    registry.add_implementation(ClassMetadata::class(ACCESS_TOKEN_HANDLER).with_constructor(
        |_| {
            Ok(handler_value(
                ACCESS_TOKEN_HANDLER,
                Arc::new(AccessTokenHandler),
            ))
        },
    ));
    // No recorded test uses the class: the OIDC tests need web-token.
    registry.add_implementation(
        ClassMetadata::class(OIDC_DISCOVERY_RESPONSE_FACTORY).with_constructor(|_| {
            Ok(ContainerObject::new(OIDC_DISCOVERY_RESPONSE_FACTORY)
                .method("__invoke", |_, arguments| {
                    let url = arguments
                        .get(1)
                        .and_then(Value::to_php_string)
                        .map_or_default(|url| url.to_string_lossy().into_owned());
                    Ok(ResponseObject::value(
                        "Symfony\\Component\\HttpClient\\Response\\MockResponse",
                        oidc_discovery_response(&url),
                    ))
                })
                .into_value())
        }),
    );
    super::json_login_bundle::register_handlers(registry, SUCCESS_HANDLER, FAILURE_HANDLER);
}

/// `AccessTokenTest::testCasSuccess()`'s CAS server: a `MockHttpClient`
/// that answers the ticket validation with `dunglas`.
pub fn cas_mock_client() -> Value {
    // The heredoc of the test, without the file's last line break.
    let body = include_str!("../data/functional/cas_service_response.xml").trim_end_matches('\n');
    let response: Arc<dyn ResponseInterface> = MockResponse::new(body, PhpArray::new());
    let client = MockHttpClient::new(
        ResponseFactory::response(FactoryItem::Response(response)),
        Some("https://example.com"),
    );
    SharedClient::new(MOCK_HTTP_CLIENT, client, None).to_value()
}
