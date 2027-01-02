//! Port of Symfony\Component\HttpKernel\DataCollector\RequestDataCollector.php:
//! the request and response of a profile (method, format, bags, route,
//! session, cookies, the controller), the `sf_redirect` cookie that
//! carries a redirect's data to the next request, and a curl command
//! that replays the request.
//!
//! PHP reflects the controller for its file and line; Rust has no
//! reflection, so a [`SourceReflector`] the collector is given answers
//! (without one, file and line are `'n/a'`). `collectSessionUsage()`
//! reads `debug_backtrace()`, which Rust has not: the session usages stay
//! empty. The cookie changes need the response itself:
//! [`DataCollectorInterface::collect_response`] makes them, `collect()`
//! does all the rest.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel DataCollector/RequestDataCollector.php

use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use php2rs_compatibility_tools::value::json::{JSON_PRETTY_PRINT, decode_object, encode};
use php2rs_compatibility_tools::value::url::rawurlencode;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value};
use symfony_event_dispatcher::Subscription;
use symfony_http_foundation::cookie::{Cookie, Expire, Options};
use symfony_http_foundation::header_bag::{ClearCookie, Values};
use symfony_http_foundation::parameter_bag::ParameterBag;
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::{Response, status_text};
use symfony_var_dumper::Data;

use super::{DataCollector, DataCollectorInterface, LateDataCollectorInterface};
use crate::controller::Controller;
use crate::event::{ControllerEvent, ResponseEvent};
use crate::exception::Throwable;
use crate::profiler::ProfiledCollector;

/// The file and line reflection gives for a controller's code.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    /// `getFileName()`.
    pub file: Value,
    /// `getStartLine()`.
    pub line: Value,
}

impl Source {
    /// `'n/a'` for both, as PHP shows a method `__call()` answers.
    pub fn unknown() -> Self {
        Self {
            file: Value::string("n/a"),
            line: Value::string("n/a"),
        }
    }
}

/// What `new \ReflectionFunction($closure)` tells of a closure.
#[derive(Debug, Clone, PartialEq)]
pub struct ClosureSource {
    /// Where the closure is.
    pub source: Source,
    /// `isAnonymous()`: `false` for a first-class callable
    /// (`$object->method(...)`, `strlen(...)`).
    pub anonymous: bool,
    /// `getClosureCalledClass()`: the class of a method's closure.
    pub called_class: Option<String>,
}

/// The reflection `parseController()` reads, which a program gives.
pub trait SourceReflector: Send + Sync {
    /// `new \ReflectionMethod($class, $method)`: `None` is the
    /// `\ReflectionException` of a method that does not exist.
    fn method(&self, class: &str, method: &str) -> Option<Source>;

    /// `is_callable($controller)` for a method that does not exist: a
    /// class with `__call()` (an object) or `__callStatic()`.
    fn is_callable(&self, class: &str, method: &str, on_object: bool) -> bool;

    /// `new \ReflectionClass($class)`.
    fn class(&self, class: &str) -> Source;

    /// `new \ReflectionFunction($closure)` for the closure named `name`.
    fn closure(&self, name: &str) -> ClosureSource;
}

thread_local! {
    /// The reflection the collectors this thread makes read.
    static REFLECTOR: std::cell::RefCell<Option<Arc<dyn SourceReflector>>> =
        const { std::cell::RefCell::new(None) };
}

/// Sets the reflection the request collectors this thread makes read
/// (the containers' `data_collector.request`), as a program declares its
/// classes (`program::declare()`); `None` for none.
pub fn set_source_reflector(reflector: Option<Arc<dyn SourceReflector>>) {
    REFLECTOR.with(|r| *r.borrow_mut() = reflector);
}

/// No reflection: every method exists, at an unknown place.
struct Unknown;

impl SourceReflector for Unknown {
    fn method(&self, _class: &str, _method: &str) -> Option<Source> {
        Some(Source::unknown())
    }

    fn is_callable(&self, _class: &str, _method: &str, _on_object: bool) -> bool {
        false
    }

    fn class(&self, _class: &str) -> Source {
        Source::unknown()
    }

    fn closure(&self, _name: &str) -> ClosureSource {
        ClosureSource {
            source: Source::unknown(),
            anonymous: true,
            called_class: None,
        }
    }
}

/// `Symfony\Component\HttpFoundation\Cookie` as a value of the collected
/// data: its properties.
#[derive(Debug)]
struct CookieObject(PhpArray);

impl PhpObject for CookieObject {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\HttpFoundation\\Cookie"
    }

    fn properties(&self) -> PhpArray {
        self.0.clone()
    }
}

fn cookie_object(cookie: &Cookie) -> Value {
    let mut p = PhpArray::new();
    p.insert("name", Value::String(cookie.name().clone()));
    p.insert(
        "value",
        cookie
            .value()
            .map_or(Value::Null, |v| Value::String(v.clone())),
    );
    p.insert(
        "domain",
        cookie
            .domain()
            .map_or(Value::Null, |v| Value::String(v.clone())),
    );
    p.insert("expire", Value::Int(cookie.expires_time()));
    p.insert("path", Value::String(cookie.path().clone()));
    p.insert("secure", Value::Bool(cookie.is_secure()));
    p.insert("httpOnly", Value::Bool(cookie.is_http_only()));
    p.insert("raw", Value::Bool(cookie.is_raw()));
    p.insert(
        "sameSite",
        cookie
            .same_site()
            .map_or(Value::Null, |v| Value::string(v.as_str())),
    );
    p.insert("partitioned", Value::Bool(cookie.is_partitioned()));
    Value::new_object(CookieObject(p))
}

