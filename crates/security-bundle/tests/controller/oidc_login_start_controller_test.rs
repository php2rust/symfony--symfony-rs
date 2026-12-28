//! Port of `Tests/Controller/OidcLoginStartControllerTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/Controller/OidcLoginStartControllerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Handle;
use php2rs_rustfony_security_bundle::controller::OidcLoginStartController;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_http::entry_point::{AuthenticationEntryPointInterface, EntryPointObject};

use super::{assert_not_found, header, locator};

const NO_HEADERS: [(&str, &str); 0] = [];

/// The entry point that answers with a redirect, and the request it got.
#[derive(Default)]
struct Authenticator {
    request: Mutex<Option<RequestHandle>>,
}

impl AuthenticationEntryPointInterface for Authenticator {
    fn start(&self, request: &RequestHandle, _: Option<&Error>) -> Result<Response, Throwable> {
        *self.request.lock().unwrap() = Some(request.clone());
        Ok(
            RedirectResponse::new("https://provider.example.com/authorize", 302, NO_HEADERS)
                .unwrap()
                .into(),
        )
    }
}

#[test]
fn testDelegatesToTheFirewallAuthenticator() {
    let authenticator = Arc::new(Authenticator::default());
    let controller = OidcLoginStartController::new(locator(vec![(
        "main",
        EntryPointObject::value(
            "Authenticator",
            Vec::new(),
            Arc::clone(&authenticator) as Arc<dyn AuthenticationEntryPointInterface>,
        ),
    )]));
    let request = Handle::new(Request::default());

    let response = controller.invoke(&request, "main").unwrap();
    assert_eq!(
        Some("https://provider.example.com/authorize"),
        header(&response, "Location").as_deref()
    );
    assert!(request.same(authenticator.request.lock().unwrap().as_ref().unwrap()));
}

#[test]
fn testThrowsNotFoundForAnUnknownFirewall() {
    let controller = OidcLoginStartController::new(locator(Vec::new()));

    assert_not_found(
        controller.invoke(&Handle::new(Request::default()), "main"),
        "No \"oidc_login\" authenticator is registered for the \"main\" firewall.",
    );
}
