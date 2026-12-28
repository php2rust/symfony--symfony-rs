//! `FormRenderer::renderCsrfToken()` with and without a CSRF token
//! manager.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_rustfony_form::form_renderer::FormRenderer;
use symfony_security_csrf::{CsrfToken, CsrfTokenManager, CsrfTokenManagerInterface, Namespace};

use crate::common::assert_exception;
use crate::fixtures::dummy_form_renderer_engine::DummyFormRendererEngine;

#[test]
fn render_csrf_token_without_manager_throws() {
    let renderer = FormRenderer::new(DummyFormRendererEngine::default());

    assert_exception(
        "Symfony\\Component\\Form\\Exception\\BadMethodCallException",
        renderer.render_csrf_token("form"),
    );
}

#[test]
fn render_csrf_token_gives_the_managers_token_value() {
    let manager = Arc::new(CsrfTokenManager::new(
        None,
        None,
        Namespace::String(String::new()),
    ));
    let renderer = FormRenderer::with_csrf_token_manager(
        DummyFormRendererEngine::default(),
        Some(manager.clone()),
    );

    let value = renderer.render_csrf_token("form");

    let valid = value
        .as_deref()
        .map(|value| manager.is_token_valid(&CsrfToken::new("form", Some(value))));
    assert!(matches!(valid, Ok(Ok(true))), "{value:?}");
}