/// A header bag's `all()` as an array of lists.
fn headers_array<'a>(headers: impl IntoIterator<Item = (&'a Key, &'a Values)>) -> PhpArray {
    let mut out = PhpArray::new();
    for (name, values) in headers {
        out.insert(
            name.clone(),
            Value::Array(PhpArray::list(
                values
                    .iter()
                    .map(|v| v.clone().map_or(Value::Null, Value::String)),
            )),
        );
    }
    out
}

/// `array_map(fn ($v) => isset($v[0]) && !isset($v[1]) ? $v[0] : $v, $headers)`.
fn single_values(headers: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    for (name, values) in headers.iter() {
        let value = match values {
            Value::Array(list) => {
                let first = list.get(&Key::Int(0)).filter(|v| !v.is_null());
                let second = list.get(&Key::Int(1)).filter(|v| !v.is_null());
                match (first, second) {
                    (Some(first), None) => first.clone(),
                    _ => values.clone(),
                }
            }
            other => other.clone(),
        };
        out.insert(name.clone(), value);
    }
    out
}

/// `RequestDataCollector`. A clone is PHP's `clone`: the controllers
/// still pending are copied.
#[derive(Clone)]
pub struct RequestDataCollector {
    /// `DataCollector`'s `$data`.
    pub base: DataCollector,
    /// `$controllers`: the request's address, its handle, the controller.
    controllers: Vec<(usize, RequestHandle, Controller)>,
    /// `$sessionData`: the request's address, its handle, the session's
    /// metadata, attributes and flashes.
    session_data: Vec<(usize, RequestHandle, SessionData)>,
    /// `$request`: a copy of the collected request, for `lateCollect()`.
    request: Option<Request>,
    request_stack: Option<RequestStack>,
    reflector: Arc<dyn SourceReflector>,
    /// The main request's `_stateless` attribute, read by
    /// [`DataCollectorInterface::collect_handle`] before it locks the
    /// collected request (which can be the main request).
    stateless_check: Option<Value>,
}

impl std::fmt::Debug for RequestDataCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RequestDataCollector")
            .field("data", &self.base.data)
            .field("controllers", &self.controllers.len())
            .finish_non_exhaustive()
    }
}

impl Default for RequestDataCollector {
    fn default() -> Self {
        Self::new(None)
    }
}

/// `$request->attributes->get('_stateless')`.
fn stateless_attribute(request: &Request) -> Value {
    request.attributes().get("_stateless", Value::Null)
}

/// The address of a request, its identity as an `SplObjectStorage` key.
fn address(request: &Request) -> usize {
    std::ptr::from_ref(request) as usize
}

/// `"'".str_replace("'", "'\\''", $value)."'"`.
fn escape_argument(value: &[u8]) -> Vec<u8> {
    let mut out = vec![b'\''];
    for &b in value {
        if b == b'\'' {
            out.extend_from_slice(b"'\\''");
        } else {
            out.push(b);
        }
    }
    out.push(b'\'');
    out
}

/// `flattenCookieArrayForCurl($data, $prefix)`.
fn flatten_cookies(data: &PhpArray, prefix: &[u8], pairs: &mut Vec<(Vec<u8>, Vec<u8>)>) {
    for (key, value) in data.iter() {
        let key = rawurlencode(key.bytes().as_ref());
        let name = if prefix.is_empty() {
            key
        } else {
            [prefix, b"[", &key, b"]"].concat()
        };
        if let Value::Array(nested) = value {
            flatten_cookies(nested, &name, pairs);
        } else if !pairs.iter().any(|(n, _)| *n == name) {
            let text = value.to_php_string().unwrap_or_default();
            pairs.push((name, rawurlencode(text.as_bytes())));
        }
    }
}

/// `ucwords($name, '-')`.
fn ucwords_dash(name: &[u8]) -> Vec<u8> {
    let mut upper = true;
    name.iter()
        .map(|&b| {
            let out = if upper { b.to_ascii_uppercase() } else { b };
            upper = b == b'-';
            out
        })
        .collect()
}

impl RequestDataCollector {
    /// The class name.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\DataCollector\\RequestDataCollector";

    /// `new RequestDataCollector($requestStack)`, with this thread's
    /// reflection ([`set_source_reflector`]).
    pub fn new(request_stack: Option<RequestStack>) -> Self {
        Self {
            base: DataCollector::new(),
            controllers: Vec::new(),
            session_data: Vec::new(),
            request: None,
            request_stack,
            reflector: REFLECTOR.with(|r| {
                r.borrow()
                    .clone()
                    .unwrap_or_else(|| Arc::new(Unknown) as Arc<dyn SourceReflector>)
            }),
            stateless_check: None,
        }
    }

