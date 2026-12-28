//! Port of Symfony\Bundle\WebProfilerBundle\Controller\ExceptionPanelController.php:
//! the stack trace and the stylesheet of the exception panel.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle Controller/ExceptionPanelController.php

use std::fmt;
use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::PhpString;
use symfony_error_handler::error_renderer::html_error_renderer::HtmlErrorRenderer;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::ExceptionDataCollector;
use symfony_http_kernel::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};

use super::profiler_controller::ProfilerService;

/// `ExceptionPanelController::class`.
pub const CLASS: &str = "Symfony\\Bundle\\WebProfilerBundle\\Controller\\ExceptionPanelController";

/// `class ExceptionPanelController`.
pub struct ExceptionPanelController {
    error_renderer: Arc<HtmlErrorRenderer>,
    profiler: Option<Arc<dyn ProfilerService>>,
}

impl fmt::Debug for ExceptionPanelController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExceptionPanelController")
            .field("profiler", &self.profiler.is_some())
            .finish_non_exhaustive()
    }
}

fn response(content: PhpString, content_type: &str) -> Result<Response, Throwable> {
    let headers = ResponseHeaderBag::new([("Content-Type", PhpString::from(content_type))])
        .map_err(|e| Arc::new(e) as Throwable)?;
    Response::new(Some(content), 200, headers).map_err(|e| Arc::new(e) as Throwable)
}

impl ExceptionPanelController {
    /// `new ExceptionPanelController($errorRenderer, $profiler)`.
    pub fn new(
        error_renderer: Arc<HtmlErrorRenderer>,
        profiler: Option<Arc<dyn ProfilerService>>,
    ) -> Self {
        Self {
            error_renderer,
            profiler,
        }
    }

    /// `body($token)`: the stack trace of the profile's exception.
    ///
    /// # Errors
    ///
    /// A `NotFoundHttpException` when the profiler is disabled; an `Error`
    /// when the profile or its exception collector is missing (PHP calls
    /// a method on null); what the profiler or the renderer throws.
    pub fn body(&self, token: &str) -> Result<Response, Throwable> {
        let Some(profiler) = &self.profiler else {
            return Err(Arc::new(HttpException::not_found(HttpArgs::message(
                "The profiler must be enabled.",
            ))));
        };
        let profile = profiler.load_profile(token)?.ok_or_else(|| {
            PhpException::new(
                PhpClass::Error,
                "Call to a member function getCollector() on null",
            )
            .throwable()
        })?;
        let collector = profile.get_collector("exception")?;
        let collector = collector.lock().unwrap_or_else(PoisonError::into_inner);
        let exception = collector
            .as_any()
            .downcast_ref::<ExceptionDataCollector>()
            .and_then(ExceptionDataCollector::get_exception)
            .ok_or_else(|| {
                PhpException::new(
                    PhpClass::TypeError,
                    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\HtmlErrorRenderer::getBody(): Argument #1 ($exception) must be of type Symfony\\Component\\ErrorHandler\\Exception\\FlattenException, null given",
                )
                .throwable()
            })?;
        let body = self
            .error_renderer
            .get_body(exception)
            .map_err(Throwable::from)?;
        response(body, "text/html")
    }

    /// `stylesheet()`: the exception page's stylesheet.
    ///
    /// # Errors
    ///
    /// What the response throws (none for these headers).
    pub fn stylesheet(&self) -> Result<Response, Throwable> {
        response(self.error_renderer.get_stylesheet(), "text/css")
    }

    /// `javascript()`: the exception panel's JavaScript.
    ///
    /// # Errors
    ///
    /// What the response throws (none for these headers).
    pub fn javascript(&self) -> Result<Response, Throwable> {
        response(self.error_renderer.get_java_script(), "text/javascript")
    }
}
