//! Port of Symfony\Component\ErrorHandler\Exception\FlattenException.php.
//!
//! A [`FlattenException`] keeps what an error page shows of a throwable:
//! its message, code, class, file, line, status code, status text, headers,
//! trace and the chain of previous throwables.
//!
//! Not ported:
//! - `createWithDataRepresentation()`, `setDataRepresentation()` and
//!   `getDataRepresentation()`: they clone the throwable with a
//!   `VarCloner` caster. There is no data, so `toArray()` gives
//!   `'data' => null`.
//!
//! The name of an anonymous class is rewritten when the class is declared
//! with var-dumper's class registry or the engine's: Rust has no
//! anonymous PHP classes.
//!
//! A Rust error has no file, line or trace (PLAN.md decision 23); a
//! [`Throwable`] gives them only when it has them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler Exception/FlattenException.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, Visibility};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::engine;
use crate::throwable::Throwable;

/// `Symfony\Component\ErrorHandler\Exception\FlattenException`.
#[derive(Debug, Clone, PartialEq)]
pub struct FlattenException {
    message: PhpString,
    code: Value,
    previous: Option<Arc<Self>>,
    trace: Vec<PhpArray>,
    trace_as_string: PhpString,
    class: String,
    status_code: i64,
    status_text: PhpString,
    headers: PhpArray,
    file: PhpString,
    line: i64,
    as_string: Option<PhpString>,
    data: Option<DataRepresentation>,
}

/// `getDataRepresentation()`: the exception's own properties, as the
/// error page shows them. PHP keeps var-dumper's `Data` and asks
/// reflection about the class; here the exception says it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DataRepresentation {
    /// The properties, without those of `\Exception` and `\Error`.
    pub properties: PhpArray,
    /// The file that declares the class, `""` when it is not known.
    pub class_file: PhpString,
    /// `instanceof HttpExceptionInterface`.
    pub is_http_exception: bool,
}

impl Default for FlattenException {
    fn default() -> Self {
        Self::new()
    }
}

impl FlattenException {
    /// `FlattenException::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\ErrorHandler\\Exception\\FlattenException";

    /// `new FlattenException()`, before its setters run: the uninitialized
    /// typed properties of PHP are empty values here.
    pub fn new() -> Self {
        Self {
            message: PhpString::default(),
            code: Value::Int(0),
            previous: None,
            trace: Vec::new(),
            trace_as_string: PhpString::default(),
            class: String::new(),
            status_code: 500,
            status_text: PhpString::default(),
            headers: PhpArray::new(),
            file: PhpString::default(),
            line: 0,
            as_string: None,
            data: None,
        }
    }

    /// `createFromThrowable($exception, $statusCode, $headers)`.
    pub fn create_from_throwable(
        exception: &dyn Throwable,
        status_code: Option<i64>,
        headers: PhpArray,
    ) -> Self {
        let mut headers = headers;
        let mut status_code = status_code;
        if let Some((code, http_headers)) = exception.http_status() {
            status_code = Some(code);
            headers = array_merge(&headers, &http_headers);
        } else if exception.is_request_exception() {
            status_code = Some(400);
        }
        let status_code = status_code.unwrap_or(500);
        let status_text = symfony_http_foundation::response::status_text(status_code)
            .unwrap_or("Whoops, looks like something went wrong.");

        let mut e = Self {
            message: PhpString::default(),
            code: exception.code(),
            previous: None,
            trace: Vec::new(),
            trace_as_string: PhpString::default(),
            class: String::new(),
            status_code,
            status_text: PhpString::from(status_text),
            headers,
            file: exception.file(),
            line: exception.line(),
            as_string: None,
            data: None,
        };
        e.set_class(exception.class())
            .set_message(exception.message());
        e.set_trace_from_throwable(exception);
        if let Some(previous) = exception.previous() {
            e.previous = Some(Arc::new(Self::create_from_throwable(
                &*previous,
                None,
                PhpArray::new(),
            )));
        }
        e
    }

