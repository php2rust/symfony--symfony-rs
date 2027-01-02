//! Port of Symfony\Component\VarDumper\Caster\ExceptionCaster.php: the
//! casters of backtraces (`TraceStub`, `FrameStub`), of PHP exceptions
//! ([`crate::exception_object::ExceptionObject`]), of a
//! `FlattenException` and of a `SilencedErrorContext`.
//!
//! Rust errors are not PHP `\Exception`/`\Error` objects: the exceptions
//! cast are the `ExceptionObject`s a program builds, with the trace it
//! gives. `castThrowingCasterException()` is not ported. A frame of a
//! Twig template is shown from the template's source when the frame has
//! the template object, or when its class was registered with
//! [`crate::reflection::register_twig_template`]. A function's signature
//! in an excerpt comes from [`crate::reflection::function`].
//!
//! `$srcContext` and `$traceArgs` are static properties in PHP; here they
//! are kept per thread ([`set_src_context`], [`set_trace_args`]), as is
//! the cache of source excerpts.
//!
//! Upstream: symfony/var-dumper Caster/ExceptionCaster.php

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value::path::to_path;
use php2rs_compatibility_tools::value::reflection::ParameterKind;
use php2rs_compatibility_tools::value::url::rawurlencode;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use super::caster::Caster;
use super::{
    args_stub, class_stub, const_stub, cut_stub, enum_stub, frame_stub, link_stub,
    previous_exception_stub, trace_stub,
};
use crate::cloner::stub::{Kind, Stub, StubObject, TraceOptions};
use crate::reflection::{self, FunctionInfo};

/// The class `castFlattenException()` is registered for.
pub const FLATTEN_EXCEPTION: &str = "Symfony\\Component\\ErrorHandler\\Exception\\FlattenException";

/// The class `castSilencedErrorContext()` is registered for.
pub const SILENCED_ERROR_CONTEXT: &str =
    "Symfony\\Component\\ErrorHandler\\Exception\\SilencedErrorContext";

/// `ExceptionCaster::$errorTypes`.
pub const ERROR_TYPES: [(i64, &str); 15] = [
    (8192, "E_DEPRECATED"),
    (16384, "E_USER_DEPRECATED"),
    (4096, "E_RECOVERABLE_ERROR"),
    (1, "E_ERROR"),
    (2, "E_WARNING"),
    (4, "E_PARSE"),
    (8, "E_NOTICE"),
    (16, "E_CORE_ERROR"),
    (32, "E_CORE_WARNING"),
    (64, "E_COMPILE_ERROR"),
    (128, "E_COMPILE_WARNING"),
    (256, "E_USER_ERROR"),
    (512, "E_USER_WARNING"),
    (1024, "E_USER_NOTICE"),
    (2048, "E_STRICT"),
];

thread_local! {
    static SRC_CONTEXT: Cell<i64> = const { Cell::new(1) };
    static TRACE_ARGS: Cell<bool> = const { Cell::new(true) };
    static FRAMES_CACHE: RefCell<HashMap<Vec<u8>, Arc<StubObject>>> = RefCell::new(HashMap::new());
}

/// `ExceptionCaster::$srcContext`: the lines shown around a frame's line
/// (negative: no source).
pub fn src_context() -> i64 {
    SRC_CONTEXT.with(Cell::get)
}

/// `ExceptionCaster::$srcContext = $lines`.
pub fn set_src_context(lines: i64) {
    SRC_CONTEXT.with(|c| c.set(lines));
}

/// `ExceptionCaster::$traceArgs`: whether traces show the arguments.
pub fn trace_args() -> bool {
    TRACE_ARGS.with(Cell::get)
}

/// `ExceptionCaster::$traceArgs = $keep`.
pub fn set_trace_args(keep: bool) {
    TRACE_ARGS.with(|c| c.set(keep));
}

fn virtual_key(name: &str) -> Key {
    Key::from_bytes(format!("{}{name}", Caster::PREFIX_VIRTUAL).as_bytes())
}

fn field<'a>(frame: &'a PhpArray, name: &str) -> Option<&'a Value> {
    frame.get(&Key::from(name)).filter(|v| !v.is_null())
}

fn text(frame: &PhpArray, name: &str) -> Vec<u8> {
    field(frame, name).map_or_else(Vec::new, |v| crate::string(v).as_bytes().to_vec())
}

/// `substr_replace($s, $insert, 2, 0)`.
fn insert_at_2(s: &[u8], insert: &[u8]) -> Vec<u8> {
    let at = s.len().min(2);
    [&s[..at], insert, &s[at..]].concat()
}

