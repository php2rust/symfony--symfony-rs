//! The constructors of the authenticator services (`form_login`,
//! `http_basic`, `x509`, `remote_user`, their success and failure handlers, the debug
//! `TraceableAuthenticator`) and of the firewall entry point argument.
//!
//! `setHttpKernel()` (`use_forward`) cannot be called on a form login
//! authenticator service.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::response_object::ResponseObject;
use symfony_http_kernel::exception::to_thrown;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::HttpKernelObject;
use symfony_http_kernel::services::{arc_of, argument};
use symfony_property_access::dependency_injection::PropertyAccessorObject;
use symfony_security_core::authentication::token::token_interface::token_of;
use symfony_security_core::exception_object::ExceptionObject;
use symfony_security_http::application_objects::ApplicationObject;
use symfony_security_http::authentication::authenticator_manager::{
    AuthenticatorEntryPoint, AuthenticatorInterface, AuthenticatorObject,
    UserAuthenticatorInterface,
};
use symfony_security_http::authentication::{
    AuthenticationFailureHandlerInterface, AuthenticationSuccessHandlerInterface,
    CustomAuthenticationFailureHandler, CustomAuthenticationSuccessHandler,
    DefaultAuthenticationFailureHandler, DefaultAuthenticationSuccessHandler,
};
use symfony_security_http::authenticator::debug::TraceableAuthenticator;
use symfony_security_http::authenticator::json_login_authenticator::{
    self, JsonLoginAuthenticator,
};
use symfony_security_http::authenticator::x509_authenticator::X509Keys;
use symfony_security_http::authenticator::{
    FormLoginAuthenticator, HttpBasicAuthenticator, RemoteUserAuthenticator, X509Authenticator,
};
use symfony_security_http::entry_point::{AuthenticationEntryPointInterface, EntryPointObject};
use symfony_security_http::http_utils::HttpUtils;
use symfony_translation_contracts::translator_object::{TRANSLATOR_INTERFACE, TranslatorObject};

use super::object::{self, ServiceObject};
use super::{
    add, lazy_handlers, logger, optional, required, string, token_storage_argument,
    user_provider_of,
};
use crate::security::user_authenticator::{USER_AUTHENTICATOR, UserAuthenticator};
use crate::security::{FirewallMap, test_browser_access_token_authenticator};

const SUCCESS_HANDLER: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\DefaultAuthenticationSuccessHandler";
const SUCCESS_HANDLER_INTERFACES: &[&str] =
    &["Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationSuccessHandlerInterface"];
const FAILURE_HANDLER: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\DefaultAuthenticationFailureHandler";
const FAILURE_HANDLER_INTERFACES: &[&str] =
    &["Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationFailureHandlerInterface"];
const FORM_LOGIN_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\FormLoginAuthenticator";
const HTTP_BASIC_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\HttpBasicAuthenticator";
const X509_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\X509Authenticator";
const REMOTE_USER_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\RemoteUserAuthenticator";
const TRACEABLE_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Debug\\TraceableAuthenticator";
const AUTHENTICATOR_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\AuthenticatorInterface";
const USER_PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\UserProviderInterface";
const HTTP_UTILS: &str = "Symfony\\Component\\Security\\Http\\HttpUtils";