    /// `createWithDataRepresentation($exception, $statusCode, $headers)`.
    pub fn create_with_data_representation(
        exception: &dyn Throwable,
        status_code: Option<i64>,
        headers: PhpArray,
    ) -> Self {
        let mut e = Self::create_from_throwable(exception, status_code, headers);
        e.data = Some(DataRepresentation {
            properties: exception.own_properties(),
            class_file: exception.class_file(),
            is_http_exception: exception.http_status().is_some(),
        });
        e
    }

    /// `getDataRepresentation()`: `None` when it was not created with one.
    pub(crate) fn get_data_representation(&self) -> Option<&DataRepresentation> {
        self.data.as_ref()
    }

    /// `toArray()`: this exception and its previous ones, each with its
    /// `message`, `class`, `trace` and `data` (always `null`).
    pub fn to_array(&self) -> PhpArray {
        let mut exceptions = vec![self];
        let all_previous = self.get_all_previous();
        exceptions.extend(all_previous.iter().map(AsRef::as_ref));
        PhpArray::list(exceptions.into_iter().map(|exception| {
            let mut entry = PhpArray::new();
            entry.insert("message", Value::String(exception.message.clone()));
            entry.insert(
                "class",
                Value::String(PhpString::from(exception.class.as_str())),
            );
            entry.insert("trace", Value::Array(exception.trace_array()));
            entry.insert("data", Value::Null);
            Value::Array(entry)
        }))
    }

    /// `getStatusCode()`.
    pub fn get_status_code(&self) -> i64 {
        self.status_code
    }

    /// `setStatusCode()`.
    pub fn set_status_code(&mut self, code: i64) -> &mut Self {
        self.status_code = code;
        self
    }

    /// `getHeaders()`.
    pub fn get_headers(&self) -> &PhpArray {
        &self.headers
    }

    /// `setHeaders()`.
    pub fn set_headers(&mut self, headers: PhpArray) -> &mut Self {
        self.headers = headers;
        self
    }

    /// `getClass()`.
    pub fn get_class(&self) -> &str {
        &self.class
    }

    /// `setClass()`.
    pub fn set_class(&mut self, class: impl Into<String>) -> &mut Self {
        let class = class.into();
        self.class = if class.contains("@anonymous\0") {
            anonymous_class_name(&class)
        } else {
            class
        };
        self
    }

    /// `getFile()`.
    pub fn get_file(&self) -> &PhpString {
        &self.file
    }

    /// `setFile()`.
    pub fn set_file(&mut self, file: impl Into<PhpString>) -> &mut Self {
        self.file = file.into();
        self
    }

    /// `getLine()`.
    pub fn get_line(&self) -> i64 {
        self.line
    }

    /// `setLine()`.
    pub fn set_line(&mut self, line: i64) -> &mut Self {
        self.line = line;
        self
    }

    /// `getStatusText()`.
    pub fn get_status_text(&self) -> &PhpString {
        &self.status_text
    }