/// `castSilencedErrorContext()`.
pub fn cast_silenced_error_context(mut a: PhpArray) -> PhpArray {
    let s_prefix = format!("\0{SILENCED_ERROR_CONTEXT}\0");
    let key = |name: &str| Key::from_bytes(format!("{s_prefix}{name}").as_bytes());

    let Some(severity) = a.get(&key("severity")).filter(|v| !v.is_null()).cloned() else {
        return a;
    };
    if let Value::Int(severity) = severity
        && let Some((_, name)) = ERROR_TYPES.iter().find(|(t, _)| *t == severity)
    {
        a.insert(
            key("severity"),
            const_stub::new(name, Some(Value::Int(severity))).to_value(),
        );
    }

    let mut first = PhpArray::new();
    first.insert("file", a.get(&key("file")).cloned().unwrap_or(Value::Null));
    first.insert("line", a.get(&key("line")).cloned().unwrap_or(Value::Null));
    let mut trace = vec![Value::Array(first)];
    if let Some(Value::Array(rest)) = a.get(&key("trace")) {
        trace.extend(rest.values().cloned());
    }

    a.remove(&key("file"));
    a.remove(&key("line"));
    a.remove(&key("trace"));
    a.insert(
        virtual_key("trace"),
        trace_stub::new(
            PhpArray::list(trace),
            TraceOptions {
                keep_args: trace_args(),
                ..TraceOptions::default()
            },
        )
        .to_value(),
    );
    a
}

