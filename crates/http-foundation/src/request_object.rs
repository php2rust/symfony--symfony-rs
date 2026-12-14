//! A `Request` as a PHP object, for templates (`app.request`): its getters
//! of values and its bags (`app.request.query.get('page')`,
//! `request.headers.get('User-Agent')` in a route condition). The
//! object shares the request ([`RequestHandle`]); each bag property is a
//! copy of the bag at the time it is read, so a template reads bags but
//! does not change them. Not upstream's.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::exception::Error;
use crate::header_bag::HeaderBag;
use crate::input_bag::InputBag;
use crate::parameter_bag::ParameterBag;
use crate::request::Request;
use crate::request_stack::RequestHandle;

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

/// The methods a template can call: getters, and `setLocale()`.
const GETTERS: &[&str] = &[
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
        GETTERS.iter().map(|&m| m.to_owned()).collect()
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
            _ => return None,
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

/// A bag as a PHP object: `get()`, `has()`, `all()`, `keys()`, `count()`.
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
        ["get", "has", "all", "keys", "count"]
            .into_iter()
            .map(str::to_owned)
            .collect()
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
            "all" => Ok(Value::Array(self.all())),
            "keys" => Ok(Value::Array(
                (0_i64..)
                    .zip(self.all().keys().cloned().map(Value::from))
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
