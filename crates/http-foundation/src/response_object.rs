//! A `Response` as a PHP object, for code in PHP style: `new
//! RedirectResponse($url)` ([`ResponseObject::construct`]), its public
//! methods, and its headers
//! ([`crate::response_header_bag_object`]). `RedirectResponse` and
//! `JsonResponse` have their own methods too. The object shares the
//! response, and a response has one object while something uses it, so
//! `===` tells two responses apart. The responses with a stream or a file
//! have theirs in [`crate::response_body_object`]. Not upstream's.
//!
//! The response of an application's class that extends one of these classes
//! is a response of the base class with the methods of the own class
//! ([`ResponseObject::extended`]).
//!
//! Not there: the methods that send the response, `cacheControl()` and
//! `closeOutputBuffers()`; `new StreamedJsonResponse()` and `new
//! EventStreamResponse()`.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::ops::to_int;
use php2rs_compatibility_tools::value::{
    Handle, Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value,
};

use crate::bag_object::{Arguments, date_value, to_header};
use crate::exception::Result;
use crate::header_bag::ResponseHeaderBag;
use crate::json_response::{self, JsonResponse, JsonResponseError};
use crate::redirect_response::{self, RedirectResponse};
use crate::request_object::{RequestObject, thrown, wrong_type};
use crate::response::{CLASS, Response, date_argument};
use crate::response_header_bag_object::ResponseHeaderBagObject;
use crate::{
    binary_file_response, event_stream_response, response_body_object as body,
    streamed_json_response, streamed_response,
};

/// Upstream's public methods.
const METHODS: &[&str] = &[
    "prepare",
    "setContent",
    "getContent",
    "setProtocolVersion",
    "getProtocolVersion",
    "setStatusCode",
    "getStatusCode",
    "setCharset",
    "getCharset",
    "isCacheable",
    "isFresh",
    "isValidateable",
    "setPrivate",
    "setPublic",
    "setImmutable",
    "isImmutable",
    "mustRevalidate",
    "getDate",
    "setDate",
    "getAge",
    "expire",
    "getExpires",
    "setExpires",
    "getMaxAge",
    "setMaxAge",
    "setStaleIfError",
    "setStaleWhileRevalidate",
    "setSharedMaxAge",
    "getTtl",
    "setTtl",
    "setClientTtl",
    "getLastModified",
    "setLastModified",
    "getEtag",
    "setEtag",
    "setCache",
    "setNotModified",
    "hasVary",
    "getVary",
    "setVary",
    "isNotModified",
    "isInvalid",
    "isInformational",
    "isSuccessful",
    "isRedirection",
    "isClientError",
    "isServerError",
    "isOk",
    "isForbidden",
    "isNotFound",
    "isRedirect",
    "isEmpty",
    "setContentSafe",
];

/// The methods of `RedirectResponse` alone.
const REDIRECT_METHODS: &[&str] = &["getTargetUrl", "setTargetUrl"];

/// The methods of `JsonResponse` alone.
const JSON_METHODS: &[&str] = &[
    "setCallback",
    "setJson",
    "setData",
    "getEncodingOptions",
    "setEncodingOptions",
];

/// The methods that a class of an application adds or overrides: `$this`,
/// the name and the arguments; `None` for a method of the parent.
pub type OwnMethods =
    Arc<dyn Fn(&Value, &str, &[Value]) -> Option<std::result::Result<Value, Thrown>> + Send + Sync>;

/// The class of an application that extends a class of the port.
pub(crate) struct Extension {
    class: &'static str,
    methods: OwnMethods,
}

impl fmt::Debug for Extension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.class)
    }
}

impl PartialEq for Extension {
    fn eq(&self, other: &Self) -> bool {
        self.class == other.class
    }
}

/// A response as a PHP object.
pub struct ResponseObject {
    response: Handle<Response>,
    /// The class of a response does not change.
    class: &'static str,
    extension: Option<Arc<Extension>>,
}

impl fmt::Debug for ResponseObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResponseObject")
            .field("class", &PhpObject::class(self))
            .field("response", &self.response)
            .finish_non_exhaustive()
    }
}

/// What a method gives: `$this`, or a value.
enum Answer {
    This,
    Value(Value),
}

type Called = std::result::Result<Answer, Thrown>;

fn this(result: Result<&mut Response>) -> Called {
    match result {
        Ok(_) => Ok(Answer::This),
        Err(error) => Err(thrown(&error)),
    }
}

fn value<T: Into<Value>>(result: Result<T>) -> Called {
    match result {
        Ok(found) => Ok(Answer::Value(found.into())),
        Err(error) => Err(thrown(&error)),
    }
}

