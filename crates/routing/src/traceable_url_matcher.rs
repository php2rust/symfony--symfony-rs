//! Port of Symfony\Component\Routing\Matcher\TraceableUrlMatcher.php: a
//! [`UrlMatcher`] that records, for each route it tries, why the route
//! does or does not match.
//!
//! Upstream's `matchCollection()` is the parent's with an `addTrace()`
//! call at each decision. The parent's loop here takes the traces in its
//! state ([`State::traces`]): the matching is the same, and the traces are
//! [`Trace`] values with the constants [`ROUTE_DOES_NOT_MATCH`],
//! [`ROUTE_ALMOST_MATCHES`] and [`ROUTE_MATCHES`]. The matcher is not a
//! `RedirectableUrlMatcherInterface`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Matcher/TraceableUrlMatcher.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;

use crate::exception::Error;
use crate::request_context::RequestContext;
use crate::route_collection::RouteCollection;
use crate::url_matcher::{ExpressionLanguageProvider, State, UrlMatcher};
pub use crate::url_matcher::{ROUTE_ALMOST_MATCHES, ROUTE_DOES_NOT_MATCH, ROUTE_MATCHES, Trace};

const EXCEPTION_INTERFACE: &str = "Symfony\\Component\\Routing\\Exception\\ExceptionInterface";

/// `TraceableUrlMatcher`.
#[derive(Debug)]
pub struct TraceableUrlMatcher {
    matcher: UrlMatcher,
}

impl TraceableUrlMatcher {
    /// `new TraceableUrlMatcher($routes, $context)`.
    pub fn new(routes: RouteCollection, context: RequestContext) -> Self {
        Self {
            matcher: UrlMatcher::new(routes, context),
        }
    }

    /// The `UrlMatcher` it extends.
    pub fn matcher(&self) -> &UrlMatcher {
        &self.matcher
    }

    /// `getContext()`.
    pub fn context(&self) -> &RequestContext {
        self.matcher.context()
    }

    /// `setContext($context)`.
    pub fn set_context(&mut self, context: RequestContext) {
        self.matcher.set_context(context);
    }

    /// `addExpressionLanguageProvider($provider)`.
    pub fn add_expression_language_provider(&mut self, provider: ExpressionLanguageProvider) {
        self.matcher.add_expression_language_provider(provider);
    }

    /// `match($pathinfo)`.
    pub fn match_path(&self, pathinfo: &[u8]) -> Result<PhpArray, Error> {
        self.matcher.match_path(pathinfo)
    }

    /// `matchRequest($request)`.
    pub fn match_request(&self, request: &mut Request) -> Result<PhpArray, Error> {
        self.matcher.match_request(request)
    }

    /// `getTraces($pathinfo)`: the traces of `match($pathinfo)`; a routing
    /// exception (`ExceptionInterface`) is caught, any other is thrown.
    pub fn get_traces(&self, pathinfo: &[u8]) -> Result<Vec<Trace>, Error> {
        self.traces_in(pathinfo, None)
    }

    /// `getTracesForRequest($request)`: the traces of the request's path
    /// info, matched in the matcher's context; route conditions see the
    /// request as `request`.
    pub fn get_traces_for_request(&self, request: &mut Request) -> Result<Vec<Trace>, Error> {
        let pathinfo = request.get_path_info()?;
        self.traces_in(
            pathinfo.as_bytes(),
            Some(RequestHandle::new(request.clone())),
        )
    }

    fn traces_in(
        &self,
        pathinfo: &[u8],
        request: Option<RequestHandle>,
    ) -> Result<Vec<Trace>, Error> {
        let mut state = State {
            traces: Some(Vec::new()),
            request,
            ..State::default()
        };
        match self
            .matcher
            .match_in(pathinfo, self.matcher.context(), &mut state, false)
        {
            Err(e) if !e.is_a(EXCEPTION_INTERFACE) => Err(e),
            _ => Ok(state.traces.unwrap_or_default()),
        }
    }
}
