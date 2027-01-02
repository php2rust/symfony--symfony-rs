//! Port of Symfony\Bundle\WebProfilerBundle\Twig\WebProfilerExtension.php:
//! the profiler's dumps of collected `Data` in Twig templates.
//!
//! The dumper writes to a buffer of the extension (PHP: a `php://memory`
//! stream that `dumpData()` reads and truncates). A new buffer, as a new
//! stream in PHP, makes the dumper write its header again: that happens
//! when the outermost profiled template is left.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle Twig/WebProfilerExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "Twig's profiler hooks take the shared template profiles"
)]

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use symfony_twig_bridge::php;
use symfony_var_dumper::cloner::data::Data;
use symfony_var_dumper::dumper::abstract_dumper::Output;
use symfony_var_dumper::dumper::html_dumper::HtmlDumper;
use twig::extension::Extension;
use twig::extension::profiler::ProfilerHooks;
use twig::interpreter::functions::NamedFunction;
use twig::profiler::Profile;
use twig::runtime::{Call, Environment, R};
use twig::{Error, named_functions};

use crate::profiler::code_extension::strtr;

#[path = "web_profiler_extension/definition.rs"]
mod definition;

/// The bytes the dumper wrote since the last read.
type Buffer = Arc<Mutex<Vec<u8>>>;

/// The resets of a `WebProfilerExtension` service, which the extension of
/// each environment made from it follows.
#[derive(Debug, Clone, Default)]
pub struct ResetSignal(Arc<AtomicU64>);

impl ResetSignal {
    /// Each extension that has this signal is reset before its next use.
    pub fn reset(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }

    fn count(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// `class WebProfilerExtension extends ProfilerExtension`.
pub struct WebProfilerExtension {
    dumper: RefCell<HtmlDumper>,
    /// `$output`.
    output: RefCell<Buffer>,
    /// `$stackLevel`.
    stack_level: Cell<i64>,
    /// The resets asked for, and how many of them are done.
    signal: ResetSignal,
    resets: Cell<u64>,
}

impl fmt::Debug for WebProfilerExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebProfilerExtension")
            .field("stack_level", &self.stack_level.get())
            .finish_non_exhaustive()
    }
}

impl Default for WebProfilerExtension {
    fn default() -> Self {
        Self::new(None)
    }
}

impl WebProfilerExtension {
    /// `WebProfilerExtension::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\WebProfilerBundle\\Twig\\WebProfilerExtension";

    /// `new WebProfilerExtension($dumper)`: a new `HtmlDumper` when none is
    /// given, writing to the extension's buffer.
    #[must_use]
    pub fn new(dumper: Option<HtmlDumper>) -> Self {
        let mut dumper = dumper.unwrap_or_default();
        let output = Buffer::default();
        dumper.set_output(buffer_output(&output));
        Self {
            dumper: RefCell::new(dumper),
            output: RefCell::new(output),
            stack_level: Cell::new(0),
            signal: ResetSignal::default(),
            resets: Cell::new(0),
        }
    }

    /// The extension, reset by `signal` too.
    #[must_use]
    pub fn with_reset_signal(mut self, signal: ResetSignal) -> Self {
        self.resets = Cell::new(signal.count());
        self.signal = signal;
        self
    }

    /// `reset()`: no template is entered, and the dumper has a new output.
    pub fn reset(&self) {
        self.stack_level.set(0);
        self.new_output();
    }

    /// The reset that the service asked for since the last use.
    fn follow_signal(&self) {
        let count = self.signal.count();
        if self.resets.replace(count) != count {
            self.reset();
        }
    }

    fn new_output(&self) {
        let output = Buffer::default();
        self.dumper.borrow_mut().set_output(buffer_output(&output));
        *self.output.borrow_mut() = output;
    }

    /// `formatBytes($bytes)`: a number of bytes in decimal units, the
    /// convention for transferred and stored sizes.
    #[must_use]
    pub fn format_bytes(bytes: &Value) -> String {
        const UNITS: [&str; 5] = ["kB", "MB", "GB", "TB", "PB"];
        let number = php2rs_compatibility_tools::value::ops::to_float(bytes);
        if number < 1000.0 {
            return format!(
                "{} bytes",
                bytes.to_php_string().unwrap_or_default().to_string_lossy()
            );
        }

        // max(1, min((int) log($bytes, 1000), \count($units)))
        let limits = [1e6, 1e9, 1e12, 1e15];
        let exponent = limits.iter().filter(|limit| number >= **limit).count();
        let scale = [1e3, 1e6, 1e9, 1e12, 1e15][exponent];
        format!("{} {}", number_format(number / scale), UNITS[exponent])
    }

