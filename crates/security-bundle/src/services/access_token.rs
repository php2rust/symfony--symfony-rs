//! The run-time constructors of `security_authenticator_access_token.php`'s
//! services that a request uses: the token extractors (header, query
//! string, form-encoded body, and the chain of several), the
//! `AccessTokenAuthenticator` and (feature `http-client`) the CAS 2.0
//! token handler of the `cas` token handler factory.
//!
//! An extractor service holds an `AccessTokenExtractorInterface`, a token
//! handler service an `AccessTokenHandlerInterface`
//! ([`ServiceObject`]); an application's own handler is made the same way.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::Result;
use symfony_security_http::access_token::chain_access_token_extractor::ChainAccessTokenExtractor;
use symfony_security_http::access_token::form_encoded_body_extractor::FormEncodedBodyExtractor;
use symfony_security_http::access_token::header_access_token_extractor::HeaderAccessTokenExtractor;
use symfony_security_http::access_token::query_access_token_extractor::QueryAccessTokenExtractor;
use symfony_security_http::access_token::{
    AccessTokenExtractorInterface, AccessTokenHandlerInterface,
};
use symfony_security_http::authenticator::access_token_authenticator::AccessTokenAuthenticator;

use super::authenticators::{arc, authenticator, failure_handler_of, success_handler_of};
use super::authorization::{SENDER_CONSTRAINT_INTERFACE, sender_constraint_of};
use super::object::ServiceObject;
use super::{add, iterable, optional, required, string, type_error, user_provider_of};

/// `AccessTokenExtractorInterface::class`.
pub const EXTRACTOR_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\AccessTokenExtractorInterface";

/// `AccessTokenHandlerInterface::class`.
pub const HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\AccessTokenHandlerInterface";

const HEADER_EXTRACTOR: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\HeaderAccessTokenExtractor";
const QUERY_EXTRACTOR: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\QueryAccessTokenExtractor";
const BODY_EXTRACTOR: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\FormEncodedBodyExtractor";
const CHAIN_EXTRACTOR: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\ChainAccessTokenExtractor";
const ACCESS_TOKEN_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\AccessTokenAuthenticator";
const USER_PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\UserProviderInterface";
const SUCCESS_HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationSuccessHandlerInterface";
const FAILURE_HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationFailureHandlerInterface";

/// An access token extractor service of class `class`.
pub fn extractor_value(class: &str, extractor: Arc<dyn AccessTokenExtractorInterface>) -> Value {
    ServiceObject::value(class, &[EXTRACTOR_INTERFACE], extractor)
}

/// The access token extractor a value holds.
pub fn extractor_of(value: &Value) -> Option<Arc<dyn AccessTokenExtractorInterface>> {
    ServiceObject::<dyn AccessTokenExtractorInterface>::of(value)
}

/// An access token handler service of class `class` (an application's
/// own handler too).
pub fn handler_value(class: &str, handler: Arc<dyn AccessTokenHandlerInterface>) -> Value {
    ServiceObject::value(class, &[HANDLER_INTERFACE], handler)
}

/// The access token handler a value holds (a lazy service too).
pub fn handler_of(value: &Value) -> Option<Arc<dyn AccessTokenHandlerInterface>> {
    super::lazy_handlers::access_token_handler(value, real_handler_of)
}

/// The access token handler a value that is no proxy holds.
fn real_handler_of(value: &Value) -> Option<Arc<dyn AccessTokenHandlerInterface>> {
    let handler = ServiceObject::<dyn AccessTokenHandlerInterface>::of(value);
    #[cfg(feature = "oidc")]
    let handler = handler
        .or_else(|| super::oidc::handler_of(value))
        .or_else(|| super::token_handlers::handler_of(value));
    handler
}

/// A string argument with its PHP default.
fn string_or(arguments: &PhpArray, position: i64, name: &str, default: &str) -> String {
    string(arguments, position, name).unwrap_or_else(|| default.to_owned())
}

