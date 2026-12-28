//! Port of Symfony\Bundle\SecurityBundle\Controller\OidcLoginBackChannelLogoutController.php:
//! receives
//! the logout tokens that an OIDC provider pushes to an `oidc_login` firewall and
//! records that the sessions they name have ended.
//!
//! The request comes from the provider and not from a browser: it carries no
//! session, no cookie and no CSRF token, and nothing of it is trusted until the
//! token it carries is verified
//! (<https://openid.net/specs/openid-connect-backchannel-1_0.html>, Section 2.6).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Controller/OidcLoginBackChannelLogoutController.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Value, php_array};
use psr_container::ContainerInterface;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::json_response::JsonResponse;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_http::oidc::OidcBackChannelLogout;

use super::{boxed, not_found};
use crate::services::object::ServiceObject;

/// `OidcLoginBackChannelLogoutController::class`.
pub const CLASS: &str =
    "Symfony\\Bundle\\SecurityBundle\\Controller\\OidcLoginBackChannelLogoutController";

/// The one parameter of the request, Back-Channel Logout 1.0, Section 2.5.
const PARAMETER: &str = "logout_token";

/// Section 2.8: no response is cached, whatever it answers.
const HEADERS: [(&str, &str); 2] = [
    ("Cache-Control", "no-cache, no-store"),
    ("Pragma", "no-cache"),
];

/// `final class OidcLoginBackChannelLogoutController`.
#[derive(Clone)]
pub struct OidcLoginBackChannelLogoutController {
    back_channel_logouts: Arc<dyn ContainerInterface>,
}

impl std::fmt::Debug for OidcLoginBackChannelLogoutController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OidcLoginBackChannelLogoutController")
            .finish_non_exhaustive()
    }
}

impl OidcLoginBackChannelLogoutController {
    /// `new OidcLoginBackChannelLogoutController($backChannelLogouts)`: the
    /// `OidcBackChannelLogout` services, by firewall name.
    pub fn new(back_channel_logouts: Arc<dyn ContainerInterface>) -> Self {
        Self {
            back_channel_logouts,
        }
    }

    /// `__invoke($request, $firewallName)`.
    ///
    /// # Errors
    ///
    /// A 404 exception when the logout is not enabled for the firewall; what
    /// the container or the logout throws, except an authentication
    /// exception.
    pub fn invoke(
        &self,
        request: &RequestHandle,
        firewall_name: &str,
    ) -> Result<Response, Throwable> {
        if !self.back_channel_logouts.has(firewall_name.as_bytes()) {
            return Err(not_found(format!(
                "Back-channel logout is not enabled for the \"{firewall_name}\" firewall."
            )));
        }

        let logout_token = request.with(|r| {
            r.request()
                .all()
                .get(&Key::from(PARAMETER))
                .and_then(|token| match token {
                    Value::String(token) if !token.as_bytes().is_empty() => {
                        Some(token.to_string_lossy().into_owned())
                    }
                    _ => None,
                })
        });
        let Some(logout_token) = logout_token else {
            return error(&format!(
                "The request carries no \"{PARAMETER}\" parameter."
            ));
        };

        let value = self
            .back_channel_logouts
            .get(firewall_name.as_bytes())
            .map_err(|e| boxed(Error::php("RuntimeException", e.to_string())))?;
        match log_out(&value, &logout_token) {
            Ok(()) => {}
            // Section 2.8: an invalid logout request is answered with a 400
            Err(e) if e.is_authentication_exception() => return error(&e.message),
            Err(e) => return Err(boxed(e)),
        }

        // Section 2.8: a successful logout is answered with a 200
        Response::new(
            Some(""),
            Response::HTTP_OK,
            ResponseHeaderBag::new(HEADERS).map_err(boxed)?,
        )
        .map_err(boxed)
    }
}

/// `$logout->logout($logoutToken)`: of the component's service, or of
/// another object that has the method.
fn log_out(logout: &Value, logout_token: &str) -> Result<(), Error> {
    if let Some(logout) = ServiceObject::<OidcBackChannelLogout>::of(logout) {
        return logout.logout(logout_token);
    }
    match logout
        .as_object()
        .and_then(|object| object.call_method("logout", &[Value::from(logout_token)]))
    {
        Some(Ok(_)) => Ok(()),
        Some(Err(thrown)) => Err(Error::thrown(thrown)),
        None => Err(Error::php(
            "Error",
            format!("Call to undefined method {}::logout()", logout.debug_type()),
        )),
    }
}

/// `error($description)`: Section 2.8, with the error parameters of RFC 6749,
/// Section 5.2.
fn error(description: &str) -> Result<Response, Throwable> {
    JsonResponse::new(
        Value::Array(php_array![
            "error" => "invalid_request",
            "error_description" => description,
        ]),
        Response::HTTP_BAD_REQUEST,
        HEADERS,
        false,
    )
    .map(Response::from)
    .map_err(boxed)
}
