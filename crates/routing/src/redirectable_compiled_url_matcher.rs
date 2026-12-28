//! Port of Symfony\Component\Routing\Matcher\RedirectableCompiledUrlMatcher.php:
//! a `CompiledUrlMatcher` whose redirects go to `RedirectController`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Matcher/RedirectableCompiledUrlMatcher.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use symfony_http_foundation::request::Request;

use crate::compiled_url_matcher::{CompiledRoutes, CompiledUrlMatcher};
use crate::exception::Error;
use crate::redirectable_url_matcher::RedirectableUrlMatcherInterface;
use crate::request_context::RequestContext;
use crate::router::RouterMatcher;

/// `Symfony\Component\Routing\Matcher\RedirectableCompiledUrlMatcher`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Matcher\\RedirectableCompiledUrlMatcher";

/// `RedirectController::urlRedirectAction`, the controller of a redirect.
pub const URL_REDIRECT_ACTION: &str =
    "Symfony\\Component\\Routing\\Controller\\RedirectController::urlRedirectAction";

/// The `redirect()` of [`RedirectableCompiledUrlMatcher`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Redirector;

impl RedirectableUrlMatcherInterface for Redirector {
    /// `redirect()` with a default `RequestContext`'s ports: the matcher
    /// calls [`Self::redirect_in`] with its own context.
    fn redirect(
        &self,
        path: &[u8],
        route: &PhpString,
        scheme: Option<&[u8]>,
    ) -> Result<PhpArray, Error> {
        self.redirect_in(path, route, scheme, &RequestContext::default())
    }

    fn redirect_in(
        &self,
        path: &[u8],
        route: &PhpString,
        scheme: Option<&[u8]>,
        context: &RequestContext,
    ) -> Result<PhpArray, Error> {
        Ok(php_array![
            "_controller" => URL_REDIRECT_ACTION,
            "path" => Value::string(keep_on_host(path)),
            "permanent" => true,
            "scheme" => scheme.map_or(Value::Null, |s| Value::string(s.to_vec())),
            "httpPort" => context.http_port(),
            "httpsPort" => context.https_port(),
            "_route" => Value::String(route.clone()),
            "_route_mapping" => PhpArray::new(),
        ])
    }
}

/// A leading "//" or "/\\", even with tabs or newlines in between, would
/// make the redirection point to another host: the second slash is encoded.
fn keep_on_host(path: &[u8]) -> Vec<u8> {
    let at = path
        .iter()
        .skip(1)
        .position(|b| !matches!(b, b'\t' | b'\n' | b'\r'))
        .map(|at| at + 1);
    let encoded: &[u8] = match at.map(|at| path[at]) {
        Some(b'/') if path[0] == b'/' => b"%2F",
        Some(b'\\') if path[0] == b'/' => b"%5C",
        _ => return path.to_vec(),
    };
    let at = at.unwrap_or_default();
    [&path[..at], encoded, &path[at + 1..]].concat()
}

/// `RedirectableCompiledUrlMatcher`.
#[derive(Debug)]
pub struct RedirectableCompiledUrlMatcher(CompiledUrlMatcher<Redirector>);

impl RedirectableCompiledUrlMatcher {
    /// `new RedirectableCompiledUrlMatcher($compiledRoutes, $context)`.
    pub fn new(compiled_routes: CompiledRoutes, context: RequestContext) -> Self {
        Self(CompiledUrlMatcher::redirectable(
            compiled_routes,
            context,
            Redirector,
        ))
    }

    /// `redirect($path, $route, $scheme)` in the matcher's context.
    pub fn redirect(
        &self,
        path: &[u8],
        route: &PhpString,
        scheme: Option<&[u8]>,
    ) -> Result<PhpArray, Error> {
        Redirector.redirect_in(path, route, scheme, self.0.context())
    }
}

impl std::ops::Deref for RedirectableCompiledUrlMatcher {
    type Target = CompiledUrlMatcher<Redirector>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for RedirectableCompiledUrlMatcher {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl RouterMatcher for RedirectableCompiledUrlMatcher {
    fn class(&self) -> &str {
        CLASS
    }

    fn match_path(&self, pathinfo: &[u8]) -> Option<Result<PhpArray, Error>> {
        Some(self.0.match_path(pathinfo))
    }

    fn match_request(&self, request: &mut Request) -> Option<Result<PhpArray, Error>> {
        Some(self.0.match_request(request))
    }

    fn set_context(&mut self, context: RequestContext) {
        self.0.set_context(context);
    }
}
