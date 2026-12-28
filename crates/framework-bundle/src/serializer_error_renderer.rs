//! Port of Symfony\Component\ErrorHandler\ErrorRenderer\SerializerErrorRenderer.php.
//!
//! The `error_handler.error_renderer.serializer` service of
//! `serializer.php`: a throwable as a `FlattenException` serialized in the
//! request's preferred format, or the fallback renderer's page when the
//! format cannot be encoded. It lives here, not in symfony-error-handler,
//! because it needs both symfony-serializer and http-kernel's service
//! objects; `FrameworkBundle` is what creates it.
//!
//! The `exception` the serializer's context gets is a view of the
//! throwable (its class, message and code, `HttpExceptionInterface`'s
//! getters when it has a status, and its previous one as the PHP object
//! its crate gives): the renderer reads a throwable through
//! symfony-error-handler's `Throwable`, which does not keep the PHP
//! object. `$format` and `$debug` are what `serializer.php` passes:
//! a string or `getPreferredFormat()`'s closure, a bool or
//! `HtmlErrorRenderer::isDebug()`'s closure.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler ErrorRenderer/SerializerErrorRenderer.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::service_object::{
    initialize_lazy_object, is_uninitialized_lazy_object,
};
use symfony_dependency_injection::{Error, ErrorKind, Result};
use symfony_error_handler::error_renderer::html_error_renderer::Debug;
use symfony_error_handler::{
    ErrorRendererInterface, FlattenException, HtmlErrorRenderer, Throwable,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::exception::{PhpClass, PhpException};
use symfony_http_kernel::services::{
    ERROR_RENDERER_INTERFACE, ErrorRendererObject, lazy_error_renderer, renderer_debug,
};
use symfony_serializer::Component;
use symfony_serializer::component_object::ComponentObject;

/// `SerializerErrorRenderer::class`.
pub const CLASS: &str = "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\SerializerErrorRenderer";

/// `SerializerInterface::class`.
const SERIALIZER_INTERFACE: &str = "Symfony\\Component\\Serializer\\SerializerInterface";

/// `HttpExceptionInterface::class`.
const HTTP_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\Exception\\HttpExceptionInterface";

/// `$format`: the format, or the closure that gives it.
#[derive(Clone)]
pub enum Format {
    /// A format (or a MIME type `Request::getMimeTypes()` does not know).
    Fixed(String),
    /// `getPreferredFormat($requestStack)`'s closure: the current
    /// request's preferred format; no request is a
    /// `NotEncodableValueException`.
    Preferred(RequestStack),
    /// A Rust closure given the `FlattenException`.
    Callable(FormatCallable),
}

/// A closure that gives the format of a `FlattenException`.
pub type FormatCallable = Arc<
    dyn Fn(&FlattenException) -> std::result::Result<String, symfony_error_handler::Error>
        + Send
        + Sync,
>;

/// `getPreferredFormat()`'s closure as a PHP value.
#[derive(Clone)]
struct PreferredFormatClosure(RequestStack);

impl std::fmt::Debug for PreferredFormatClosure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Closure")
    }
}

impl PhpObject for PreferredFormatClosure {
    fn class(&self) -> &'static str {
        "Closure"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `SerializerErrorRenderer`.
pub struct SerializerErrorRenderer {
    serializer: Component,
    format: Format,
    fallback: Arc<dyn ErrorRendererInterface + Send + Sync>,
    debug: Debug,
}

impl SerializerErrorRenderer {
    /// `new SerializerErrorRenderer($serializer, $format,
    /// $fallbackErrorRenderer, $debug)`; no fallback is a
    /// `HtmlErrorRenderer`.
    pub fn new(
        serializer: Component,
        format: Format,
        fallback: Option<Arc<dyn ErrorRendererInterface + Send + Sync>>,
        debug: Debug,
    ) -> Self {
        Self {
            serializer,
            format,
            fallback: fallback
                .unwrap_or_else(|| Arc::new(HtmlErrorRenderer::new(Debug::Bool(false)))),
            debug,
        }
    }

    /// `getPreferredFormat($requestStack)`.
    pub fn get_preferred_format(request_stack: RequestStack) -> Format {
        Format::Preferred(request_stack)
    }

    fn is_debug(&self) -> std::result::Result<bool, symfony_error_handler::Error> {
        match &self.debug {
            Debug::Bool(debug) => Ok(*debug),
            Debug::Callable(debug) => debug(),
        }
    }

