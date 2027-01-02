//! Port of Symfony\Bridge\Twig\ErrorRenderer\TwigErrorRenderer.php.
//!
//! Renders custom Twig HTML error pages in non-debug mode, else falls
//! back to the `HtmlErrorRenderer`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge ErrorRenderer/TwigErrorRenderer.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_error_handler::error_renderer::ErrorRendererInterface;
use symfony_error_handler::error_renderer::html_error_renderer::{Debug, HtmlErrorRenderer};
use symfony_error_handler::{Error, FlattenException, Throwable};
use symfony_http_foundation::request_stack::RequestStack;

use crate::service::EnvironmentObject;

/// `TwigErrorRenderer::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\ErrorRenderer\\TwigErrorRenderer";

/// `TwigErrorRenderer`.
pub struct TwigErrorRenderer {
    twig: Arc<EnvironmentObject>,
    fallback_error_renderer: Arc<dyn ErrorRendererInterface + Send + Sync>,
    debug: Debug,
}

impl std::fmt::Debug for TwigErrorRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TwigErrorRenderer")
            .field("twig", &self.twig)
            .field("debug", &self.debug)
            .finish_non_exhaustive()
    }
}

impl TwigErrorRenderer {
    /// `new TwigErrorRenderer($twig, $fallbackErrorRenderer, $debug)`:
    /// a new `HtmlErrorRenderer` when `fallback_error_renderer` is `None`.
    pub fn new(
        twig: Arc<EnvironmentObject>,
        fallback_error_renderer: Option<Arc<dyn ErrorRendererInterface + Send + Sync>>,
        debug: Debug,
    ) -> Self {
        Self {
            twig,
            fallback_error_renderer: fallback_error_renderer
                .unwrap_or_else(|| Arc::new(HtmlErrorRenderer::new(Debug::Bool(false)))),
            debug,
        }
    }

    /// `TwigErrorRenderer::isDebug($requestStack, $debug)`: `$debug`, and
    /// with a current request, also its `showException` attribute
    /// (`true` when not set).
    pub fn is_debug(request_stack: RequestStack, debug: bool) -> Debug {
        HtmlErrorRenderer::is_debug_for(request_stack, debug)
    }

    fn debug(&self) -> Result<bool, Error> {
        match &self.debug {
            Debug::Bool(debug) => Ok(*debug),
            Debug::Callable(debug) => debug(),
        }
    }

    /// `findTemplate($statusCode)`.
    fn find_template(&self, status_code: i64) -> Result<Option<String>, Error> {
        let templates = [
            format!("@Twig/Exception/error{status_code}.html.twig"),
            "@Twig/Exception/error.html.twig".to_owned(),
        ];
        let found = self.twig.with_environment(|environment| {
            let loader = environment.loader();
            Ok(templates.into_iter().find(|template| {
                loader
                    .as_ref()
                    .is_some_and(|l| l.exists(template.as_bytes()))
            }))
        })?;
        Ok(found)
    }
}

impl ErrorRendererInterface for TwigErrorRenderer {
    fn render(&self, exception: &dyn Throwable) -> Result<FlattenException, Error> {
        let charset = self
            .twig
            .with_environment(|environment| Ok(environment.charset_string()))?;
        let mut headers = PhpArray::new();
        headers.insert(
            "Content-Type",
            Value::from(PhpString::from(
                [b"text/html; charset=".as_slice(), charset.as_bytes()].concat(),
            )),
        );
        let mut flatten_exception =
            FlattenException::create_from_throwable(exception, None, headers);
        if self.debug()? {
            return self.fallback_error_renderer.render(exception);
        }
        let Some(template) = self.find_template(flatten_exception.get_status_code())? else {
            return self.fallback_error_renderer.render(exception);
        };
        let mut context = PhpArray::new();
        context.insert("exception", Value::new_object(flatten_exception.clone()));
        context.insert(
            "status_code",
            Value::from(flatten_exception.get_status_code()),
        );
        context.insert(
            "status_text",
            Value::from(flatten_exception.get_status_text().clone()),
        );
        let page = self.twig.render(template.as_bytes(), context)?;
        flatten_exception.set_as_string(Some(PhpString::from(page)));
        Ok(flatten_exception)
    }
}
