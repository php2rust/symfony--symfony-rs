//! Port of Symfony\Component\Security\Http\Authorization\InsufficientScopeAccessDeniedHandler.php:
//! answers the RFC 6750 section 3.1 `insufficient_scope` challenge when access
//! was denied for a missing `OAuth2` scope.
//!
//! Access denials that no `OAuth2` scope took part in are handed to the handler
//! the application configured, or left to the regular handling when it
//! configured none, so that a firewall mixing scopes with roles keeps
//! answering the latter the way the application asked for.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authorization/InsufficientScopeAccessDeniedHandler.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authorization::voter::voter_interface::{ACCESS_DENIED, Vote};
use symfony_security_core::exception::Class;

use super::AccessDeniedHandlerInterface;
use super::bearer_header::{challenge_header, resource_metadata};
use super::oauth2_scope_voter::{REQUIRED_SCOPES, required_scopes_of, strings, unique};
use crate::access_token::{Challenge, SenderConstraintInterface};

/// `InsufficientScopeAccessDeniedHandler::class`.
pub const INSUFFICIENT_SCOPE_ACCESS_DENIED_HANDLER: &str =
    "Symfony\\Component\\Security\\Http\\Authorization\\InsufficientScopeAccessDeniedHandler";

/// The description RFC 6750 section 3.1 gives for the `insufficient_scope`
/// error code.
const ERROR_DESCRIPTION: &str =
    "The request requires higher privileges than provided by the access token.";

/// `class InsufficientScopeAccessDeniedHandler implements
/// AccessDeniedHandlerInterface`.
#[derive(Default)]
pub struct InsufficientScopeAccessDeniedHandler {
    realm: Option<String>,
    inner: Option<Arc<dyn AccessDeniedHandlerInterface>>,
    resource_metadata_uri: Option<String>,
    sender_constraint: Option<Arc<dyn SenderConstraintInterface>>,
}

fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

/// `getDeniedScopes($votes)`: the scopes the denying `OAuth2` votes list, down
/// to the checks a denying expression or closure made, for a denial whose
/// attributes require none.
fn get_denied_scopes(votes: &[Vote]) -> Vec<String> {
    let mut scopes = Vec::new();
    for vote in votes.iter().filter(|vote| vote.result == ACCESS_DENIED) {
        if let Some(Value::Array(required)) = vote.extra_data.get(&Key::from(REQUIRED_SCOPES)) {
            scopes.extend(strings(required));
        }
        scopes.extend(get_denied_scopes(&vote.nested_votes));
    }
    scopes
}

impl InsufficientScopeAccessDeniedHandler {
    /// `new InsufficientScopeAccessDeniedHandler($realm, $inner,
    /// $resourceMetadataUri, $senderConstraint)`.
    pub fn new(
        realm: Option<&str>,
        inner: Option<Arc<dyn AccessDeniedHandlerInterface>>,
        resource_metadata_uri: Option<&str>,
        sender_constraint: Option<Arc<dyn SenderConstraintInterface>>,
    ) -> Self {
        Self {
            realm: realm.map(str::to_owned),
            inner,
            resource_metadata_uri: resource_metadata_uri.map(str::to_owned),
            sender_constraint,
        }
    }

    /// `getAuthenticateHeader($request, $scopes)`. RFC 9728 section 5.1 does
    /// not restrict `resource_metadata` to a 401, and a client denied for a
    /// missing scope is the one that most needs to find the authorization
    /// server again.
    fn get_authenticate_header(
        &self,
        request: &RequestHandle,
        scopes: Vec<String>,
    ) -> Result<PhpString, Throwable> {
        // a denial is no failure of the proof of possession, so the
        // constraint answers it with its scheme and with nothing else;
        // "insufficient_scope" describes the token, which is a valid one
        let challenge = Challenge::of(self.sender_constraint.as_deref(), None);
        let data = [
            ("realm", self.realm.as_deref().map(PhpString::from)),
            ("error", Some(PhpString::from("insufficient_scope"))),
            (
                "error_description",
                Some(PhpString::from(ERROR_DESCRIPTION)),
            ),
            ("scope", Some(PhpString::from(unique(scopes).join(" ")))),
            (
                "resource_metadata",
                resource_metadata(request, self.resource_metadata_uri.as_deref()).map_err(boxed)?,
            ),
        ];

        Ok(challenge_header(&challenge.scheme, &data, &PhpArray::new()))
    }
}

impl AccessDeniedHandlerInterface for InsufficientScopeAccessDeniedHandler {
    fn handle(
        &self,
        request: &RequestHandle,
        access_denied_exception: &Error,
    ) -> Result<Option<Response>, Throwable> {
        let mut scopes = Vec::new();
        if let Class::AccessDenied(denied) = &access_denied_exception.class {
            scopes.extend(
                denied
                    .attributes
                    .iter()
                    .filter_map(required_scopes_of)
                    .flatten(),
            );
            if scopes.is_empty()
                && let Some(decision) = &denied.access_decision
            {
                scopes = get_denied_scopes(&decision.votes);
            }
        }

        if scopes.is_empty() {
            return match &self.inner {
                Some(inner) => inner.handle(request, access_denied_exception),
                None => Ok(None),
            };
        }

        let header = self.get_authenticate_header(request, scopes)?;
        let headers = ResponseHeaderBag::new([
            ("Content-Type", "text/plain"),
            ("WWW-Authenticate", &*header.to_string_lossy()),
        ])
        .map_err(boxed)?;

        Response::new(Some(ERROR_DESCRIPTION), Response::HTTP_FORBIDDEN, headers)
            .map(Some)
            .map_err(boxed)
    }
}