/// `castTraceStub()`: a nested trace as one entry per frame, labeled with
/// the call it made and its stack level.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, ported statement by statement"
)]
pub fn cast_trace_stub(trace: &Value, a: PhpArray, stub: &mut Stub, is_nested: bool) -> PhpArray {
    if !is_nested {
        return a;
    }
    let Some(trace) = StubObject::from_value(trace) else {
        return a;
    };
    let Kind::TraceStub(options) = *trace.kind() else {
        return a;
    };
    stub.class = Value::from("");
    stub.handle = 0;
    stub.cut = trace.get().cut;
    let Value::Array(value) = trace.get().value else {
        return PhpArray::new();
    };
    // `$frames[$i]`: the loop stops at the first key that is not there
    let mut frames: Vec<PhpArray> = (0..)
        .map_while(|i| value.get(&Key::Int(i)))
        .map(|f| match f {
            Value::Array(f) => f.clone(),
            _ => PhpArray::new(),
        })
        .collect();
    let int_keys = value.keys().filter(|k| matches!(k, Key::Int(_))).count();

    let mut a = PhpArray::new();
    let mut j = i64::try_from(value.len()).unwrap_or(i64::MAX);
    let mut i = options.slice_offset;
    if i < 0 {
        i = (j + i).max(0);
    }
    let Some(start) = usize::try_from(i).ok().filter(|i| *i < frames.len()) else {
        return PhpArray::new();
    };
    let mut last_call: Vec<u8> = if field(&frames[start], "function").is_some() {
        let mut call = if field(&frames[start], "class").is_some() {
            [text(&frames[0], "class"), text(&frames[start], "type")].concat()
        } else {
            Vec::new()
        };
        call.extend(text(&frames[start], "function"));
        call.extend(b"()");
        call
    } else {
        Vec::new()
    };
    if int_keys == frames.len() {
        let mut sentinel = PhpArray::new();
        sentinel.insert("function", Value::from(""));
        frames.push(sentinel);
    }
    let mut collapse = false;

    let mut length = j - i;
    if let Some(slice) = options.slice_length {
        length = if slice < 0 {
            length + slice
        } else {
            length.min(slice)
        };
    }

    j += options.numbering_offset - i;
    let mut i = start + 1;
    while length > 0 && i < frames.len() {
        length -= 1;
        let f = &frames[i];
        let call: Vec<u8> = if field(f, "function").is_some() {
            let mut call = if field(f, "class").is_some() {
                [text(f, "class"), text(f, "type")].concat()
            } else {
                Vec::new()
            };
            call.extend(text(f, "function"));
            call
        } else {
            b"???".to_vec()
        };

        let mut frame_array = PhpArray::new();
        for name in ["object", "class", "type", "function"] {
            frame_array.insert(name, field(f, name).cloned().unwrap_or(Value::Null));
        }
        for (k, v) in frames[i - 1].iter() {
            if !frame_array.contains_key(k) {
                frame_array.insert(k.clone(), v.clone());
            }
        }
        let frame_stub =
            frame_stub::with_src_context(frame_array, false, true, options.src_context);
        let cast = cast_frame_stub(&frame_stub.to_value(), PhpArray::new(), true);

        let (label, frame) = if let Some(src) = cast
            .get(&virtual_key("src"))
            .and_then(StubObject::from_value)
        {
            let mut label = Vec::new();
            let mut frame = Value::Null;
            if let Value::Array(entries) = src.get().value {
                for (k, v) in entries.iter() {
                    label = k.bytes().to_vec();
                    frame = v.clone();
                    if label.starts_with(b"\0~collapse=0") {
                        if collapse {
                            label[11] = b'1';
                        } else {
                            collapse = true;
                        }
                    }
                    label = insert_at_2(&label, format!("title=Stack level {j}.&").as_bytes());
                }
            }
            let f = &frames[i - 1];
            if let Some(source) = StubObject::from_value(&frame)
                && source.kind().dump_keys().is_some()
                && options.keep_args
                && let Some(Value::Array(args)) = field(f, "args")
                && !args.is_empty()
            {
                let function = text(f, "function");
                let class =
                    field(f, "class").map(|c| crate::string(c).to_string_lossy().into_owned());
                let arguments =
                    args_stub::new(args, &String::from_utf8_lossy(&function), class.as_deref());
                if let Value::Array(values) = &mut source.lock().value {
                    values.insert("arguments", arguments.to_value());
                }
            }
            (label, frame)
        } else if last_call != b"???" {
            let class = class_stub::new(&String::from_utf8_lossy(&last_call)).get();
            let value = crate::string(&class.value).as_bytes().to_vec();
            let label = if let Some(Value::Int(ellipsis)) = class.attr.get(&Key::from("ellipsis")) {
                let ellipsis = ellipsis + 2;
                let attrs = format!(
                    "ellipsis-type=class&ellipsis={ellipsis}&ellipsis-tail=1&title=Stack level {j}."
                );
                [
                    insert_at_2(Caster::PREFIX_VIRTUAL.as_bytes(), attrs.as_bytes()),
                    value,
                    b"()".to_vec(),
                ]
                .concat()
            } else {
                let attrs = format!("title=Stack level {j}.");
                [
                    insert_at_2(Caster::PREFIX_VIRTUAL.as_bytes(), attrs.as_bytes()),
                    value,
                    b"()".to_vec(),
                ]
                .concat()
            };
            (label, frame_stub.to_value())
        } else {
            let attrs = format!("title=Stack level {j}.");
            let label = [
                insert_at_2(Caster::PREFIX_VIRTUAL.as_bytes(), attrs.as_bytes()),
                last_call.clone(),
            ]
            .concat();
            (label, frame_stub.to_value())
        };
        let is_enum =
            StubObject::from_value(&frame).is_some_and(|s| s.kind().dump_keys().is_some());
        let separator = format!("separator={}&", if is_enum { ' ' } else { ':' });
        a.insert(
            Key::from_bytes(&insert_at_2(&label, separator.as_bytes())),
            frame,
        );

        last_call = call;
        i += 1;
        j -= 1;
    }
    a
}

