//! A `Request` as a PHP object, for templates (`app.request`) and for code
//! in PHP style: its public methods, and its bags
//! (`app.request.query.get('page')`, `$request->attributes->set('a', 1)`),
//! which [`crate::bag_object`] makes. The object shares the request
//! ([`RequestHandle`]), and a request has one object while something uses
//! it, so `===` and `spl_object_id()` tell two requests apart. Not
//! upstream's.
//!
//! Not there: `initialize()`, `overrideGlobals()`, `setSessionFactory()`
//! and the static methods, except [`RequestObject::create`].
//!
//! Upstream: none

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::{
    Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value,
};

pub use crate::bag_object::construct as construct_bag;
use crate::bag_object::{Bag, BagObject};
use crate::exception::Error;
use crate::request::{Content, ContentValue, Create, Duplicate, Parameters, Request};
use crate::request_stack::RequestHandle;
use crate::session_object::{SESSION_INTERFACE, SessionObject};

/// `Symfony\Component\HttpFoundation\Request`.
pub const CLASS: &str = "Symfony\\Component\\HttpFoundation\\Request";

/// `Symfony\Component\HttpFoundation\ParameterBag`.
pub const PARAMETER_BAG_CLASS: &str = "Symfony\\Component\\HttpFoundation\\ParameterBag";

/// `Symfony\Component\HttpFoundation\InputBag`.
pub const INPUT_BAG_CLASS: &str = "Symfony\\Component\\HttpFoundation\\InputBag";

/// `Symfony\Component\HttpFoundation\HeaderBag`.
pub const HEADER_BAG_CLASS: &str = "Symfony\\Component\\HttpFoundation\\HeaderBag";

/// `Symfony\Component\HttpFoundation\ServerBag`.
pub const SERVER_BAG_CLASS: &str = "Symfony\\Component\\HttpFoundation\\ServerBag";

/// Upstream's public methods. `getContent()` gives the string only.
const METHODS: &[&str] = &[
    "__toString",
    "setLocale",
    "setDefaultLocale",
    "setMethod",
    "setFormat",
    "setRequestFormat",
    "setSession",
    "duplicate",
    "getLocale",
    "getDefaultLocale",
    "getMethod",
    "getPathInfo",
    "getRequestUri",
    "getUri",
    "getHost",
    "getScheme",
    "getSchemeAndHttpHost",
    "getBaseUrl",
    "getQueryString",
    "getClientIp",
    "isXmlHttpRequest",
    "getSession",
    "hasPreviousSession",
    "hasSession",
    "getClientIps",
    "getScriptName",
    "getBasePath",
    "getPort",
    "getUser",
    "getPassword",
    "getUserInfo",
    "getHttpHost",
    "getUriForPath",
    "getRelativeUriForPath",
    "isSecure",
    "getRealMethod",
    "getMimeType",
    "getFormat",
    "getRequestFormat",
    "getContentTypeFormat",
    "isMethod",
    "isMethodSafe",
    "isMethodIdempotent",
    "isMethodCacheable",
    "getProtocolVersion",
    "getContent",
    "getPayload",
    "toArray",
    "getETags",
    "isNoCache",
    "getPreferredFormat",
    "getPreferredLanguage",
    "getLanguages",
    "getCharsets",
    "getEncodings",
    "getAcceptableContentTypes",
    "preferSafeContent",
    "isFromTrustedProxy",
];

/// A thrown PHP exception of an http-foundation error.
pub(crate) fn thrown(error: &Error) -> Thrown {
    Thrown::new(error.class().name(), error.message().clone(), 0)
}

/// A request as a PHP object.
#[derive(Debug)]
pub struct RequestObject(RequestHandle);

/// The argument `index`; `None` when it is missing or null.
fn given(arguments: &[Value], index: usize) -> Option<&Value> {
    arguments.get(index).filter(|value| !value.is_null())
}

/// An array among the arguments.
fn array(arguments: &[Value], index: usize) -> PhpArray {
    let array = given(arguments, index).and_then(Value::as_array);
    array.cloned().unwrap_or_default()
}

