//! Port of Symfony\Bundle\WebProfilerBundle\Controller\RouterController.php:
//! the router panel and its matching traces.
//!
//! The matcher is the PHP object the container gives (its `getContext()`
//! and, for a router, `getRouteCollection()`). Upstream asks a router for
//! its routes in the constructor; here they are asked for when the panel
//! is first rendered, because the container is still building services
//! when it calls the constructor. The collection is the router's own
//! object either way.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle Controller/RouterController.php

use std::fmt;
use std::sync::{Arc, OnceLock, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::{Content, Parameters, Request};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::RequestDataCollector;
use symfony_http_kernel::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};
use symfony_routing::request_context_object::RequestContextObject;
use symfony_routing::route_collection::RouteCollectionObject;
use symfony_routing::traceable_url_matcher::TraceableUrlMatcher;
use symfony_routing::url_matcher::ExpressionLanguageProvider;

use super::profiler_controller::{ProfilerService, TwigService, collector_value};

/// `RouterController::class`.
pub const CLASS: &str = "Symfony\\Bundle\\WebProfilerBundle\\Controller\\RouterController";

const ROUTER_INTERFACE: &str = "Symfony\\Component\\Routing\\RouterInterface";

/// `class RouterController`.
pub struct RouterController {
    profiler: Option<Arc<dyn ProfilerService>>,
    twig: Arc<dyn TwigService>,
    matcher: Option<Value>,
    routes: OnceLock<Option<Arc<RouteCollectionObject>>>,
    expression_language_providers: Providers,
}

/// What gives the expression language providers when the panel is
/// rendered (the container's lazy tagged iterator).
pub type Providers =
    Arc<dyn Fn() -> Result<Vec<ExpressionLanguageProvider>, Throwable> + Send + Sync>;

impl fmt::Debug for RouterController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RouterController")
            .field("matcher", &self.matcher)
            .finish_non_exhaustive()
    }
}

fn thrown(error: impl std::error::Error + Send + Sync + 'static) -> Throwable {
    Arc::new(error)
}

fn php_error(class: PhpClass, message: impl Into<String>) -> Throwable {
    PhpException::new(class, message.into()).throwable()
}

impl RouterController {
    /// `new RouterController($profiler, $twig, $matcher, $routes,
    /// $expressionLanguageProviders)`: `matcher` is a
    /// `UrlMatcherInterface` object, or null.
    pub fn new(
        profiler: Option<Arc<dyn ProfilerService>>,
        twig: Arc<dyn TwigService>,
        matcher: Option<Value>,
        routes: Option<Arc<RouteCollectionObject>>,
        expression_language_providers: Vec<ExpressionLanguageProvider>,
    ) -> Self {
        let set = OnceLock::new();
        if routes.is_some() {
            let _ = set.set(routes);
        }
        Self {
            profiler,
            twig,
            matcher: matcher.filter(|m| !m.is_null()),
            routes: set,
            expression_language_providers: Arc::new(move || {
                Ok(expression_language_providers.clone())
            }),
        }
    }

    /// The controller with providers that `providers` gives at each
    /// render (the container's iterator).
    #[must_use]
    pub fn with_lazy_providers(mut self, providers: Providers) -> Self {
        self.expression_language_providers = providers;
        self
    }

    /// `$this->routes ??= $this->matcher->getRouteCollection()` for a
    /// router.
    fn routes(&self) -> Result<Option<Arc<RouteCollectionObject>>, Throwable> {
        if let Some(routes) = self.routes.get() {
            return Ok(routes.clone());
        }
        let routes = match self.matcher.as_ref().and_then(Value::as_object) {
            Some(matcher) if matcher.instance_of(ROUTER_INTERFACE) => {
                match matcher.call_method("getRouteCollection", &[]) {
                    Some(Ok(collection)) => RouteCollectionObject::of(&collection),
                    Some(Err(e)) => return Err(Arc::new(e)),
                    None => None,
                }
            }
            _ => None,
        };
        Ok(self.routes.get_or_init(|| routes).clone())
    }

