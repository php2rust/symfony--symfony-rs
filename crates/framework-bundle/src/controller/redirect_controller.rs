//! Port of Symfony\Bundle\FrameworkBundle\Controller\RedirectController.php:
//! redirects to a route or to a path or URL, as configured in the route's
//! parameters (`__invoke()`). The URL generator is a PHP value (the
//! `router` service), whose `generate()` is called by name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Controller/RedirectController.php

use php_value::compare::loose_equals;
use php_value::url::parse_url;
use php_value::{Key, PhpArray, PhpString, Value};
use symfony_dependency_injection::service_object::call_method;
use symfony_http_foundation::header_utils::parse_query;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::exception::{HttpArgs, HttpException};

use super::abstract_controller::{Error, Result};

/// `RedirectController::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Controller\\RedirectController";

/// `UrlGeneratorInterface::ABSOLUTE_URL`.
const ABSOLUTE_URL: i64 = 0;

/// `$ignoreAttributes` (`bool|array`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IgnoreAttributes {
    /// `false`: keep the route attributes; `true`: keep none.
    All(bool),
    /// The attributes to leave out.
    Names(Vec<PhpString>),
}

impl Default for IgnoreAttributes {
    fn default() -> Self {
        Self::All(false)
    }
}

impl IgnoreAttributes {
    /// `$p['ignoreAttributes'] ?? false`: an array is a list of names;
    /// anything else is a bool.
    pub(super) fn of(value: Option<&Value>) -> Self {
        match value {
            Some(Value::Array(names)) => {
                Self::Names(names.values().filter_map(Value::to_php_string).collect())
            }
            Some(value) => Self::All(value.is_truthy()),
            None => Self::All(false),
        }
    }
}

/// `RedirectController`.
#[derive(Debug, Clone, Default)]
pub struct RedirectController {
    router: Option<Value>,
    http_port: Option<i64>,
    https_port: Option<i64>,
}

/// `new HttpException($permanent ? 410 : 404)`.
fn gone_or_not_found(permanent: bool) -> Error {
    Error::Http(HttpException::new(
        if permanent { 410 } else { 404 },
        HttpArgs::default(),
    ))
}

/// The status of a redirect.
#[expect(clippy::fn_params_excessive_bools, reason = "upstream's two flags")]
const fn status_code(permanent: bool, keep_request_method: bool) -> i64 {
    match (keep_request_method, permanent) {
        (true, true) => 308,
        (true, false) => 307,
        (false, true) => 301,
        (false, false) => 302,
    }
}

/// `array_merge($a, $b)`: integer keys renumbered, string keys of `b`
/// replace those of `a`.
fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut merged = PhpArray::new();
    for (key, value) in a.iter().chain(b.iter()) {
        match key {
            Key::Int(_) => {
                // A list built here always has a next index.
                let _ = merged.push(value.clone());
            }
            Key::Str(_) => merged.insert(key.clone(), value.clone()),
        }
    }
    merged
}

/// A route parameter as `bool` (`$p[$name] ?? false`, coerced).
fn flag(parameters: &PhpArray, name: &str) -> bool {
    parameters
        .get(&Key::from(name))
        .is_some_and(Value::is_truthy)
}

/// A route parameter as `?int` (`$p[$name] ?? null`, coerced).
fn port(parameters: &PhpArray, name: &str) -> Option<i64> {
    match parameters.get(&Key::from(name)) {
        None | Some(Value::Null) => None,
        Some(value) => Some(php_value::ops::to_int(value)),
    }
}