/// `castFrameStub()`: a nested frame with an excerpt of its source.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, ported statement by statement"
)]
pub fn cast_frame_stub(frame: &Value, mut a: PhpArray, is_nested: bool) -> PhpArray {
    if !is_nested {
        return a;
    }
    let Some(frame) = StubObject::from_value(frame) else {
        return a;
    };
    let Kind::FrameStub {
        keep_args,
        in_trace_stub,
        src_context: own_context,
    } = *frame.kind()
    else {
        return a;
    };
    let mut f = match frame.get().value {
        Value::Array(f) => f,
        _ => PhpArray::new(),
    };

    if field(&f, "file").is_some() && field(&f, "line").is_some() {
        let context = own_context.unwrap_or_else(src_context);
        let cache_key = [
            text(&f, "file"),
            b"-".to_vec(),
            text(&f, "line"),
            b"-".to_vec(),
            text(&f, "class"),
            b"-".to_vec(),
            text(&f, "type"),
            b"-".to_vec(),
            text(&f, "function"),
            format!("-{context}").into_bytes(),
        ]
        .concat();

        if let Some(cached) = FRAMES_CACHE.with(|c| c.borrow().get(&cache_key).cloned()) {
            a.insert(virtual_key("src"), cached.to_value());
        } else {
            if let Some((file, line)) = eval_origin(&text(&f, "file")) {
                f.insert("file", Value::String(PhpString::from(file.as_slice())));
                f.insert("line", Value::Int(line));
            }
            let file = text(&f, "file");
            let line_value = f.get(&Key::from("line")).cloned().unwrap_or(Value::Null);
            let line = php2rs_compatibility_tools::value::ops::to_int(&line_value);
            let mut src = line_value;
            let mut src_key = file.clone();
            let ellipsis_stub = link_stub::new(&src_key, 0, None);
            let in_vendor = matches!(ellipsis_stub.kind(), Kind::LinkStub(true));
            let mut src_attr = format!("collapse={}", i32::from(in_vendor));
            let link_attr = ellipsis_stub.get().attr;
            let int_attr = |name: &str| match link_attr.get(&Key::from(name)) {
                Some(Value::Int(v)) => *v,
                _ => 0,
            };
            let ellipsis_tail = int_attr("ellipsis-tail");
            let mut ellipsis = int_attr("ellipsis");

            let is_file = to_path(&file).is_some_and(|p| p.is_file());
            if is_file {
                let mut template_path = None;
                if let Some(template) = twig_template(&f) {
                    ellipsis = 0;
                    if let Some(twig) = twig_source(&template, &f, line, context) {
                        template_path = twig.path;
                        if let Some((twig_src, twig_key)) = twig.source {
                            src = twig_src;
                            src_key = twig_key;
                        }
                    }
                }
                if src_key == file && 0 <= context {
                    let contents = to_path(&file)
                        .and_then(|p| std::fs::read(p).ok())
                        .unwrap_or_default();
                    src =
                        extract_source(&contents, line, context, "php", Some(&file), &f).to_value();
                    src_key.extend(format!(":{line}").into_bytes());
                    if ellipsis != 0 {
                        ellipsis += 1 + i64::try_from(line.to_string().len()).unwrap_or(0);
                    }
                }
                let (separator, link_file, link_line) = match &template_path {
                    Some(path) if 0 > context => (
                        ':',
                        path,
                        php2rs_compatibility_tools::value::ops::to_int(&src),
                    ),
                    _ => (if 0 > context { ':' } else { ' ' }, &file, line),
                };
                let _ = write!(src_attr, "&separator={separator}&file=");
                src_attr.push_str(&String::from_utf8_lossy(&rawurlencode(link_file)));
                let _ = write!(src_attr, "&line={link_line}");
            } else {
                src_attr.push_str("&separator=:");
            }
            if ellipsis != 0 {
                let _ = write!(
                    src_attr,
                    "&ellipsis-type=path&ellipsis={ellipsis}&ellipsis-tail={ellipsis_tail}"
                );
            }
            let mut entries = PhpArray::new();
            entries.insert(
                Key::from_bytes(&[b"\0~", src_attr.as_bytes(), b"\0", &src_key].concat()),
                src,
            );
            let stub = enum_stub::new(entries, true);
            FRAMES_CACHE.with(|c| c.borrow_mut().insert(cache_key, Arc::clone(&stub)));
            a.insert(virtual_key("src"), stub.to_value());
        }
    }

    a.remove(&virtual_key("args"));
    a.remove(&virtual_key("line"));
    a.remove(&virtual_key("file"));
    if in_trace_stub {
        a.remove(&virtual_key("class"));
        a.remove(&virtual_key("type"));
        a.remove(&virtual_key("function"));
    }
    a = a
        .iter()
        .filter(|(_, v)| v.is_truthy())
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if keep_args
        && let Some(Value::Array(args)) = field(&f, "args")
        && !args.is_empty()
    {
        let function = text(&f, "function");
        let class = field(&f, "class").map(|c| crate::string(c).to_string_lossy().into_owned());
        a.insert(
            virtual_key("arguments"),
            args_stub::new(args, &String::from_utf8_lossy(&function), class.as_deref()).to_value(),
        );
    }
    a
}

/// `castError()`.
pub fn cast_error(a: PhpArray, stub: &Stub, filter: i64) -> PhpArray {
    filter_exception_array(stub, a, "\0Error\0", filter)
}

/// `castException()`.
pub fn cast_exception(a: PhpArray, stub: &Stub, filter: i64) -> PhpArray {
    filter_exception_array(stub, a, "\0Exception\0", filter)
}