    /// `setStatusText()`.
    pub fn set_status_text(&mut self, status_text: impl Into<PhpString>) -> &mut Self {
        self.status_text = status_text.into();
        self
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &PhpString {
        &self.message
    }

    /// `setMessage()`.
    pub fn set_message(&mut self, message: impl Into<PhpString>) -> &mut Self {
        let message = message.into();
        self.message = if has_anonymous_class(message.as_bytes()) {
            PhpString::from(parse_anonymous_class(message.as_bytes()))
        } else {
            message
        };
        self
    }

    /// `getCode()`: an int, or a string (`PDOException`).
    pub fn get_code(&self) -> &Value {
        &self.code
    }

    /// `setCode()`.
    pub fn set_code(&mut self, code: Value) -> &mut Self {
        self.code = code;
        self
    }

    /// `getPrevious()`: shared, as a PHP object is.
    pub fn get_previous(&self) -> Option<&Arc<Self>> {
        self.previous.as_ref()
    }

    /// `setPrevious()`.
    pub fn set_previous(&mut self, previous: Option<Arc<Self>>) -> &mut Self {
        self.previous = previous;
        self
    }

    /// `getAllPrevious()`.
    pub fn get_all_previous(&self) -> Vec<Arc<Self>> {
        let mut exceptions = Vec::new();
        let mut e = self.previous.as_ref();
        while let Some(previous) = e {
            exceptions.push(Arc::clone(previous));
            e = previous.previous.as_ref();
        }
        exceptions
    }

    /// `getTrace()`: the frames, the throw site first.
    pub fn get_trace(&self) -> &[PhpArray] {
        &self.trace
    }

    fn trace_array(&self) -> PhpArray {
        PhpArray::list(self.trace.iter().cloned().map(Value::Array))
    }

    /// `setTraceFromThrowable()`.
    pub fn set_trace_from_throwable(&mut self, throwable: &dyn Throwable) -> &mut Self {
        self.trace_as_string = throwable.trace_as_string();
        self.set_trace(
            &throwable.trace(),
            Some(throwable.file()),
            Some(throwable.line()),
        )
    }

    /// `setTrace($trace, $file, $line)`.
    pub fn set_trace(
        &mut self,
        trace: &[PhpArray],
        file: Option<PhpString>,
        line: Option<i64>,
    ) -> &mut Self {
        let empty = || Value::String(PhpString::default());
        let mut first = PhpArray::new();
        first.insert("namespace", empty());
        first.insert("short_class", empty());
        first.insert("class", empty());
        first.insert("type", empty());
        first.insert("function", empty());
        first.insert("file", file.map_or(Value::Null, Value::String));
        first.insert("line", line.map_or(Value::Null, Value::Int));
        first.insert("args", Value::Array(PhpArray::new()));
        self.trace = vec![first];

        for entry in trace {
            let field = |name: &str| {
                entry
                    .get(&Key::from(name))
                    .filter(|value| !value.is_null())
                    .cloned()
            };
            let (namespace, class) = if let Some(Value::String(full)) = field("class") {
                let mut parts: Vec<&[u8]> = full.as_bytes().split(|b| *b == b'\\').collect();
                let class = PhpString::from(parts.pop().unwrap_or_default());
                (PhpString::from(parts.join(&b'\\').as_slice()), class)
            } else {
                (PhpString::default(), PhpString::default())
            };
            let mut frame = PhpArray::new();
            frame.insert("namespace", Value::String(namespace));
            frame.insert("short_class", Value::String(class));
            frame.insert("class", field("class").unwrap_or_else(empty));
            frame.insert("type", field("type").unwrap_or_else(empty));
            frame.insert("function", field("function").unwrap_or(Value::Null));
            frame.insert("file", field("file").unwrap_or(Value::Null));
            frame.insert("line", field("line").unwrap_or(Value::Null));
            let args = match field("args") {
                Some(Value::Array(args)) => flatten_args(&args, 0, &mut 0).unwrap_or_else(|| {
                    PhpArray::list([Value::Array(PhpArray::list([
                        Value::from("array"),
                        Value::from(TOO_MANY_ARGS),
                    ]))])
                }),
                _ => PhpArray::new(),
            };
            frame.insert("args", Value::Array(args));
            self.trace.push(frame);
        }
        self
    }

    /// The private properties `serialize()` writes, in declaration order
    /// (without `dataRepresentation`, which PHP leaves out when it is not
    /// set, and which only the error page sets). `previous` is given to
    /// `previous_value`, which makes the object a serializer writes.
    pub fn serialized_properties(&self, previous_value: &dyn Fn(&Arc<Self>) -> Value) -> PhpArray {
        let name = |property: &str| format!("\0{}\0{property}", Self::CLASS);
        let mut properties = PhpArray::new();
        properties.insert(name("message"), Value::String(self.message.clone()));
        properties.insert(name("code"), self.code.clone());
        properties.insert(
            name("previous"),
            self.previous.as_ref().map_or(Value::Null, previous_value),
        );
        properties.insert(name("trace"), Value::Array(self.trace_array()));
        properties.insert(
            name("traceAsString"),
            Value::String(self.trace_as_string.clone()),
        );
        properties.insert(
            name("class"),
            Value::String(PhpString::from(self.class.as_str())),
        );
        properties.insert(name("statusCode"), Value::Int(self.status_code));
        properties.insert(name("statusText"), Value::String(self.status_text.clone()));
        properties.insert(name("headers"), Value::Array(self.headers.clone()));
        properties.insert(name("file"), Value::String(self.file.clone()));
        properties.insert(name("line"), Value::Int(self.line));
        properties.insert(
            name("asString"),
            self.as_string.clone().map_or(Value::Null, Value::String),
        );
        properties
    }

    /// An exception from the properties `unserialize()` read (by their
    /// declared names), as PHP assigns them; `previous` is what
    /// `previous_of` finds in the value of that property.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for a value its typed property refuses, and its
    /// `Error` for a property the data leaves unset.
    pub fn from_serialized_properties(
        properties: &[(String, Value)],
        previous_of: &dyn Fn(&Value) -> Option<Arc<Self>>,
    ) -> Result<Self, Thrown> {
        let type_error = |property: &str, declared: &str, value: &Value| {
            Thrown::new(
                "TypeError",
                format!(
                    "Cannot assign {} to property {}::${property} of type {declared}",
                    type_name(value),
                    Self::CLASS
                ),
                0,
            )
        };
        let mut message = None;
        let mut code = None;
        let mut previous = None;
        let mut trace = None;
        let mut trace_as_string = None;
        let mut class = None;
        let mut status_code = None;
        let mut status_text = None;
        let mut headers = None;
        let mut file = None;
        let mut line = None;
        let mut as_string = None;
        for (name, value) in properties {
            match (name.as_str(), value) {
                ("message", Value::String(s)) => message = Some(s.clone()),
                ("code", Value::Int(_) | Value::String(_)) => code = Some(value.clone()),
                ("previous", Value::Null) => previous = None,
                ("previous", value) => {
                    previous = Some(
                        previous_of(value).ok_or_else(|| type_error("previous", "?self", value))?,
                    );
                }
                ("trace", Value::Array(frames)) => {
                    trace = Some(
                        frames
                            .values()
                            .map(|frame| match frame {
                                Value::Array(frame) => frame.clone(),
                                _ => PhpArray::new(),
                            })
                            .collect::<Vec<_>>(),
                    );
                }
                ("traceAsString", Value::String(s)) => trace_as_string = Some(s.clone()),
                ("class", Value::String(s)) => class = Some(s.to_string_lossy().into_owned()),
                ("statusCode", Value::Int(i)) => status_code = Some(*i),
                ("statusText", Value::String(s)) => status_text = Some(s.clone()),
                ("headers", Value::Array(a)) => headers = Some(a.clone()),
                ("file", Value::String(s)) => file = Some(s.clone()),
                ("line", Value::Int(i)) => line = Some(*i),
                ("asString", Value::Null) => as_string = None,
                ("asString", Value::String(s)) => as_string = Some(s.clone()),
                ("message" | "traceAsString" | "class" | "statusText" | "file", value) => {
                    return Err(type_error(name, "string", value));
                }
                ("code", value) => return Err(type_error(name, "string|int", value)),
                ("trace" | "headers", value) => return Err(type_error(name, "array", value)),
                ("statusCode" | "line", value) => return Err(type_error(name, "int", value)),
                ("asString", value) => return Err(type_error(name, "?string", value)),
                _ => {}
            }
        }
        let uninitialized = |property: &str| {
            Thrown::new(
                "Error",
                format!(
                    "Typed property {}::${property} must not be accessed before initialization",
                    Self::CLASS
                ),
                0,
            )
        };
        Ok(Self {
            message: message.ok_or_else(|| uninitialized("message"))?,
            code: code.ok_or_else(|| uninitialized("code"))?,
            previous,
            trace: trace.ok_or_else(|| uninitialized("trace"))?,
            trace_as_string: trace_as_string.ok_or_else(|| uninitialized("traceAsString"))?,
            class: class.ok_or_else(|| uninitialized("class"))?,
            status_code: status_code.ok_or_else(|| uninitialized("statusCode"))?,
            status_text: status_text.ok_or_else(|| uninitialized("statusText"))?,
            headers: headers.ok_or_else(|| uninitialized("headers"))?,
            file: file.ok_or_else(|| uninitialized("file"))?,
            line: line.ok_or_else(|| uninitialized("line"))?,
            as_string,
            data: None,
        })
    }

    /// `getTraceAsString()`.
    pub fn get_trace_as_string(&self) -> &PhpString {
        &self.trace_as_string
    }

    /// `(new \ReflectionProperty(FlattenException::class, 'trace'))
    /// ->setValue($exception, $trace)`: the frames as given.
    pub fn set_raw_trace(&mut self, trace: Vec<PhpArray>) -> &mut Self {
        self.trace = trace;
        self
    }

    /// `(new \ReflectionProperty(FlattenException::class,
    /// 'traceAsString'))->setValue($exception, $traceAsString)`.
    pub fn set_trace_as_string(&mut self, trace_as_string: impl Into<PhpString>) -> &mut Self {
        self.trace_as_string = trace_as_string.into();
        self
    }

    /// `setAsString()`.
    pub fn set_as_string(&mut self, as_string: Option<PhpString>) -> &mut Self {
        self.as_string = as_string;
        self
    }

    /// `getAsString()`: `__toString()` of the throwable, oldest previous
    /// first.
    pub fn get_as_string(&self) -> PhpString {
        if let Some(as_string) = &self.as_string {
            return as_string.clone();
        }
        let all_previous = self.get_all_previous();
        let mut chain: Vec<&Self> = vec![self];
        chain.extend(all_previous.iter().map(AsRef::as_ref));

        let mut message: Vec<u8> = Vec::new();
        for (index, exception) in chain.into_iter().rev().enumerate() {
            if index > 0 {
                message.extend_from_slice(b"Next ");
            }
            message.extend_from_slice(exception.class.as_bytes());
            if !exception.message.as_bytes().is_empty() {
                message.extend_from_slice(b": ");
                message.extend_from_slice(exception.message.as_bytes());
            }
            message.extend_from_slice(b" in ");
            message.extend_from_slice(exception.file.as_bytes());
            message.push(b':');
            message.extend_from_slice(exception.line.to_string().as_bytes());
            message.extend_from_slice(b"\nStack trace:\n");
            message.extend_from_slice(exception.trace_as_string.as_bytes());
            message.extend_from_slice(b"\n\n");
        }
        // rtrim(): " \n\r\t\v\0".
        while message
            .last()
            .is_some_and(|b| matches!(b, b' ' | b'\n' | b'\r' | b'\t' | 0x0b | 0))
        {
            message.pop();
        }
        PhpString::from(message.as_slice())
    }
}

/// The getters a controller or a template calls on the object.
const METHODS: [&str; 13] = [
    "getStatusCode",
    "getHeaders",
    "getClass",
    "getFile",
    "getLine",
    "getStatusText",
    "getMessage",
    "getCode",
    "getPrevious",
    "getAllPrevious",
    "getTrace",
    "getTraceAsString",
    "getAsString",
];

/// The declared properties, for `(array)` casts and dumps.
static CLASS_INFO: LazyLock<ClassInfo> = LazyLock::new(|| {
    [
        ("message", "string"),
        ("code", "string|int"),
        ("previous", "?self"),
        ("trace", "array"),
        ("traceAsString", "string"),
        ("class", "string"),
        ("statusCode", "int"),
        ("statusText", "string"),
        ("headers", "array"),
        ("file", "string"),
        ("line", "int"),
        ("asString", "?string"),
        (
            "dataRepresentation",
            "Symfony\\Component\\VarDumper\\Cloner\\Data",
        ),
    ]
    .into_iter()
    .fold(
        ClassInfo::new(FlattenException::CLASS),
        |info, (name, ty)| {
            info.property(
                PropertyInfo::new(name)
                    .typed(ty)
                    .visibility(Visibility::Private),
            )
        },
    )
});

/// A `FlattenException` as a PHP object (a controller's `$exception`
/// argument): its getters.
impl PhpObject for FlattenException {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// `(array) $e`: the private properties in declaration order;
    /// `$dataRepresentation` is never set here, so it is uninitialized.
    fn properties(&self) -> PhpArray {
        let key = |name: &str| Key::from_bytes(format!("\0{}\0{name}", Self::CLASS).as_bytes());
        let mut a = PhpArray::new();
        a.insert(key("message"), Value::String(self.message.clone()));
        a.insert(key("code"), self.code.clone());
        a.insert(
            key("previous"),
            self.previous
                .as_ref()
                .map_or(Value::Null, |p| Value::new_object(Self::clone(p))),
        );
        a.insert(key("trace"), Value::Array(self.trace_array()));
        a.insert(
            key("traceAsString"),
            Value::String(self.trace_as_string.clone()),
        );
        a.insert(
            key("class"),
            Value::String(PhpString::from(self.class.as_str())),
        );
        a.insert(key("statusCode"), Value::Int(self.status_code));
        a.insert(key("statusText"), Value::String(self.status_text.clone()));
        a.insert(key("headers"), Value::Array(self.headers.clone()));
        a.insert(key("file"), Value::String(self.file.clone()));
        a.insert(key("line"), Value::Int(self.line));
        a.insert(
            key("asString"),
            self.as_string.clone().map_or(Value::Null, Value::String),
        );
        a
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&CLASS_INFO)
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(Self::CLASS)
    }

