//! The constructors of the CSRF services of `FrameworkBundle`
//! (`Resources/config/security_csrf.php`): `security.csrf.token_generator`,
//! `security.csrf.token_storage`, `security.csrf.token_manager`,
//! `security.csrf.same_origin_token_manager` and
//! `security.csrf.same_origin_listener`. Not upstream's.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_event_dispatcher::{Callable, EventDispatcherInterface, EventObject, UndefinedMethod};
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::exception::{PhpClass, PhpException};
use symfony_security_csrf::token_generator::{TokenGeneratorInterface, UriSafeTokenGenerator};
use symfony_security_csrf::token_storage::{SessionTokenStorage, TokenStorageInterface};
use symfony_security_csrf::values::{
    CSRF_TOKEN_MANAGER_INTERFACE, TOKEN_GENERATOR_INTERFACE, TOKEN_STORAGE_INTERFACE,
    token_generator_of, token_generator_value, token_manager_of, token_manager_value,
    token_storage_of, token_storage_value,
};
use symfony_security_csrf::{
    CheckHeader, CsrfTokenManager, DEFAULT_COOKIE_NAME, Namespace, SameOriginCsrfListener,
    SameOriginCsrfTokenManager,
};

/// `Symfony\Component\Security\Csrf\TokenGenerator\UriSafeTokenGenerator`.
pub const URI_SAFE_TOKEN_GENERATOR: &str =
    "Symfony\\Component\\Security\\Csrf\\TokenGenerator\\UriSafeTokenGenerator";

/// `Symfony\Component\Security\Csrf\TokenStorage\SessionTokenStorage`.
pub const SESSION_TOKEN_STORAGE: &str =
    "Symfony\\Component\\Security\\Csrf\\TokenStorage\\SessionTokenStorage";

/// `Symfony\Component\Security\Csrf\CsrfTokenManager`.
pub const CSRF_TOKEN_MANAGER: &str = "Symfony\\Component\\Security\\Csrf\\CsrfTokenManager";

/// `Symfony\Component\Security\Csrf\SameOriginCsrfTokenManager`.
pub const SAME_ORIGIN_CSRF_TOKEN_MANAGER: &str =
    "Symfony\\Component\\Security\\Csrf\\SameOriginCsrfTokenManager";

/// `Symfony\Component\Security\Csrf\SameOriginCsrfListener`.
pub const SAME_ORIGIN_CSRF_LISTENER: &str =
    "Symfony\\Component\\Security\\Csrf\\SameOriginCsrfListener";

/// `SameOriginCsrfListener` as the dispatcher calls it.
struct SameOriginListener(SameOriginCsrfListener);

impl Callable for SameOriginListener {
    fn class(&self) -> &'static str {
        SAME_ORIGIN_CSRF_LISTENER
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        if method != "onKernelResponse" {
            return Err(UndefinedMethod::error(SAME_ORIGIN_CSRF_LISTENER, method));
        }
        let Some(event) = event.downcast_ref::<ResponseEvent>() else {
            return Err(Box::new(PhpException::new(
                PhpClass::TypeError,
                format!(
                    "{SAME_ORIGIN_CSRF_LISTENER}::onKernelResponse(): Argument #1 ($event) must be of type {}",
                    ResponseEvent::CLASS
                ),
            )));
        };
        self.0
            .on_kernel_response(event)
            .map_err(|e| Box::new(e) as _)
    }
}

fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> symfony_dependency_injection::Result<Value>
    + Send
    + Sync
    + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

fn type_error(class: &str, position: i64, name: &str, type_name: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{position} (${name}) must be of type {type_name}, {} given",
            given.debug_type()
        ),
    )
}

/// A CSRF error as a container error.
fn csrf_error(error: &symfony_security_csrf::Error) -> Error {
    Error::new(ErrorKind::Other(error.class_name()), error.message())
}

/// An optional string argument.
fn string_argument(value: &Value) -> Option<String> {
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
}