/// `castErrorException()`: the severity as its `E_*` constant.
pub fn cast_error_exception(mut a: PhpArray) -> PhpArray {
    let key = Key::from_bytes(format!("{}severity", Caster::PREFIX_PROTECTED).as_bytes());
    if let Some(Value::Int(severity)) = a.get(&key).cloned()
        && let Some((_, name)) = ERROR_TYPES.iter().find(|(t, _)| *t == severity)
    {
        a.insert(
            key,
            const_stub::new(name, Some(Value::Int(severity))).to_value(),
        );
    }
    a
}

/// `filterExceptionArray()`.
fn filter_exception_array(stub: &Stub, mut a: PhpArray, x_prefix: &str, filter: i64) -> PhpArray {
    let private = |name: &str| Key::from_bytes(format!("{x_prefix}{name}").as_bytes());
    let protected =
        |name: &str| Key::from_bytes(format!("{}{name}", Caster::PREFIX_PROTECTED).as_bytes());

    // Ensures the trace is always last
    let mut trace = match a.remove(&private("trace")) {
        Some(Value::Array(trace)) => trace,
        _ => PhpArray::new(),
    };

    let file = a.get(&protected("file")).filter(|v| !v.is_null()).cloned();
    let line = a.get(&protected("line")).filter(|v| !v.is_null()).cloned();
    if filter & Caster::EXCLUDE_VERBOSE == 0 && !trace.is_empty() {
        if let Some(previous) = a.get(&private("previous")).cloned()
            && let Value::Object(object) = &previous
            && object.instance_of("Throwable")
        {
            let shared_frames = count_shared_frames(&trace_of(object), &trace);
            if shared_frames != 0 {
                a.insert(
                    private("previous"),
                    previous_exception_stub::new(previous, shared_frames).to_value(),
                );
            }
        }
        if let (Some(file), Some(line)) = (&file, &line) {
            trace = trace_unshift(trace, &stub.class_str(), file, line);
        }
        let shared_frames = StubObject::from_value(&stub.value).and_then(|s| match s.kind() {
            Kind::PreviousExceptionStub(shared_frames) => Some(*shared_frames),
            _ => None,
        });
        let trace = trace_stub::new(
            trace,
            TraceOptions {
                keep_args: trace_args(),
                slice_length: shared_frames.map(|n| -n),
                ..TraceOptions::default()
            },
        );
        if let Some(shared_frames) = shared_frames {
            trace.lock().cut = shared_frames;
        }
        a.insert(virtual_key("trace"), trace.to_value());
    }
    if a.get(&private("previous")).is_none_or(|v| !v.is_truthy()) {
        a.remove(&private("previous"));
    }
    a.remove(&private("string"));
    a.remove(&Key::from_bytes(
        format!("{}xdebug_message", Caster::PREFIX_DYNAMIC).as_bytes(),
    ));

    if let Some(Value::String(message)) = a.get(&protected("message"))
        && message.as_bytes().windows(11).any(|w| w == b"@anonymous\0")
    {
        let message = class_stub::anonymous_class_names(&message.to_string_lossy());
        a.insert(protected("message"), Value::from(message.as_str()));
    }

    if let (Some(file), Some(Value::Int(line))) = (file, line) {
        let file = crate::string(&file);
        a.insert(
            protected("file"),
            link_stub::new(file.as_bytes(), line, None).to_value(),
        );
    }
    a
}

/// `$exception->getTrace()`.
fn trace_of(exception: &php2rs_compatibility_tools::value::Object) -> PhpArray {
    if let Some(Value::Array(trace)) = call(exception, "getTrace") {
        return trace;
    }
    let properties = exception.properties();
    ["\0Exception\0trace", "\0Error\0trace"]
        .iter()
        .find_map(
            |name| match properties.get(&Key::from_bytes(name.as_bytes())) {
                Some(Value::Array(trace)) => Some(trace.clone()),
                _ => None,
            },
        )
        .unwrap_or_default()
}

/// `countSharedFrames()`: the frames at the end of both traces that have
/// the same file, line, class and function.
fn count_shared_frames(trace: &PhpArray, parent_trace: &PhpArray) -> i64 {
    if !trace.is_list() || !parent_trace.is_list() {
        return 0;
    }
    let frames: Vec<&Value> = trace.values().collect();
    let parent_frames: Vec<&Value> = parent_trace.values().collect();
    let part = |frame: &Value, name: &str| match frame {
        Value::Array(frame) => field(frame, name).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    };
    let shared = frames
        .iter()
        .rev()
        .zip(parent_frames.iter().rev())
        .take_while(|(frame, parent)| {
            ["file", "line", "class", "function"]
                .iter()
                .all(|name| part(frame, name).identical(&part(parent, name)))
        })
        .count();
    i64::try_from(shared).unwrap_or(i64::MAX)
}