    fn methods(&self) -> Vec<String> {
        METHODS.iter().map(|m| (*m).to_owned()).collect()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let method = METHODS.iter().find(|m| m.eq_ignore_ascii_case(name))?;
        let object = |e: &Arc<Self>| Value::new_object(Self::clone(e));
        Some(Ok(match *method {
            "getStatusCode" => Value::Int(self.status_code),
            "getHeaders" => Value::Array(self.headers.clone()),
            "getClass" => Value::String(PhpString::from(self.class.as_str())),
            "getFile" => Value::String(self.file.clone()),
            "getLine" => Value::Int(self.line),
            "getStatusText" => Value::String(self.status_text.clone()),
            "getMessage" => Value::String(self.message.clone()),
            "getCode" => self.code.clone(),
            "getPrevious" => self.previous.as_ref().map_or(Value::Null, object),
            "getAllPrevious" => {
                Value::Array(PhpArray::list(self.get_all_previous().iter().map(object)))
            }
            "getTrace" => Value::Array(self.trace_array()),
            "getTraceAsString" => Value::String(self.trace_as_string.clone()),
            _ => Value::String(self.get_as_string()),
        }))
    }
}

/// How PHP names a value's type in a `TypeError`.
fn type_name(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(true) => "true".to_owned(),
        Value::Bool(false) => "false".to_owned(),
        Value::Int(_) => "int".to_owned(),
        Value::Float(_) => "float".to_owned(),
        Value::String(_) => "string".to_owned(),
        Value::Array(_) => "array".to_owned(),
        Value::Object(o) => o.class().to_owned(),
        Value::Resource(_) => "resource".to_owned(),
    }
}

