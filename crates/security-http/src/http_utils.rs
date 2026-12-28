//! Port of Symfony\Component\Security\Http\HttpUtils.php: helpers for
//! paths and routes in redirects, sub-requests and path checks.
//!
//! The URL generator and matcher are the [`UrlGenerator`] and
//! [`UrlMatcher`] traits: a routing `UrlGeneratorInterface` behind a
//! mutex is one; the container's router implements both.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http HttpUtils.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::url::parse_url;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, url};
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request::{Content, Create, Request};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_routing::exception::{Class as RoutingClass, Error as RoutingError};
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;
use symfony_routing::url_generator::{ReferenceType, UrlGeneratorInterface};

use crate::security_request_attributes::SecurityRequestAttributes;

/// `UrlGeneratorInterface`, as `HttpUtils` uses it.
pub trait UrlGenerator: Send + Sync {
    /// `generate($name, $parameters, $referenceType)`.
    ///
    /// # Errors
    ///
    /// The routing exception of a route that cannot be generated.
    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<PhpString, RoutingError>;

    /// `getContext()->getBaseUrl()`.
    fn context_base_url(&self) -> PhpString;

    /// `getContext()->setBaseUrl($baseUrl)`.
    fn set_context_base_url(&self, base_url: &[u8]);

    /// `$urlGenerator instanceof RouterInterface`: the router, if it is one.
    /// `checkRequestPath()` knows the aliases of a route from a router only.
    fn as_router(&self) -> Option<&dyn RouterInterface> {
        None
    }
}

/// `RouterInterface`, as `HttpUtils` uses it.
pub trait RouterInterface: Send + Sync {
    /// `generate($name, $parameters)`, with strict requirements on while it
    /// runs when the generator is a `ConfigurableRequirementsInterface`: a
    /// parameter that doesn't match the requirements of the route should
    /// fail the check instead of logging an error.
    ///
    /// # Errors
    ///
    /// The routing exception of a route that cannot be generated.
    fn generate_strictly(
        &self,
        name: &[u8],
        parameters: PhpArray,
    ) -> Result<PhpString, RoutingError>;

    /// `getContext()->getParameter($name)`.
    fn context_parameter(&self, name: &[u8]) -> Option<Value>;

    /// `getRouteCollection()`, given to `read`.
    ///
    /// # Errors
    ///
    /// What loading the routes throws.
    fn with_route_collection(
        &self,
        read: &mut dyn FnMut(&RouteCollection),
    ) -> Result<(), Throwable>;
}

impl<G: UrlGeneratorInterface + Send> UrlGenerator for Mutex<G> {
    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<PhpString, RoutingError> {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .generate(name, parameters, reference_type)
    }

    fn context_base_url(&self) -> PhpString {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .context()
            .base_url()
            .clone()
    }

    fn set_context_base_url(&self, base_url: &[u8]) {
        let mut generator = self.lock().unwrap_or_else(PoisonError::into_inner);
        let mut context = generator.context().clone();
        context.set_base_url(base_url);
        generator.set_context(context);
    }
}

/// `UrlMatcherInterface|RequestMatcherInterface`, as `HttpUtils` uses it.
pub trait UrlMatcher: Send + Sync {
    /// `getContext()->getScheme()`.
    fn context_scheme(&self) -> PhpString;

    /// `matchRequest($request)`; `None` for a matcher that is not a
    /// `RequestMatcherInterface`.
    fn match_request(&self, request: &mut Request) -> Option<Result<PhpArray, Throwable>>;

    /// `match($pathinfo)`.
    ///
    /// # Errors
    ///
    /// `ResourceNotFoundException`, `MethodNotAllowedException`, or what
    /// the matcher throws.
    fn match_path(&self, pathinfo: &[u8]) -> Result<PhpArray, Throwable>;
}

/// `class HttpUtils`.
#[derive(Default)]
pub struct HttpUtils {
    url_generator: Option<Arc<dyn UrlGenerator>>,
    url_matcher: Option<Arc<dyn UrlMatcher>>,
    domain_regexp: Option<String>,
    secure_domain_regexp: Option<String>,
}

fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

fn routing(e: RoutingError) -> Throwable {
    Arc::new(e)
}

/// `preg_match($pattern, $subject, $matches)`: the whole match; `None`
/// for no match, and for PHP's `false` (a pattern that does not compile
/// or a subject it cannot read), which the callers read as no match too.
fn preg_match(pattern: &[u8], subject: &[u8]) -> Option<Vec<u8>> {
    let regex = Pcre::new(pattern).ok()?;
    let groups = regex.captures_from(subject, 0).ok()??;
    let (start, end) = groups.first().copied().flatten()?;
    Some(subject[start..end].to_vec())
}