    /// With the reflection `parseController()` reads.
    #[must_use]
    pub fn with_reflector(mut self, reflector: Arc<dyn SourceReflector>) -> Self {
        self.reflector = reflector;
        self
    }

    /// `$this->data[$key]`, from the array or the `Data` of its clone.
    fn data(&self, key: &str) -> Value {
        match &self.base.data {
            Value::Array(data) => data.get(&Key::from(key)).cloned().unwrap_or_default(),
            other => Data::from_value(other).map_or(Value::Null, |d| d.get(&Key::from(key))),
        }
    }

    fn has_data(&self, key: &str) -> bool {
        match &self.base.data {
            Value::Array(data) => data.contains_key(&Key::from(key)),
            other => Data::from_value(other).is_some_and(|d| d.isset(&Key::from(key))),
        }
    }

    /// `$this->data[$key]->getValue()`: an array entry as it is.
    fn value_of(&self, key: &str) -> Value {
        let value = self.data(key);
        Data::from_value(&value).map_or_else(|| value.clone(), |d| d.get_value(false))
    }

    fn bag(&self, key: &str) -> ParameterBag {
        ParameterBag::new(match self.value_of(key) {
            Value::Array(array) => array,
            _ => PhpArray::new(),
        })
    }

    fn string(&self, key: &str) -> PhpString {
        self.data(key)
            .to_php_string_or_stringable()
            .unwrap_or_default()
    }

    /// `getMethod()`.
    pub fn get_method(&self) -> PhpString {
        self.string("method")
    }

    /// `getPathInfo()`.
    pub fn get_path_info(&self) -> PhpString {
        self.string("path_info")
    }

    /// `getRequestRequest()`.
    pub fn get_request_request(&self) -> ParameterBag {
        self.bag("request_request")
    }

    /// `getRequestQuery()`.
    pub fn get_request_query(&self) -> ParameterBag {
        self.bag("request_query")
    }

    /// `getRequestFiles()`.
    pub fn get_request_files(&self) -> ParameterBag {
        self.bag("request_files")
    }

    /// `getRequestHeaders()`.
    pub fn get_request_headers(&self) -> ParameterBag {
        self.bag("request_headers")
    }

    /// `getRequestServer()`.
    pub fn get_request_server(&self) -> ParameterBag {
        self.bag("request_server")
    }

    /// `getRequestCookies()`.
    pub fn get_request_cookies(&self) -> ParameterBag {
        self.bag("request_cookies")
    }

    /// `getRequestAttributes()`.
    pub fn get_request_attributes(&self) -> ParameterBag {
        self.bag("request_attributes")
    }

    /// `getResponseHeaders()`.
    pub fn get_response_headers(&self) -> ParameterBag {
        self.bag("response_headers")
    }

    /// `getResponseCookies()`.
    pub fn get_response_cookies(&self) -> ParameterBag {
        self.bag("response_cookies")
    }

    /// `getSessionMetadata()`.
    pub fn get_session_metadata(&self) -> Value {
        self.value_of("session_metadata")
    }

    /// `getSessionAttributes()`.
    pub fn get_session_attributes(&self) -> Value {
        self.value_of("session_attributes")
    }

    /// `getStatelessCheck()`.
    pub fn get_stateless_check(&self) -> bool {
        self.data("stateless_check").is_truthy()
    }

    /// `getSessionUsages()`.
    pub fn get_session_usages(&self) -> Value {
        self.data("session_usages")
    }

    /// `getFlashes()`.
    pub fn get_flashes(&self) -> Value {
        self.value_of("flashes")
    }

    /// `getContent()`.
    pub fn get_content(&self) -> Value {
        self.data("content")
    }

    /// `isJsonRequest()`: the `content-type` request header is
    /// `application/...json`.
    pub fn is_json_request(&self) -> bool {
        let headers = self.value_of("request_headers");
        let Value::Array(headers) = headers else {
            return false;
        };
        let content_type = headers
            .get(&Key::from("content-type"))
            .and_then(Value::to_php_string)
            .unwrap_or_default();
        let lower = content_type.as_bytes().to_ascii_lowercase();
        // `{^application/(?:[\w.-]++\+)*json\s*+(?:;|$)}i`
        let Some(mut rest) = lower.strip_prefix(b"application/") else {
            return false;
        };
        loop {
            if let Some(end) = rest.strip_prefix(b"json") {
                let is_space = |b: &&u8| matches!(**b, b' ' | b'\t'..=b'\r');
                let spaces = end.iter().take_while(is_space).count();
                if matches!(end.get(spaces), None | Some(b';')) {
                    return true;
                }
            }
            let is_word = |b: &&u8| b.is_ascii_alphanumeric() || b"_.-".contains(*b);
            let word = rest.iter().take_while(is_word).count();
            if word == 0 || rest.get(word) != Some(&b'+') {
                return false;
            }
            rest = &rest[word + 1..];
        }
    }