/// `array_merge($a, $b)`: string keys of `$b` overwrite, int keys are
/// renumbered.
fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut result = PhpArray::new();
    let mut next = 0_i64;
    for (key, value) in a.iter().chain(b.iter()) {
        match key {
            Key::Int(_) => {
                result.insert(next, value.clone());
                next += 1;
            }
            Key::Str(_) => result.insert(key.clone(), value.clone()),
        }
    }
    result
}

/// What stands for the arguments (or the array in them) that have too many
/// entries.
const TOO_MANY_ARGS: &str = "*SKIPPED over 10000 entries*";

/// `flattenArgs()`: each argument as `[type, value]`; objects by class.
/// `None` when there are more than 10000 entries.
fn flatten_args(args: &PhpArray, level: usize, count: &mut usize) -> Option<PhpArray> {
    let pair =
        |kind: &str, value: Value| PhpArray::list([Value::String(PhpString::from(kind)), value]);
    let mut result = PhpArray::new();
    for (key, value) in args.iter() {
        *count += 1;
        if *count > 10_000 {
            return None;
        }
        let flat = match value {
            Value::Object(object) if object.class() == "__PHP_Incomplete_Class" => {
                let name = object
                    .properties()
                    .get(&Key::from("__PHP_Incomplete_Class_Name"))
                    .cloned()
                    .unwrap_or(Value::Null);
                pair("incomplete-object", name)
            }
            Value::Object(object) => pair("object", Value::String(PhpString::from(object.class()))),
            Value::Array(_) if level > 10 => pair(
                "array",
                Value::String(PhpString::from("*DEEP NESTED ARRAY*")),
            ),
            Value::Array(array) => pair(
                "array",
                flatten_args(array, level + 1, count)
                    .map_or_else(|| Value::from(TOO_MANY_ARGS), Value::Array),
            ),
            Value::Null => pair("null", Value::Null),
            Value::Bool(_) => pair("boolean", value.clone()),
            Value::Int(_) => pair("integer", value.clone()),
            Value::Float(_) => pair("float", value.clone()),
            Value::Resource(resource) => pair(
                "resource",
                Value::String(PhpString::from(
                    php2rs_compatibility_tools::value::stream::get_resource_type(resource),
                )),
            ),
            Value::String(_) => pair("string", value.clone()),
        };
        result.insert(key.clone(), Value::Array(flat));
    }
    Some(result)
}

