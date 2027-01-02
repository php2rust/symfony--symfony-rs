//! Port of Symfony\Component\Routing\Controller\RedirectController.php:
//! redirects to a route or to a path or URL, as configured in the route's
//! parameters (`__invoke()`). The URL generator is a PHP value (the
//! `router` service), whose `generate()` is called by name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Controller/RedirectController.php

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::url::parse_url;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::service_object::call_method;
use symfony_http_foundation::header_utils::parse_query;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request_stack::RequestHandle;

/// `RedirectController::class`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Controller\\RedirectController";

/// `RedirectController::class.'::urlRedirectAction'`.
pub const URL_REDIRECT_ACTION: &str =
    "Symfony\\Component\\Routing\\Controller\\RedirectController::urlRedirectAction";

/// `UrlGeneratorInterface::ABSOLUTE_URL`.
const ABSOLUTE_URL: i64 = 0;

/// `RouteNotFoundException::class`.
const ROUTE_NOT_FOUND: &str = "Symfony\\Component\\Routing\\Exception\\RouteNotFoundException";

/// `InvalidParameterException::class`.
const INVALID_PARAMETER: &str = "Symfony\\Component\\Routing\\Exception\\InvalidParameterException";

/// The namespace of the classes that implement routing's
/// `ExceptionInterface`.
const ROUTING_EXCEPTIONS: &str = "Symfony\\Component\\Routing\\Exception\\";

/// What a redirect throws.
#[derive(Debug)]
pub enum Error {
    /// `HttpKernel`'s `HttpException` with this status and no message.
    HttpStatus(i64),
    /// `HttpKernel`'s `HttpException` with this status, for what the router
    /// throws: its message, and itself as the previous exception.
    Http(i64, symfony_dependency_injection::Error),
    /// A `\RuntimeException`.
    Runtime(String),
    /// What the router throws.
    Router(symfony_dependency_injection::Error),
    /// What reading the request throws.
    HttpFoundation(symfony_http_foundation::exception::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::HttpStatus(_) => Ok(()),
            Self::Runtime(message) => f.write_str(message),
            Self::Http(_, error) | Self::Router(error) => f.write_str(&error.message()),
            Self::HttpFoundation(error) => f.write_str(&error.message().to_string_lossy()),
        }
    }
}

impl std::error::Error for Error {}

impl From<symfony_dependency_injection::Error> for Error {
    fn from(error: symfony_dependency_injection::Error) -> Self {
        Self::Router(error)
    }
}

impl From<symfony_http_foundation::exception::Error> for Error {
    fn from(error: symfony_http_foundation::exception::Error) -> Self {
        Self::HttpFoundation(error)
    }
}