    /// `panelAction($token)`: the router panel of a profile.
    ///
    /// # Errors
    ///
    /// A `NotFoundHttpException` when the profiler is disabled; what the
    /// profiler, the matcher or Twig throws.
    pub fn panel_action(&self, token: &str) -> Result<Response, Throwable> {
        let Some(profiler) = &self.profiler else {
            return Err(Arc::new(HttpException::not_found(HttpArgs::message(
                "The profiler must be enabled.",
            ))));
        };
        profiler.disable();

        let headers = || {
            ResponseHeaderBag::new([("Content-Type", PhpString::from("text/html"))]).map_err(thrown)
        };
        let (Some(matcher), Some(routes)) = (&self.matcher, self.routes()?) else {
            return Response::new(
                Some(PhpString::from("The Router is not enabled.")),
                200,
                headers()?,
            )
            .map_err(thrown);
        };

        let profile = profiler.load_profile(token)?.ok_or_else(|| {
            php_error(
                PhpClass::Error,
                "Call to a member function getCollector() on null",
            )
        })?;
        let request = profile.get_collector("request")?;
        let router_collector = profile.get_collector("router")?;
        let method = profile.get_method().unwrap_or_default();
        let traces = {
            let collector = request.lock().unwrap_or_else(PoisonError::into_inner);
            let collector = collector
                .as_any()
                .downcast_ref::<RequestDataCollector>()
                .ok_or_else(|| {
                    php_error(
                        PhpClass::TypeError,
                        format!(
                            "{CLASS}::getTraces(): Argument #1 ($request) must be of type Symfony\\Component\\HttpKernel\\DataCollector\\RequestDataCollector"
                        ),
                    )
                })?;
            self.get_traces(matcher, &routes, collector, &method)?
        };

        let content = self
            .twig
            .render(
                "@WebProfiler/Router/panel.html.twig",
                php_array![
                    "request" => collector_value(request),
                    "router" => collector_value(router_collector),
                    "traces" => Value::Array(traces),
                ],
            )
            .map_err(|e| Arc::new(symfony_twig_bridge::service::thrown(&e)) as Throwable)?;
        Response::new(Some(PhpString::from(content)), 200, headers()?).map_err(thrown)
    }

    /// `getTraces($request, $method)`: the routing traces of the profiled
    /// request.
    fn get_traces(
        &self,
        matcher: &Value,
        routes: &RouteCollectionObject,
        request: &RequestDataCollector,
        method: &PhpString,
    ) -> Result<PhpArray, Throwable> {
        let mut trace_request = Request::new(Parameters {
            query: request.get_request_query().all().clone(),
            request: request.get_request_request().all().clone(),
            attributes: request.get_request_attributes().all().clone(),
            cookies: request.get_request_cookies().all().clone(),
            files: PhpArray::new(),
            server: request.get_request_server().all().clone(),
            content: Content::default(),
        })
        .map_err(thrown)?;

        let context = match matcher
            .as_object()
            .map(|m| m.call_method("getContext", &[]))
        {
            Some(Some(Ok(context))) => RequestContextObject::of(&context),
            Some(Some(Err(e))) => return Err(Arc::new(e)),
            _ => None,
        }
        .ok_or_else(|| {
            php_error(
                PhpClass::Error,
                format!(
                    "Call to undefined method {}::getContext()",
                    matcher.debug_type()
                ),
            )
        })?;
        // $context->setMethod($method): the matcher's own context changes
        let handle = context.handle();
        handle.with_mut(|context| {
            context.set_method(method.as_bytes());
        });
        let snapshot = handle.get();

        let mut traceable = TraceableUrlMatcher::new(routes.lock().clone(), snapshot);
        for provider in (self.expression_language_providers)()? {
            traceable.add_expression_language_provider(provider);
        }
        let traces = traceable
            .get_traces_for_request(&mut trace_request)
            .map_err(thrown)?;
        Ok(PhpArray::list(
            traces.iter().map(|trace| Value::Array(trace.to_array())),
        ))
    }
}