/// The array of a method's first argument.
fn array_argument(arguments: &[Value]) -> PhpArray {
    arguments
        .first()
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// PHP's error for an argument of another type.
fn wrong_type(
    method: &str,
    (position, name, expected): (usize, &str, &str),
    given: &Value,
) -> Thrown {
    let given = given.debug_type();
    Thrown::new(
        "TypeError",
        format!(
            "{method}(): Argument #{position} (${name}) must be of type {expected}, {given} given"
        ),
        0,
    )
}

/// The `Request $request` argument of a handler.
fn request_argument(
    method: &str,
    arguments: &[Value],
) -> std::result::Result<RequestHandle, Thrown> {
    let given = arguments.first().unwrap_or(&Value::Null);
    let expected = (1, "request", "Symfony\\Component\\HttpFoundation\\Request");
    RequestObject::handle(given).ok_or_else(|| wrong_type(method, expected, given))
}

/// `$handler->onAuthenticationSuccess($request, $token)`.
fn on_authentication_success(
    handler: &DefaultAuthenticationSuccessHandler,
    arguments: &[Value],
) -> std::result::Result<Value, Thrown> {
    let method = format!("{SUCCESS_HANDLER}::onAuthenticationSuccess");
    let request = request_argument(&method, arguments)?;
    let given = arguments.get(1).unwrap_or(&Value::Null);
    let expected = (
        2,
        "token",
        "Symfony\\Component\\Security\\Core\\Authentication\\Token\\TokenInterface",
    );
    let token = token_of(given).ok_or_else(|| wrong_type(&method, expected, given))?;
    let response = handler
        .on_authentication_success(&request, &token)
        .map_err(|error| to_thrown(&*error))?;
    Ok(response.map_or(Value::Null, ResponseObject::value))
}

/// `$handler->onAuthenticationFailure($request, $exception)`.
fn on_authentication_failure(
    handler: &DefaultAuthenticationFailureHandler,
    arguments: &[Value],
) -> std::result::Result<Value, Thrown> {
    let method = format!("{FAILURE_HANDLER}::onAuthenticationFailure");
    let request = request_argument(&method, arguments)?;
    let given = arguments.get(1).unwrap_or(&Value::Null);
    let expected = (
        2,
        "exception",
        "Symfony\\Component\\Security\\Core\\Exception\\AuthenticationException",
    );
    let exception =
        ExceptionObject::exception_of(given).ok_or_else(|| wrong_type(&method, expected, given))?;
    let response = handler
        .on_authentication_failure(&request, &exception)
        .map_err(|error| to_thrown(&*error))?;
    Ok(ResponseObject::value(response))
}

const SUCCESS_HANDLER_METHODS: &[object::Method<DefaultAuthenticationSuccessHandler>] = &[
    ("onAuthenticationSuccess", on_authentication_success),
    ("getOptions", |handler, _| Ok(handler.get_options().into())),
    ("getFirewallName", |handler, _| {
        Ok(handler.get_firewall_name().map_or(Value::Null, Value::from))
    }),
    ("setOptions", |handler, arguments| {
        handler.set_options(&array_argument(arguments));
        Ok(Value::Null)
    }),
    ("setFirewallName", |handler, arguments| {
        let name = arguments
            .first()
            .and_then(Value::to_php_string)
            .unwrap_or_default();
        handler.set_firewall_name(&name.to_string_lossy());
        Ok(Value::Null)
    }),
];

const FAILURE_HANDLER_METHODS: &[object::Method<DefaultAuthenticationFailureHandler>] = &[
    ("onAuthenticationFailure", on_authentication_failure),
    ("getOptions", |handler, _| Ok(handler.get_options().into())),
    ("setOptions", |handler, arguments| {
        handler.set_options(&array_argument(arguments));
        Ok(Value::Null)
    }),
];

/// The success handler a value holds (a lazy service too).
pub fn success_handler_of(value: &Value) -> Option<Arc<dyn AuthenticationSuccessHandlerInterface>> {
    lazy_handlers::success_handler(value, real_success_handler_of)
}

/// The success handler a value that is no proxy holds.
fn real_success_handler_of(
    value: &Value,
) -> Option<Arc<dyn AuthenticationSuccessHandlerInterface>> {
    ServiceObject::<DefaultAuthenticationSuccessHandler>::of(value)
        .map(|handler| handler as Arc<dyn AuthenticationSuccessHandlerInterface>)
        .or_else(|| ServiceObject::<dyn AuthenticationSuccessHandlerInterface>::of(value))
        .or_else(|| {
            ApplicationObject::of(value, SUCCESS_HANDLER_INTERFACES[0])
                .map(|handler| handler as Arc<_>)
        })
}

/// The failure handler a value holds (a lazy service too).
pub fn failure_handler_of(value: &Value) -> Option<Arc<dyn AuthenticationFailureHandlerInterface>> {
    lazy_handlers::failure_handler(value, real_failure_handler_of)
}

/// The failure handler a value that is no proxy holds.
fn real_failure_handler_of(
    value: &Value,
) -> Option<Arc<dyn AuthenticationFailureHandlerInterface>> {
    ServiceObject::<DefaultAuthenticationFailureHandler>::of(value)
        .map(|handler| handler as Arc<dyn AuthenticationFailureHandlerInterface>)
        .or_else(|| ServiceObject::<dyn AuthenticationFailureHandlerInterface>::of(value))
        .or_else(|| {
            ApplicationObject::of(value, FAILURE_HANDLER_INTERFACES[0])
                .map(|handler| handler as Arc<_>)
        })
}

/// The firewall entry point a value holds: an authenticator service, or
/// an entry point of the application's
/// ([`EntryPointObject`]).
pub fn entry_point_of(value: &Value) -> Option<Arc<dyn AuthenticationEntryPointInterface>> {
    AuthenticatorObject::of(value)
        .map(|authenticator| {
            Arc::new(AuthenticatorEntryPoint(authenticator))
                as Arc<dyn AuthenticationEntryPointInterface>
        })
        .or_else(|| EntryPointObject::of(value))
}

pub(super) fn http_utils(
    arguments: &PhpArray,
    class: &str,
    position: i64,
) -> Result<Arc<HttpUtils>> {
    required(
        arguments,
        class,
        position,
        "httpUtils",
        HTTP_UTILS,
        ServiceObject::<HttpUtils>::of,
    )
}

/// An authenticator as an `AuthenticatorInterface`.
pub(super) fn arc<T: AuthenticatorInterface + 'static>(
    authenticator: T,
) -> Arc<dyn AuthenticatorInterface> {
    Arc::new(authenticator)
}