/// `str_contains($message, "@anonymous\0")`.
pub(crate) fn has_anonymous_class(message: &[u8]) -> bool {
    const MARK: &[u8] = b"@anonymous\0";
    message.windows(MARK.len()).any(|w| w == MARK)
}

/// The parent (or first interface) of an anonymous class, followed by
/// `@anonymous`.
fn anonymous_class_name(class: &str) -> String {
    let base = engine::get_parent_class(class)
        .or_else(|| engine::class_implements(class).into_iter().next())
        .unwrap_or_else(|| "class".to_owned());
    format!("{base}@anonymous")
}

/// `parseAnonymousClass($message)`: an anonymous class's name becomes its
/// parent's (or first interface's) followed by `@anonymous`.
pub(crate) fn parse_anonymous_class(message: &[u8]) -> Vec<u8> {
    let Ok(pattern) = php2rs_compatibility_tools::regex::Pcre::new(
        br"/[a-zA-Z_\x7f-\xff][\\a-zA-Z0-9_\x7f-\xff]*+@anonymous\x00.*?\.php(?:0x?|:[0-9]++\$)?[0-9a-fA-F]++/",
    ) else {
        return message.to_vec();
    };
    pattern
        .replace_callback(message, |groups| {
            let name = groups.first().copied().flatten().unwrap_or_default();
            let class = String::from_utf8_lossy(name);
            if engine::class(&class).is_none() {
                return name.to_vec();
            }
            anonymous_class_name(&class).into_bytes()
        })
        .unwrap_or_else(|_| message.to_vec())
}