    /// `getPrettyJson()`: the content as pretty JSON, `None` when it is
    /// no JSON.
    pub fn get_pretty_json(&self) -> Option<String> {
        let content = self.get_content().to_php_string().unwrap_or_default();
        let decoded = decode_object(content.as_bytes(), 512, false).ok()?;
        encode(&decoded, JSON_PRETTY_PRINT, 512).ok()?.json
    }

    /// `getContentType()`.
    pub fn get_content_type(&self) -> PhpString {
        self.string("content_type")
    }

    /// `getStatusText()`.
    pub fn get_status_text(&self) -> PhpString {
        self.string("status_text")
    }

    /// `getStatusCode()`.
    pub fn get_status_code(&self) -> i64 {
        match self.data("status_code") {
            Value::Int(code) => code,
            _ => 0,
        }
    }

    /// `getFormat()`.
    pub fn get_format(&self) -> Value {
        self.data("format")
    }

    /// `getLocale()`.
    pub fn get_locale(&self) -> PhpString {
        self.string("locale")
    }

    /// `getDotenvVars()`.
    pub fn get_dotenv_vars(&self) -> ParameterBag {
        self.bag("dotenv_vars")
    }

    /// `getRoute()`.
    pub fn get_route(&self) -> PhpString {
        self.string("route")
    }

    /// `getIdentifier()`.
    pub fn get_identifier(&self) -> PhpString {
        self.string("identifier")
    }

    /// `getRouteParams()`.
    pub fn get_route_params(&self) -> Value {
        let attributes = self.data("request_attributes");
        let params = match &attributes {
            Value::Array(a) => a.get(&Key::from("_route_params")).cloned(),
            other => Data::from_value(other)
                .filter(|d| d.isset(&Key::from("_route_params")))
                .map(|d| d.get(&Key::from("_route_params"))),
        };
        match params {
            Some(params) => {
                Data::from_value(&params).map_or_else(|| params.clone(), |d| d.get_value(false))
            }
            None => Value::Array(PhpArray::new()),
        }
    }

    /// `getController()`.
    pub fn get_controller(&self) -> Value {
        self.data("controller")
    }

    /// `getRedirect()`: `false` without one.
    pub fn get_redirect(&self) -> Value {
        if self.has_data("redirect") {
            self.data("redirect")
        } else {
            Value::Bool(false)
        }
    }

    /// `getForwardToken()`.
    pub fn get_forward_token(&self) -> Option<PhpString> {
        self.has_data("forward_token")
            .then(|| self.data("forward_token").to_php_string())
            .flatten()
    }

    /// `getCurlCommand()`: `''` before `lateCollect()`.
    pub fn get_curl_command(&self) -> PhpString {
        let command = if self.has_data("curlCommand") {
            self.string("curlCommand")
        } else {
            PhpString::default()
        };
        if self.has_data("curlCommandBody") && self.data("curlCommandBody").is_truthy() {
            let content = escape_argument(self.string("content").as_bytes());
            return PhpString::from(
                [
                    command.as_bytes(),
                    b" \\\n  --data-raw ",
                    content.as_slice(),
                ]
                .concat(),
            );
        }
        command
    }

    /// `onKernelController($event)`.
    pub fn on_kernel_controller(&mut self, event: &ControllerEvent) {
        let request = event.get_request();
        let key = request.with(address);
        let controller = event.get_controller();
        match self.controllers.iter_mut().find(|(k, _, _)| *k == key) {
            Some(entry) => entry.2 = controller,
            None => self.controllers.push((key, request, controller)),
        }
    }

    /// `onKernelResponse($event)`: a main request with the `sf_redirect`
    /// cookie gets the `_redirected` attribute, and its session is read
    /// before it is saved.
    pub fn on_kernel_response(&mut self, event: &ResponseEvent) {
        if !event.is_main_request() {
            return;
        }
        let request = event.get_request();
        let (key, mut copy) = request.with_mut(|r| {
            if r.cookies().has("sf_redirect") {
                r.attributes_mut().set("_redirected", Value::Bool(true));
            }
            (address(r), r.clone())
        });

        self.session_data.retain(|(k, _, _)| *k != key);
        if copy.has_session(true) {
            let data = session_data(&mut copy);
            self.session_data.push((key, request.clone(), data));
        }
    }

