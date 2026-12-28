//! `AccessTokenBundle` (`Tests/Functional/Bundle/AccessTokenBundle`): the
//! controllers the `AccessToken` test case routes to, its
//! `AccessTokenHandler` and the handler that decorates another one, its
//! `AppAccessDeniedHandler`, the mocked introspection endpoint and OIDC
//! discovery, and its JSON success and failure
//! handlers (the same code as `JsonLoginBundle`'s, see
//! `json_login_bundle::register_handlers()`).
//!
//! Upstream: symfony/security-bundle Tests/Functional/Bundle/AccessTokenBundle/AccessTokenBundle.php Tests/Functional/Bundle/AccessTokenBundle/Controller/FooController.php Tests/Functional/Bundle/AccessTokenBundle/Controller/BarController.php Tests/Functional/Bundle/AccessTokenBundle/Controller/AllScopesController.php Tests/Functional/Bundle/AccessTokenBundle/Controller/ScopedController.php Tests/Functional/Bundle/AccessTokenBundle/Security/AppAccessDeniedHandler.php Tests/Functional/Bundle/AccessTokenBundle/Security/Handler/DecoratingAccessTokenHandler.php Tests/Functional/Bundle/AccessTokenBundle/Security/Handler/IntrospectionResponseFactory.php Tests/Functional/Bundle/AccessTokenBundle/Security/Handler/AccessTokenHandler.php Tests/Functional/Bundle/AccessTokenBundle/Security/Http/JsonAuthenticationSuccessHandler.php Tests/Functional/Bundle/AccessTokenBundle/Security/Http/JsonAuthenticationFailureHandler.php Tests/Functional/Bundle/AccessTokenBundle/Security/Http/OidcDiscoveryResponseFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::services::access_token::{handler_of, handler_value};
use php2rs_rustfony_security_bundle::services::authorization::access_denied_handler_value;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as Classes};
use symfony_dependency_injection::exception::Error as DiError;
use symfony_dependency_injection::service_object::ServiceObject as ContainerObject;
use symfony_http_client::Exception as ClientError;
use symfony_http_client::contracts::ResponseInterface;
use symfony_http_client::dependency_injection::services::{
    MOCK_HTTP_CLIENT, ResponseObject, SharedClient,
};
use symfony_http_client::mock_http_client::{FactoryItem, MockHttpClient, ResponseFactory};
use symfony_http_client::response::{JsonMockResponse, MockResponse};
use symfony_http_foundation::json_response::JsonResponse;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;
use symfony_security_core::exception::{Class as SecurityClass, Error as SecurityError};
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::user_interface::{USER_INTERFACE, UserRef, user_of};
use symfony_security_http::access_token::AccessTokenHandlerInterface;
use symfony_security_http::attribute::IsGranted;
use symfony_security_http::authenticator::passport::badge::user_badge::UserBadge;
use symfony_security_http::authorization::AccessDeniedHandlerInterface;

use super::tokens::{jws, time};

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

/// `DecoratingAccessTokenHandler::class`.
const DECORATING_ACCESS_TOKEN_HANDLER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\AccessTokenBundle\\Security\\Handler\\DecoratingAccessTokenHandler";

/// `IntrospectionResponseFactory::class`.
pub const INTROSPECTION_RESPONSE_FACTORY: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\AccessTokenBundle\\Security\\Handler\\IntrospectionResponseFactory";

/// `AppAccessDeniedHandler::class`.
const APP_ACCESS_DENIED_HANDLER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\AccessTokenBundle\\Security\\AppAccessDeniedHandler";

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
            r#"{"issuer":"https://www.example.com","jwks_uri":"https://www.example.com/jwks","userinfo_endpoint":"https://www.example.com/userinfo"}"#,
        ),
        "https://www.example.com/jwks" => json(
            r#"{"keys":[{"kty":"EC","use":"sig","crv":"P-256","x":"0QEAsI1wGI-dmYatdUZoWSRWggLEpyzopuhwk-YUnA4","y":"KYl-qyZ26HobuYwlQh-r0iHX61thfP82qqEku7i0woo"}]}"#,
        ),
        _ => MockResponse::new("", php_array!["http_code" => 404_i64]),
    }
}

/// The members of an active introspection response.
fn introspection(subject: &str, issuer: &str) -> PhpArray {
    php_array![
        "active" => true,
        "sub" => subject,
        "iss" => issuer,
        "aud" => php_array!["https://protected.example.net/resource"],
        "exp" => time() + 3600,
    ]
}

