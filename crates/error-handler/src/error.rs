//! Port of Symfony\Component\ErrorHandler\Error\*.php and
//! ThrowableUtils.php: the errors the error handler and its enhancers
//! create, as [`Thrown`] values of their class, and what PHP's
//! `\Throwable` gives of a [`Thrown`] (its `file`, `line`, `trace` and
//! `severity` properties, `instanceof`, `__toString()`).
//!
//! A `FatalError` keeps `getError()` (without its `trace` entry) in its
//! `error` property and the trace it was given in `trace`. With no trace
//! given, PHP would ask Xdebug for one; Rust has none, so it is empty.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler Error/FatalError.php Error/OutOfMemoryError.php Error/MaxExecutionTimeError.php Error/ClassNotFoundError.php Error/UndefinedFunctionError.php Error/UndefinedMethodError.php ThrowableUtils.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};

use crate::engine::{self, ClassEntry, E_ERROR, E_PARSE, E_RECOVERABLE_ERROR};
use crate::exception::silenced_error_context::SilencedErrorContext;

/// `Symfony\Component\ErrorHandler\Error\FatalError`.
pub const FATAL_ERROR: &str = "Symfony\\Component\\ErrorHandler\\Error\\FatalError";
/// `Symfony\Component\ErrorHandler\Error\OutOfMemoryError`.
pub const OUT_OF_MEMORY_ERROR: &str = "Symfony\\Component\\ErrorHandler\\Error\\OutOfMemoryError";
/// `Symfony\Component\ErrorHandler\Error\MaxExecutionTimeError`.
pub const MAX_EXECUTION_TIME_ERROR: &str =
    "Symfony\\Component\\ErrorHandler\\Error\\MaxExecutionTimeError";
/// `Symfony\Component\ErrorHandler\Error\ClassNotFoundError`.
pub const CLASS_NOT_FOUND_ERROR: &str =
    "Symfony\\Component\\ErrorHandler\\Error\\ClassNotFoundError";
/// `Symfony\Component\ErrorHandler\Error\UndefinedFunctionError`.
pub const UNDEFINED_FUNCTION_ERROR: &str =
    "Symfony\\Component\\ErrorHandler\\Error\\UndefinedFunctionError";
/// `Symfony\Component\ErrorHandler\Error\UndefinedMethodError`.
pub const UNDEFINED_METHOD_ERROR: &str =
    "Symfony\\Component\\ErrorHandler\\Error\\UndefinedMethodError";

/// Declares this module's classes in [`engine`]'s class table (once per
/// thread, as PHP loads them).
pub fn register_classes() {
    if engine::class(FATAL_ERROR).is_some() {
        return;
    }
    engine::declare_class(ClassEntry::class(FATAL_ERROR).extends("Error"));
    engine::declare_class(ClassEntry::class(OUT_OF_MEMORY_ERROR).extends(FATAL_ERROR));
    engine::declare_class(ClassEntry::class(MAX_EXECUTION_TIME_ERROR).extends(FATAL_ERROR));
    for class in [
        CLASS_NOT_FOUND_ERROR,
        UNDEFINED_FUNCTION_ERROR,
        UNDEFINED_METHOD_ERROR,
    ] {
        engine::declare_class(ClassEntry::class(class).extends("Error"));
    }
}

/// `$throwable instanceof $class`.
pub fn instance_of(throwable: &Thrown, class: &str) -> bool {
    register_classes();
    let class = class.trim_start_matches('\\');
    if class.eq_ignore_ascii_case("Throwable") {
        return true;
    }
    if engine::class(&throwable.class).is_some() {
        return engine::is_a(&throwable.class, class);
    }
    // a class not declared here is an exception class
    throwable.class.eq_ignore_ascii_case(class) || engine::is_a("Exception", class)
}

/// `$e instanceof \Error`.
pub fn is_error(throwable: &Thrown) -> bool {
    instance_of(throwable, "Error")
}

/// `getFile()`.
pub fn file(throwable: &Thrown) -> PhpString {
    match throwable.property("file") {
        Some(Value::String(file)) => file.clone(),
        _ => PhpString::default(),
    }
}

/// `getLine()`.
pub fn line(throwable: &Thrown) -> i64 {
    match throwable.property("line") {
        Some(Value::Int(line)) => *line,
        _ => 0,
    }
}

/// `getTrace()`.
pub fn trace(throwable: &Thrown) -> PhpArray {
    match throwable.property("trace") {
        Some(Value::Array(trace)) => trace.clone(),
        _ => PhpArray::new(),
    }
}

/// `ErrorException::getSeverity()`: `E_ERROR` when the property is unset,
/// as `new \ErrorException($message)` gives.
pub fn severity(throwable: &Thrown) -> i64 {
    match throwable.property("severity") {
        Some(Value::Int(severity)) => *severity,
        _ => E_ERROR,
    }
}

/// `new \ErrorException($message, $code, $severity, $filename, $line)`.
pub fn error_exception(message: &[u8], code: i64, severity: i64, file: &[u8], line: i64) -> Thrown {
    Thrown::new("ErrorException", message, code)
        .with_property("severity", Value::Int(severity))
        .with_property("file", Value::String(PhpString::from(file)))
        .with_property("line", Value::Int(line))
}

/// `FatalError::getError()`.
pub fn get_error(throwable: &Thrown) -> PhpArray {
    match throwable.property("error") {
        Some(Value::Array(error)) => error.clone(),
        _ => PhpArray::new(),
    }
}