/// A route parameter as a string, for messages.
fn text(value: Option<&Value>) -> String {
    value
        .and_then(Value::to_php_string)
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

#[expect(clippy::similar_names, reason = "upstream's httpPort and httpsPort")]
impl RedirectController {
    /// `new RedirectController($router, $httpPort, $httpsPort)`.
    #[must_use]
    pub const fn new(
        router: Option<Value>,
        http_port: Option<i64>,
        https_port: Option<i64>,
    ) -> Self {
        Self {
            router,
            http_port,
            https_port,
        }
    }

    /// `redirectAction($request, $route, $permanent, $ignoreAttributes,
    /// $keepRequestMethod, $keepQueryParams)`: a redirect to the route,
    /// with the current route's parameters unless they are ignored.
    ///
    /// # Errors
    ///
    /// An `HttpException` (410 when permanent, else 404) for an empty
    /// route; what the router throws.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "mirrors the upstream PHP signature's bool parameters"
    )]
    pub fn redirect_action(
        &self,
        request: &RequestHandle,
        route: &str,
        permanent: bool,
        ignore_attributes: &IgnoreAttributes,
        keep_request_method: bool,
        keep_query_params: bool,
    ) -> Result<RedirectResponse> {
        if route.is_empty() {
            return Err(gone_or_not_found(permanent));
        }

        let mut attributes = PhpArray::new();
        if matches!(
            ignore_attributes,
            IgnoreAttributes::All(false) | IgnoreAttributes::Names(_)
        ) {
            attributes = request.with(|request| {
                match request.attributes().get("_route_params", Value::Null) {
                    Value::Array(attributes) => attributes,
                    _ => PhpArray::new(),
                }
            });

            if keep_query_params {
                let query = request.with(|request| {
                    match request.server().get("QUERY_STRING", Value::Null) {
                        query if query.is_truthy() => {
                            parse_query(&query.to_php_string().unwrap_or_default(), false, b"&")
                        }
                        _ => Ok(request.query().all().clone()),
                    }
                })?;
                attributes = array_merge(&query, &attributes);
            }

            for name in [
                "route",
                "permanent",
                "ignoreAttributes",
                "keepRequestMethod",
                "keepQueryParams",
            ] {
                attributes.remove(&Key::from(name));
            }
            if let IgnoreAttributes::Names(names) = ignore_attributes
                && !names.is_empty()
            {
                for name in names {
                    attributes.remove(&Key::from_bytes(name.as_bytes()));
                }
            }
        }

        let status_code = status_code(permanent, keep_request_method);

        let router = self.router.clone().unwrap_or(Value::Null);
        let url = call_method(
            &router,
            "generate",
            &[
                Value::String(PhpString::from(route)),
                Value::Array(attributes),
                Value::Int(ABSOLUTE_URL),
            ],
        )?;
        Ok(RedirectResponse::new(
            url.to_php_string().unwrap_or_default(),
            status_code,
            Vec::<(&str, &str)>::new(),
        )?)
    }

    /// `urlRedirectAction($request, $path, $permanent, $scheme, $httpPort,
    /// $httpsPort, $keepRequestMethod)`: a redirect to a URL, or to a path
    /// of this host (with the request's query string, and the port of the
    /// scheme when it is not the default one).
    ///
    /// # Errors
    ///
    /// An `HttpException` (410 when permanent, else 404) for an empty
    /// path; what reading the request throws.
    #[expect(
        clippy::too_many_arguments,
        clippy::fn_params_excessive_bools,
        reason = "mirrors the upstream PHP signature"
    )]
    pub fn url_redirect_action(
        &self,
        request: &RequestHandle,
        path: &str,
        permanent: bool,
        scheme: Option<&str>,
        http_port: Option<i64>,
        https_port: Option<i64>,
        keep_request_method: bool,
    ) -> Result<RedirectResponse> {
        if path.is_empty() {
            return Err(gone_or_not_found(permanent));
        }

        let status_code = status_code(permanent, keep_request_method);

        let request_scheme =
            request.with_mut(symfony_http_foundation::request::Request::get_scheme)?;
        let scheme = scheme.unwrap_or(request_scheme);

        let path = if path.starts_with("//") {
            format!("{scheme}:{path}")
        } else {
            path.to_owned()
        };

        // redirect if the path is a full URL
        if parse_url(path.as_bytes())
            .and_then(|url| url.scheme)
            .is_some_and(|scheme| Value::String(PhpString::from(scheme)).is_truthy())
        {
            return Ok(RedirectResponse::new(
                path,
                status_code,
                Vec::<(&str, &str)>::new(),
            )?);
        }

        let server_query =
            request.with(|request| request.server().get("QUERY_STRING", Value::Null));
        let qs = if server_query.is_truthy() {
            server_query.to_php_string()
        } else {
            request.with(symfony_http_foundation::request::Request::get_query_string)?
        };
        let mut qs: Vec<u8> = match qs {
            Some(qs) if Value::String(qs.clone()).is_truthy() => {
                let separator = if path.contains('?') { b'&' } else { b'?' };
                [&[separator][..], qs.as_bytes()].concat()
            }
            other => other.map_or_else(Vec::new, |qs| qs.as_bytes().to_vec()),
        };

        let mut port = String::new();
        let port_of = |port: Option<i64>, configured: Option<i64>, own: &str| -> Result<Value> {
            if let Some(port) = port {
                return Ok(Value::Int(port));
            }
            if request_scheme == own {
                Ok(request.with_mut(symfony_http_foundation::request::Request::get_port)?)
            } else {
                Ok(configured.map_or(Value::Null, Value::Int))
            }
        };
        if scheme == "http" {
            let http_port = port_of(http_port, self.http_port, "http")?;
            if !http_port.is_null() && !loose_equals(&Value::Int(80), &http_port) {
                port = format!(":{}", text(Some(&http_port)));
            }
        } else if scheme == "https" {
            let https_port = port_of(https_port, self.https_port, "https")?;
            if !https_port.is_null() && !loose_equals(&Value::Int(443), &https_port) {
                port = format!(":{}", text(Some(&https_port)));
            }
        }

        let (host, base_url) = request.with_mut(|request| {
            Ok::<_, symfony_http_foundation::exception::Error>((
                request.get_host()?,
                request.get_base_url()?,
            ))
        })?;
        let mut url = format!("{scheme}://").into_bytes();
        url.extend_from_slice(host.as_bytes());
        url.extend_from_slice(port.as_bytes());
        url.extend_from_slice(base_url.as_bytes());
        url.extend_from_slice(path.as_bytes());
        url.append(&mut qs);

        Ok(RedirectResponse::new(
            PhpString::from(url),
            status_code,
            Vec::<(&str, &str)>::new(),
        )?)
    }

    /// `__invoke($request)`: the redirect that the route parameters
    /// (`_route_params`) configure.
    ///
    /// # Errors
    ///
    /// `\RuntimeException` for both or neither of `path` and `route`; see
    /// [`Self::redirect_action`] and [`Self::url_redirect_action`].
    pub fn invoke(&self, request: &RequestHandle) -> Result<RedirectResponse> {
        let (p, route_name) = request.with(|request| {
            let attributes = request.attributes();
            let p = match attributes.get("_route_params", Value::Array(PhpArray::new())) {
                Value::Array(p) => p,
                _ => PhpArray::new(),
            };
            (p, attributes.get("_route", Value::Null))
        });

        if let Some(route) = p.get(&Key::from("route")) {
            if let Some(path) = p.get(&Key::from("path")) {
                return Err(Error::Runtime(format!(
                    "Ambiguous redirection settings, use the \"path\" or \"route\" parameter, not both: \"{}\" and \"{}\" found respectively in \"{}\" routing configuration.",
                    text(Some(path)),
                    text(Some(route)),
                    text(Some(&route_name))
                )));
            }

            return self.redirect_action(
                request,
                &text(Some(route)),
                flag(&p, "permanent"),
                &IgnoreAttributes::of(p.get(&Key::from("ignoreAttributes"))),
                flag(&p, "keepRequestMethod"),
                flag(&p, "keepQueryParams"),
            );
        }

        if let Some(path) = p.get(&Key::from("path")) {
            let scheme = match p.get(&Key::from("scheme")) {
                None | Some(Value::Null) => None,
                Some(scheme) => Some(text(Some(scheme))),
            };
            return self.url_redirect_action(
                request,
                &text(Some(path)),
                flag(&p, "permanent"),
                scheme.as_deref(),
                port(&p, "httpPort"),
                port(&p, "httpsPort"),
                flag(&p, "keepRequestMethod"),
            );
        }

        Err(Error::Runtime(format!(
            "The parameter \"path\" or \"route\" is required to configure the redirect action in \"{}\" routing configuration.",
            text(Some(&route_name))
        )))
    }
}