    /// `dumpData($env, $data, $maxDepth)`.
    ///
    /// # Errors
    ///
    /// What the dumper throws.
    pub fn dump_data(
        &self,
        env: &Environment,
        data: &Data,
        max_depth: i64,
    ) -> Result<PhpString, Thrown> {
        self.follow_signal();
        {
            let mut dumper = self.dumper.borrow_mut();
            dumper.set_charset(&env.charset_string().to_string_lossy());
            let mut options = PhpArray::new();
            options.insert("maxDepth", Value::Int(max_depth));
            dumper.dump_with_options(data, false, options)?;
        }

        let dump = std::mem::take(
            &mut *self
                .output
                .borrow()
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );

        // str_replace("\n</pre", '</pre', rtrim($dump))
        let end = dump
            .iter()
            .rposition(|b| !b" \t\n\r\0\x0B".contains(b))
            .map_or(0, |i| i + 1);
        Ok(PhpString::from(strtr(
            &dump[..end],
            &[(b"\n</pre", b"</pre")],
        )))
    }

    /// `dumpLog($env, $message, $context)`.
    ///
    /// # Errors
    ///
    /// What the escaper or the dumper throws.
    pub fn dump_log(
        &self,
        env: &Environment,
        message: &[u8],
        context: Option<&Data>,
    ) -> Result<PhpString, Thrown> {
        let message = escape(env, message)?;
        let message = php2rs_compatibility_tools::regex::Pcre::new(b"/&quot;(.*?)&quot;/")
            .ok()
            .and_then(|p| p.replace(&message, b"&quot;<b>$1</b>&quot;").ok())
            .unwrap_or(message);

        // The keys in the order they were first set, as a PHP array.
        let mut replacements: Vec<(Vec<u8>, Value)> = Vec::new();
        if let Some(context) = context {
            for (k, v) in context.get_iterator()? {
                let mut key = b"{".to_vec();
                key.extend(escape(env, &k.to_php_string().unwrap_or_default())?);
                key.push(b'}');
                if contains(&message, &key) {
                    set(&mut replacements, key, v);
                }
            }
        }

        if replacements.is_empty() {
            return Ok(inline(&message));
        }

        let mut dumped: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for (k, v) in replacements {
            let data = Data::from_value(&v).ok_or_else(|| {
                Thrown::new(
                    "TypeError",
                    "Symfony\\Bundle\\WebProfilerBundle\\Twig\\WebProfilerExtension::dumpData(): Argument #2 ($data) must be of type Symfony\\Component\\VarDumper\\Cloner\\Data",
                    0,
                )
            })?;
            let dump = self.dump_data(env, data, 0)?.as_bytes().to_vec();
            let mut bold = b"&quot;<b>".to_vec();
            bold.extend_from_slice(&k);
            bold.extend_from_slice(b"</b>&quot;");
            let mut quoted = b"&quot;".to_vec();
            quoted.extend_from_slice(&k);
            quoted.extend_from_slice(b"&quot;");
            for key in [k, quoted, bold] {
                set(&mut dumped, key, dump.clone());
            }
        }

        let pairs: Vec<(&[u8], &[u8])> = dumped
            .iter()
            .map(|(k, v)| (k.as_slice(), v.as_slice()))
            .collect();
        Ok(inline(&strtr(&message, &pairs)))
    }

    /// `getName()`.
    pub const NAME: &'static str = "profiler";
}

impl ProfilerHooks for WebProfilerExtension {
    /// `enter($profile)`.
    fn enter(&self, _profile: &Rc<Profile>) {
        self.follow_signal();
        self.stack_level.set(self.stack_level.get() + 1);
    }

    /// `leave($profile)`: the outermost template gives the dumper a new
    /// output.
    fn leave(&self, _profile: &Rc<Profile>) {
        let level = self.stack_level.get() - 1;
        self.stack_level.set(level);
        if level == 0 {
            self.new_output();
        }
    }
}