    /// `getSubscribedEvents()`.
    pub const fn get_subscribed_events() -> [(&'static str, Subscription); 2] {
        [
            (
                "kernel.controller",
                Subscription::Method("onKernelController"),
            ),
            // run before AbstractSessionListener saves the session
            (
                "kernel.response",
                Subscription::Prioritized("onKernelResponse", -999),
            ),
        ]
    }

    /// `parseController($controller)` for a PHP callable value.
    fn parse_value(&self, controller: &Value) -> Value {
        let split;
        let controller = match controller {
            Value::String(s) if s.as_bytes().windows(2).any(|w| w == b"::") => {
                let text = s.as_bytes();
                let at = text.windows(2).position(|w| w == b"::").unwrap_or(0);
                split = Value::Array(PhpArray::list([
                    Value::String(PhpString::from(&text[..at])),
                    Value::String(PhpString::from(&text[at + 2..])),
                ]));
                &split
            }
            other => other,
        };

        if let Value::Array(parts) = controller {
            let target = parts.get(&Key::Int(0)).cloned().unwrap_or_default();
            let method = parts
                .get(&Key::Int(1))
                .and_then(Value::to_php_string)
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let (class, on_object) = match &target {
                Value::Object(o) => (o.class().to_owned(), true),
                other => (
                    other
                        .to_php_string()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    false,
                ),
            };
            let entry = |source: Source| {
                let mut a = PhpArray::new();
                a.insert("class", Value::string(class.as_str()));
                a.insert("method", Value::string(method.as_str()));
                a.insert("file", source.file);
                a.insert("line", source.line);
                Value::Array(a)
            };
            match self.reflector.method(&class, &method) {
                Some(source) => return entry(source),
                None if self.reflector.is_callable(&class, &method, on_object) => {
                    // using __call or  __callStatic
                    return entry(Source::unknown());
                }
                None => {}
            }
        }

        if let Value::Object(o) = controller {
            let source = self.reflector.class(o.class());
            let mut a = PhpArray::new();
            a.insert("class", Value::string(o.class()));
            a.insert("method", Value::Null);
            a.insert("file", source.file);
            a.insert("line", source.line);
            return Value::Array(a);
        }

        match controller {
            Value::String(s) => Value::String(s.clone()),
            _ => Value::string("n/a"),
        }
    }

    /// `parseController($controller)` for a controller `getController()`
    /// gave: its PHP callable, or a closure.
    fn parse_controller(&self, controller: &Controller) -> Value {
        if let Some(callable) = controller.callable() {
            return self.parse_value(callable);
        }
        let name = controller.name();
        let r = self.reflector.closure(name);
        let mut a = PhpArray::new();
        a.insert("class", Value::string(name));
        a.insert("method", Value::Null);
        a.insert("file", r.source.file);
        a.insert("line", r.source.line);
        if r.anonymous {
            return Value::Array(a);
        }
        a.insert("method", Value::string(name));
        match r.called_class {
            Some(class) => {
                a.insert("class", Value::string(class.as_str()));
                Value::Array(a)
            }
            None => Value::string(name),
        }
    }

    /// `computeCurlCommand($request)`.
    fn compute_curl_command(request: &mut Request) -> PhpString {
        let mut command: Vec<Vec<u8>> = vec![b"curl".to_vec(), b"--compressed".to_vec()];
        let method = request
            .get_method()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if method == "HEAD" {
            command.push(b"--head".to_vec());
        } else if method != "GET" {
            command.push(format!("--request {method}").into_bytes());
        }
        let uri = request.get_uri().unwrap_or_default();
        command.push([b"--url ".as_slice(), &escape_argument(uri.as_bytes())].concat());

        for (name, values) in request.headers().all().iter() {
            let name = PhpString::from(name.bytes().into_owned());
            let lower = name.as_bytes().to_ascii_lowercase();
            if lower == b"host" || lower == b"cookie" {
                continue;
            }
            let joined = values
                .iter()
                .map(|v| v.clone().unwrap_or_default().as_bytes().to_vec())
                .collect::<Vec<_>>()
                .join(b", ".as_slice());
            let header = [ucwords_dash(name.as_bytes()), b": ".to_vec(), joined].concat();
            command.push([b"--header ".as_slice(), &escape_argument(&header)].concat());
        }

        let mut pairs = Vec::new();
        flatten_cookies(request.cookies().all(), b"", &mut pairs);
        if !pairs.is_empty() {
            let joined = pairs
                .iter()
                .map(|(name, value)| [name.as_slice(), b"=", value].concat())
                .collect::<Vec<_>>()
                .join(b"; ".as_slice());
            command.push([b"--cookie ".as_slice(), &escape_argument(&joined)].concat());
        }

        PhpString::from(command.join(b" \\\n  ".as_slice()))
    }

    /// The part of `collect()` that reads the request and the response.
    #[expect(
        clippy::too_many_lines,
        reason = "one step per entry of PHP's collect()"
    )]
    fn collect_data(&mut self, request: &Request, response: &Response) {
        let controller_key = address(request);
        // The getters PHP calls cache what they compute: on a copy here.
        let mut request = request.clone();

        // attributes are serialized and as they can be anything, they need to be converted to strings.
        let mut attributes = PhpArray::new();
        let mut route = Value::string("");
        for (key, value) in request.attributes().all().iter() {
            if *key == Key::from("_route") {
                route = match value {
                    Value::Object(o) => o
                        .call_method("getPath", &[])
                        .and_then(Result::ok)
                        .unwrap_or_default(),
                    other => other.clone(),
                };
                attributes.insert(key.clone(), route.clone());
            } else {
                attributes.insert(key.clone(), value.clone());
            }
        }

        let mut content = match request.get_content(false) {
            Ok(ContentValue::String(s)) => s,
            _ => PhpString::default(),
        };

        let known = self
            .session_data
            .iter()
            .position(|(k, _, _)| *k == controller_key)
            .map(|at| self.session_data.remove(at).2);
        let (session_metadata, session_attributes, flashes) =
            known.unwrap_or_else(|| session_data(&mut request));

        let status_code = response.get_status_code();

        let mut response_cookies = PhpArray::new();
        if let Ok(symfony_http_foundation::header_bag::Cookies::Flat(cookies)) =
            response.headers().get_cookies("flat")
        {
            for cookie in &cookies {
                response_cookies.insert(cookie.name().clone(), cookie_object(cookie));
            }
        }

        let mut dotenv_vars = PhpArray::new();
        let names = match request.server().get("SYMFONY_DOTENV_VARS", Value::Null) {
            Value::Null => symfony_console::env::env("SYMFONY_DOTENV_VARS").unwrap_or_default(),
            other => other
                .to_php_string()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        };
        for name in names.split(',') {
            if let Some(value) = (!name.is_empty())
                .then(|| symfony_console::env::env(name))
                .flatten()
            {
                dotenv_vars.insert(name, Value::string(value));
            }
        }

        let stateless_check = match self.stateless_check.take() {
            Some(check) => check,
            None => self
                .request_stack
                .as_ref()
                .and_then(RequestStack::get_main_request)
                .map_or(Value::Null, |main| main.with(stateless_attribute)),
        };
        let stateless_check = if stateless_check.is_null() {
            Value::Bool(false)
        } else {
            stateless_check
        };

        let mut request_headers = single_values(&headers_array(request.headers().all().iter()));
        let mut request_server = request.server().all().clone();
        let mut request_request = request.request().all().clone();
        let content_type = response
            .headers()
            .get("Content-Type", Some("text/html"))
            .map_or(Value::Null, Value::String);

        if request_headers.contains_key(&Key::from("php-auth-pw")) {
            request_headers.insert("php-auth-pw", Value::string("******"));
        }
        if request_server.contains_key(&Key::from("PHP_AUTH_PW")) {
            request_server.insert("PHP_AUTH_PW", Value::string("******"));
        }
        if let Some(password) = request_request.get(&Key::from("_password")).cloned() {
            let encoded = rawurlencode(password.to_php_string().unwrap_or_default().as_bytes());
            let search = [b"_password=".as_slice(), &encoded].concat();
            content = PhpString::from(replace(content.as_bytes(), &search, b"_password=******"));
            request_request.insert("_password", Value::string("******"));
        }

        let mut data = PhpArray::new();
        data.insert(
            "method",
            Value::String(request.get_method().unwrap_or_default()),
        );
        data.insert(
            "format",
            request
                .get_request_format(Some("html"))
                .ok()
                .flatten()
                .map_or(Value::Null, Value::String),
        );
        data.insert("content_type", content_type);
        data.insert(
            "status_text",
            Value::string(status_text(status_code).unwrap_or("")),
        );
        data.insert("status_code", Value::Int(status_code));
        data.insert("request_query", Value::Array(request.query().all().clone()));
        data.insert("request_request", Value::Array(request_request));
        data.insert("request_files", Value::Array(request.files().all().clone()));
        data.insert("request_headers", Value::Array(request_headers));
        data.insert("request_server", Value::Array(request_server));
        data.insert(
            "request_cookies",
            Value::Array(request.cookies().all().clone()),
        );
        data.insert("request_attributes", Value::Array(attributes));
        data.insert("route", route.clone());
        data.insert(
            "response_headers",
            Value::Array(single_values(&headers_array(
                response.headers().all().iter(),
            ))),
        );
        data.insert("response_cookies", Value::Array(response_cookies));
        data.insert("session_metadata", Value::Array(session_metadata));
        data.insert("session_attributes", Value::Array(session_attributes));
        data.insert("session_usages", Value::Array(PhpArray::new()));
        data.insert("stateless_check", stateless_check);
        data.insert("flashes", Value::Array(flashes));
        data.insert(
            "path_info",
            Value::String(request.get_path_info().unwrap_or_default()),
        );
        data.insert("controller", Value::string("n/a"));
        data.insert("locale", Value::String(request.get_locale()));
        data.insert("dotenv_vars", Value::Array(dotenv_vars));
        data.insert("content", Value::String(content));

        if let Some(at) = self
            .controllers
            .iter()
            .position(|(k, _, _)| *k == controller_key)
        {
            let (_, _, controller) = self.controllers.remove(at);
            data.insert("controller", self.parse_controller(&controller));
        }

        if request.attributes().has("_redirected")
            && let Some(cookie) = request
                .cookies()
                .get("sf_redirect", Value::Null)
                .ok()
                .filter(Value::is_truthy)
                .and_then(|v| v.to_php_string())
        {
            data.insert(
                "redirect",
                php2rs_compatibility_tools::value::json::decode_assoc(
                    cookie.as_bytes(),
                    512,
                    false,
                )
                .unwrap_or(Value::Null),
            );
        }

        let identifier = if route.is_truthy() {
            route
        } else {
            match data.get(&Key::from("controller")) {
                Some(Value::Array(c)) => Value::String(PhpString::from(
                    [
                        c.get(&Key::from("class"))
                            .and_then(Value::to_php_string)
                            .unwrap_or_default()
                            .as_bytes(),
                        b"::",
                        c.get(&Key::from("method"))
                            .and_then(Value::to_php_string)
                            .unwrap_or_default()
                            .as_bytes(),
                        b"()",
                    ]
                    .concat(),
                )),
                Some(other) => other.clone(),
                None => Value::Null,
            }
        };
        data.insert("identifier", identifier);

        if response.headers().has("x-previous-debug-token") {
            data.insert(
                "forward_token",
                response
                    .headers()
                    .get("x-previous-debug-token", None)
                    .map_or(Value::Null, Value::String),
            );
        }

        self.base.data = Value::Array(data);
        // the curl command is computed by lateCollect()
        self.request = Some(request);
    }
}