/// The authenticator a value holds.
#[cfg(feature = "console")]
pub(crate) fn authenticator_of(value: &Value) -> Option<Arc<dyn AuthenticatorInterface>> {
    AuthenticatorObject::of(value)
}

pub(super) fn authenticator(authenticator: &Arc<dyn AuthenticatorInterface>) -> Value {
    AuthenticatorObject::value(authenticator)
}

/// `$authenticator->setTranslator($translator)`, a method call of the
/// service `security.authenticator.json_login`.
fn set_translator(
    authenticator: &JsonLoginAuthenticator,
    arguments: &[Value],
) -> std::result::Result<Value, Thrown> {
    let given = arguments.first().unwrap_or(&Value::Null);
    let translator = TranslatorObject::of(given).ok_or_else(|| {
        Thrown::new(
            "TypeError",
            format!(
                "{}::setTranslator(): Argument #1 ($translator) must be of type {TRANSLATOR_INTERFACE}, {} given",
                json_login_authenticator::CLASS,
                given.debug_type()
            ),
            0,
        )
    })?;
    authenticator.set_translator(translator);
    Ok(Value::Null)
}

/// Registers the constructors.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    register_handlers(registry);
    register_authenticators(registry);
    register_user_authenticator(registry);
}

/// `security.user_authenticator` (`new UserAuthenticator($firewallMap,
/// $userAuthenticators, $requestStack)`).
fn register_user_authenticator(registry: &mut ClassRegistry) {
    add(registry, USER_AUTHENTICATOR, |arguments| {
        let class = USER_AUTHENTICATOR;
        let map = required(
            arguments,
            class,
            0,
            "firewallMap",
            "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallMap",
            ServiceObject::<FirewallMap>::of,
        )?;
        let locator = required(
            arguments,
            class,
            1,
            "userAuthenticators",
            "Psr\\Container\\ContainerInterface",
            arc_of::<ServiceLocator>,
        )?;
        let given = argument(arguments, 2, "requestStack");
        let stack = RequestStackObject::stack(&given).ok_or_else(|| {
            super::type_error(
                class,
                2,
                "requestStack",
                "Symfony\\Component\\HttpFoundation\\RequestStack",
                &given,
            )
        })?;
        let authenticator: Arc<dyn UserAuthenticatorInterface> =
            Arc::new(UserAuthenticator::new(map, locator, stack));
        Ok(ServiceObject::value(
            class,
            &["Symfony\\Component\\Security\\Http\\Authentication\\UserAuthenticatorInterface"],
            authenticator,
        ))
    });
}