/// Registers the constructors.
#[expect(
    clippy::too_many_lines,
    reason = "one constructor per class, as the service files list them"
)]
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add(registry, HEADER_EXTRACTOR, |arguments| {
        let extractor = HeaderAccessTokenExtractor::new(
            &string_or(arguments, 0, "headerParameter", "Authorization"),
            &string_or(arguments, 1, "tokenType", "Bearer"),
        );
        Ok(extractor_value(HEADER_EXTRACTOR, Arc::new(extractor)))
    });
    add(registry, QUERY_EXTRACTOR, |arguments| {
        let extractor =
            QueryAccessTokenExtractor::new(&string_or(arguments, 0, "parameter", "access_token"));
        Ok(extractor_value(QUERY_EXTRACTOR, Arc::new(extractor)))
    });
    add(registry, BODY_EXTRACTOR, |arguments| {
        let extractor =
            FormEncodedBodyExtractor::new(&string_or(arguments, 0, "parameter", "access_token"));
        Ok(extractor_value(BODY_EXTRACTOR, Arc::new(extractor)))
    });
    add(registry, CHAIN_EXTRACTOR, |arguments| {
        let extractors = iterable(arguments, CHAIN_EXTRACTOR, 0, "accessTokenExtractors")?
            .values()?
            .iter()
            .map(|value| {
                extractor_of(value).ok_or_else(|| {
                    type_error(
                        CHAIN_EXTRACTOR,
                        0,
                        "accessTokenExtractors",
                        EXTRACTOR_INTERFACE,
                        value,
                    )
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(extractor_value(
            CHAIN_EXTRACTOR,
            Arc::new(ChainAccessTokenExtractor::new(extractors)),
        ))
    });
    add(registry, ACCESS_TOKEN_AUTHENTICATOR, |arguments| {
        let class = ACCESS_TOKEN_AUTHENTICATOR;
        let handler = required(
            arguments,
            class,
            0,
            "accessTokenHandler",
            HANDLER_INTERFACE,
            handler_of,
        )?;
        let extractor = required(
            arguments,
            class,
            1,
            "accessTokenExtractor",
            EXTRACTOR_INTERFACE,
            extractor_of,
        )?;
        let provider = optional(
            arguments,
            class,
            2,
            "userProvider",
            USER_PROVIDER_INTERFACE,
            user_provider_of,
        )?;
        let success = optional(
            arguments,
            class,
            3,
            "successHandler",
            SUCCESS_HANDLER_INTERFACE,
            success_handler_of,
        )?;
        let failure = optional(
            arguments,
            class,
            4,
            "failureHandler",
            FAILURE_HANDLER_INTERFACE,
            failure_handler_of,
        )?;
        let realm = string(arguments, 5, "realm");
        let constraint = optional(
            arguments,
            class,
            7,
            "senderConstraint",
            SENDER_CONSTRAINT_INTERFACE,
            sender_constraint_of,
        )?;
        Ok(authenticator(&arc(AccessTokenAuthenticator::new(
            handler,
            extractor,
            provider,
            success,
            failure,
            realm.as_deref(),
        )
        .with_resource_metadata_uri(string(arguments, 6, "resourceMetadataUri").as_deref())
        .with_sender_constraint(constraint))))
    });
    #[cfg(feature = "http-client")]
    cas::register_classes(registry);
    #[cfg(feature = "oidc")]
    super::oidc::register_classes(registry);
}

/// The CAS 2.0 token handler (feature `http-client`).
#[cfg(feature = "http-client")]
mod cas {
    use std::sync::Arc;

    use symfony_dependency_injection::class_metadata::ClassRegistry;
    use symfony_http_client::dependency_injection::services::HttpClientObject;
    use symfony_http_foundation::request_stack_object::RequestStackObject;
    use symfony_http_kernel::services::argument;
    use symfony_security_http::access_token::cas::cas2_handler::Cas2Handler;

    use super::super::{add, string, type_error};
    use super::handler_value;

    const CAS2_HANDLER: &str = "Symfony\\Component\\Security\\Http\\AccessToken\\Cas\\Cas2Handler";

    pub(super) fn register_classes(registry: &mut ClassRegistry) {
        // `new Cas2Handler($requestStack, $validationUrl, $prefix,
        // $client)`.
        add(registry, CAS2_HANDLER, |arguments| {
            let stack = argument(arguments, 0, "requestStack");
            let stack = RequestStackObject::stack(&stack).ok_or_else(|| {
                type_error(
                    CAS2_HANDLER,
                    0,
                    "requestStack",
                    "Symfony\\Component\\HttpFoundation\\RequestStack",
                    &stack,
                )
            })?;
            let client = argument(arguments, 3, "client");
            // Without a client PHP makes one with `HttpClient::create()`;
            // the `cas` factory always passes its `http_client` service.
            let client = HttpClientObject::of(&client).ok_or_else(|| {
                type_error(
                    CAS2_HANDLER,
                    3,
                    "client",
                    "?Symfony\\Contracts\\HttpClient\\HttpClientInterface",
                    &client,
                )
            })?;
            let handler = Cas2Handler::new(
                stack,
                &string(arguments, 1, "validationUrl").unwrap_or_default(),
                &string(arguments, 2, "prefix").unwrap_or_else(|| "cas".to_owned()),
                Arc::new(client),
            );
            Ok(handler_value(CAS2_HANDLER, Arc::new(handler)))
        });
    }
}