/// `$content` of a new request.
fn content(arguments: &[Value]) -> Content {
    let content = given(arguments, 6).and_then(Value::to_php_string);
    content.map_or(Content::Null, Content::String)
}

/// A new request as a value.
fn made(request: Result<Request, Error>) -> Result<Value, Thrown> {
    let request = request.map_err(|error| thrown(&error))?;
    Ok(RequestObject::value(RequestHandle::new(request)))
}

impl RequestObject {
    /// `new Request($query, $request, $attributes, $cookies, $files,
    /// $server, $content)`.
    ///
    /// # Errors
    ///
    /// The exception of a file or a header that is not valid.
    pub fn construct(arguments: &[Value]) -> Result<Value, Thrown> {
        made(Request::new(Parameters {
            query: array(arguments, 0),
            request: array(arguments, 1),
            attributes: array(arguments, 2),
            cookies: array(arguments, 3),
            files: array(arguments, 4),
            server: array(arguments, 5),
            content: content(arguments),
        }))
    }

    /// `Request::create($uri, $method, $parameters, $cookies, $files,
    /// $server, $content)`.
    ///
    /// # Errors
    ///
    /// The exception of a URI, a file or a header that is not valid.
    pub fn create(arguments: &[Value]) -> Result<Value, Thrown> {
        let uri = given(arguments, 0).and_then(Value::to_php_string);
        let create = Create {
            method: given(arguments, 1).and_then(Value::to_php_string),
            parameters: array(arguments, 2),
            cookies: array(arguments, 3),
            files: array(arguments, 4),
            server: array(arguments, 5),
            content: content(arguments),
        };
        made(Request::create_with(uri.unwrap_or_default(), create))
    }

    /// The object of `request`, as a value.
    #[must_use]
    pub fn value(request: RequestHandle) -> Value {
        let shared = request.clone();
        let object = shared.with_mut(|own| {
            own.object().get().unwrap_or_else(|| {
                let object = Arc::new(Self(request));
                own.object().set(&object);
                object
            })
        });
        Value::Object(object)
    }

    /// The request of a value that holds a `RequestObject`.
    #[must_use]
    pub fn handle(value: &Value) -> Option<RequestHandle> {
        let Value::Object(object) = value else {
            return None;
        };
        let any: Arc<dyn std::any::Any + Send + Sync> = Object::clone(object);
        any.downcast::<Self>().ok().map(|object| object.0.clone())
    }

    fn string(
        &self,
        getter: impl FnOnce(&mut Request) -> Result<PhpString, Error>,
    ) -> Result<Value, Thrown> {
        self.0
            .with_mut(getter)
            .map(Value::String)
            .map_err(|e| thrown(&e))
    }
}

/// The object of a request or a response, as long as something uses it. A
/// clone of the request is another request, which has none, and the object
/// says nothing about whether two of them are equal.
#[derive(Debug)]
pub(crate) struct ObjectSlot<T>(Weak<T>);

impl<T> ObjectSlot<T> {
    pub(crate) fn get(&self) -> Option<Arc<T>> {
        self.0.upgrade()
    }

    pub(crate) fn set(&mut self, object: &Arc<T>) {
        self.0 = Arc::downgrade(object);
    }
}

impl<T> Default for ObjectSlot<T> {
    fn default() -> Self {
        Self(Weak::new())
    }
}