impl Extension for WebProfilerExtension {
    fn name(&self) -> &'static str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_web_profiler_bundle::twig::web_profiler_extension",
            crate::twig::web_profiler_extension,
            [
                profiler_format_bytes,
                profiler_dump,
                profiler_dump_log,
                profiler_mailer_body,
                profiler_mailer_body_part,
                profiler_mailer_as_string
            ]
        )
    }

    fn filters(&self) -> Vec<twig::TwigCallable> {
        definition::filters()
    }

    fn functions(&self) -> Vec<twig::TwigCallable> {
        definition::functions()
    }

    fn profiler(&self) -> Option<&dyn ProfilerHooks> {
        Some(self)
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// The dumper's output into `buffer`: each line as a stream gets it
/// (`str_repeat($indentPad, $depth).$line."\n"`; nothing for the end of
/// the dump, depth -1).
fn buffer_output(buffer: &Buffer) -> Output {
    let buffer = Arc::clone(buffer);
    Output::Callable(Box::new(move |line, depth, indent_pad| {
        if let Ok(depth) = usize::try_from(depth) {
            let mut buffer = buffer.lock().unwrap_or_else(PoisonError::into_inner);
            buffer.extend(indent_pad.repeat(depth));
            buffer.extend_from_slice(line);
            buffer.push(b'\n');
        }
    }))
}

/// `$env->getRuntime(EscaperRuntime::class)->escape($s)`.
fn escape(env: &Environment, s: &[u8]) -> Result<Vec<u8>, Thrown> {
    let escaped = env
        .escaper()
        .escape(&Value::from(PhpString::from(s)), b"html", None, false)
        .map_err(|error| Thrown::new("Twig\\Error\\RuntimeError", error.to_string(), 0))?;
    Ok(escaped
        .to_php_string()
        .unwrap_or_default()
        .as_bytes()
        .to_vec())
}

/// `str_contains($haystack, $needle)`.
fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || haystack.windows(needle.len()).any(|w| w == needle)
}

/// `$array[$key] = $value`: a known key keeps its place.
fn set<V>(array: &mut Vec<(Vec<u8>, V)>, key: Vec<u8>, value: V) {
    if let Some(slot) = array.iter_mut().find(|(k, _)| *k == key) {
        slot.1 = value;
    } else {
        array.push((key, value));
    }
}

/// `'<span class="dump-inline">'.$message.'</span>'`.
fn inline(message: &[u8]) -> PhpString {
    let mut out = b"<span class=\"dump-inline\">".to_vec();
    out.extend_from_slice(message);
    out.extend_from_slice(b"</span>");
    PhpString::from(out)
}

/// The extension of the environment the template runs in.
fn with_extension<T>(
    call: &Call<'_>,
    f: impl FnOnce(&WebProfilerExtension) -> Result<T, Thrown>,
) -> Result<T, Error> {
    let extension = symfony_twig_bridge::service::extension_of::<WebProfilerExtension>(
        call.env,
        WebProfilerExtension::CLASS,
    )?;
    f(&extension).map_err(|e| thrown(&e))
}

/// A PHP exception thrown on through the template.
fn thrown(e: &Thrown) -> Error {
    Error::exception(e.class.clone(), e.message.as_bytes().to_vec())
}

/// The `TypeError` of a call whose argument is not a `Data`.
fn not_data(method: &str, position: usize, name: &str, value: &Value) -> Error {
    php::type_error(
        &format!("{}::{method}", WebProfilerExtension::CLASS),
        position,
        name,
        "Symfony\\Component\\VarDumper\\Cloner\\Data",
        value,
    )
}