/// `traceUnshift()`: the place the exception was created at as the first
/// frame, unless the trace starts there.
fn trace_unshift(trace: PhpArray, class: &str, file: &Value, line: &Value) -> PhpArray {
    let starts_there = trace.get(&Key::Int(0)).is_some_and(|first| {
        matches!(first, Value::Array(first)
            if field(first, "file").is_some_and(|f| f.identical(file))
                && field(first, "line").is_some_and(|l| l.identical(line)))
    });
    if starts_there {
        return trace;
    }
    let mut frame = PhpArray::new();
    frame.insert(
        "function",
        if class.is_empty() {
            Value::Null
        } else {
            Value::from(format!("new {class}").as_str())
        },
    );
    frame.insert("file", file.clone());
    frame.insert("line", line.clone());
    // array_unshift(): the integer keys are numbered again, the others stay
    let mut frames = PhpArray::list([Value::Array(frame)]);
    let mut next = 1;
    for (key, value) in trace.iter() {
        if matches!(key, Key::Int(_)) {
            frames.insert(Key::Int(next), value.clone());
            next += 1;
        } else {
            frames.insert(key.clone(), value.clone());
        }
    }
    frames
}

/// `castFlattenException()`: a nested exception's trace as a string is
/// cut.
pub fn cast_flatten_exception(mut a: PhpArray, is_nested: bool) -> PhpArray {
    if is_nested {
        let k = Caster::private_key(FLATTEN_EXCEPTION, "traceAsString");
        let value = a.get(&k).cloned().unwrap_or(Value::Null);
        a.insert(k, cut_stub::new(&value).to_value());
    }
    a
}

/// The template of a frame of a `Twig\Template` subclass: the frame's
/// object, else a new instance of its class
/// ([`reflection::register_twig_template`]).
fn twig_template(f: &PhpArray) -> Option<php2rs_compatibility_tools::value::Object> {
    let class = text(f, "class");
    if class.is_empty() {
        return None;
    }
    if let Some(Value::Object(object)) = field(f, "object")
        && object.instance_of("Twig\\Template")
    {
        return Some(object.clone());
    }
    reflection::twig_template(&String::from_utf8_lossy(&class))
}

fn call(object: &php2rs_compatibility_tools::value::Object, method: &str) -> Option<Value> {
    object.call_method(method, &[])?.ok()
}

/// What a frame in a Twig template shows.
struct TwigSource {
    /// The template's file, if it exists.
    path: Option<Vec<u8>>,
    /// The excerpt (or the template line alone, without source context) and
    /// its key.
    source: Option<(Value, Vec<u8>)>,
}

/// The excerpt of the template's source at the template line of the
/// frame's PHP line (`getDebugInfo()`), and its key
/// (`path:line` or `name:line`).
fn twig_source(
    template: &php2rs_compatibility_tools::value::Object,
    f: &PhpArray,
    line: i64,
    context: i64,
) -> Option<TwigSource> {
    let source = call(template, "getSourceContext");
    let source = source.as_ref().and_then(Value::as_object);
    let template_src = source
        .and_then(|s| call(s, "getCode"))
        .or_else(|| call(template, "getSource"))
        .map_or_else(Vec::new, |code| crate::string(&code).as_bytes().to_vec());
    let Some(Value::Array(info)) = call(template, "getDebugInfo") else {
        return None;
    };
    let template_line = php2rs_compatibility_tools::value::ops::to_int(info.get(&Key::Int(line))?);
    let template_path = source
        .and_then(|s| call(s, "getPath"))
        .map(|path| crate::string(&path).as_bytes().to_vec())
        .filter(|path| to_path(path).is_some_and(|p| p.is_file()));
    let mut key = template_path.clone().unwrap_or_else(|| {
        call(template, "getTemplateName")
            .map_or_else(Vec::new, |name| crate::string(&name).as_bytes().to_vec())
    });
    if 0 > context {
        return Some(TwigSource {
            path: template_path,
            source: Some((Value::Int(template_line), key)),
        });
    }
    if template_src.is_empty() {
        return Some(TwigSource {
            path: template_path,
            source: None,
        });
    }
    let src = extract_source(
        &template_src,
        template_line,
        context,
        "twig",
        template_path.as_deref(),
        f,
    );
    key.extend(format!(":{template_line}").into_bytes());
    Some(TwigSource {
        path: template_path,
        source: Some((src.to_value(), key)),
    })
}