/// `new FatalError($message, $code, $error, $traceOffset, $traceArgs,
/// $trace)` (or `OutOfMemoryError`, `MaxExecutionTimeError`: `class`).
pub fn fatal_error(
    class: &str,
    message: &[u8],
    code: i64,
    mut error: PhpArray,
    trace_args: bool,
    trace: Option<PhpArray>,
) -> Thrown {
    error.remove(&Key::from("trace"));
    let trace = trace.map(|trace| {
        if trace_args {
            return trace;
        }
        let mut out = PhpArray::new();
        for (index, frame) in trace.iter() {
            let mut frame = frame.clone();
            if let Value::Array(frame) = &mut frame {
                frame.remove(&Key::from("args"));
                frame.remove(&Key::from("this"));
            }
            out.insert(index.clone(), frame);
        }
        out
    });
    let mut thrown = Thrown::new(class, message, code);
    if let Some(file) = error.get(&Key::from("file")) {
        thrown = thrown.with_property("file", file.clone());
    }
    if let Some(line) = error.get(&Key::from("line")) {
        thrown = thrown.with_property("line", line.clone());
    }
    thrown
        .with_property("trace", Value::Array(trace.unwrap_or_default()))
        .with_property("error", Value::Array(error))
}

/// `new ClassNotFoundError($message, $previous)` (or
/// `UndefinedFunctionError`, `UndefinedMethodError`: `class`): the
/// previous error's code, file, line and trace, and its previous one.
pub fn enhanced_error(class: &str, message: &[u8], previous: &Thrown) -> Thrown {
    let mut thrown = Thrown::new(class, message, previous.code)
        .with_property("file", Value::String(file(previous)))
        .with_property("line", Value::Int(line(previous)))
        .with_property("trace", Value::Array(trace(previous)));
    thrown.previous.clone_from(&previous.previous);
    thrown
}

/// `ThrowableUtils::getSeverity($throwable)`.
pub fn get_severity(throwable: &Thrown) -> i64 {
    if instance_of(throwable, "ErrorException") {
        return severity(throwable);
    }
    if instance_of(throwable, "ParseError") {
        return E_PARSE;
    }
    if instance_of(throwable, "TypeError") {
        return E_RECOVERABLE_ERROR;
    }
    E_ERROR
}

/// `ThrowableUtils::getSeverity($context)` for a silenced error.
pub const fn get_silenced_severity(context: &SilencedErrorContext) -> i64 {
    context.get_severity()
}

/// `(string) $throwable`: PHP's text, the previous throwables first, each
/// with its trace ([`trace_as_string`]).
pub fn to_string(throwable: &Thrown) -> Vec<u8> {
    let mut chain = vec![throwable];
    let mut current = throwable;
    while let Some(previous) = current.previous.as_deref() {
        chain.push(previous);
        current = previous;
    }
    let mut out = Vec::new();
    for (i, t) in chain.iter().rev().enumerate() {
        if i > 0 {
            out.extend_from_slice(b"\n\nNext ");
        }
        out.extend_from_slice(t.class.as_bytes());
        if !t.message.as_bytes().is_empty() {
            out.extend_from_slice(b": ");
            out.extend_from_slice(t.message.as_bytes());
        }
        out.extend_from_slice(b" in ");
        out.extend_from_slice(file(t).as_bytes());
        out.push(b':');
        out.extend_from_slice(line(t).to_string().as_bytes());
        out.extend_from_slice(b"\nStack trace:\n");
        out.extend_from_slice(&trace_as_string(t));
    }
    out
}

/// `$throwable->getTraceAsString()`: one line per frame of
/// [`trace()`], then `{main}`. A frame with no `args` has none, without a
/// warning (`FatalErrorTest`).
pub fn trace_as_string(throwable: &Thrown) -> Vec<u8> {
    let mut out = Vec::new();
    let mut index = 0;
    for (_, frame) in trace(throwable).iter() {
        let Value::Array(frame) = frame else {
            continue;
        };
        let text = |key: &str| match frame.get(&Key::from(key)) {
            Some(Value::String(s)) => s.as_bytes().to_vec(),
            Some(Value::Int(i)) => i.to_string().into_bytes(),
            _ => Vec::new(),
        };
        out.extend_from_slice(format!("#{index} ").as_bytes());
        if frame.get(&Key::from("file")).is_some() {
            out.extend_from_slice(&text("file"));
            out.push(b'(');
            out.extend_from_slice(&text("line"));
            out.extend_from_slice(b"): ");
        } else {
            out.extend_from_slice(b"[internal function]: ");
        }
        out.extend_from_slice(&text("class"));
        out.extend_from_slice(&text("type"));
        out.extend_from_slice(&text("function"));
        out.push(b'(');
        if let Some(Value::Array(args)) = frame.get(&Key::from("args")) {
            for (i, (_, arg)) in args.iter().enumerate() {
                if i > 0 {
                    out.extend_from_slice(b", ");
                }
                out.extend_from_slice(&trace_arg(arg));
            }
        }
        out.extend_from_slice(b")\n");
        index += 1;
    }
    out.extend_from_slice(format!("#{index} {{main}}").as_bytes());
    out
}

/// An argument in a trace line: a string is quoted and cut after 15
/// bytes, as PHP's `exception_string_param_max_len` default.
fn trace_arg(arg: &Value) -> Vec<u8> {
    match arg {
        Value::Null => b"NULL".to_vec(),
        Value::Bool(true) => b"true".to_vec(),
        Value::Bool(false) => b"false".to_vec(),
        Value::String(s) => {
            let bytes = s.as_bytes();
            let mut out = vec![b'\''];
            out.extend_from_slice(&bytes[..bytes.len().min(15)]);
            out.extend_from_slice(if bytes.len() > 15 { b"...'" } else { b"'" });
            out
        }
        Value::Array(_) => b"Array".to_vec(),
        Value::Object(object) => format!("Object({})", object.class()).into_bytes(),
        other => other
            .to_php_string()
            .map_or_else(Vec::new, |s| s.as_bytes().to_vec()),
    }
}