/// An exception of `JsonResponse`.
fn json_thrown(error: JsonResponseError) -> Thrown {
    match error {
        JsonResponseError::Exception(error) => thrown(&error),
        JsonResponseError::Thrown(error) => error,
        JsonResponseError::JsonWithPrevious {
            exception,
            previous,
        } => Thrown {
            previous: Some(previous),
            ..thrown(&exception)
        },
    }
}

/// The methods of a class that extends `Response`, for its object: the
/// response is one of the class during `change`.
fn with_class<T: Into<Response>, R>(
    response: &mut Response,
    of: impl FnOnce(Response) -> T,
    change: impl FnOnce(&mut T) -> R,
) -> R {
    let object = std::mem::take(response.object());
    let mut own = of(std::mem::take(response));
    let result = change(&mut own);
    *response = own.into();
    *response.object() = object;
    result
}

/// The methods that only a class that extends `Response` has.
fn call_class(
    response: &mut Response,
    class: &str,
    name: &str,
    arguments: &Arguments<'_>,
) -> Option<Called> {
    let own = body::call_stream(response, name, arguments);
    if let Some(answer) = own.or_else(|| body::call_file(response, name, arguments)) {
        return Some(answer.map(|answer| answer.map_or(Answer::This, Answer::Value)));
    }
    if class == redirect_response::CLASS {
        return Some(match name {
            "gettargeturl" => {
                let url = response.redirect_target_url().cloned();
                Ok(Answer::Value(url.map_or(Value::Null, Value::String)))
            }
            "settargeturl" => with_class(response, RedirectResponse::of, |redirect| match redirect
                .set_target_url(arguments.string(0))
            {
                Ok(_) => Ok(Answer::This),
                Err(error) => Err(thrown(&error)),
            }),
            _ => return None,
        });
    }
    if class != json_response::CLASS {
        return None;
    }
    if name == "getencodingoptions" {
        let options = response.json_state().map(|json| json.encoding_options);
        return Some(Ok(Answer::Value(options.map_or(Value::Null, Value::Int))));
    }
    if !(JSON_METHODS.iter()).any(|method| method.eq_ignore_ascii_case(name)) {
        return None;
    }
    Some(with_class(response, JsonResponse::of, |json| {
        let changed = match name {
            "setcallback" => {
                let callback = arguments.nullable(0);
                json.set_callback(callback.as_ref().map(PhpString::as_bytes))
            }
            "setjson" => Ok(json.set_json(arguments.string(0))),
            "setencodingoptions" => json.set_encoding_options(to_int(&arguments.value(0))),
            _ => match arguments.0.first() {
                // `mixed $data = []`
                None => json.set_data(&Value::Array(PhpArray::new())),
                Some(data) => json.set_data(data),
            },
        };
        match changed {
            Ok(_) => Ok(Answer::This),
            Err(error) => Err(json_thrown(error)),
        }
    }))
}

/// The methods of `Response` that change it and give `$this`.
fn change(response: &mut Response, name: &str, arguments: &Arguments<'_>) -> Option<Called> {
    let int = |index: usize| to_int(&arguments.value(index));
    let given = arguments.value(0);
    let wrong = |method, expected| Some(Err(wrong_type(CLASS, method, expected, &given)));
    Some(this(match name {
        "prepare" => {
            let Some(request) = RequestObject::handle(&given) else {
                return wrong("prepare", ("request", crate::request_object::CLASS));
            };
            request.with_mut(|request| response.prepare(request).map(|_| ()))
        }
        .map(|()| response),
        "setcontent" => response.set_content(arguments.nullable(0)),
        "setprotocolversion" => Ok(response.set_protocol_version(arguments.string(0))),
        "setstatuscode" => response.set_status_code(int(0), arguments.nullable(1)),
        "setcharset" => Ok(response.set_charset(arguments.string(0))),
        "setprivate" => response.set_private(),
        "setpublic" => response.set_public(),
        "setimmutable" => response.set_immutable(arguments.flag(0, true)),
        "setdate" => {
            let Some(date) = date_argument(&given) else {
                return wrong("setDate", ("date", "DateTimeInterface"));
            };
            response.set_date(&date)
        }
        "expire" => response.expire(),
        "setexpires" | "setlastmodified" => {
            let date = date_argument(&given);
            let expires = name == "setexpires";
            if date.is_none() && !given.is_null() {
                let method = if expires {
                    "setExpires"
                } else {
                    "setLastModified"
                };
                return wrong(method, ("date", "?DateTimeInterface"));
            }
            if expires {
                response.set_expires(date.as_ref())
            } else {
                response.set_last_modified(date.as_ref())
            }
        }
        "setmaxage" => response.set_max_age(int(0)),
        "setstaleiferror" => response.set_stale_if_error(int(0)),
        "setstalewhilerevalidate" => response.set_stale_while_revalidate(int(0)),
        "setsharedmaxage" => response.set_shared_max_age(int(0)),
        "setttl" => response.set_ttl(int(0)),
        "setclientttl" => response.set_client_ttl(int(0)),
        "setetag" => {
            let etag = arguments.nullable(0);
            let etag = etag.as_ref().map(PhpString::as_bytes);
            response.set_etag(etag, arguments.flag(1, false))
        }
        "setcache" => response.set_cache(&arguments.array(0)),
        "setnotmodified" => Ok(response.set_not_modified()),
        "setvary" => response.set_vary(to_header(&given), arguments.flag(1, true)),
        _ => return None,
    }))
}