/// The file and line of `eval()`'d code or of a runtime-created function:
/// `/\((\d+)\)(?:\([\da-f]{32}\))? : (?:eval\(\)'d code|runtime-created function)$/`.
fn eval_origin(file: &[u8]) -> Option<(Vec<u8>, i64)> {
    let rest = file
        .strip_suffix(b" : eval()'d code")
        .or_else(|| file.strip_suffix(b" : runtime-created function"))?;
    let hash = |s: &[u8]| -> Option<usize> {
        let s = s.strip_suffix(b")")?;
        let open = s.len().checked_sub(33)?;
        (s[open] == b'('
            && s[open + 1..]
                .iter()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b)))
        .then_some(open)
    };
    let line_paren = |s: &[u8]| -> Option<(usize, i64)> {
        let s = s.strip_suffix(b")")?;
        let open = s.iter().rposition(|b| *b == b'(')?;
        let digits = &s[open + 1..];
        if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
            return None;
        }
        Some((open, str::from_utf8(digits).ok()?.parse().ok()?))
    };
    let (open, line) = line_paren(rest).or_else(|| line_paren(&rest[..hash(rest)?]))?;
    Some((rest[..open].to_vec(), line))
}

/// `extractSource()`: the lines around `line`, without their common
/// indentation, as `ConstStub`s (the frame's own line has the call as its
/// value), after the called function's signature.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, ported statement by statement"
)]
fn extract_source(
    src_lines: &[u8],
    line: i64,
    src_context: i64,
    lang: &str,
    file: Option<&[u8]>,
    frame: &PhpArray,
) -> Arc<StubObject> {
    let bytes = normalize_line_endings(src_lines);
    let all_lines: Vec<&[u8]> = bytes.split(|b| *b == b'\n').collect();
    let mut src: Vec<Vec<u8>> = Vec::new();
    for i in (line - 1 - src_context)..=(line - 1 + src_context) {
        let mut l = usize::try_from(i)
            .ok()
            .and_then(|i| all_lines.get(i))
            .map_or_else(Vec::new, |l| l.to_vec());
        l.push(b'\n');
        src.push(l);
    }

    let mut out = PhpArray::new();
    let signature_stub = if field(frame, "function").is_some_and(Value::is_truthy) {
        let object = php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new());
        let stub = cut_stub::new(&object);
        {
            let mut s = stub.lock();
            let mut class = if field(frame, "class").is_some() {
                [text(frame, "class"), text(frame, "type")].concat()
            } else {
                Vec::new()
            };
            class.extend(text(frame, "function"));
            s.r#type = Stub::TYPE_OBJECT;
            s.attr.insert("cut_hash", Value::Bool(true));
            s.attr.insert(
                "file",
                frame
                    .get(&Key::from("file"))
                    .cloned()
                    .unwrap_or(Value::Null),
            );
            s.attr.insert(
                "line",
                frame
                    .get(&Key::from("line"))
                    .cloned()
                    .unwrap_or(Value::Null),
            );

            let class_name =
                field(frame, "class").map(|c| crate::string(c).to_string_lossy().into_owned());
            let function = String::from_utf8_lossy(&text(frame, "function")).into_owned();
            if let Some(caller) = reflection::function(class_name.as_deref(), &function) {
                class.extend(signature(&caller).into_bytes());
                if let Some(location) = &caller.location {
                    s.attr.insert(
                        "file",
                        Value::String(PhpString::from(location.file.as_slice())),
                    );
                    s.attr.insert("line", Value::Int(location.line));
                }
            }
            s.class = Value::String(PhpString::from(class.as_slice()));
        }
        out.insert(Key::from_bytes(b"\0~separator=\0"), stub.to_value());
        Some(stub)
    } else {
        None
    };

    let mut ltrim = 0usize;
    loop {
        let mut pad: Option<u8> = None;
        let mut broke = false;
        for l in src.iter().rev() {
            if let Some(&c) = l.get(ltrim)
                && c != b'\n'
            {
                let p = *pad.get_or_insert(c);
                if (c != b' ' && c != b'\t') || p != c {
                    broke = true;
                    break;
                }
            }
        }
        ltrim += 1;
        if broke || pad.is_none() {
            break;
        }
    }
    ltrim -= 1;

    let in_call = signature_stub
        .as_ref()
        .map_or_else(PhpString::default, |stub| {
            let mut text = b"in ".to_vec();
            text.extend(crate::string(&stub.lock().class).as_bytes());
            PhpString::from(text.as_slice())
        });
    let context = usize::try_from(src_context).unwrap_or(0);
    for (i, c) in src.into_iter().enumerate() {
        let mut c = if ltrim > 0 {
            if c.len() > ltrim {
                c[ltrim..].to_vec()
            } else {
                let start = c
                    .iter()
                    .position(|b| *b != b' ' && *b != b'\t')
                    .unwrap_or(c.len());
                c[start..].to_vec()
            }
        } else {
            c
        };
        c.pop();
        let text = Value::String(PhpString::from(c.as_slice()));
        let stub = if i == context {
            let stub = const_stub::new(
                &String::from_utf8_lossy(&c),
                Some(Value::String(in_call.clone())),
            );
            if let Some(file) = file {
                let mut s = stub.lock();
                s.attr.insert("file", Value::String(PhpString::from(file)));
                s.attr.insert("line", Value::Int(line));
            }
            stub
        } else {
            const_stub::new("default", Some(text))
        };
        stub.lock().attr.insert("lang", Value::from(lang));
        let number = i64::try_from(i).unwrap_or(0) + line - src_context;
        out.insert(
            Key::from_bytes(format!("\0~separator=› &{number}\0").as_bytes()),
            stub.to_value(),
        );
    }
    enum_stub::new(out, true)
}