/// `sprintf($format, $value)` for a domain pattern: `%s` is the value and
/// `%%` a percent sign.
fn sprintf(format: &str, value: &[u8]) -> Vec<u8> {
    let bytes = format.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() + value.len());
    let mut i = 0;
    while i < bytes.len() {
        match (bytes[i], bytes.get(i + 1)) {
            (b'%', Some(b's')) => {
                out.extend_from_slice(value);
                i += 2;
            }
            (b'%', Some(b'%')) => {
                out.push(b'%');
                i += 2;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// The host ends at the first `/`, `\`, `?` or `#`, as in browsers. A `\`
/// right after the host fails the check, because other URL parsers don't end
/// the host there.
const HOST_PATTERN: &[u8] = b"#^https?:[/\\\\]{2,}+[^/\\\\?\\#]*+\\\\?#i";

/// The server parameter that keeps the trusted header set of a sub-request.
const TRUSTED_HEADER_SET: &str = "SYMFONY_SUB_REQUEST_TRUSTED_HEADER_SET";

impl HttpUtils {
    /// `new HttpUtils($urlGenerator, $urlMatcher, $domainRegexp,
    /// $secureDomainRegexp)`: the regexps are `sprintf()` formats that get
    /// the request's quoted HTTP host, for redirections to other hosts.
    pub fn new(
        url_generator: Option<Arc<dyn UrlGenerator>>,
        url_matcher: Option<Arc<dyn UrlMatcher>>,
        domain_regexp: Option<&str>,
        secure_domain_regexp: Option<&str>,
    ) -> Self {
        Self {
            url_generator,
            url_matcher,
            domain_regexp: domain_regexp.map(str::to_owned),
            secure_domain_regexp: secure_domain_regexp.map(str::to_owned),
        }
    }

    /// Whether the path leaves for a host that `regexp` refuses.
    fn foreign_host(request: &mut Request, regexp: &str, path: &[u8]) -> Result<bool, Throwable> {
        let Some(host) = preg_match(HOST_PATTERN, path) else {
            return Ok(false);
        };
        let http_host = request.get_http_host().map_err(boxed)?;
        let pattern = sprintf(
            regexp,
            &php2rs_compatibility_tools::regex::preg_quote(http_host.as_bytes(), None),
        );
        Ok(preg_match(&pattern, &host).is_none())
    }

    /// `createRedirectResponse($request, $path, $status)`: a redirect to
    /// a path, an absolute URL or a route name (302 by default).
    ///
    /// # Errors
    ///
    /// What generating the URI throws.
    pub fn create_redirect_response(
        &self,
        request: &mut Request,
        path: &[u8],
        status: i64,
    ) -> Result<RedirectResponse, Throwable> {
        let mut path = path.to_vec();
        if let Some(regexp) = &self.secure_domain_regexp
            && self
                .url_matcher
                .as_ref()
                .is_some_and(|matcher| matcher.context_scheme().as_bytes() == b"https")
            && Self::foreign_host(request, regexp, &path)?
        {
            path = b"/".to_vec();
        }
        if let Some(regexp) = &self.domain_regexp
            && Self::foreign_host(request, regexp, &path)?
        {
            path = b"/".to_vec();
        }

        let uri = self.generate_uri(request, &path)?;
        RedirectResponse::new(uri, status, Vec::<(&str, &str)>::new()).map_err(boxed)
    }

    /// `createRequest($request, $path)`: a `GET` request for a path, an
    /// absolute URL or a route name, with the request's cookies, server
    /// parameters, session, security attributes, `_format` and locale.
    ///
    /// # Errors
    ///
    /// What generating the URI or creating the request throws.
    pub fn create_request(&self, request: &mut Request, path: &[u8]) -> Result<Request, Throwable> {
        let server = request.server().all().clone();
        let trusted_header_set = server
            .get(&TRUSTED_HEADER_SET.into())
            .filter(|set| !set.is_null())
            .cloned();

        let trusted_proxies = Request::get_trusted_proxies();
        if !trusted_proxies.is_empty() {
            Request::set_trusted_proxies(
                Vec::<PhpString>::new(),
                Request::get_trusted_header_set(),
            )
            .map_err(boxed)?;
        }
        request.server_mut().remove(TRUSTED_HEADER_SET);

        // Trusted proxies are disabled above, so getBaseUrl() now returns only the
        // webserver-derived portion of the base URL (e.g. an Apache "Alias /myapp …"
        // sub-directory install). That portion must remain in the generated sub-request
        // URI so it can re-detect its own base URL from SCRIPT_NAME/REQUEST_URI; only
        // the trusted-proxy prefix is dropped from the URL generator's context here,
        // otherwise it would be doubled once the sub-request is processed.
        let created = (|| {
            let mut reset = None;
            if let Some(generator) = &self.url_generator {
                let context_base_url = generator.context_base_url();
                let real_base_url = request.get_base_url().map_err(boxed)?;
                if context_base_url != real_base_url {
                    generator.set_context_base_url(real_base_url.as_bytes());
                    reset = Some(context_base_url);
                }
            }

            let created = self.generate_uri(request, path).and_then(|uri| {
                Request::create_with(
                    uri.as_bytes(),
                    Create {
                        method: Some(PhpString::from("get")),
                        cookies: request.cookies().all().clone(),
                        server: server.clone(),
                        // an empty content keeps the sub-request from reading the body of the main request from php://input
                        content: Content::String(PhpString::from("")),
                        ..Create::default()
                    },
                )
                .map_err(boxed)
            });

            if let (Some(base_url), Some(generator)) = (reset, &self.url_generator) {
                generator.set_context_base_url(base_url.as_bytes());
            }
            created
        })();

        if !trusted_proxies.is_empty() {
            Request::set_trusted_proxies(trusted_proxies, Request::get_trusted_header_set())
                .map_err(boxed)?;
        }
        if let Some(set) = trusted_header_set {
            request.server_mut().set(TRUSTED_HEADER_SET, set);
        }
        let mut new_request = created?;

        new_request.share_session(request);

        for attribute in [
            SecurityRequestAttributes::AUTHENTICATION_ERROR,
            SecurityRequestAttributes::ACCESS_DENIED_ERROR,
            SecurityRequestAttributes::LAST_USERNAME,
            "_format",
        ] {
            if request.attributes().has(attribute) {
                let value = request.attributes().get(attribute, Value::Null);
                new_request.attributes_mut().set(attribute, value);
            }
        }
        if request.get_default_locale() != request.get_locale() {
            new_request.set_locale(request.get_locale());
        }

        Ok(new_request)
    }

    /// `checkRequestPath($request, $path)`: whether the request is at the
    /// path, or matches the route name (or one of its aliases).
    ///
    /// # Errors
    ///
    /// What the URL matcher throws, other than "not found" and "method not
    /// allowed".
    pub fn check_request_path(
        &self,
        request: &mut Request,
        path: &[u8],
    ) -> Result<bool, Throwable> {
        if path.first() != Some(&b'/') {
            // Shortcut if request has already been matched before
            if request.attributes().has("_route") {
                let route = request.attributes().get("_route", Value::Null);
                if route.identical(&Value::String(PhpString::from(path))) {
                    return Ok(true);
                }
                let parameters = match request
                    .attributes()
                    .get("_route_params", Value::Array(PhpArray::new()))
                {
                    Value::Array(parameters) => parameters,
                    _ => PhpArray::new(),
                };
                return self.targets_matched_route(request, path, &route, parameters);
            }

            let Some(url_matcher) = &self.url_matcher else {
                return Err(PhpException::new(
                    PhpClass::Error,
                    "Call to a member function match() on null",
                )
                .throwable());
            };
            // matching a request is more powerful than matching a URL path + context, so try that first
            let result = if let Some(result) = url_matcher.match_request(request) {
                result
            } else {
                let pathinfo = request.get_path_info().map_err(boxed)?;
                url_matcher.match_path(pathinfo.as_bytes())
            };
            let parameters = match result {
                Ok(parameters) => parameters,
                Err(e) => {
                    return match e.downcast_ref::<RoutingError>() {
                        Some(error)
                            if matches!(
                                error.class(),
                                RoutingClass::MethodNotAllowed | RoutingClass::ResourceNotFound
                            ) =>
                        {
                            Ok(false)
                        }
                        _ => Err(e),
                    };
                }
            };

            let Some(route) = parameters.get(&"_route".into()) else {
                return Ok(false);
            };
            if route.is_null() {
                return Ok(false);
            }
            if route.identical(&Value::String(PhpString::from(path))) {
                return Ok(true);
            }
            let route = route.clone();
            return self.targets_matched_route(request, path, &route, parameters);
        }

        let path_info = request.get_path_info().map_err(boxed)?;
        Ok(path == url::rawurldecode(path_info.as_bytes()))
    }

    /// `generateUri($request, $path)`: a path for the request's host, an
    /// absolute URL as it is, or the absolute URL of a route name (with the
    /// request's scalar and stringable attributes as parameters, without
    /// the query string).
    ///
    /// # Errors
    ///
    /// A `LogicException` for a route name without a URL generator, or what
    /// the generator throws.
    pub fn generate_uri(&self, request: &mut Request, path: &[u8]) -> Result<PhpString, Throwable> {
        let url = parse_url(path);

        if path.is_empty()
            || url
                .as_ref()
                .is_some_and(|url| url.scheme.is_some() && url.host.is_some())
        {
            return Ok(PhpString::from(path));
        }

        if path.first() == Some(&b'/') {
            return request.get_uri_for_path(path).map_err(boxed);
        }

        let Some(generator) = &self.url_generator else {
            return Err(PhpException::new(
                PhpClass::LogicException,
                "You must provide a UrlGeneratorInterface instance to be able to use routes.",
            )
            .throwable());
        };

        // only scalars and stringables can fill path variables, the query string is removed below
        let mut parameters = PhpArray::new();
        for (key, value) in request.attributes().all().iter() {
            match value {
                Value::Object(object) => {
                    if let Some(string) = object.to_php_string() {
                        parameters.insert(key.clone(), Value::String(string));
                    }
                }
                Value::Array(_) => {}
                other => {
                    parameters.insert(key.clone(), other.clone());
                }
            }
        }

        let url = generator
            .generate(path, parameters, ReferenceType::AbsoluteUrl)
            .map_err(routing)?;

        // unnecessary query string parameters must be removed from URL
        // (ie. query parameters that are presents in $attributes)
        // fortunately, they all are, so we have to remove entire query string
        let bytes = url.as_bytes();
        if let Some(position) = bytes.iter().position(|&c| c == b'?') {
            let fragment = parse_url(bytes).and_then(|url| url.fragment);
            let mut url = bytes[..position].to_vec();
            // fragment must be preserved
            if let Some(fragment) = fragment
                && !fragment.is_empty()
                && fragment != b"0"
            {
                url.push(b'#');
                url.extend_from_slice(&fragment);
            }
            return Ok(PhpString::from(url));
        }

        Ok(url)
    }

    /// `targetsMatchedRoute($request, $route, $matchedRoute,
    /// $parameters)`: whether the route name designates the route that
    /// matched the current request, which makes route aliases work, since
    /// matching a request always yields the canonical route name.
    fn targets_matched_route(
        &self,
        request: &mut Request,
        route: &[u8],
        matched_route: &Value,
        mut parameters: PhpArray,
    ) -> Result<bool, Throwable> {
        let Some(router) = self
            .url_generator
            .as_deref()
            .and_then(UrlGenerator::as_router)
        else {
            return Ok(false);
        };
        let Value::String(matched_route) = matched_route else {
            return Ok(false);
        };

        parameters.remove(&"_route".into());
        parameters.remove(&"_controller".into());
        let locale = parameters
            .get(&"_locale".into())
            .filter(|locale| !locale.is_null())
            .cloned();

        let Ok(url) = router.generate_strictly(route, parameters) else {
            return Ok(false);
        };

        let mut request_path = request.get_base_url().map_err(boxed)?.as_bytes().to_vec();
        request_path.extend_from_slice(request.get_path_info().map_err(boxed)?.as_bytes());
        if url.as_bytes() != request_path.as_slice() {
            return Ok(false);
        }

        // another route can have the same path, with other methods or conditions: generating a URL ignores them
        let locale = match locale.or_else(|| router.context_parameter(b"_locale")) {
            Some(Value::String(locale)) => locale,
            _ => PhpString::from(""),
        };
        let mut same = Ok(false);
        router.with_route_collection(&mut |routes| {
            same =
                get_route(routes, matched_route.as_bytes(), locale.as_bytes()).and_then(|target| {
                    let route = get_route(routes, route, locale.as_bytes())?;
                    Ok(target
                        .zip(route)
                        .is_some_and(|(target, route)| std::ptr::eq(target, route)))
                });
        })?;
        same.map_err(routing)
    }
}

/// `getRoute($routes, $name, $locale)`: the route that the URL generator uses
/// for the given name.
fn get_route<'a>(
    routes: &'a RouteCollection,
    name: &[u8],
    locale: &[u8],
) -> Result<Option<&'a Route>, RoutingError> {
    let mut locale = locale;
    while !locale.is_empty() {
        if let Some(route) = routes.get(&[name, b".", locale].concat())?
            && route
                .default_value(b"_canonical_route")
                .is_some_and(|canonical| canonical.identical(&Value::string(name)))
        {
            return Ok(Some(route));
        }
        let Some(end) = locale.iter().position(|&b| b == b'_') else {
            break;
        };
        locale = &locale[..end];
    }

    routes.get(name)
}