/// The methods of `Response` that read.
fn read(response: &mut Response, name: &str, arguments: &Arguments<'_>) -> Option<Called> {
    let text =
        |text: Option<&PhpString>| Ok(text.map_or(Value::Null, |text| Value::String(text.clone())));
    Some(value(match name {
        "getcontent" => Ok(response
            .get_content()
            .map_or(Value::Bool(false), |content| Value::String(content.clone()))),
        "getprotocolversion" => text(Some(response.get_protocol_version())),
        "getstatuscode" => Ok(Value::Int(response.get_status_code())),
        "getcharset" => text(response.get_charset()),
        "iscacheable" => response.is_cacheable().map(Value::Bool),
        "isfresh" => response.is_fresh().map(Value::Bool),
        "isvalidateable" => Ok(Value::Bool(response.is_validateable())),
        "isimmutable" => Ok(Value::Bool(response.is_immutable())),
        "mustrevalidate" => Ok(Value::Bool(response.must_revalidate())),
        "getdate" => return Some(value(response.get_date().map(date_value))),
        "getexpires" => return Some(value(response.get_expires().map(date_value))),
        "getlastmodified" => return Some(value(response.get_last_modified().map(date_value))),
        "getage" => response.get_age().map(Value::Int),
        "getmaxage" => response.get_max_age().map(int_or_null),
        "getttl" => response.get_ttl().map(int_or_null),
        "getetag" => text(response.get_etag().as_ref()),
        "hasvary" => Ok(Value::Bool(response.has_vary())),
        "getvary" => {
            let names = response.get_vary().into_iter().map(Value::String);
            Ok(Value::Array(PhpArray::list(names)))
        }
        "isnotmodified" => {
            let given = arguments.value(0);
            let Some(request) = RequestObject::handle(&given) else {
                let expected = ("request", crate::request_object::CLASS);
                return Some(Err(wrong_type(CLASS, "isNotModified", expected, &given)));
            };
            request
                .with_mut(|request| response.is_not_modified(request))
                .map(Value::Bool)
        }
        "isredirect" => {
            let location = arguments.nullable(0);
            let location = location.as_ref().map(PhpString::as_bytes);
            Ok(Value::Bool(response.is_redirect(location)))
        }
        "setcontentsafe" => response
            .set_content_safe(arguments.flag(0, true))
            .map(|()| Value::Null),
        "__tostring" => Ok(Value::String(response.to_php_string())),
        name => Ok(Value::Bool(is(response, name)?)),
    }))
}

/// The methods that read the status.
fn is(response: &Response, name: &str) -> Option<bool> {
    Some(match name {
        "isinvalid" => response.is_invalid(),
        "isinformational" => response.is_informational(),
        "issuccessful" => response.is_successful(),
        "isredirection" => response.is_redirection(),
        "isclienterror" => response.is_client_error(),
        "isservererror" => response.is_server_error(),
        "isok" => response.is_ok(),
        "isforbidden" => response.is_forbidden(),
        "isnotfound" => response.is_not_found(),
        "isempty" => response.is_empty(),
        _ => return None,
    })
}

/// `?int`.
fn int_or_null(value: Option<i64>) -> Value {
    value.map_or(Value::Null, Value::Int)
}

impl ResponseObject {
    /// The object of `response`, as a value.
    #[must_use]
    pub fn value(response: Handle<Response>) -> Value {
        let shared = response.clone();
        let object = shared.with_mut(|own| {
            let class = own.class();
            let extension = own.extension().clone();
            own.object().get().unwrap_or_else(|| {
                let object = Arc::new(Self {
                    response,
                    class,
                    extension,
                });
                own.object().set(&object);
                object
            })
        });
        Value::Object(object)
    }

