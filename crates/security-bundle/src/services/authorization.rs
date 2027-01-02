//! The constructors of the access denied handlers, the entry points that
//! are no authenticators, the OAuth 2.0 scope voter, the user provider of
//! `OpenID` Connect users and the delegating CSRF token manager
//! (`security.php` and `security_authenticator_access_token.php`).
//!
//! An application's own access denied handler is made a service with
//! [`access_denied_handler_value`].
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::services::{arc_of, argument};
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authorization::voter::VoterInterface;
use symfony_security_core::user::oidc_user_provider::{OIDC_USER_PROVIDER, OidcUserProvider};
use symfony_security_core::user::user_provider_interface::UserProviderInterface;
use symfony_security_csrf::delegating_csrf_token_manager::{
    DELEGATING_CSRF_TOKEN_MANAGER, DelegatingCsrfTokenManager,
};
use symfony_security_csrf::values::{
    CSRF_TOKEN_MANAGER_INTERFACE, token_manager_of, token_manager_value,
};
use symfony_security_http::access_token::SenderConstraintInterface;
use symfony_security_http::application_objects::ApplicationObject;
use symfony_security_http::authentication::AuthenticationUtils;
use symfony_security_http::authorization::AccessDeniedHandlerInterface;
use symfony_security_http::authorization::insufficient_scope_access_denied_handler::{
    INSUFFICIENT_SCOPE_ACCESS_DENIED_HANDLER, InsufficientScopeAccessDeniedHandler,
};
use symfony_security_http::authorization::oauth2_scope_voter::{
    OAUTH2_SCOPE_VOTER, OAuth2ScopeVoter,
};
use symfony_security_http::entry_point::{
    AuthenticationEntryPointInterface, EntryPointObject, ReAuthenticationEntryPointInterface,
    RedirectAuthenticationEntryPoint,
};

use super::authenticators::{entry_point_of, http_utils};
use super::object::{Method, ServiceObject};
use super::{
    USER_PROVIDER_INTERFACES, add, optional, required, string, thrown, type_error, voter_value,
};

/// `AccessDeniedHandlerInterface::class`.
pub const ACCESS_DENIED_HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authorization\\AccessDeniedHandlerInterface";

/// `SenderConstraintInterface::class`.
pub const SENDER_CONSTRAINT_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\SenderConstraintInterface";

/// `AuthenticationUtils::class`.
const AUTHENTICATION_UTILS: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationUtils";

/// An access denied handler service of class `class`.
pub fn access_denied_handler_value(
    class: &str,
    handler: Arc<dyn AccessDeniedHandlerInterface>,
) -> Value {
    ServiceObject::value(class, &[ACCESS_DENIED_HANDLER_INTERFACE], handler)
}

/// The access denied handler a value holds.
pub fn access_denied_handler_of(value: &Value) -> Option<Arc<dyn AccessDeniedHandlerInterface>> {
    ServiceObject::<dyn AccessDeniedHandlerInterface>::of(value).or_else(|| {
        ApplicationObject::of(value, ACCESS_DENIED_HANDLER_INTERFACE)
            .map(|handler| handler as Arc<_>)
    })
}

/// A sender constraint service of class `class`.
pub fn sender_constraint_value(
    class: &str,
    constraint: Arc<dyn SenderConstraintInterface>,
) -> Value {
    ServiceObject::value(class, &[SENDER_CONSTRAINT_INTERFACE], constraint)
}

/// The sender constraint a value holds.
pub fn sender_constraint_of(value: &Value) -> Option<Arc<dyn SenderConstraintInterface>> {
    ServiceObject::<dyn SenderConstraintInterface>::of(value)
}

/// An entry point that is a `ReAuthenticationEntryPointInterface`.
struct ReAuthentication(Arc<dyn AuthenticationEntryPointInterface>);

impl ReAuthenticationEntryPointInterface for ReAuthentication {
    fn class(&self) -> &str {
        self.0
            .as_re_authentication_entry_point()
            .map_or("", ReAuthenticationEntryPointInterface::class)
    }

    fn start_re_authentication(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
    ) -> Result<Response, Throwable> {
        self.0.as_re_authentication_entry_point().map_or_else(
            || {
                Err(Arc::new(
                    symfony_security_http::entry_point::NotAnEntryPointException::default(),
                ) as Throwable)
            },
            |entry_point| entry_point.start_re_authentication(request, token),
        )
    }
}

/// The re-authentication entry point a value holds.
pub(super) fn re_authentication_entry_point_of(
    value: &Value,
) -> Option<Arc<dyn ReAuthenticationEntryPointInterface>> {
    let entry_point = entry_point_of(value)?;
    entry_point.as_re_authentication_entry_point()?;
    Some(Arc::new(ReAuthentication(entry_point)))
}