/// `IntrospectionResponseFactory::__invoke($method, $url, $options)`: the
/// answer of the introspection endpoint for the token of the body.
fn introspection_response(options: &PhpArray) -> Result<Arc<dyn ResponseInterface>, ClientError> {
    const ISSUER: &str = "https://authorization-server.example.com/";
    let body = options
        .get(&Key::from("body"))
        .and_then(Value::to_php_string)
        .unwrap_or_default();
    let token = parse_str(body.as_bytes())
        .get(&Key::from("token"))
        .and_then(Value::to_php_string)
        .map_or_default(|token| token.to_string_lossy().into_owned());
    let members = match token.as_str() {
        "SIGNED_ACCESS_TOKEN" => return signed_response(options, introspection("dunglas", ISSUER)),
        "FOREIGN_ISSUER_ACCESS_TOKEN" => introspection(
            "dunglas",
            "https://another-authorization-server.example.com/",
        ),
        "UNKNOWN_USER_ACCESS_TOKEN" => introspection("unknown", ISSUER),
        "VALID_ACCESS_TOKEN" => introspection("dunglas", ISSUER),
        _ => php_array!["active" => false],
    };
    Ok(JsonMockResponse::new(
        &Value::Array(members),
        PhpArray::new(),
    )?)
}

/// `signedResponse($accept)`: the signed introspection response of RFC
/// 9701, or plain JSON when the request did not announce that media type.
fn signed_response(
    options: &PhpArray,
    members: PhpArray,
) -> Result<Arc<dyn ResponseInterface>, ClientError> {
    const MEDIA_TYPE: &str = "application/token-introspection+jwt";
    let accept = normalized_header(options, "accept").unwrap_or_default();
    if !accept.contains(MEDIA_TYPE) {
        return Ok(JsonMockResponse::new(
            &Value::Array(members),
            PhpArray::new(),
        )?);
    }
    let token = jws(
        php_array![
            "iss" => "https://authorization-server.example.com/",
            "aud" => "https://protected.example.net/resource",
            "iat" => time(),
            "token_introspection" => Value::Array(members),
        ],
        php_array!["typ" => "token-introspection+jwt"],
    );
    Ok(MockResponse::new(
        token.as_str(),
        php_array!["response_headers" => php_array!["Content-Type" => MEDIA_TYPE]],
    ))
}

/// `$options['normalized_headers'][$name][0]`.
pub fn normalized_header(options: &PhpArray, name: &str) -> Option<String> {
    let Some(Value::Array(headers)) = options.get(&Key::from("normalized_headers")) else {
        return None;
    };
    let Some(Value::Array(lines)) = headers.get(&Key::from(name)) else {
        return None;
    };
    lines
        .values()
        .next()
        .and_then(Value::to_php_string)
        .map(|line| line.to_string_lossy().into_owned())
}

/// `final class DecoratingAccessTokenHandler implements
/// AccessTokenHandlerInterface`: it has no `reset()`, as many decorators.
struct DecoratingAccessTokenHandler(Arc<dyn AccessTokenHandlerInterface>);

impl AccessTokenHandlerInterface for DecoratingAccessTokenHandler {
    fn get_user_badge_from(&self, access_token: &str) -> Result<UserBadge, SecurityError> {
        self.0.get_user_badge_from(access_token)
    }
}

/// `class AppAccessDeniedHandler implements AccessDeniedHandlerInterface`.
struct AppAccessDeniedHandler;

impl AccessDeniedHandlerInterface for AppAccessDeniedHandler {
    fn handle(
        &self,
        _request: &RequestHandle,
        _access_denied_exception: &SecurityError,
    ) -> Result<Option<Response>, Throwable> {
        JsonResponse::new(
            Value::Array(php_array!["message" => "Denied by the application."]),
            403,
            Vec::<(&str, &str)>::new(),
            false,
        )
        .map(|response| Some(Response::from(response)))
        .map_err(|e| Arc::new(e) as Throwable)
    }
}

/// `static fn () => new InMemoryUser('dunglas', null, ['ROLE_USER'])`.
fn dunglas(_: &str, _: Option<&PhpArray>) -> Result<Option<UserRef>, SecurityError> {
    let user = InMemoryUser::new(Some("dunglas"), None, vec!["ROLE_USER".to_owned()], true)?;
    Ok(Some(Arc::new(user)))
}

/// `class AccessTokenHandler implements AccessTokenHandlerInterface`.
struct AccessTokenHandler;