    /// The format, `None` for the closure's `NotEncodableValueException`.
    fn format(
        &self,
        flatten: &FlattenException,
    ) -> std::result::Result<Option<String>, symfony_error_handler::Error> {
        match &self.format {
            Format::Callable(format) => format(flatten).map(Some),
            Format::Fixed(format) => Ok(Some(format.clone())),
            Format::Preferred(stack) => {
                let Some(request) = stack.get_current_request() else {
                    return Ok(None);
                };
                let format =
                    request.with_mut(|request| request.get_preferred_format(Some("html")))?;
                Ok(Some(format.map_or_else(String::new, |f| {
                    f.to_string_lossy().into_owned()
                })))
            }
        }
    }
}

/// `$headers + $other`: the keys of `$headers` win.
fn union(headers: &PhpArray, other: &PhpArray) -> PhpArray {
    let mut result = headers.clone();
    for (key, value) in other.iter() {
        if result.get(key).is_none() {
            result.insert(key.clone(), value.clone());
        }
    }
    result
}

/// `varyOnAccept($headers)`: one `Vary` header with `Accept` in it, last.
fn vary_on_accept(mut headers: PhpArray) -> PhpArray {
    let names: Vec<Key> = headers
        .keys()
        .filter(|name| name.bytes().eq_ignore_ascii_case(b"vary"))
        .cloned()
        .collect();
    let mut values = Vec::new();
    for name in names {
        match headers.remove(&name) {
            Some(Value::Array(lines)) => values.extend(lines.values().map(text)),
            Some(value) => values.push(text(&value)),
            None => {}
        }
    }

    let values = values.join(",");
    let mut vary: Vec<&str> = values
        .split(|c: char| c == ',' || c.is_ascii_whitespace() || c == '\u{b}')
        .filter(|name| !name.is_empty())
        .collect();
    if !vary
        .iter()
        .any(|name| *name == "*" || name.eq_ignore_ascii_case("accept"))
    {
        vary.push("Accept");
    }
    headers.insert("Vary", Value::from(vary.join(", ")));
    headers
}

/// Whether the JSON has the `type`, `title` and `status` of a problem
/// document (RFC 9457).
fn is_problem_document(json: &[u8]) -> bool {
    match php2rs_compatibility_tools::value::json::decode_assoc(json, 512, false) {
        Ok(Value::Array(data)) => ["type", "title", "status"]
            .iter()
            .all(|name| data.get(&Key::from(*name)).is_some_and(|v| !v.is_null())),
        _ => false,
    }
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `rawurlencode()` of bytes.
fn rawurlencode(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::rawurlencode(bytes))
        .into_owned()
}

impl ErrorRendererInterface for SerializerErrorRenderer {
    fn render(
        &self,
        exception: &dyn Throwable,
    ) -> std::result::Result<FlattenException, symfony_error_handler::Error> {
        let mut headers = PhpArray::new();
        let debug = self.is_debug()?;
        if debug {
            let message = exception.message();
            let message = &message.as_bytes()[..message.len().min(2000)];
            headers.insert(
                Key::from("X-Debug-Exception"),
                Value::from(rawurlencode(message)),
            );
            headers.insert(
                Key::from("X-Debug-Exception-File"),
                Value::from(format!(
                    "{}:{}",
                    rawurlencode(exception.file().as_bytes()),
                    exception.line()
                )),
            );
        }

        let mut flatten = FlattenException::create_from_throwable(exception, None, headers.clone());

        let serialized = match self.format(&flatten)? {
            None => None,
            Some(format) => {
                let format = if format == "problem" {
                    "json".to_owned()
                } else {
                    format
                };
                let content_type = Request::get_mime_types(format.as_bytes())
                    .into_iter()
                    .next()
                    .map_or_else(|| format.clone(), |m| m.to_string_lossy().into_owned());
                headers.insert(Key::from("Content-Type"), Value::from(content_type));
                let mut context = PhpArray::new();
                context.insert(
                    Key::from("exception"),
                    Value::new_object(ExceptionView::of(exception)),
                );
                context.insert(Key::from("debug"), Value::Bool(debug));
                let Some(serializer) = self.serializer.as_serializer() else {
                    return Err(Box::new(Thrown::new(
                        "Error",
                        format!("Call to undefined method {SERIALIZER_INTERFACE}::serialize()"),
                        0,
                    )));
                };
                match serializer.serialize(&Value::new_object(flatten.clone()), &format, &context) {
                    Ok(text) => {
                        if format == "json" && is_problem_document(text.as_bytes()) {
                            headers.insert(
                                Key::from("Content-Type"),
                                Value::from("application/problem+json"),
                            );
                        }
                        Some(text)
                    }
                    Err(e)
                        if e.is_a(
                            "Symfony\\Component\\Serializer\\Exception\\NotEncodableValueException",
                        ) =>
                    {
                        None
                    }
                    Err(e) => return Err(Box::new(e)),
                }
            }
        };
        match serialized {
            Some(serialized) => {
                flatten.set_as_string(Some(serialized));
            }
            None => flatten = self.fallback.render(exception)?,
        }
        let merged = union(flatten.get_headers(), &headers);
        flatten.set_headers(vary_on_accept(merged));
        Ok(flatten)
    }
}

/// The throwable as the serializer's `exception` context reads it.
#[derive(Debug, Clone)]
struct ExceptionView {
    class: String,
    message: PhpString,
    code: Value,
    http: Option<(i64, PhpArray)>,
    previous: Option<Value>,
}

impl ExceptionView {
    fn of(exception: &dyn Throwable) -> Self {
        Self {
            class: exception.class(),
            message: exception.message(),
            code: exception.code(),
            http: exception.http_status(),
            previous: exception.previous_object(),
        }
    }
}

impl PhpObject for ExceptionView {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || class.eq_ignore_ascii_case("Throwable")
            || (self.http.is_some() && class.eq_ignore_ascii_case(HTTP_EXCEPTION_INTERFACE))
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = vec![
            "getMessage".to_owned(),
            "getCode".to_owned(),
            "getPrevious".to_owned(),
        ];
        if self.http.is_some() {
            methods.extend(["getStatusCode".to_owned(), "getHeaders".to_owned()]);
        }
        methods
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessage" => Value::String(self.message.clone()),
            "getcode" => self.code.clone(),
            "getprevious" => self.previous.clone().unwrap_or_default(),
            "getstatuscode" => Value::Int(self.http.as_ref()?.0),
            "getheaders" => Value::Array(self.http.as_ref()?.1.clone()),
            _ => return None,
        }))
    }
}