/// The success and failure handlers.
#[expect(
    clippy::too_many_lines,
    reason = "one table of the services and their constructor arguments"
)]
fn register_handlers(registry: &mut ClassRegistry) {
    add(
        registry,
        CustomAuthenticationSuccessHandler::CLASS,
        |arguments| {
            let class = CustomAuthenticationSuccessHandler::CLASS;
            let handler = required(
                arguments,
                class,
                0,
                "handler",
                SUCCESS_HANDLER_INTERFACES[0],
                success_handler_of,
            )?;
            let handler: Arc<dyn AuthenticationSuccessHandlerInterface> =
                Arc::new(CustomAuthenticationSuccessHandler::new(
                    handler,
                    argument(arguments, 1, "options")
                        .as_array()
                        .cloned()
                        .unwrap_or_default(),
                    &string(arguments, 2, "firewallName").unwrap_or_default(),
                ));
            Ok(ServiceObject::value(
                class,
                SUCCESS_HANDLER_INTERFACES,
                handler,
            ))
        },
    );
    add(
        registry,
        CustomAuthenticationFailureHandler::CLASS,
        |arguments| {
            let class = CustomAuthenticationFailureHandler::CLASS;
            let handler = required(
                arguments,
                class,
                0,
                "handler",
                FAILURE_HANDLER_INTERFACES[0],
                failure_handler_of,
            )?;
            let handler: Arc<dyn AuthenticationFailureHandlerInterface> =
                Arc::new(CustomAuthenticationFailureHandler::new(
                    handler,
                    argument(arguments, 1, "options")
                        .as_array()
                        .cloned()
                        .unwrap_or_default(),
                ));
            Ok(ServiceObject::value(
                class,
                FAILURE_HANDLER_INTERFACES,
                handler,
            ))
        },
    );
    add(registry, SUCCESS_HANDLER, |arguments| {
        let handler = DefaultAuthenticationSuccessHandler::new(
            http_utils(arguments, SUCCESS_HANDLER, 0)?,
            &argument(arguments, 1, "options")
                .as_array()
                .cloned()
                .unwrap_or_default(),
            logger(&argument(arguments, 2, "logger")),
        );
        Ok(ServiceObject::with_methods(
            SUCCESS_HANDLER,
            SUCCESS_HANDLER_INTERFACES,
            Arc::new(handler),
            SUCCESS_HANDLER_METHODS,
        ))
    });
    add(registry, FAILURE_HANDLER, |arguments| {
        let kernel = required(
            arguments,
            FAILURE_HANDLER,
            0,
            "httpKernel",
            "Symfony\\Component\\HttpKernel\\HttpKernelInterface",
            |value| {
                HttpKernelObject::from_value(value).map(|kernel| Arc::clone(kernel.http_kernel()))
            },
        )?;
        let handler = DefaultAuthenticationFailureHandler::new(
            kernel as Arc<dyn HttpKernelInterface>,
            http_utils(arguments, FAILURE_HANDLER, 1)?,
            &argument(arguments, 2, "options")
                .as_array()
                .cloned()
                .unwrap_or_default(),
            logger(&argument(arguments, 3, "logger")),
            string(arguments, 4, "firewallName"),
        );
        Ok(ServiceObject::with_methods(
            FAILURE_HANDLER,
            FAILURE_HANDLER_INTERFACES,
            Arc::new(handler),
            FAILURE_HANDLER_METHODS,
        ))
    });
}