/// The methods PHP code calls on `AuthenticationUtils`.
const AUTHENTICATION_UTILS_METHODS: &[Method<AuthenticationUtils>] = &[
    ("getLastAuthenticationError", |utils, arguments| {
        let clear = arguments.first().is_none_or(Value::is_truthy);
        utils
            .get_last_authentication_error(clear)
            .map(Option::unwrap_or_default)
            .map_err(|e| thrown(&e))
    }),
    ("getLastUsername", |utils, _| {
        utils.get_last_username().map_err(|e| thrown(&e))
    }),
    ("getReAuthenticationAttribute", |utils, _| {
        utils
            .get_re_authentication_attribute()
            .map(|attribute| attribute.map_or(Value::Null, Value::from))
            .map_err(|e| thrown(&e))
    }),
];

/// Declares to `registry` the constructors of these services.
#[expect(
    clippy::too_many_lines,
    reason = "one constructor per class, as the service files list them"
)]
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    // `new InsufficientScopeAccessDeniedHandler($realm, $inner,
    // $resourceMetadataUri, $senderConstraint)`.
    add(
        registry,
        INSUFFICIENT_SCOPE_ACCESS_DENIED_HANDLER,
        |arguments| {
            let class = INSUFFICIENT_SCOPE_ACCESS_DENIED_HANDLER;
            let inner = optional(
                arguments,
                class,
                1,
                "inner",
                ACCESS_DENIED_HANDLER_INTERFACE,
                access_denied_handler_of,
            )?;
            let constraint = optional(
                arguments,
                class,
                3,
                "senderConstraint",
                SENDER_CONSTRAINT_INTERFACE,
                sender_constraint_of,
            )?;
            Ok(access_denied_handler_value(
                class,
                Arc::new(InsufficientScopeAccessDeniedHandler::new(
                    string(arguments, 0, "realm").as_deref(),
                    inner,
                    string(arguments, 2, "resourceMetadataUri").as_deref(),
                    constraint,
                )),
            ))
        },
    );
    add(registry, OAUTH2_SCOPE_VOTER, |_| {
        Ok(voter_value(
            OAUTH2_SCOPE_VOTER,
            Arc::new(OAuth2ScopeVoter) as Arc<dyn VoterInterface>,
        ))
    });
    add(registry, OIDC_USER_PROVIDER, |_| {
        Ok(ServiceObject::with_methods(
            OIDC_USER_PROVIDER,
            USER_PROVIDER_INTERFACES,
            Arc::new(OidcUserProvider) as Arc<dyn UserProviderInterface>,
            super::by_name::USER_PROVIDER_METHODS,
        ))
    });
    // `new RedirectAuthenticationEntryPoint($httpUtils, $path)`.
    add(
        registry,
        RedirectAuthenticationEntryPoint::CLASS,
        |arguments| {
            let class = RedirectAuthenticationEntryPoint::CLASS;
            let path = string(arguments, 1, "path").unwrap_or_default();
            Ok(EntryPointObject::value(
                class,
                vec![],
                Arc::new(RedirectAuthenticationEntryPoint::new(
                    http_utils(arguments, class, 0)?,
                    path,
                )),
            ))
        },
    );
    // `new AuthenticationUtils($requestStack)`.
    add(registry, AUTHENTICATION_UTILS, |arguments| {
        let given = argument(arguments, 0, "requestStack");
        let stack = RequestStackObject::stack(&given).ok_or_else(|| {
            type_error(
                AUTHENTICATION_UTILS,
                0,
                "requestStack",
                "Symfony\\Component\\HttpFoundation\\RequestStack",
                &given,
            )
        })?;
        Ok(ServiceObject::with_methods(
            AUTHENTICATION_UTILS,
            &[],
            Arc::new(AuthenticationUtils::new(stack)),
            AUTHENTICATION_UTILS_METHODS,
        ))
    });
    // `new DelegatingCsrfTokenManager($fallbackCsrfTokenManager,
    // $csrfTokenManagers)`.
    add(registry, DELEGATING_CSRF_TOKEN_MANAGER, |arguments| {
        let class = DELEGATING_CSRF_TOKEN_MANAGER;
        let fallback = required(
            arguments,
            class,
            0,
            "fallbackCsrfTokenManager",
            CSRF_TOKEN_MANAGER_INTERFACE,
            token_manager_of,
        )?;
        let managers = required(
            arguments,
            class,
            1,
            "csrfTokenManagers",
            "Psr\\Container\\ContainerInterface",
            arc_of::<ServiceLocator>,
        )?;
        Ok(token_manager_value(Arc::new(
            DelegatingCsrfTokenManager::new(fallback, managers),
        )))
    });
}