/// `[$sessionMetadata, $sessionAttributes, $flashes]`.
type SessionData = (PhpArray, PhpArray, PhpArray);

/// `collectSessionData($request)`: the metadata, attributes and flashes of
/// the session when the request is not stateless and its session is
/// started. This is not a usage of the session.
fn session_data(request: &mut Request) -> SessionData {
    let stateless = request
        .attributes()
        .get_boolean("_stateless", false)
        .unwrap_or(false);
    let session = if !stateless && request.has_session(false) {
        request.get_session().ok().filter(|s| s.is_started())
    } else {
        None
    };
    let Some(session) = session else {
        return (PhpArray::new(), PhpArray::new(), PhpArray::new());
    };
    let usage_index = session.as_session().map(|session| {
        let index = session.get_usage_index();
        let value = index.swap(i64::MIN, Ordering::Relaxed);
        (index, value)
    });

    let bag = session.get_metadata_bag();
    // date(DATE_RFC822, $timestamp)
    let rfc822 = |ts: i64| {
        php2rs_compatibility_tools::date::DateTimeImmutable::new("now", None)
            .map_or(Value::Null, |d| {
                Value::string(d.set_timestamp(ts).format("D, d M y H:i:s O"))
            })
    };
    let mut metadata = PhpArray::new();
    metadata.insert("Created", rfc822(bag.get_created().unwrap_or(0)));
    metadata.insert("Last used", rfc822(bag.get_last_used().unwrap_or(0)));
    metadata.insert("Lifetime", Value::Int(bag.get_lifetime().unwrap_or(0)));
    let attributes = session.all().unwrap_or_default();
    let flashes = session
        .as_flash_bag_aware()
        .and_then(|s| s.get_flash_bag().ok())
        .and_then(|bag| bag.peek_all().ok())
        .unwrap_or_default();

    if let Some((index, value)) = usage_index {
        index.store(value, Ordering::Relaxed);
    }
    (metadata, attributes, flashes)
}

