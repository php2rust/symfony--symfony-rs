//! A `Request` as a PHP object, for templates (`app.request`): its methods
//! that read it and its bags (`app.request.query.get('page')`,
//! `request.headers.get('User-Agent')` in a route condition). The
//! object shares the request ([`RequestHandle`]); each bag property is a
//! copy of the bag at the time it is read, so a template reads bags but
//! does not change them. Not upstream's.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::exception::Error;
use crate::header_bag::HeaderBag;
use crate::input_bag::InputBag;
use crate::parameter_bag::{ParameterBag, key_string};
use crate::request::{ContentValue, Request};
use crate::request_stack::RequestHandle;
use crate::session_object::SessionObject;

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

/// The methods a template can call: upstream's public methods that read the
/// request, and `setLocale()`. `getContent()` gives the string only.
const METHODS: &[&str] = &[
    "setLocale",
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

impl RequestObject {
    /// The object of `request`, as a value.
    #[must_use]
    pub fn value(request: RequestHandle) -> Value {
        Value::Object(Arc::new(Self(request)))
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
        "getpayload" => request
            .get_payload()
            .map(|bag| BagObject::value(Bag::Input(bag))),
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
        let mut properties = PhpArray::new();
        self.0.with(|r| {
            let parameter = |bag: &ParameterBag| BagObject::value(Bag::Parameter(bag.clone()));
            let input = |bag: &InputBag| BagObject::value(Bag::Input(bag.clone()));
            properties.insert("attributes", parameter(r.attributes()));
            properties.insert("request", input(r.request()));
            properties.insert("query", input(r.query()));
            properties.insert("cookies", input(r.cookies()));
            properties.insert(
                "server",
                BagObject::value(Bag::Server(ParameterBag::clone(r.server()))),
            );
            properties.insert(
                "headers",
                BagObject::value(Bag::Header(r.headers().clone())),
            );
        });
        properties
    }

    fn methods(&self) -> Vec<String> {
        METHODS.iter().map(|&m| m.to_owned()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let result = match name.to_ascii_lowercase().as_str() {
            // `setLocale(string $locale): void`.
            "setlocale" => {
                let locale = arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .unwrap_or_default();
                self.0.with_mut(|r| r.set_locale(locale));
                Ok(Value::Null)
            }
            "getlocale" => Ok(Value::String(self.0.with(Request::get_locale))),
            "getdefaultlocale" => Ok(Value::String(self.0.with(Request::get_default_locale))),
            "getmethod" => self.string(Request::get_method),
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
            name => self
                .0
                .with_mut(|request| call(request, name, arguments))?
                .map_err(|e| thrown(&e)),
        };
        Some(result)
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\').eq_ignore_ascii_case(CLASS)
    }
}

/// A copy of one of a request's bags.
#[derive(Debug)]
enum Bag {
    Parameter(ParameterBag),
    Input(InputBag),
    /// The server bag, a `ParameterBag`.
    Server(ParameterBag),
    Header(HeaderBag),
}

/// A bag as a PHP object: `get()`, `has()`, `all()`, `keys()`, `count()`, and
/// `getBoolean()` for all but the headers.
#[derive(Debug)]
struct BagObject(Bag);

impl BagObject {
    fn value(bag: Bag) -> Value {
        Value::Object(Arc::new(Self(bag)))
    }

    fn all(&self) -> PhpArray {
        match &self.0 {
            Bag::Parameter(bag) | Bag::Server(bag) => bag.all().clone(),
            Bag::Input(bag) => bag.all().clone(),
            Bag::Header(bag) => bag
                .all()
                .iter()
                .map(|(key, values)| {
                    let values = values
                        .iter()
                        .map(|v| v.clone().map_or(Value::Null, Value::String));
                    (key.clone(), Value::Array(PhpArray::list(values)))
                })
                .collect(),
        }
    }
}

impl PhpObject for BagObject {
    fn class(&self) -> &str {
        match self.0 {
            Bag::Parameter(_) => PARAMETER_BAG_CLASS,
            Bag::Input(_) => INPUT_BAG_CLASS,
            Bag::Server(_) => SERVER_BAG_CLASS,
            Bag::Header(_) => HEADER_BAG_CLASS,
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = vec!["get", "has", "all", "keys", "count"];
        // `HeaderBag` is not a `ParameterBag`.
        if !matches!(self.0, Bag::Header(_)) {
            methods.push("getBoolean");
        }
        methods.into_iter().map(str::to_owned).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let key = arguments
            .first()
            .and_then(Value::to_php_string)
            .unwrap_or_default();
        let key = String::from_utf8_lossy(key.as_bytes());
        let default = arguments.get(1).cloned().unwrap_or(Value::Null);
        let result = match name.to_ascii_lowercase().as_str() {
            "get" => match &self.0 {
                Bag::Parameter(bag) | Bag::Server(bag) => Ok(bag.get(&key, default)),
                Bag::Input(bag) => bag.get(&key, default).map_err(|e| thrown(&e)),
                Bag::Header(bag) => {
                    let default = if default.is_null() {
                        None
                    } else {
                        default.to_php_string()
                    };
                    let default = default.as_ref().map(|d| d.to_string_lossy());
                    Ok(bag
                        .get(&key, default.as_deref())
                        .map_or(Value::Null, Value::String))
                }
            },
            "has" => Ok(Value::Bool(match &self.0 {
                Bag::Parameter(bag) | Bag::Server(bag) => bag.has(&key),
                Bag::Input(bag) => bag.has(&key),
                Bag::Header(bag) => bag.has(&key),
            })),
            // `getBoolean(string $key, bool $default = false): bool`.
            "getboolean" => {
                let default = default.is_truthy();
                match &self.0 {
                    Bag::Parameter(bag) | Bag::Server(bag) => bag.get_boolean(&key, default),
                    Bag::Input(bag) => bag.get_boolean(&key, default),
                    Bag::Header(_) => return None,
                }
                .map(Value::Bool)
                .map_err(|e| thrown(&e))
            }
            "all" => Ok(Value::Array(self.all())),
            "keys" => Ok(Value::Array(
                (0_i64..)
                    .zip(self.all().keys().map(|key| Value::String(key_string(key))))
                    .collect(),
            )),
            "count" => Ok(Value::Int(
                i64::try_from(self.all().len()).unwrap_or(i64::MAX),
            )),
            _ => return None,
        };
        Some(result)
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class())
            || !matches!(self.0, Bag::Header(_)) && class.eq_ignore_ascii_case(PARAMETER_BAG_CLASS)
            || class.eq_ignore_ascii_case("Countable")
            || class.eq_ignore_ascii_case("IteratorAggregate")
    }
}