/// What the actions return.
pub type Result<T> = std::result::Result<T, Error>;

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
    #[must_use]
    pub fn of(value: Option<&Value>) -> Self {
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
const fn gone_or_not_found(permanent: bool) -> Error {
    Error::HttpStatus(if permanent { 410 } else { 404 })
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

/// `array_diff_key($a, $b)`.
fn diff_key(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut kept = PhpArray::new();
    for (key, value) in a.iter().filter(|(key, _)| !b.contains_key(key)) {
        kept.insert(key.clone(), value.clone());
    }
    kept
}

/// `getUrlHost($url)`: the host of a generated URL, byte for byte.
///
/// `parse_url()` is not used because it replaces control characters, and
/// more bytes depending on the locale.
fn host_of(url: &PhpString) -> Option<Vec<u8>> {
    // `#^(?:[a-zA-Z][a-zA-Z0-9+.\-]*+:)?//([^/?\#\\]*+)#`
    let url = url.as_bytes();
    let rest = url.strip_prefix(b"//").or_else(|| {
        let is_scheme = |b: &&u8| b.is_ascii_alphanumeric() || b"+.-".contains(*b);
        let end = url.iter().take_while(is_scheme).count();
        let (scheme, rest) = url.split_at(end);
        scheme
            .first()
            .filter(|first| first.is_ascii_alphabetic())
            .and_then(|_| rest.strip_prefix(b"://"))
    })?;
    let end = rest.iter().take_while(|b| !b"/?#\\".contains(b)).count();
    // `/:[0-9]*+$/D`
    let host = &rest[..end];
    let port = host.iter().rev().take_while(|b| b.is_ascii_digit()).count();
    let without_port = host[..end - port].strip_suffix(b":");
    Some(without_port.unwrap_or(host).to_vec())
}

/// Other values that fit common route requirements, including valid IPv6
/// literals.
fn other_values(value: &[u8]) -> Vec<Vec<u8>> {
    let digit = |b: u8| if b == b'9' { b'0' } else { b + 1 };
    let swap_case = |b: &u8| match *b {
        b if b.is_ascii_digit() => digit(b),
        b if b.is_ascii_alphabetic() => b ^ 0x20,
        b => b,
    };
    let next = |b: &u8| match *b {
        b if b.is_ascii_digit() => digit(b),
        b'z' => b'a',
        b'Z' => b'A',
        b if b.is_ascii_alphabetic() => b + 1,
        b => b,
    };
    let mut values = Vec::new();
    if value.starts_with(b"[") && value.ends_with(b"]") {
        values.push(if value == b"[::1]" {
            b"[::2]".to_vec()
        } else {
            b"[::1]".to_vec()
        });
    }
    values.push(value.iter().map(swap_case).collect());
    values.push(value.iter().map(next).collect());
    values.push(value.repeat(2));
    values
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
        Some(value) => Some(php2rs_compatibility_tools::value::ops::to_int(value)),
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
    /// An [`Error::HttpStatus`] (410 when permanent, else 404) for an empty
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
        let mut query = PhpArray::new();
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
                query = request.with(|request| {
                    match request.server().get("QUERY_STRING", Value::Null) {
                        query if query.is_truthy() => {
                            parse_query(&query.to_php_string().unwrap_or_default(), false, b"&")
                        }
                        _ => Ok(request.query().all().clone()),
                    }
                })?;
                // keep the names the query string provides on its own, the parameters of the source route winning
                query = diff_key(&query, &attributes);
                attributes = array_merge(&query, &attributes);
            }

            // "_stateless" and "_firewall" are about the source route
            attributes.remove(&Key::from("_stateless"));
            attributes.remove(&Key::from("_firewall"));
            for name in [
                "route",
                "permanent",
                "ignoreAttributes",
                "keepRequestMethod",
                "keepQueryParams",
            ] {
                attributes.remove(&Key::from(name));
                query.remove(&Key::from(name));
            }
            if let IgnoreAttributes::Names(names) = ignore_attributes
                && !names.is_empty()
            {
                for name in names {
                    attributes.remove(&Key::from_bytes(name.as_bytes()));
                    query.remove(&Key::from_bytes(name.as_bytes()));
                }
            }
        }

        let status_code = status_code(permanent, keep_request_method);

        let mut url = self.generate_url(route, attributes.clone())?;

        // the query string is chosen by the client: it may fill query parameters and path placeholders of the
        // target route, but not its host, which would make the redirection point to a site of its choosing;
        // leaving a parameter out can select another route of the same name, whose host is checked in turn
        while !query.is_empty()
            && let Some(host) = host_of(&url)
            && request
                .with_mut(symfony_http_foundation::request::Request::get_host)?
                .as_bytes()
                != host.to_ascii_lowercase()
        {
            let host_parameters = self.host_parameters(route, &attributes, &query, &host)?;
            if host_parameters.is_empty() {
                break;
            }
            for name in &host_parameters {
                attributes.remove(name);
                query.remove(name);
            }
            url = self.generate_url(route, attributes.clone())?;
        }

        Ok(RedirectResponse::new(
            url,
            status_code,
            Vec::<(&str, &str)>::new(),
        )?)
    }

    /// `generateUrl($route, $attributes)`.
    fn generate_url(&self, route: &str, attributes: PhpArray) -> Result<PhpString> {
        let url = self.generate(route, attributes).map_err(|e| {
            if e.class() == INVALID_PARAMETER {
                Error::Http(404, e)
            } else {
                Error::Router(e)
            }
        })?;

        // the generator returns an empty string instead of throwing when requirements are not strict
        if url.is_empty() {
            return Err(Error::HttpStatus(404));
        }

        Ok(url)
    }

    /// `$this->router->generate($route, $parameters, ABSOLUTE_URL)`.
    fn generate(&self, route: &str, parameters: PhpArray) -> DiResult<PhpString> {
        let url = call_method(
            self.router.as_ref().unwrap_or(&Value::Null),
            "generate",
            &[
                Value::String(PhpString::from(route)),
                Value::Array(parameters),
                Value::Int(ABSOLUTE_URL),
            ],
        )?;
        Ok(url.to_php_string().unwrap_or_default())
    }

    /// `getHostParameters($route, $attributes, $query, $host)`: the names
    /// of the query string that fill a placeholder of the host of the
    /// target route.
    ///
    /// A parameter fills the host when another value of the parameter
    /// changes the host. The routes are not read, because that would load
    /// all of them on each redirection in production.
    fn host_parameters(
        &self,
        route: &str,
        attributes: &PhpArray,
        query: &PhpArray,
        host: &[u8],
    ) -> DiResult<Vec<Key>> {
        let mut host_parameters = Vec::new();
        for (name, value) in query.iter() {
            // the value of a host placeholder is found as is in the host
            if matches!(value, Value::Array(_) | Value::Object(_) | Value::Null) {
                continue;
            }
            let value = value.to_php_string().unwrap_or_default();
            let value = value.as_bytes();
            if value.is_empty()
                || !host
                    .windows(value.len())
                    .any(|part| part.eq_ignore_ascii_case(value))
            {
                continue;
            }

            // If none can be generated, assume the parameter fills the host.
            let mut fills_host = true;
            for other_value in other_values(value) {
                if other_value == value {
                    continue;
                }

                let mut parameters = attributes.clone();
                parameters.insert(name.clone(), Value::string(other_value));
                match self.generate(route, parameters) {
                    Ok(other_url) if other_url.as_bytes().is_empty() => {}
                    Ok(other_url) => {
                        fills_host = host_of(&other_url).as_deref() != Some(host);
                        break;
                    }
                    Err(e) if e.class() == ROUTE_NOT_FOUND => {
                        // Keep a route selector such as "_locale".
                        fills_host = false;
                        break;
                    }
                    Err(e) if e.class().starts_with(ROUTING_EXCEPTIONS) => {}
                    Err(e) => return Err(e),
                }
            }

            if fills_host {
                host_parameters.push(name.clone());
            }
        }
        Ok(host_parameters)
    }

    /// `urlRedirectAction($request, $path, $permanent, $scheme, $httpPort,
    /// $httpsPort, $keepRequestMethod)`: a redirect to a URL, or to a path
    /// of this host (with the request's query string, and the port of the
    /// scheme when it is not the default one).
    ///
    /// # Errors
    ///
    /// An [`Error::HttpStatus`] (410 when permanent, else 404) for an empty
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
        let scheme = match scheme.map(str::to_ascii_lowercase).as_deref() {
            Some("http") => "http",
            Some("https") => "https",
            _ => request_scheme,
        };

        let path = if path.starts_with("//") {
            format!("{scheme}:{path}")
        } else {
            path.to_owned()
        };

        // redirect if the path is a full URL
        // a host is required for http(s) URLs, since browsers resolve "https:\\example.com" to another host
        if parse_url(path.as_bytes()).is_some_and(|url| {
            url.scheme.is_some_and(|scheme| {
                url.host.is_some()
                    || !(scheme.eq_ignore_ascii_case(b"http")
                        || scheme.eq_ignore_ascii_case(b"https"))
            })
        }) {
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

        // a path that doesn't start with "/" would change the host
        let path = if path.starts_with('/') {
            path
        } else {
            format!("/{path}")
        };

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