impl<T> Clone for ObjectSlot<T> {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl<T> PartialEq for ObjectSlot<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// PHP's error for a first argument (`parameter`: its name and type) of
/// another type.
pub(crate) fn wrong_type(
    class: &str,
    method: &str,
    (name, expected): (&str, &str),
    given: &Value,
) -> Thrown {
    Thrown::new(
        "TypeError",
        format!(
            "{class}::{method}(): Argument #1 (${name}) must be of type {expected}, {} given",
            given.debug_type()
        ),
        0,
    )
}

/// The methods that change the request; `None` for another one.
fn change(request: &mut Request, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
    let argument = |index: usize| arguments.get(index).filter(|value| !value.is_null());
    let text = |index: usize| {
        argument(index)
            .and_then(Value::to_php_string)
            .unwrap_or_default()
    };
    match name {
        "setlocale" => request.set_locale(text(0)),
        "setdefaultlocale" => request.set_default_locale(text(0)),
        "setmethod" => request.set_method(text(0)),
        "setrequestformat" => {
            request.set_request_format(argument(0).and_then(Value::to_php_string));
        }
        "setformat" => match argument(1) {
            Some(Value::Array(types)) => {
                let types = types.values().filter_map(Value::to_php_string);
                request.set_format(text(0), types);
            }
            _ => request.set_format(text(0), [text(1)]),
        },
        "setsession" => {
            let argument = arguments.first().unwrap_or(&Value::Null);
            let Some(session) = SessionObject::session(argument) else {
                return Some(Err(wrong_type(
                    CLASS,
                    "setSession",
                    ("session", SESSION_INTERFACE),
                    argument,
                )));
            };
            request.set_session(session);
        }
        "duplicate" => {
            let bag = |index: usize| argument(index).and_then(Value::as_array).cloned();
            let duplicate = request.duplicate(Duplicate {
                query: bag(0),
                request: bag(1),
                attributes: bag(2),
                cookies: bag(3),
                files: bag(4),
                server: bag(5),
            });
            let value = |request| RequestObject::value(RequestHandle::new(request));
            return Some(duplicate.map(value).map_err(|error| thrown(&error)));
        }
        _ => return None,
    }
    Some(Ok(Value::Null))
}

/// `?string`.
fn nullable(string: Option<PhpString>) -> Value {
    string.map_or(Value::Null, Value::String)
}

/// `string[]`.
fn strings(strings: Vec<PhpString>) -> Value {
    Value::Array(PhpArray::list(strings.into_iter().map(Value::String)))
}

/// The methods of the request that take arguments, or read more than one
/// string.
fn call(request: &mut Request, name: &str, arguments: &[Value]) -> Option<Result<Value, Error>> {
    let argument = |index: usize| arguments.get(index).filter(|value| !value.is_null());
    let text = |index: usize| {
        argument(index)
            .and_then(Value::to_php_string)
            .unwrap_or_default()
    };
    let flag = |index: usize| argument(index).is_some_and(Value::is_truthy);
    // `?string $default = 'html'`
    let format = || match arguments.first() {
        None => Some("html".to_owned()),
        Some(Value::Null) => None,
        Some(_) => Some(text(0).to_string_lossy().into_owned()),
    };
    Some(match name {
        "getsession" => request.get_session().map(SessionObject::value),
        "hasprevioussession" => request.has_previous_session().map(Value::Bool),
        "hassession" => Ok(Value::Bool(request.has_session(flag(0)))),
        "getclientips" => request
            .get_client_ips()
            .map(|ips| Value::Array(PhpArray::list(ips.into_iter().map(nullable)))),
        "getscriptname" => request.get_script_name().map(Value::String),
        "getbasepath" => request.get_base_path().map(Value::String),
        "getport" => request.get_port(),
        "getuser" => Ok(nullable(request.get_user())),
        "getpassword" => Ok(nullable(request.get_password())),
        "getuserinfo" => Ok(nullable(request.get_user_info())),
        "gethttphost" => request.get_http_host().map(Value::String),
        "geturiforpath" => request
            .get_uri_for_path(text(0).as_bytes())
            .map(Value::String),
        "getrelativeuriforpath" => request
            .get_relative_uri_for_path(text(0).as_bytes())
            .map(Value::String),
        "issecure" => request.is_secure().map(Value::Bool),
        "getrealmethod" => request.get_real_method().map(Value::String),
        "getmimetype" => Ok(nullable(request.get_mime_type(text(0).as_bytes()))),
        "getformat" => {
            let mime_type = argument(0).and_then(Value::to_php_string);
            let mime_type = mime_type.as_ref().map(PhpString::as_bytes);
            Ok(nullable(request.get_format(mime_type, flag(1))))
        }
        "getrequestformat" => request
            .get_request_format(format().as_deref())
            .map(nullable),
        "getcontenttypeformat" => Ok(nullable(request.get_content_type_format())),
        "ismethod" => request
            .is_method(&text(0).to_string_lossy())
            .map(Value::Bool),
        "ismethodsafe" => request.is_method_safe().map(Value::Bool),
        "ismethodidempotent" => request.is_method_idempotent().map(Value::Bool),
        "ismethodcacheable" => request.is_method_cacheable().map(Value::Bool),
        "getprotocolversion" => request.get_protocol_version().map(nullable),
        "getcontent" => request.get_content(false).map(|content| match content {
            ContentValue::String(content) => Value::String(content),
            ContentValue::Resource(_) => Value::Null,
        }),
        "getpayload" => request.get_payload().map(BagObject::of_input),
        "toarray" => request.to_array().map(Value::Array),
        "getetags" => Ok(strings(request.get_etags())),
        "isnocache" => Ok(Value::Bool(request.is_no_cache())),
        "getpreferredformat" => request
            .get_preferred_format(format().as_deref())
            .map(nullable),
        "getpreferredlanguage" => {
            let locales: Vec<String> = argument(0)
                .and_then(Value::as_array)
                .into_iter()
                .flat_map(PhpArray::values)
                .filter_map(Value::to_php_string)
                .map(|locale| locale.to_string_lossy().into_owned())
                .collect();
            let locales: Vec<&str> = locales.iter().map(String::as_str).collect();
            request.get_preferred_language(Some(&locales)).map(nullable)
        }
        "getlanguages" => request.get_languages().map(Value::Array),
        "getcharsets" => Ok(strings(request.get_charsets())),
        "getencodings" => Ok(strings(request.get_encodings())),
        "getacceptablecontenttypes" => request.get_acceptable_content_types().map(strings),
        "prefersafecontent" => request.prefer_safe_content().map(Value::Bool),
        "isfromtrustedproxy" => request.is_from_trusted_proxy().map(Value::Bool),
        _ => return None,
    })
}

impl PhpObject for RequestObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        Bag::ALL
            .into_iter()
            .map(|(name, bag)| (Key::from(name), BagObject::value(self.0.clone(), bag)))
            .collect()
    }

    /// The `set` hooks of the bags.
    fn set_property(&self, name: &[u8], value: Value) -> Option<Result<(), Thrown>> {
        let (name, bag) = Bag::ALL
            .into_iter()
            .find(|(bag, _)| bag.as_bytes() == name)?;
        Some(bag.assign(&self.0, name, &value))
    }

    /// `__toString()`: the request as text, as it is sent.
    fn to_php_string(&self) -> Option<PhpString> {
        self.0.with_mut(Request::to_php_string).ok()
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn methods(&self) -> Vec<String> {
        METHODS.iter().map(|&m| m.to_owned()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let result = match name.to_ascii_lowercase().as_str() {
            "getlocale" => Ok(Value::String(self.0.with(Request::get_locale))),
            "getdefaultlocale" => Ok(Value::String(self.0.with(Request::get_default_locale))),
            "getmethod" => self.string(Request::get_method),
            "__tostring" => self.string(Request::to_php_string),
            "getpathinfo" => self.string(Request::get_path_info),
            "getrequesturi" => self.string(Request::get_request_uri),
            "geturi" => self.string(Request::get_uri),
            "gethost" => self.string(Request::get_host),
            "getscheme" => self.string(|r| r.get_scheme().map(PhpString::from)),
            "getschemeandhttphost" => self.string(Request::get_scheme_and_http_host),
            "getbaseurl" => self.string(Request::get_base_url),
            "getquerystring" => self
                .0
                .with(Request::get_query_string)
                .map(|q| q.map_or(Value::Null, Value::String))
                .map_err(|e| thrown(&e)),
            "getclientip" => self
                .0
                .with_mut(Request::get_client_ip)
                .map(|ip| ip.map_or(Value::Null, Value::String))
                .map_err(|e| thrown(&e)),
            "isxmlhttprequest" => Ok(Value::Bool(self.0.with(Request::is_xml_http_request))),
            name => self.0.with_mut(|request| {
                change(request, name, arguments).or_else(|| {
                    call(request, name, arguments).map(|result| result.map_err(|e| thrown(&e)))
                })
            })?,
        };
        Some(result)
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\').eq_ignore_ascii_case(CLASS)
    }
}