impl AccessTokenHandlerInterface for AccessTokenHandler {
    /// `VALID_ACCESS_TOKEN` is `dunglas`; `SELF_CONTAINED_ACCESS_TOKEN`
    /// loads its own user (`ROLE_USER`), and so does `SCOPED_ACCESS_TOKEN`,
    /// which carries scopes; any other token throws
    /// `BadCredentialsException`.
    fn get_user_badge_from(&self, access_token: &str) -> Result<UserBadge, SecurityError> {
        match access_token {
            "VALID_ACCESS_TOKEN" => UserBadge::new("dunglas", None, None, None),
            "SELF_CONTAINED_ACCESS_TOKEN" => UserBadge::with_loader("dunglas", dunglas),
            "SCOPED_ACCESS_TOKEN" => UserBadge::new(
                "dunglas",
                Some(Arc::new(dunglas)),
                Some(php_array!["scope" => "openid profile:read"]),
                None,
            ),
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

/// `__invoke()` of the controller `name`, with its parameters and its
/// attributes.
fn invoke(
    name: &str,
    parameters: Vec<Parameter>,
    attributes: Vec<Value>,
    body: fn(&[Value]) -> Result<ControllerResult, Throwable>,
) -> Class {
    let class = format!("{NAMESPACE}Controller\\{name}");
    let full = format!("{class}::__invoke");
    let message = format!("Non-static method {full}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&full)
    .with_parameters(parameters)
    .with_attributes(attributes);
    Class::new(&class).with_method(
        Method::new("__invoke", unbound).with_this(move |_, arguments| body(arguments)),
    )
}

/// The program the controllers are.
pub fn program() -> Program {
    let mut classes = ClassRegistry::new();
    // `__invoke(UserInterface $user)`.
    let welcome = |name, attributes| {
        invoke(
            name,
            vec![Parameter::new("user").typed(USER_INTERFACE)],
            attributes,
            |arguments| {
                let user = arguments
                    .first()
                    .and_then(user_of)
                    .map_or_default(|user| user.get_user_identifier());
                json(php_array!["message" => format!("Welcome @{user}!")])
            },
        )
    };
    let scopes = |scopes: &str| vec![IsGranted::new(format!("OAUTH2_SCOPE({scopes})")).object()];
    let foo_controller = welcome("FooController", Vec::new());
    let scoped_controller = welcome("ScopedController", scopes("profile:write"));
    let all_scopes_controller = welcome("AllScopesController", scopes("openid profile:write"));
    // `BarController::__invoke()`.
    let bar_controller = invoke("BarController", Vec::new(), Vec::new(), |_| {
        json(php_array!["message" => "Welcome anonymous!"])
    });
    for declared in [
        foo_controller,
        bar_controller,
        scoped_controller,
        all_scopes_controller,
    ] {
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
    // `new DecoratingAccessTokenHandler($inner)`.
    registry.add_implementation(
        ClassMetadata::class(DECORATING_ACCESS_TOKEN_HANDLER).with_constructor(|arguments| {
            let inner = arguments
                .values()
                .next()
                .and_then(handler_of)
                .ok_or_else(|| DiError::logic("$inner must be an access token handler."))?;
            Ok(handler_value(
                DECORATING_ACCESS_TOKEN_HANDLER,
                Arc::new(DecoratingAccessTokenHandler(inner)),
            ))
        }),
    );
    registry.add_implementation(
        ClassMetadata::class(APP_ACCESS_DENIED_HANDLER).with_constructor(|_| {
            Ok(access_denied_handler_value(
                APP_ACCESS_DENIED_HANDLER,
                Arc::new(AppAccessDeniedHandler),
            ))
        }),
    );
    registry.add_implementation(
        ClassMetadata::class(INTROSPECTION_RESPONSE_FACTORY).with_constructor(|_| {
            Ok(ContainerObject::new(INTROSPECTION_RESPONSE_FACTORY)
                .with_property("requests", Value::Array(PhpArray::new()))
                .method("__invoke", |factory, arguments| {
                    let argument = |position: usize| arguments.get(position).cloned();
                    let options = argument(2).unwrap_or_default();
                    let mut requests: Vec<Value> = match factory.property("requests") {
                        Some(Value::Array(requests)) => requests.values().cloned().collect(),
                        _ => Vec::new(),
                    };
                    requests.push(Value::Array(php_array![
                        "method" => argument(0).unwrap_or_default(),
                        "url" => argument(1).unwrap_or_default(),
                        "options" => options.clone(),
                    ]));
                    factory.set_property("requests", Value::Array(PhpArray::list(requests)));
                    let Value::Array(options) = options else {
                        return Err(DiError::logic("$options must be an array."));
                    };
                    let response = introspection_response(&options)
                        .map_err(|e| DiError::logic(e.to_string()))?;
                    Ok(ResponseObject::value(
                        "Symfony\\Component\\HttpClient\\Response\\MockResponse",
                        response,
                    ))
                })
                .into_value())
        }),
    );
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
