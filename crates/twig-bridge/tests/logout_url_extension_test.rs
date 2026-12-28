//! Port of Tests/Extension/LogoutUrlExtensionTest.php. The templates are
//! compiled by build.rs (`tests/fixtures/callables/templates.json`).
//!
//! Upstream: symfony/twig-bridge Tests/Extension/LogoutUrlExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc"
)]

use std::rc::Rc;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_security_csrf::{CsrfToken, CsrfTokenManagerInterface, Error};
use symfony_security_http::logout::LogoutUrlGenerator;
use symfony_twig_bridge::extension::LogoutUrlExtension;

use crate::callables::environment;

/// `$this->createStub(CsrfTokenManagerInterface::class)` with this token.
#[derive(Debug)]
struct TokenManager(&'static str);

impl CsrfTokenManagerInterface for TokenManager {
    fn get_token(&self, _token_id: &str) -> Result<CsrfToken, Error> {
        Ok(CsrfToken::new("logout", Some(self.0)))
    }

    fn refresh_token(&self, token_id: &str) -> Result<CsrfToken, Error> {
        self.get_token(token_id)
    }

    fn remove_token(&self, _token_id: &str) -> Result<Option<String>, Error> {
        Ok(None)
    }

    fn is_token_valid(&self, _token: &CsrfToken) -> Result<bool, Error> {
        Ok(false)
    }
}

/// `render($template, $csrfFieldAttr, $token)`.
fn render(template: &str, csrf_field_attr: &[(&str, &str)], token: &'static str) -> String {
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(Request::create("/").unwrap()));

    let generator = LogoutUrlGenerator::new(Some(request_stack), None, None);
    generator.register_listener(
        "main",
        "/logout",
        Some("logout"),
        Some("_csrf_token"),
        Some(Arc::new(TokenManager(token))),
        None,
    );
    generator.register_listener("admin", "/admin/logout", None, None, None, None);
    generator.register_listener("escaped", "/log\"out&", None, None, None, None);
    generator.set_current_firewall(Some("main"), None);

    let mut attributes = PhpArray::new();
    for (name, value) in csrf_field_attr {
        attributes.insert(*name, Value::from(*value));
    }
    let twig = environment(Rc::new(
        LogoutUrlExtension::new(Arc::new(generator)).with_csrf_field_attr(attributes),
    ));

    String::from_utf8(twig.render(template.as_bytes(), PhpArray::new()).unwrap()).unwrap()
}

#[test]
fn testLogoutButtonRendersTheLogoutForm() {
    // {{ logout_button() }}
    assert_eq!(
        r#"<form method="post" action="/logout"><input type="hidden" name="_csrf_token" value="T0K3N"><button type="submit">Log out</button></form>"#,
        render("logout_LogoutButtonRendersTheLogoutForm_0", &[], "T0K3N")
    );
}

#[test]
fn testLogoutButtonRendersTheFormOfTheGivenFirewall() {
    // {{ logout_button("Sign out", "admin") }}
    assert_eq!(
        r#"<form method="post" action="/admin/logout"><button type="submit">Sign out</button></form>"#,
        render(
            "logout_LogoutButtonRendersTheFormOfTheGivenFirewall_0",
            &[],
            "T0K3N"
        )
    );
}

#[test]
fn testLogoutButtonAddsTheCsrfFieldAttributesToTheCsrfFieldOnly() {
    // {{ logout_button() }}
    assert_eq!(
        r#"<form method="post" action="/logout"><input type="hidden" name="_csrf_token" value="T0K3N" data-controller="csrf-protection"><button type="submit">Log out</button></form>"#,
        render(
            "logout_LogoutButtonAddsTheCsrfFieldAttributesToTheCsrfFieldOnly_0",
            &[("data-controller", "csrf-protection")],
            "T0K3N"
        )
    );
    // {{ logout_button(key: "admin") }}
    assert_eq!(
        r#"<form method="post" action="/admin/logout"><button type="submit">Log out</button></form>"#,
        render(
            "logout_LogoutButtonAddsTheCsrfFieldAttributesToTheCsrfFieldOnly_1",
            &[("data-controller", "csrf-protection")],
            "T0K3N"
        )
    );
}

#[test]
fn testLogoutButtonRendersTheAttributesOfTheButtonAndOfTheForm() {
    // {{ logout_button("Sign out", "admin", {class: "link", "data-turbo": "false", hidden: false}, {class: "inline", action: "/elsewhere"}) }}
    assert_eq!(
        r#"<form method="post" action="/admin/logout" class="inline"><button type="submit" class="link" data-turbo="false">Sign out</button></form>"#,
        render(
            "logout_LogoutButtonRendersTheAttributesOfTheButtonAndOfTheForm_0",
            &[],
            "T0K3N"
        )
    );
    // {{ logout_button(attr: {class: "link", disabled: true}, form_attr: {class: "inline"}, key: "admin") }}
    assert_eq!(
        r#"<form method="post" action="/admin/logout" class="inline"><button type="submit" class="link" disabled="disabled">Log out</button></form>"#,
        render(
            "logout_LogoutButtonRendersTheAttributesOfTheButtonAndOfTheForm_1",
            &[],
            "T0K3N"
        )
    );
}

#[test]
fn testLogoutButtonEscapesWhatItRenders() {
    // {{ logout_button("<b>Bye</b>", "escaped", {title: '"><script>'}) }}
    assert_eq!(
        r#"<form method="post" action="/log&quot;out&amp;"><button type="submit" title="&quot;&gt;&lt;script&gt;">&lt;b&gt;Bye&lt;/b&gt;</button></form>"#,
        render("logout_LogoutButtonEscapesWhatItRenders_0", &[], "T0K3N")
    );
    // {{ logout_button() }}
    assert_eq!(
        r#"<form method="post" action="/logout"><input type="hidden" name="_csrf_token" value="&lt;&quot;&gt;"><button type="submit">Log out</button></form>"#,
        render("logout_LogoutButtonEscapesWhatItRenders_1", &[], "<\">")
    );
}

#[test]
fn testLogoutButtonRendersAMarkupLabelAsIs() {
    // {% set label %}<i class="icon"></i> Log out{% endset %}{{ logout_button(label, "admin") }}
    assert_eq!(
        r#"<form method="post" action="/admin/logout"><button type="submit"><i class="icon"></i> Log out</button></form>"#,
        render("logout_LogoutButtonRendersAMarkupLabelAsIs_0", &[], "T0K3N")
    );
}