/// `str_replace(["\r\n", "\r"], "\n", $srcLines)`.
fn normalize_line_endings(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' {
            out.push(b'\n');
            if bytes.get(i + 1) == Some(&b'\n') {
                i += 1;
            }
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    out
}

/// `ReflectionCaster::getSignature(ReflectionCaster::castFunctionAbstract(...))`:
/// `($a, ?int $b = null): Type`.
pub(crate) fn signature(function: &FunctionInfo) -> String {
    let mut signature = String::new();
    for parameter in &function.info.parameters {
        signature.push_str(", ");
        if let Some(ty) = &parameter.ty {
            if let Some(name) = ty.name() {
                if ty.allows_null() && name != "mixed" && name != "null" {
                    signature.push('?');
                }
                signature.push_str(short_name(name));
            } else {
                signature.push_str(&ty.to_string());
            }
            signature.push(' ');
        }
        let mut k = format!("${}", parameter.name);
        if parameter.kind == ParameterKind::Variadic {
            k = format!("...{k}");
        }
        if function.is_passed_by_reference(&parameter.name) {
            k = format!("&{k}");
        }
        signature.push_str(&k);

        let Some(default) = parameter
            .default
            .as_ref()
            .filter(|_| parameter.kind == ParameterKind::Optional)
        else {
            continue;
        };
        signature.push_str(" = ");
        match default {
            Value::Null => signature.push_str("null"),
            Value::Array(v) if v.is_empty() => signature.push_str("[]"),
            Value::Array(v) => {
                let _ = write!(signature, "[…{}]", v.len());
            }
            Value::String(v) => {
                let bytes = v.as_bytes();
                if bytes.len() < 10 && !bytes.contains(&b'\\') {
                    let _ = write!(signature, "'{}'", v.to_string_lossy());
                } else {
                    let _ = write!(signature, "'…{}'", bytes.len());
                }
            }
            Value::Bool(v) => signature.push_str(if *v { "true" } else { "false" }),
            Value::Object(o) => {
                signature.push_str("new ");
                signature.push_str(short_name(
                    php2rs_compatibility_tools::value::value::debug_class_name(o.class()),
                ));
            }
            other => signature.push_str(&crate::string(other).to_string_lossy()),
        }
    }
    let mut out = String::new();
    if function.info.returns_reference {
        out.push('&');
    }
    out.push('(');
    out.push_str(signature.get(2..).unwrap_or_default());
    out.push(')');
    if let Some(ty) = &function.info.return_type {
        let name = match ty.name() {
            Some(name) if ty.allows_null() && name != "mixed" && name != "null" => {
                format!("?{name}")
            }
            Some(name) => name.to_owned(),
            None => ty.to_string(),
        };
        out.push_str(": ");
        out.push_str(&short_names(&name));
    }
    out
}

/// `preg_replace('/[^?|&()\s\\\\]*+\\\\/', '', $type)`: a type with the short
/// name of each of its classes.
fn short_names(ty: &str) -> String {
    ty.split_inclusive(['?', '|', '&', '(', ')', ' '])
        .map(short_name)
        .collect()
}

/// `substr(strrchr('\\'.$name, '\\'), 1)`.
fn short_name(name: &str) -> &str {
    name.rfind('\\').map_or(name, |i| &name[i + 1..])
}
