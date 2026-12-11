//! Port of Tests/FormRendererTest.php.
//!
//! Upstream: symfony/form Tests/FormRendererTest.php

use php_value::{PhpArray, Value};
use symfony_form::form_renderer::FormRenderer;
use symfony_form::form_view::FormView;

use crate::common::assert_exception;
use crate::fixtures::dummy_form_renderer_engine::DummyFormRendererEngine;

#[test]
fn testHumanize() {
    let renderer = FormRenderer::new(DummyFormRendererEngine::default());

    assert_eq!("Is active", renderer.humanize("is_active"));
    assert_eq!("Is active", renderer.humanize("isActive"));
}

#[test]
fn testRenderARenderedField() {
    let form_view = FormView::new(None);
    form_view.set_var("name", Value::from("foo"));
    form_view.set_rendered();

    let renderer = FormRenderer::new(DummyFormRendererEngine::default());
    let result = renderer.search_and_render_block(&form_view, "row", PhpArray::new());
    let Err(error) = &result else {
        panic!("expected an exception, got {result:?}");
    };
    assert_eq!(
        "Field \"foo\" has already been rendered, save the result of previous render call to a variable and output that instead.",
        error.message
    );
    assert_exception("BadMethodCallException", result);
}