/// The authenticators.
#[expect(
    clippy::too_many_lines,
    reason = "one constructor per class, as the service files list them"
)]
fn register_authenticators(registry: &mut ClassRegistry) {
    add(registry, FORM_LOGIN_AUTHENTICATOR, |arguments| {
        let class = FORM_LOGIN_AUTHENTICATOR;
        let provider = required(
            arguments,
            class,
            1,
            "userProvider",
            USER_PROVIDER_INTERFACE,
            user_provider_of,
        )?;
        let success = required(
            arguments,
            class,
            2,
            "successHandler",
            SUCCESS_HANDLER_INTERFACES[0],
            success_handler_of,
        )?;
        let failure = required(
            arguments,
            class,
            3,
            "failureHandler",
            FAILURE_HANDLER_INTERFACES[0],
            failure_handler_of,
        )?;
        let form_login = Arc::new(FormLoginAuthenticator::new(
            http_utils(arguments, class, 0)?,
            provider,
            success,
            failure,
            &argument(arguments, 4, "options")
                .as_array()
                .cloned()
                .unwrap_or_default(),
        ));
        let target = Arc::clone(&form_login);
        let as_authenticator: Arc<dyn AuthenticatorInterface> = form_login;
        // `setHttpKernel($kernel)`: the factory's call for `use_forward`.
        Ok(AuthenticatorObject::with_methods(
            &as_authenticator,
            Arc::new(move |name, arguments| {
                if !name.eq_ignore_ascii_case("setHttpKernel") {
                    return None;
                }
                let given = arguments.first().cloned().unwrap_or_default();
                Some(match HttpKernelObject::from_value(&given) {
                    Some(kernel) => {
                        target.set_http_kernel(Arc::clone(kernel.http_kernel()));
                        Ok(Value::Null)
                    }
                    None => Err(Thrown::new(
                        "TypeError",
                        format!(
                            "{FORM_LOGIN_AUTHENTICATOR}::setHttpKernel(): Argument #1 ($httpKernel) must be of type Symfony\\Component\\HttpKernel\\HttpKernelInterface, {} given",
                            given.debug_type()
                        ),
                        0,
                    )),
                })
            }),
        ))
    });
    add(registry, json_login_authenticator::CLASS, |arguments| {
        let class = json_login_authenticator::CLASS;
        let provider = required(
            arguments,
            class,
            1,
            "userProvider",
            USER_PROVIDER_INTERFACE,
            user_provider_of,
        )?;
        let success = optional(
            arguments,
            class,
            2,
            "successHandler",
            SUCCESS_HANDLER_INTERFACES[0],
            success_handler_of,
        )?;
        let failure = optional(
            arguments,
            class,
            3,
            "failureHandler",
            FAILURE_HANDLER_INTERFACES[0],
            failure_handler_of,
        )?;
        let accessor = argument(arguments, 5, "propertyAccessor");
        let accessor = PropertyAccessorObject::of(&accessor)
            .map(|accessor| accessor as json_login_authenticator::PropertyAccessorRef);
        let json_login = Arc::new(JsonLoginAuthenticator::new(
            http_utils(arguments, class, 0)?,
            provider,
            success,
            failure,
            &argument(arguments, 4, "options")
                .as_array()
                .cloned()
                .unwrap_or_default(),
            accessor,
        ));
        let called = Arc::clone(&json_login);
        Ok(AuthenticatorObject::with_methods(
            &(json_login as Arc<dyn AuthenticatorInterface>),
            Arc::new(move |name, arguments| {
                name.eq_ignore_ascii_case("setTranslator")
                    .then(|| set_translator(&called, arguments))
            }),
        ))
    });
    add(registry, HTTP_BASIC_AUTHENTICATOR, |arguments| {
        let class = HTTP_BASIC_AUTHENTICATOR;
        let provider = required(
            arguments,
            class,
            1,
            "userProvider",
            USER_PROVIDER_INTERFACE,
            user_provider_of,
        )?;
        Ok(authenticator(&arc(HttpBasicAuthenticator::new(
            string(arguments, 0, "realmName").unwrap_or_default(),
            provider,
            logger(&argument(arguments, 2, "logger")),
        ))))
    });
    register_pre_authenticated_authenticators(registry);
    // `new TestBrowserAccessTokenAuthenticator($authenticator,
    // $firewallName, $userProvider)`.
    add(
        registry,
        test_browser_access_token_authenticator::CLASS,
        |arguments| {
            let class = test_browser_access_token_authenticator::CLASS;
            let inner = required(
                arguments,
                class,
                0,
                "authenticator",
                AUTHENTICATOR_INTERFACE,
                AuthenticatorObject::of,
            )?;
            let provider = optional(
                arguments,
                class,
                2,
                "userProvider",
                USER_PROVIDER_INTERFACE,
                user_provider_of,
            )?;
            Ok(authenticator(&arc(
                test_browser_access_token_authenticator::TestBrowserAccessTokenAuthenticator::new(
                    inner,
                    string(arguments, 1, "firewallName").unwrap_or_default(),
                    provider,
                ),
            )))
        },
    );
    add(registry, TRACEABLE_AUTHENTICATOR, |arguments| {
        let inner = required(
            arguments,
            TRACEABLE_AUTHENTICATOR,
            0,
            "authenticator",
            AUTHENTICATOR_INTERFACE,
            AuthenticatorObject::of,
        )?;
        Ok(authenticator(&arc(TraceableAuthenticator::new(inner))))
    });
}

/// The authenticators of a user that the web server authenticated.
fn register_pre_authenticated_authenticators(registry: &mut ClassRegistry) {
    add(registry, X509_AUTHENTICATOR, |arguments| {
        let class = X509_AUTHENTICATOR;
        let provider = required(
            arguments,
            class,
            0,
            "userProvider",
            USER_PROVIDER_INTERFACE,
            user_provider_of,
        )?;
        let defaults = X509Keys::default();
        Ok(authenticator(&arc(X509Authenticator::new(
            provider,
            token_storage_argument(arguments, class, 1)?,
            &string(arguments, 2, "firewallName").unwrap_or_default(),
            X509Keys {
                user_key: string(arguments, 3, "userKey").unwrap_or(defaults.user_key),
                credentials_key: string(arguments, 4, "credentialsKey")
                    .unwrap_or(defaults.credentials_key),
                credential_user_identifier: string(arguments, 6, "credentialUserIdentifier")
                    .unwrap_or(defaults.credential_user_identifier),
            },
            logger(&argument(arguments, 5, "logger")),
        ))))
    });
    add(registry, REMOTE_USER_AUTHENTICATOR, |arguments| {
        let class = REMOTE_USER_AUTHENTICATOR;
        let provider = required(
            arguments,
            class,
            0,
            "userProvider",
            USER_PROVIDER_INTERFACE,
            user_provider_of,
        )?;
        Ok(authenticator(&arc(RemoteUserAuthenticator::new(
            provider,
            token_storage_argument(arguments, class, 1)?,
            &string(arguments, 2, "firewallName").unwrap_or_default(),
            string(arguments, 3, "userKey").as_deref(),
            logger(&argument(arguments, 4, "logger")),
        ))))
    });
}