/// `str_replace($search, $replace, $subject)`.
fn replace(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    if search.is_empty() {
        return subject.to_vec();
    }
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        if subject[i..].starts_with(search) {
            out.extend_from_slice(replace);
            i += search.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}

impl DataCollectorInterface for RequestDataCollector {
    /// `collect($request, $response, $exception)` without the changes to
    /// the response (see [`Self::collect_response`]).
    fn collect(&mut self, request: &Request, response: &Response, _exception: Option<&Throwable>) {
        self.collect_data(request, response);
    }

    /// `collect()` for a request the main request can be: its
    /// `_stateless` attribute and its session are read before the request
    /// is locked, as the session's factory gives the session to the
    /// request.
    fn collect_handle(
        &mut self,
        request: &RequestHandle,
        response: &mut Response,
        exception: Option<&Throwable>,
    ) {
        let main = self
            .request_stack
            .as_ref()
            .and_then(RequestStack::get_main_request);
        let is_main = main.as_ref().is_some_and(|m| m.same(request));
        if !is_main {
            self.stateless_check = Some(main.map_or(Value::Null, |m| m.with(stateless_attribute)));
        }
        let (key, mut copy) = request.with(|r| (address(r), r.clone()));
        if !self.session_data.iter().any(|(k, _, _)| *k == key) {
            let data = session_data(&mut copy);
            self.session_data.push((key, request.clone(), data));
        }
        request.with(|r| {
            if is_main {
                self.stateless_check = Some(stateless_attribute(r));
            }
            self.collect_response(r, response, exception);
        });
    }

    /// `collect()`: also clears a used `sf_redirect` cookie, and sets one
    /// on a redirect response. The main request of the request stack must
    /// not be locked: see [`Self::collect_handle`].
    fn collect_response(
        &mut self,
        request: &Request,
        response: &mut Response,
        exception: Option<&Throwable>,
    ) {
        self.collect(request, response, exception);

        if self.has_data("redirect") {
            let _ = response.headers_mut().clear_cookie(
                "sf_redirect",
                None,
                None,
                ClearCookie::default(),
            );
        }

        if response.is_redirect(None) {
            let mut request = request.clone();
            let status_code = response.get_status_code();
            let mut payload = PhpArray::new();
            payload.insert(
                "token",
                response
                    .headers()
                    .get("x-debug-token", None)
                    .map_or(Value::Null, Value::String),
            );
            payload.insert(
                "route",
                request.attributes().get("_route", Value::string("n/a")),
            );
            payload.insert(
                "method",
                Value::String(request.get_method().unwrap_or_default()),
            );
            let controller = request.attributes().get("_controller", Value::Null);
            payload.insert("controller", self.parse_value(&controller));
            payload.insert("status_code", Value::Int(status_code));
            payload.insert(
                "status_text",
                Value::string(status_text(status_code).unwrap_or("")),
            );
            let json = encode(&Value::Array(payload), 0, 512)
                .ok()
                .and_then(|e| e.json)
                .unwrap_or_default();
            let secure = request.is_secure().unwrap_or(false);
            if let Ok(cookie) = Cookie::new(
                "sf_redirect",
                Options {
                    value: Some(PhpString::from(json)),
                    expire: Expire::Timestamp(0),
                    path: Some(PhpString::from("/")),
                    domain: None,
                    secure: Some(secure),
                    http_only: true,
                    raw: false,
                    same_site: Some(PhpString::from("lax")),
                    partitioned: false,
                },
            ) {
                response.headers_mut().set_cookie(cookie);
            }
        }
    }

    fn get_name(&self) -> String {
        "request".to_owned()
    }

    /// `reset()`.
    fn reset(&mut self) {
        self.base.reset();
        self.controllers.clear();
        self.session_data.clear();
        self.request = None;
    }
}

impl LateDataCollectorInterface for RequestDataCollector {
    /// `lateCollect()`: the curl command, then the data as a `Data`
    /// clone.
    fn late_collect(&mut self) {
        if let Some(mut request) = self.request.take()
            && let Value::Array(data) = &mut self.base.data
        {
            let has_body = data
                .get(&Key::from("content"))
                .is_some_and(Value::is_truthy)
                && request.get_method().is_ok_and(|method| {
                    matches!(method.as_bytes(), b"POST" | b"PUT" | b"PATCH" | b"DELETE")
                });
            let command = Self::compute_curl_command(&mut request);
            data.insert("curlCommand", Value::String(command));
            data.insert("curlCommandBody", Value::Bool(has_body));
        }

        let data = self.base.data.clone();
        self.base.data = self.base.clone_var(&data).to_value();
    }
}

impl ProfiledCollector for RequestDataCollector {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn template_methods(&self) -> Vec<&'static str> {
        vec![
            "getMethod",
            "getPathInfo",
            "getRequestRequest",
            "getRequestQuery",
            "getRequestFiles",
            "getRequestHeaders",
            "getRequestServer",
            "getRequestCookies",
            "getRequestAttributes",
            "getResponseHeaders",
            "getResponseCookies",
            "getSessionMetadata",
            "getSessionAttributes",
            "getStatelessCheck",
            "getSessionUsages",
            "getFlashes",
            "getContent",
            "isJsonRequest",
            "getPrettyJson",
            "getContentType",
            "getStatusText",
            "getStatusCode",
            "getFormat",
            "getLocale",
            "getDotenvVars",
            "getRoute",
            "getIdentifier",
            "getRouteParams",
            "getController",
            "getRedirect",
            "getForwardToken",
            "getCurlCommand",
        ]
    }

    fn call_template_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        use super::parameter_bag_object::ParameterBagObject;

        let bag = ParameterBagObject::value;
        let string = |s: PhpString| Value::String(s);
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmethod" => string(self.get_method()),
            "getpathinfo" => string(self.get_path_info()),
            "getrequestrequest" => bag(self.get_request_request()),
            "getrequestquery" => bag(self.get_request_query()),
            "getrequestfiles" => bag(self.get_request_files()),
            "getrequestheaders" => bag(self.get_request_headers()),
            "getrequestserver" => bag(self.get_request_server()),
            "getrequestcookies" => bag(self.get_request_cookies()),
            "getrequestattributes" => bag(self.get_request_attributes()),
            "getresponseheaders" => bag(self.get_response_headers()),
            "getresponsecookies" => bag(self.get_response_cookies()),
            "getsessionmetadata" => self.get_session_metadata(),
            "getsessionattributes" => self.get_session_attributes(),
            "getstatelesscheck" => Value::Bool(self.get_stateless_check()),
            "getsessionusages" => self.get_session_usages(),
            "getflashes" => self.get_flashes(),
            "getcontent" => self.get_content(),
            "isjsonrequest" => Value::Bool(self.is_json_request()),
            "getprettyjson" => self
                .get_pretty_json()
                .map_or(Value::Null, |json| Value::from(json.as_str())),
            "getcontenttype" => string(self.get_content_type()),
            "getstatustext" => string(self.get_status_text()),
            "getstatuscode" => Value::Int(self.get_status_code()),
            "getformat" => self.get_format(),
            "getlocale" => string(self.get_locale()),
            "getdotenvvars" => bag(self.get_dotenv_vars()),
            "getroute" => string(self.get_route()),
            "getidentifier" => string(self.get_identifier()),
            "getrouteparams" => self.get_route_params(),
            "getcontroller" => self.get_controller(),
            "getredirect" => self.get_redirect(),
            "getforwardtoken" => self.get_forward_token().map_or(Value::Null, string),
            "getcurlcommand" => string(self.get_curl_command()),
            _ => return None,
        }))
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn late_collect(&mut self) -> bool {
        LateDataCollectorInterface::late_collect(self);
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