    /// The object of a response of the application's class `class`, which
    /// extends the class of `response`. `parent::$method()` is a call of
    /// [`Self::call_parent`].
    #[must_use]
    pub fn extended(mut response: Response, class: &'static str, methods: OwnMethods) -> Value {
        *response.extension() = Some(Arc::new(Extension { class, methods }));
        Self::value(Handle::new(response))
    }

    /// The response of a value that holds a `ResponseObject`.
    #[must_use]
    pub fn handle(value: &Value) -> Option<Handle<Response>> {
        let Value::Object(object) = value else {
            return None;
        };
        let any: Arc<dyn std::any::Any + Send + Sync> = Object::clone(object);
        let object = any.downcast::<Self>().ok()?;
        Some(object.response.clone())
    }

    /// `new $class(...$arguments)` for `Response`, `RedirectResponse`,
    /// `JsonResponse`, `StreamedResponse` and `BinaryFileResponse`; `None`
    /// for another class.
    #[must_use]
    pub fn construct(
        class: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let class = class.trim_start_matches('\\');
        let is = |known: &str| class.eq_ignore_ascii_case(known);
        let arguments = Arguments(arguments);
        let status = |default| match arguments.0.get(1) {
            None => default,
            Some(status) => to_int(status),
        };
        let headers = arguments.headers(2);
        let response = if is(CLASS) {
            ResponseHeaderBag::new(headers)
                .and_then(|headers| {
                    let content = arguments.nullable(0);
                    Response::new(content, status(200), headers)
                })
                .map_err(|error| thrown(&error))
        } else if is(redirect_response::CLASS) {
            RedirectResponse::new(arguments.string(0), status(302), headers)
                .map(Response::from)
                .map_err(|error| thrown(&error))
        } else if is(json_response::CLASS) {
            let json = arguments.flag(3, false);
            JsonResponse::new(arguments.value(0), status(200), headers, json)
                .map(Response::from)
                .map_err(json_thrown)
        } else if is(streamed_response::CLASS) {
            ResponseHeaderBag::new(headers)
                .map_err(|error| thrown(&error))
                .and_then(|headers| body::streamed(&arguments.value(0), status(200), headers))
        } else if is(binary_file_response::CLASS) {
            body::binary(&arguments, status(200))
        } else {
            return None;
        };
        Some(response.map(|response| Self::value(Handle::new(response))))
    }

    /// `parent::$name(...$arguments)` of a class that extends the class of the
    /// port.
    pub fn call_parent(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let name = name.to_ascii_lowercase();
        let arguments = Arguments(arguments);
        let called = self.response.with_mut(|response| {
            call_class(response, self.class, &name, &arguments)
                .or_else(|| change(response, &name, &arguments))
                .or_else(|| read(response, &name, &arguments))
        })?;
        Some(called.map(|answer| match answer {
            Answer::This => Self::value(self.response.clone()),
            Answer::Value(value) => value,
        }))
    }

    /// `$this instanceof StreamedResponse`.
    fn is_streamed(&self) -> bool {
        let streamed = [
            streamed_response::CLASS,
            event_stream_response::CLASS,
            streamed_json_response::CLASS,
        ];
        streamed.contains(&self.class)
    }
}

impl PhpObject for ResponseObject {
    fn class(&self) -> &str {
        let own = self.extension.as_ref().map(|own| own.class);
        own.unwrap_or(self.class)
    }

    fn properties(&self) -> PhpArray {
        let headers = ResponseHeaderBagObject::value(self.response.clone());
        std::iter::once((Key::from("headers"), headers)).collect()
    }

    fn methods(&self) -> Vec<String> {
        let own = if self.class == redirect_response::CLASS {
            REDIRECT_METHODS
        } else if self.class == json_response::CLASS {
            JSON_METHODS
        } else if self.class == binary_file_response::CLASS {
            body::FILE_METHODS
        } else if self.is_streamed() {
            body::STREAM_METHODS
        } else {
            &[]
        };
        let methods = METHODS.iter().chain(own);
        methods.map(|&method| method.to_owned()).collect()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if let Some(extension) = &self.extension {
            let this = Self::value(self.response.clone());
            if let Some(result) = (extension.methods)(&this, name, arguments) {
                return Some(result);
            }
        }
        self.call_parent(name, arguments)
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CLASS)
            || class.eq_ignore_ascii_case(self.class)
            || class.eq_ignore_ascii_case(PhpObject::class(self))
            || self.is_streamed() && class.eq_ignore_ascii_case(streamed_response::CLASS)
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.response.with(Response::to_php_string))
    }
}
