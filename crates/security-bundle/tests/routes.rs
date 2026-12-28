//! What the tests of URLs share: a router's generator and matcher, and a
//! CSRF token manager with one token.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use symfony_http_kernel::exception::Throwable;
use symfony_routing::request_context::RequestContext;
use symfony_routing::route_collection::RouteCollection;
use symfony_routing::url_generator::UrlGenerator as RoutingUrlGenerator;
use symfony_routing::url_matcher::UrlMatcher;
use symfony_security_bundle::data_collector::LinkMatcher;
use symfony_security_csrf::{CsrfToken, CsrfTokenManagerInterface, Error};
use symfony_security_http::http_utils::UrlGenerator;

/// `new UrlGenerator($routes, $context)`.
pub fn generator(routes: &RouteCollection, context: &RequestContext) -> Arc<dyn UrlGenerator> {
    Arc::new(Mutex::new(RoutingUrlGenerator::new(
        routes.clone(),
        context.clone(),
        None,
        None,
    )))
}

/// `new UrlMatcher($routes, $context)`.
pub struct Matcher(Mutex<UrlMatcher>);

impl Matcher {
    pub fn new(routes: &RouteCollection, context: &RequestContext) -> Arc<Self> {
        Arc::new(Self(Mutex::new(UrlMatcher::new(
            routes.clone(),
            context.clone(),
        ))))
    }
}

impl LinkMatcher for Matcher {
    fn get_context(&self) -> RequestContext {
        self.0.lock().unwrap().context().clone()
    }

    fn set_context(&self, context: RequestContext) {
        self.0.lock().unwrap().set_context(context);
    }

    fn match_path(&self, path_info: &[u8]) -> Result<bool, Throwable> {
        Ok(self.0.lock().unwrap().match_path(path_info).is_ok())
    }
}

/// `$this->createMock(CsrfTokenManagerInterface::class)`: `getToken()`
/// gives the token `T0K3N`, and its calls are kept.
#[derive(Debug, Default)]
pub struct TokenManager {
    pub calls: Mutex<Vec<String>>,
}

impl CsrfTokenManagerInterface for TokenManager {
    fn get_token(&self, token_id: &str) -> Result<CsrfToken, Error> {
        self.calls.lock().unwrap().push(token_id.to_owned());
        Ok(CsrfToken::new(token_id, Some("T0K3N")))
    }

    fn refresh_token(&self, token_id: &str) -> Result<CsrfToken, Error> {
        self.get_token(token_id)
    }

    fn remove_token(&self, _: &str) -> Result<Option<String>, Error> {
        Ok(None)
    }

    fn is_token_valid(&self, _: &CsrfToken) -> Result<bool, Error> {
        Ok(false)
    }
}