/// An argument of a constructor or factory.
fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

/// PHP's `TypeError` for argument `position` (from 0) of the constructor.
fn type_error(position: usize, name: &str, expected: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{CLASS}::__construct(): Argument #{} (${name}) must be of type {expected}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// The fallback renderer: an `ErrorRendererInterface` service, or a lazy
/// proxy of one (`LazyClosure`'s adapter), resolved on its first render.
fn fallback(value: &Value) -> Result<Option<Arc<dyn ErrorRendererInterface + Send + Sync>>> {
    if value.is_null() {
        return Ok(None);
    }
    if let Some(renderer) = ErrorRendererObject::of(value) {
        return Ok(Some(renderer));
    }
    if is_uninitialized_lazy_object(value)
        && value
            .as_object()
            .is_some_and(|o| o.instance_of(ERROR_RENDERER_INTERFACE))
    {
        let proxy = value.clone();
        let lazy = lazy_error_renderer(Arc::new(move || {
            let real = initialize_lazy_object(&proxy)
                .map_err(|e| PhpException::new(PhpClass::Error, e.message()).throwable())?;
            ErrorRendererObject::of(&real).ok_or_else(|| {
                PhpException::new(
                    PhpClass::Error,
                    format!(
                        "The lazy {ERROR_RENDERER_INTERFACE} gives a {} with no Rust renderer",
                        real.debug_type()
                    ),
                )
                .throwable()
            })
        }));
        return Ok(ErrorRendererObject::of(&lazy));
    }
    Err(type_error(
        2,
        "fallbackErrorRenderer",
        &format!("?{ERROR_RENDERER_INTERFACE}"),
        value,
    ))
}

fn construct(arguments: &PhpArray) -> Result<Value> {
    let serializer_value = argument(arguments, 0, "serializer");
    let serializer = ComponentObject::of(&serializer_value)
        .filter(|c| c.as_serializer().is_some())
        .ok_or_else(|| type_error(0, "serializer", SERIALIZER_INTERFACE, &serializer_value))?;
    let format_value = argument(arguments, 1, "format");
    let format = match &format_value {
        Value::String(format) => Format::Fixed(format.to_string_lossy().into_owned()),
        value => match value
            .as_object()
            .and_then(|o| o.downcast_ref::<PreferredFormatClosure>())
        {
            Some(closure) => Format::Preferred(closure.0.clone()),
            None => return Err(type_error(1, "format", "callable|string", value)),
        },
    };
    let fallback = fallback(&argument(arguments, 2, "fallbackErrorRenderer"))?;
    let debug_value = argument(arguments, 3, "debug");
    let debug = match &debug_value {
        Value::Bool(debug) => Debug::Bool(*debug),
        Value::Null => Debug::Bool(false),
        value => {
            renderer_debug(value).ok_or_else(|| type_error(3, "debug", "callable|bool", value))?
        }
    };
    Ok(ErrorRendererObject::value(
        CLASS,
        Arc::new(SerializerErrorRenderer::new(
            serializer, format, fallback, debug,
        )),
    ))
}

/// `SerializerErrorRenderer::getPreferredFormat($requestStack)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the container calls constructors and factories as fallible"
)]
fn get_preferred_format(arguments: &PhpArray) -> Result<Value> {
    let stack =
        RequestStackObject::stack(&argument(arguments, 0, "requestStack")).unwrap_or_default();
    Ok(Value::new_object(PreferredFormatClosure(stack)))
}

/// Declares the constructor and `getPreferredFormat()` to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    let mut metadata = registry
        .class(CLASS)
        .map_or_else(
            || ClassMetadata::class(CLASS).with_interfaces(&[ERROR_RENDERER_INTERFACE]),
            |c| (*c).clone(),
        )
        .with_constructor(construct);
    let implementation = MethodMetadata::default()
        .with_implementation(get_preferred_format)
        .implementation;
    match metadata
        .methods
        .iter_mut()
        .find(|m| m.name.eq_ignore_ascii_case("getPreferredFormat"))
    {
        Some(method) => method.implementation = implementation,
        None => metadata.methods.push(
            MethodMetadata::public("getPreferredFormat")
                .with_static(true)
                .with_return_type("Closure")
                .with_implementation(get_preferred_format),
        ),
    }
    registry.add_class(metadata);
}
