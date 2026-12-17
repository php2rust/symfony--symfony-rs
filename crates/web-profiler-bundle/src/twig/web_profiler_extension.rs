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
use std::sync::{Arc, Mutex, PoisonError};

use php_value::{PhpArray, PhpString, Thrown, Value};
use symfony_var_dumper::cloner::data::Data;
use symfony_var_dumper::dumper::abstract_dumper::Output;
use symfony_var_dumper::dumper::html_dumper::HtmlDumper;
use twig::extension::Extension;
use twig::extension::profiler::ProfilerHooks;
use twig::profiler::Profile;
use twig::runtime::Environment;

use crate::profiler::code_extension::strtr;

/// The bytes the dumper wrote since the last read.
type Buffer = Arc<Mutex<Vec<u8>>>;

/// `class WebProfilerExtension extends ProfilerExtension`.
pub struct WebProfilerExtension {
    dumper: RefCell<HtmlDumper>,
    /// `$output`.
    output: RefCell<Buffer>,
    /// `$stackLevel`.
    stack_level: Cell<i64>,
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
        }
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
        let message = php_pcre::Pcre::new(b"/&quot;(.*?)&quot;/")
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
        self.stack_level.set(self.stack_level.get() + 1);
    }

    /// `leave($profile)`: the outermost template gives the dumper a new
    /// output.
    fn leave(&self, _profile: &Rc<Profile>) {
        let level = self.stack_level.get() - 1;
        self.stack_level.set(level);
        if level == 0 {
            let output = Buffer::default();
            self.dumper.borrow_mut().set_output(buffer_output(&output));
            *self.output.borrow_mut() = output;
        }
    }
}

impl Extension for WebProfilerExtension {
    fn name(&self) -> &'static str {
        Self::CLASS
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