/// `number_format($number, 2)`.
fn number_format(number: f64) -> String {
    let text = format!(
        "{:.2}",
        php2rs_compatibility_tools::value::numeric::round(number, 2)
    );
    let (integer, decimals) = text.split_once('.').unwrap_or((&text, "00"));
    let mut out = String::with_capacity(text.len() + 2);
    for (i, digit) in integer.chars().enumerate() {
        if i > 0 && (integer.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out.push('.');
    out.push_str(decimals);
    out
}

/// `bytes|profiler_format_bytes`.
///
/// # Errors
///
/// A `TypeError` for an argument that is not a number.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn profiler_format_bytes(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let bytes = arguments.first().cloned().unwrap_or_default();
    let bytes = match &bytes {
        Value::Int(_) | Value::Float(_) => bytes,
        // the weak mode of PHP's type declarations
        Value::Bool(b) => Value::Int(i64::from(*b)),
        Value::String(s)
            if php2rs_compatibility_tools::value::numeric::is_numeric(s.as_bytes()) =>
        {
            Value::Float(php2rs_compatibility_tools::value::ops::to_float(&bytes))
        }
        _ => {
            return Err(php::type_error(
                &format!("{}::formatBytes", WebProfilerExtension::CLASS),
                1,
                "bytes",
                "int|float",
                &bytes,
            ));
        }
    };
    Ok(Value::from(WebProfilerExtension::format_bytes(&bytes)))
}

/// `profiler_dump(data, maxDepth = 0)`.
///
/// # Errors
///
/// A `TypeError` for an argument of another type, and what the dumper
/// throws.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn profiler_dump(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let data = arguments.first().cloned().unwrap_or_default();
    let data = Data::from_value(&data).ok_or_else(|| not_data("dumpData", 2, "data", &data))?;
    let max_depth = match arguments.get(1) {
        None => 0,
        Some(value) => php::int(
            value,
            &format!("{}::dumpData", WebProfilerExtension::CLASS),
            3,
            "maxDepth",
        )?,
    };
    with_extension(call, |e| e.dump_data(call.env, data, max_depth)).map(Value::String)
}

/// `profiler_dump_log(message, context = null)`.
///
/// # Errors
///
/// A `TypeError` for a context of another type, and what the escaper or
/// the dumper throws.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn profiler_dump_log(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let message = arguments
        .first()
        .and_then(Value::to_php_string)
        .unwrap_or_default();
    let context = arguments.get(1).cloned().unwrap_or_default();
    let context = if context.is_null() {
        None
    } else {
        Some(
            Data::from_value(&context)
                .ok_or_else(|| not_data("dumpLog", 3, "context", &context))?,
        )
    };
    with_extension(call, |e| e.dump_log(call.env, message.as_bytes(), context)).map(Value::String)
}

/// `$part->getBody()`, `$message->getBody()` or `$message->toString()`;
/// `null` when it throws one of the exceptions `caught`.
fn mime_call(value: &Value, method: &str, caught: &[&str]) -> R {
    let Value::Object(object) = value else {
        return Err(Error::exception(
            "TypeError",
            format!(
                "Call to a member function {method}() on {}",
                value.debug_type()
            ),
        ));
    };
    match object.call_method(method, &[]) {
        Some(Ok(value)) => Ok(value),
        Some(Err(e)) if caught.contains(&&*e.class) => Ok(Value::Null),
        Some(Err(e)) => Err(thrown(&e)),
        None => Err(Error::exception(
            "Error",
            format!("Call to undefined method {}::{method}()", object.class()),
        )),
    }
}

/// `Symfony\Component\Mime\Exception\LogicException`.
const MIME_LOGIC: &str = "Symfony\\Component\\Mime\\Exception\\LogicException";

/// `Symfony\Component\Mime\Exception\InvalidArgumentException`.
const MIME_INVALID_ARGUMENT: &str = "Symfony\\Component\\Mime\\Exception\\InvalidArgumentException";

/// `profiler_mailer_body(part)`: `mailerBody()`.
///
/// # Errors
///
/// What the part throws, other than the mime `InvalidArgumentException`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn profiler_mailer_body(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    mime_call(
        &arguments.first().cloned().unwrap_or_default(),
        "getBody",
        &[MIME_INVALID_ARGUMENT],
    )
}

/// `profiler_mailer_body_part(message)`: `mailerBodyPart()`, `null` when
/// the message has no body.
///
/// # Errors
///
/// What the message throws, other than the mime `LogicException`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn profiler_mailer_body_part(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    mime_call(
        &arguments.first().cloned().unwrap_or_default(),
        "getBody",
        &[MIME_LOGIC],
    )
}

/// `profiler_mailer_as_string(message)`: `mailerAsString()`, `null` when
/// the message cannot be generated.
///
/// # Errors
///
/// What the message throws, other than the mime
/// `InvalidArgumentException` and `LogicException`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn profiler_mailer_as_string(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    mime_call(
        &arguments.first().cloned().unwrap_or_default(),
        "toString",
        &[MIME_INVALID_ARGUMENT, MIME_LOGIC],
    )
}
