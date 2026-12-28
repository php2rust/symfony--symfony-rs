//! The classes of `EventBundle` (`Tests/Functional/Bundle/EventBundle`)
//! that the `OidcLoginRouteLoader` test case uses: the
//! `ProtectedController`, `OidcAuthorizationRequestListener` and
//! `OidcSessionEndedListener`.
//!
//! Upstream: symfony/security-bundle Tests/Functional/Bundle/EventBundle/Controller/ProtectedController.php Tests/Functional/Bundle/EventBundle/EventListener/OidcAuthorizationRequestListener.php Tests/Functional/Bundle/EventBundle/EventListener/OidcSessionEndedListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as Classes};
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_event_dispatcher::{Callable, EventDispatcherInterface, EventObject, Throwable};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry};
use symfony_http_kernel::program::Program;
use symfony_security_http::event::{OidcAuthorizationRequestEvent, TokenDeauthenticatedEvent};

use super::form_login_bundle::{ControllerService, action, response};

/// `ProtectedController::class`.
const PROTECTED_CONTROLLER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\EventBundle\\Controller\\ProtectedController";

/// `OidcAuthorizationRequestListener::class`.
const OIDC_AUTHORIZATION_REQUEST_LISTENER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\EventBundle\\EventListener\\OidcAuthorizationRequestListener";

/// `OidcSessionEndedListener::class`.
const OIDC_SESSION_ENDED_LISTENER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\EventBundle\\EventListener\\OidcSessionEndedListener";

/// `OidcSessionEndedException::class`.
const OIDC_SESSION_ENDED_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Http\\Exception\\OidcSessionEndedException";

/// The program `ProtectedController` is: `__invoke()` answers `protected`.
pub fn program() -> Program {
    let mut classes = ClassRegistry::new();
    let protected = Class::new(PROTECTED_CONTROLLER).with_method(action(
        PROTECTED_CONTROLLER,
        "__invoke",
        Vec::new(),
        |_, _| response(&Value::from("protected"), 200),
    ));
    if let Err(error) = classes.declare_class(protected) {
        panic!("ProtectedController: {error:?}");
    }
    Program::new(classes, Registry::default())
}

/// `final class OidcAuthorizationRequestListener`: sets one parameter of
/// the authorization request.
struct OidcAuthorizationRequestListener {
    name: String,
    value: String,
}

impl Callable for OidcAuthorizationRequestListener {
    fn class(&self) -> &'static str {
        OIDC_AUTHORIZATION_REQUEST_LISTENER
    }

    /// `__invoke(OidcAuthorizationRequestEvent $event)`.
    fn call(
        &self,
        _method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        if let Some(event) = event.downcast_mut::<OidcAuthorizationRequestEvent>() {
            event.set_param(&self.name, self.value.clone());
        }
        Ok(())
    }
}

/// `final class OidcSessionEndedListener`: ends the session of a user
/// whose provider session ended.
struct OidcSessionEndedListener;

impl Callable for OidcSessionEndedListener {
    fn class(&self) -> &'static str {
        OIDC_SESSION_ENDED_LISTENER
    }

    /// `__invoke(TokenDeauthenticatedEvent $event)`.
    fn call(
        &self,
        _method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        let Some(event) = event.downcast_mut::<TokenDeauthenticatedEvent>() else {
            return Ok(());
        };
        if event
            .get_exception()
            .is_some_and(|e| e.is_a(OIDC_SESSION_ENDED_EXCEPTION))
        {
            event
                .get_request()
                .with_mut(|r| r.get_session().and_then(|session| session.invalidate(None)))
                .map_err(|e| Box::new(e) as Throwable)?;
        }
        Ok(())
    }
}

/// Declares the constructors of the bundle's services.
pub fn register_services(registry: &mut Classes) {
    registry.add_implementation(ClassMetadata::class(PROTECTED_CONTROLLER).with_constructor(
        |_| {
            Ok(Value::new_object(ControllerService {
                class: PROTECTED_CONTROLLER,
                container: Value::Null,
            }))
        },
    ));
    // `new OidcAuthorizationRequestListener($name, $value)`.
    registry.add_implementation(
        ClassMetadata::class(OIDC_AUTHORIZATION_REQUEST_LISTENER).with_constructor(
            |arguments: &PhpArray| {
                let string = |position: i64| {
                    arguments
                        .get(&Key::Int(position))
                        .and_then(Value::to_php_string)
                        .map_or_default(|s| s.to_string_lossy().into_owned())
                };
                Ok(
                    CallableObject::new(Arc::new(OidcAuthorizationRequestListener {
                        name: string(0),
                        value: string(1),
                    }))
                    .into_value(),
                )
            },
        ),
    );
    registry.add_implementation(
        ClassMetadata::class(OIDC_SESSION_ENDED_LISTENER).with_constructor(|_| {
            Ok(CallableObject::new(Arc::new(OidcSessionEndedListener)).into_value())
        }),
    );
}