/// Declares to `registry` the constructors of the CSRF services.
#[expect(
    clippy::too_many_lines,
    reason = "one constructor per class, as the service file lists them"
)]
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, URI_SAFE_TOKEN_GENERATOR, |arguments| {
        let entropy = argument(arguments, 0, "entropy");
        let generator = if entropy.is_null() {
            UriSafeTokenGenerator::default()
        } else {
            UriSafeTokenGenerator::new(php2rs_compatibility_tools::value::ops::to_int(&entropy))
                .map_err(|e| csrf_error(&e))?
        };
        let generator: Arc<dyn TokenGeneratorInterface> = Arc::new(generator);
        Ok(token_generator_value(URI_SAFE_TOKEN_GENERATOR, generator))
    });
    add(registry, SESSION_TOKEN_STORAGE, |arguments| {
        let given = argument(arguments, 0, "requestStack");
        let stack = RequestStackObject::stack(&given).ok_or_else(|| {
            type_error(
                SESSION_TOKEN_STORAGE,
                1,
                "requestStack",
                "Symfony\\Component\\HttpFoundation\\RequestStack",
                &given,
            )
        })?;
        let namespace = string_argument(&argument(arguments, 1, "namespace"));
        let storage: Arc<dyn TokenStorageInterface> =
            Arc::new(SessionTokenStorage::new(stack, namespace.as_deref()));
        Ok(token_storage_value(SESSION_TOKEN_STORAGE, storage))
    });
    add(registry, CSRF_TOKEN_MANAGER, |arguments| {
        let generator = argument(arguments, 0, "generator");
        let generator = if generator.is_null() {
            None
        } else {
            Some(token_generator_of(&generator).ok_or_else(|| {
                type_error(
                    CSRF_TOKEN_MANAGER,
                    1,
                    "generator",
                    &format!("?{TOKEN_GENERATOR_INTERFACE}"),
                    &generator,
                )
            })?)
        };
        let storage = argument(arguments, 1, "storage");
        let storage = if storage.is_null() {
            None
        } else {
            Some(token_storage_of(&storage).ok_or_else(|| {
                type_error(
                    CSRF_TOKEN_MANAGER,
                    2,
                    "storage",
                    &format!("?{TOKEN_STORAGE_INTERFACE}"),
                    &storage,
                )
            })?)
        };
        let namespace = argument(arguments, 2, "namespace");
        let namespace = if namespace.is_null() {
            Namespace::SuperGlobal
        } else if let Some(stack) = RequestStackObject::stack(&namespace) {
            Namespace::RequestStack(stack)
        } else if let Some(namespace) = string_argument(&namespace) {
            Namespace::String(namespace)
        } else {
            return Err(Error::new(
                ErrorKind::Other("InvalidArgumentException".to_owned()),
                "$namespace must be a string, a callable returning a string, null or an instance of \"RequestStack\". \"".to_owned()
                    + namespace.debug_type().as_str()
                    + "\" given.",
            ));
        };
        Ok(token_manager_value(Arc::new(CsrfTokenManager::new(
            generator, storage, namespace,
        ))))
    });
    add(registry, SAME_ORIGIN_CSRF_TOKEN_MANAGER, |arguments| {
        let given = argument(arguments, 0, "requestStack");
        let stack = RequestStackObject::stack(&given).ok_or_else(|| {
            type_error(
                SAME_ORIGIN_CSRF_TOKEN_MANAGER,
                1,
                "requestStack",
                "Symfony\\Component\\HttpFoundation\\RequestStack",
                &given,
            )
        })?;
        let logger = logger_of(&argument(arguments, 1, "logger"));
        let fallback = argument(arguments, 2, "fallbackCsrfTokenManager");
        let fallback = if fallback.is_null() {
            None
        } else {
            Some(token_manager_of(&fallback).ok_or_else(|| {
                type_error(
                    SAME_ORIGIN_CSRF_TOKEN_MANAGER,
                    3,
                    "fallbackCsrfTokenManager",
                    &format!("?{CSRF_TOKEN_MANAGER_INTERFACE}"),
                    &fallback,
                )
            })?)
        };
        let token_ids: Vec<String> = argument(arguments, 3, "tokenIds")
            .as_array()
            .map_or_default(|ids| ids.values().filter_map(string_argument).collect());
        let token_ids: Vec<&str> = token_ids.iter().map(String::as_str).collect();
        let check_header = match argument(arguments, 4, "checkHeader") {
            Value::Bool(true) => CheckHeader::Header,
            Value::Bool(false) | Value::Null => CheckHeader::NoHeader,
            value => match php2rs_compatibility_tools::value::ops::to_int(&value) {
                1 => CheckHeader::Header,
                2 => CheckHeader::OnlyHeader,
                _ => CheckHeader::NoHeader,
            },
        };
        let cookie_name = string_argument(&argument(arguments, 5, "cookieName"));
        let manager = SameOriginCsrfTokenManager::new(
            stack,
            logger,
            fallback,
            &token_ids,
            check_header,
            cookie_name.as_deref(),
        )
        .map_err(|e| csrf_error(&e))?;
        Ok(token_manager_value(Arc::new(manager)))
    });
    // `new SameOriginCsrfListener($cookieName = 'csrf-token')`.
    add(registry, SAME_ORIGIN_CSRF_LISTENER, |arguments| {
        let cookie_name = string_argument(&argument(arguments, 0, "cookieName"));
        let listener =
            SameOriginCsrfListener::new(cookie_name.as_deref().unwrap_or(DEFAULT_COOKIE_NAME))
                .map_err(|e| csrf_error(&e))?;
        Ok(CallableObject::new(Arc::new(SameOriginListener(listener))).into_value())
    });
}
