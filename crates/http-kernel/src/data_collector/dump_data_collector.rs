//! Port of Symfony\Component\HttpKernel\DataCollector\DumpDataCollector.php:
//! keeps the `dump()` calls of a request for the profiler, or writes them
//! to the output when the toolbar will not show them.
//!
//! Differences that Rust imposes:
//! - The source of a dump (`SourceContextProvider::getContext()`, a walk
//!   of `debug_backtrace()`) is the caller of [`DumpDataCollector::dump`]
//!   (`#[track_caller]`): the file as the compiler names it, its line, and
//!   the file's base name. There is no file excerpt (`false`, as for a
//!   PHP file).
//! - `php://output` is the request's recorded output
//!   ([`symfony_http_foundation::php::Output`], as for `StreamedResponse`)
//!   in a web SAPI and standard output in a CLI one, or the stream given
//!   to [`DumpDataCollector::set_output_stream`]. `PHP_SAPI` is that
//!   output's `sapi`.
//! - `dd()` is not ported, so no dump is "dump and die".
//! - A `FileLinkFormatter` is a callback; `__serialize()` writes it as
//!   `false` (a Rust closure has no serialized form), and a `CliDumper`
//!   gets no source links from it.
//! - A `Connection` dumper is a [`ServerConnection`]; its own source
//!   context provider is not used.
//! - The clones share their dumps and counters (PHP's `$rootRefs`) through
//!   one lock; `__destruct()` runs on drop and through
//!   [`DumpDataCollector::destruct`].
//!
//! Upstream: symfony/http-kernel DataCollector/DumpDataCollector.php

use std::any::Any;
use std::fmt;
use std::panic::Location;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::stream::{Resource, stream_get_contents, temp_stream};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_http_foundation::php::{OutputCall, with_output};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_stopwatch::Stopwatch;
use symfony_var_dumper::dumper::html_dumper::{FileLinkFormatter, Nonce};
use symfony_var_dumper::{
    CliDumper, ClonerInterface, Data, DataDumperInterface, HtmlDumper, Output, VarCloner,
};

use super::DataCollectorInterface;
use crate::exception::Throwable;
use crate::profiler::ProfiledCollector;

/// The collector's class.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\DataCollector\\DumpDataCollector";

/// `Symfony\Component\VarDumper\Server\Connection`: sends dumps to a dump
/// server.
pub trait ServerConnection: Send {
    /// `write($data)`: whether the server took the dump.
    fn write(&mut self, data: &Data) -> bool;
}

/// `DataDumperInterface|Connection`: where the collector dumps at once.
pub enum CollectorDumper {
    Cli(CliDumper),
    Html(HtmlDumper),
    /// Another `DataDumperInterface`.
    Other(Box<dyn DataDumperInterface + Send>),
    Connection(Box<dyn ServerConnection>),
}

impl fmt::Debug for CollectorDumper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Cli(_) => "Cli",
            Self::Html(_) => "Html",
            Self::Other(_) => "Other",
            Self::Connection(_) => "Connection",
        })
    }
}

/// `string|FileLinkFormatter|false $fileLinkFormat`.
#[derive(Clone, Default)]
pub enum FileLinkFormat {
    /// `false`: no links.
    #[default]
    None,
    /// A format with `%f` and `%l`.
    Format(String),
    /// A `FileLinkFormatter`.
    Formatter(FileLinkFormatter),
}

impl fmt::Debug for FileLinkFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("None"),
            Self::Format(format) => f.debug_tuple("Format").field(format).finish(),
            Self::Formatter(_) => f.write_str("Formatter"),
        }
    }
}

impl FileLinkFormat {
    /// The link of a file and line, if any.
    fn link(&self, file: &[u8], line: i64) -> Option<Vec<u8>> {
        match self {
            Self::None => None,
            Self::Format(format) => {
                let mut href = Vec::new();
                let mut rest = format.as_bytes();
                while let Some(first) = rest.first() {
                    if rest.starts_with(b"%f") {
                        href.extend_from_slice(file);
                        rest = rest.get(2..).unwrap_or_default();
                    } else if rest.starts_with(b"%l") {
                        href.extend_from_slice(line.to_string().as_bytes());
                        rest = rest.get(2..).unwrap_or_default();
                    } else {
                        href.push(*first);
                        rest = rest.get(1..).unwrap_or_default();
                    }
                }
                Some(href)
            }
            Self::Formatter(formatter) => formatter(file, line),
        }
        .filter(|link| !link.is_empty())
    }

    /// The value `__serialize()` writes.
    fn to_value(&self) -> Value {
        match self {
            Self::Format(format) => Value::from(format.as_str()),
            Self::None | Self::Formatter(_) => Value::Bool(false),
        }
    }
}

/// A collected dump: `compact('data', 'name', 'file', 'line',
/// 'fileExcerpt', 'label')`.
#[derive(Debug, Clone, PartialEq)]
pub struct Dump {
    pub data: Data,
    pub name: PhpString,
    pub file: PhpString,
    pub line: i64,
    pub file_excerpt: Value,
    pub label: PhpString,
}

impl Dump {
    fn to_value(&self) -> Value {
        let mut a = PhpArray::new();
        a.insert("data", self.data.to_value());
        a.insert("name", Value::String(self.name.clone()));
        a.insert("file", Value::String(self.file.clone()));
        a.insert("line", Value::Int(self.line));
        a.insert("fileExcerpt", self.file_excerpt.clone());
        a.insert("label", Value::String(self.label.clone()));
        Value::Array(a)
    }
}

/// A dump as `getDumps()` gives it: its HTML instead of its data.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderedDump {
    pub data: PhpString,
    pub name: PhpString,
    pub file: PhpString,
    pub line: i64,
    pub file_excerpt: Value,
    pub label: PhpString,
}

impl RenderedDump {
    /// The dump as the array that the templates get.
    fn into_value(self) -> Value {
        Value::Array(PhpArray::from_iter(
            [
                ("data", Value::String(self.data)),
                ("name", Value::String(self.name)),
                ("file", Value::String(self.file)),
                ("line", Value::Int(self.line)),
                ("fileExcerpt", self.file_excerpt),
                ("label", Value::String(self.label)),
            ]
            .map(|(key, value)| (Key::from(key), value)),
        ))
    }
}

/// What the clones share (`$rootRefs`): `$data`, `$dataCount`,
/// `$isCollected` and `$clonesCount`.
#[derive(Debug)]
struct Shared {
    /// `$this->data`: the dumps, then what `__serialize()` appended.
    data: Vec<Entry>,
    data_count: i64,
    is_collected: bool,
    clones_count: i64,
}

/// An entry of `$this->data`.
#[derive(Debug, Clone)]
enum Entry {
    Dump(Dump),
    /// `null`, as `flush()` leaves a written dump.
    Null,
    /// What `__serialize()` appended (the file link format, the charset).
    Value(Value),
}

/// `!\in_array(\PHP_SAPI, ['cli', 'phpdbg', 'embed'], true)`.
fn is_web_sapi() -> bool {
    with_output(|o| !matches!(o.sapi.as_bytes(), b"cli" | b"phpdbg" | b"embed"))
}

/// `DumpDataCollector`.
pub struct DumpDataCollector {
    shared: Arc<Mutex<Shared>>,
    clones_index: i64,
    stopwatch: Option<Arc<Stopwatch>>,
    file_link_format: FileLinkFormat,
    charset: String,
    request_stack: Option<RequestStack>,
    dumper: Option<Arc<Mutex<CollectorDumper>>>,
    web_mode: bool,
    script_nonce: Option<String>,
    style_nonce: Option<String>,
    /// `php://output`: the SAPI's when `None`.
    output: Option<Resource>,
}

impl fmt::Debug for DumpDataCollector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DumpDataCollector")
            .field("clones_index", &self.clones_index)
            .field("file_link_format", &self.file_link_format)
            .field("charset", &self.charset)
            .field("web_mode", &self.web_mode)
            .finish_non_exhaustive()
    }
}

impl Default for DumpDataCollector {
    fn default() -> Self {
        Self::new(None, FileLinkFormat::None, None, None, None, None)
    }
}

impl DumpDataCollector {
    /// `new DumpDataCollector($stopwatch, $fileLinkFormat, $charset,
    /// $requestStack, $dumper, $webMode)`.
    pub fn new(
        stopwatch: Option<Arc<Stopwatch>>,
        file_link_format: FileLinkFormat,
        charset: Option<&str>,
        request_stack: Option<RequestStack>,
        dumper: Option<CollectorDumper>,
        web_mode: Option<bool>,
    ) -> Self {
        let file_link_format = match file_link_format {
            FileLinkFormat::Format(format) if format.is_empty() => FileLinkFormat::None,
            FileLinkFormat::Formatter(formatter) if formatter(b"", 0).is_none() => {
                FileLinkFormat::None
            }
            other => other,
        };
        Self {
            shared: Arc::new(Mutex::new(Shared {
                data: Vec::new(),
                data_count: 0,
                is_collected: true,
                clones_count: 0,
            })),
            clones_index: 0,
            stopwatch,
            file_link_format,
            charset: charset
                .filter(|c| !c.is_empty())
                .unwrap_or("UTF-8")
                .to_owned(),
            request_stack,
            dumper: dumper.map(|d| Arc::new(Mutex::new(d))),
            web_mode: web_mode.unwrap_or_else(is_web_sapi),
            script_nonce: None,
            style_nonce: None,
            output: None,
        }
    }

    /// The collector made again from its `__serialize()` data
    /// (`__unserialize()`).
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` when a dump's name, file or line has the
    /// wrong type.
    pub fn from_serialized(serialized: &PhpArray) -> Result<Self, Thrown> {
        let mut data: Vec<Value> = match serialized.iter().last() {
            Some((_, Value::Array(data))) => data.iter().map(|(_, v)| v.clone()).collect(),
            _ => Vec::new(),
        };
        let charset = data.pop();
        let file_link_format = data.pop();
        let mut dumps = Vec::new();
        for dump in &data {
            let field = |name: &str| match dump {
                Value::Array(a) => a.get(&Key::from(name)).cloned(),
                _ => None,
            };
            let (Some(Value::String(name)), Some(Value::String(file)), Some(Value::Int(line))) =
                (field("name"), field("file"), field("line"))
            else {
                return Err(Thrown::new(
                    "BadMethodCallException",
                    format!("Cannot unserialize {CLASS}"),
                    0,
                ));
            };
            let Some(data) = field("data").as_ref().and_then(Data::from_value).cloned() else {
                return Err(Thrown::new(
                    "BadMethodCallException",
                    format!("Cannot unserialize {CLASS}"),
                    0,
                ));
            };
            dumps.push(Entry::Dump(Dump {
                data,
                name,
                file,
                line,
                file_excerpt: field("fileExcerpt").unwrap_or(Value::Bool(false)),
                label: match field("label") {
                    Some(Value::String(label)) => label,
                    _ => PhpString::default(),
                },
            }));
        }
        let file_link_format = match file_link_format {
            Some(Value::String(format)) => {
                FileLinkFormat::Format(String::from_utf8_lossy(format.as_bytes()).into_owned())
            }
            _ => FileLinkFormat::None,
        };
        let charset = match charset {
            Some(Value::String(charset)) => {
                Some(String::from_utf8_lossy(charset.as_bytes()).into_owned())
            }
            _ => None,
        };
        let collector = Self::new(None, file_link_format, charset.as_deref(), None, None, None);
        {
            let mut shared = collector.shared();
            shared.data_count = i64::try_from(dumps.len()).unwrap_or(i64::MAX);
            shared.data = dumps;
        }
        Ok(collector)
    }

    /// `php://output` is this stream from now on (tests read what
    /// `collect()` and `__destruct()` write).
    pub fn set_output_stream(&mut self, output: Option<Resource>) {
        self.output = output;
    }

    fn shared(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn php_output(&self) -> Output {
        if let Some(stream) = &self.output {
            return Output::Stream(stream.clone());
        }
        if !is_web_sapi() {
            return Output::Stdout;
        }
        Output::Callable(Box::new(|line, depth, indent_pad| {
            let Ok(depth) = usize::try_from(depth) else {
                return;
            };
            let mut text = indent_pad.repeat(depth);
            text.extend_from_slice(line);
            text.push(b'\n');
            with_output(|o| o.calls.push(OutputCall::Echo(PhpString::from(text))));
        }))
    }

    /// `setNonce()`: without a style nonce, the script nonce is used for
    /// both tags.
    pub fn set_nonce(&mut self, script_nonce: Option<&str>, style_nonce: Option<&str>) {
        self.script_nonce = script_nonce.map(str::to_owned);
        self.style_nonce = style_nonce.map(str::to_owned);
    }

    /// `dump($data)`: the dump's source is the caller.
    ///
    /// # Errors
    ///
    /// What the dumper threw.
    #[track_caller]
    pub fn dump(&mut self, data: &Data) -> Result<(), Thrown> {
        let caller = Location::caller();
        self.dump_from(data, caller.file(), i64::from(caller.line()))
    }

    /// `dump($data)` with the source given.
    ///
    /// # Errors
    ///
    /// What the dumper threw.
    pub fn dump_from(&mut self, data: &Data, file: &str, line: i64) -> Result<(), Thrown> {
        if let Some(stopwatch) = &self.stopwatch {
            stopwatch.start("dump", None);
        }
        let normalized = file.replace('\\', "/");
        let name = normalized.rsplit('/').next().unwrap_or(&normalized);
        let name = PhpString::from(name);
        let file = PhpString::from(file);

        let written = match &self.dumper {
            None => false,
            Some(dumper) => match &mut *dumper.lock().unwrap_or_else(PoisonError::into_inner) {
                CollectorDumper::Connection(connection) => connection.write(data),
                _ => true,
            },
        };
        if !written {
            self.shared().is_collected = false;
        }

        let mut context = data.get_context().clone();
        let label = match context.remove(&Key::from("label")) {
            Some(Value::Null) | None => PhpString::default(),
            Some(label) => {
                php2rs_compatibility_tools::value::ops::to_string(&label).unwrap_or_default()
            }
        };
        let data = data.with_context(context);

        if let Some(dumper) = &self.dumper {
            let mut dumper = dumper.lock().unwrap_or_else(PoisonError::into_inner);
            if !matches!(&*dumper, CollectorDumper::Connection(_)) {
                self.do_dump(&mut dumper, &data, &name, &file, line, &label)?;
            }
        }

        let mut shared = self.shared();
        if shared.data_count == 0 {
            shared.data.clear();
        }
        shared.data.push(Entry::Dump(Dump {
            data,
            name,
            file,
            line,
            file_excerpt: Value::Bool(false),
            label,
        }));
        shared.data_count += 1;
        drop(shared);

        if let Some(stopwatch) = &self.stopwatch {
            // a stop without a start cannot happen: it was started above
            let _ = stopwatch.stop("dump");
        }
        Ok(())
    }

    /// `collect()`, `is_main` telling whether the request is the request
    /// stack's main request.
    fn collect_request(&mut self, request: &Request, is_main: bool, response: &Response) {
        if self.shared().data_count == 0 {
            self.shared().data.clear();
        }

        // Sub-requests and programmatic calls stay in the collected profile.
        if self.dumper.is_some()
            || (self.request_stack.is_some() && !is_main)
            || request.is_xml_http_request()
            || request.headers().has("Origin")
        {
            return;
        }

        let content_type = response.headers().has("Content-Type").then(|| {
            response
                .headers()
                .get("Content-Type", None)
                .unwrap_or_default()
        });
        let is_html = content_type
            .as_ref()
            .is_some_and(|t| t.as_bytes().windows(4).any(|w| w == b"html"));
        let format = request
            .clone()
            .get_request_format(Some("html"))
            .ok()
            .flatten();
        let has_body = response.get_content().is_some_and(|c| {
            c.as_bytes()
                .to_ascii_lowercase()
                .windows(7)
                .any(|w| w == b"</body>")
        });

        // In all other conditions that remove the web debug toolbar, dumps are written on the output.
        if self.request_stack.is_none()
            || !response.headers().has("X-Debug-Token")
            || response.is_redirection()
            || (content_type.is_some() && !is_html)
            || format.as_ref().map(PhpString::as_bytes) != Some(b"html")
            || !has_body
        {
            let mut dumper = if is_html {
                let mut dumper = HtmlDumper::new(Some(self.php_output()), Some(&self.charset), 0);
                self.apply_nonce_to(&mut dumper);
                CollectorDumper::Html(dumper)
            } else {
                CollectorDumper::Cli(CliDumper::new(
                    Some(self.php_output()),
                    Some(&self.charset),
                    0,
                ))
            };
            self.set_file_link_format(&mut dumper);

            let dumps: Vec<Entry> = self.shared().data.clone();
            for entry in dumps {
                if let Entry::Dump(dump) = entry {
                    // errors of php://output are not reported by collect()
                    let _ = self.do_dump(
                        &mut dumper,
                        &dump.data,
                        &dump.name,
                        &dump.file,
                        dump.line,
                        &dump.label,
                    );
                }
            }
        }
    }

    /// `$dumper->setDisplayOptions(['fileLinkFormat' => $this->fileLinkFormat])`.
    fn set_file_link_format(&self, dumper: &mut CollectorDumper) {
        match dumper {
            CollectorDumper::Html(dumper) => match &self.file_link_format {
                FileLinkFormat::None => dumper.set_file_link_formatter(None),
                FileLinkFormat::Format(format) => {
                    let mut options = PhpArray::new();
                    options.insert("fileLinkFormat", Value::from(format.as_str()));
                    dumper.set_display_options(&options);
                }
                FileLinkFormat::Formatter(formatter) => {
                    dumper.set_file_link_formatter(Some(Arc::clone(formatter)));
                }
            },
            CollectorDumper::Cli(dumper) => match &self.file_link_format {
                FileLinkFormat::Format(format) => dumper.set_file_link_format(Some(format)),
                FileLinkFormat::None | FileLinkFormat::Formatter(_) => {
                    dumper.set_file_link_format(None);
                }
            },
            CollectorDumper::Other(_) | CollectorDumper::Connection(_) => {}
        }
    }

    /// `applyNonceTo()`.
    fn apply_nonce_to(&self, dumper: &mut HtmlDumper) {
        if self.script_nonce.is_some() || self.style_nonce.is_some() {
            dumper.set_nonce(
                self.script_nonce.as_deref().map(Nonce::from),
                self.style_nonce.as_deref().map(Nonce::from),
            );
        }
    }

    /// `__serialize()`.
    pub fn serialize(&self) -> PhpArray {
        let mut shared = self.shared();
        if shared.data_count == 0 {
            shared.data.clear();
        }
        if shared.clones_count != self.clones_index {
            return PhpArray::new();
        }
        shared
            .data
            .push(Entry::Value(self.file_link_format.to_value()));
        shared
            .data
            .push(Entry::Value(Value::from(self.charset.as_str())));
        shared.data_count = 0;
        shared.is_collected = true;

        let mut data = PhpArray::new();
        for entry in &shared.data {
            // a list: the next index is free
            let _ = data.push(match entry {
                Entry::Dump(dump) => dump.to_value(),
                Entry::Null => Value::Null,
                Entry::Value(value) => value.clone(),
            });
        }
        let mut a = PhpArray::new();
        a.insert("data", Value::Array(data));
        a
    }

    /// `serialize($collector)`.
    pub fn serialize_string(&self) -> PhpString {
        php2rs_compatibility_tools::value::serialize::serialize(&Value::new_object(
            GenericObject::new(CLASS, self.serialize()),
        ))
    }

    /// `getDumpsCount()`.
    pub fn get_dumps_count(&self) -> i64 {
        self.shared().data_count
    }

    /// `getDumps($format, $maxDepthLimit, $maxItemsPerDepth)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a format other than `html`; what
    /// the dumper threw.
    pub fn get_dumps(
        &self,
        format: &str,
        max_depth_limit: i64,
        max_items_per_depth: i64,
    ) -> Result<Vec<RenderedDump>, Thrown> {
        let stream = temp_stream(b"");
        if format != "html" {
            return Err(Thrown::new(
                "InvalidArgumentException",
                format!("Invalid dump format: \"{format}\"."),
                0,
            ));
        }
        let mut dumper =
            HtmlDumper::new(Some(Output::Stream(stream.clone())), Some(&self.charset), 0);
        let mut wrapped = CollectorDumper::Html(dumper);
        self.set_file_link_format(&mut wrapped);
        let CollectorDumper::Html(html) = wrapped else {
            return Ok(Vec::new());
        };
        dumper = html;
        self.apply_nonce_to(&mut dumper);

        let entries = {
            let mut shared = self.shared();
            if shared.data_count == 0 {
                shared.data.clear();
                return Ok(Vec::new());
            }
            shared.data.clone()
        };
        let mut dumps = Vec::new();
        let mut read = 0;
        for entry in entries {
            let Entry::Dump(dump) = entry else {
                continue;
            };
            dumper.dump(
                &dump
                    .data
                    .with_max_depth(max_depth_limit)
                    .with_max_items_per_depth(max_items_per_depth),
                false,
            )?;
            let all = stream_get_contents(&stream, None, 0)?.unwrap_or_default();
            let html = all.as_bytes().get(read..).unwrap_or_default().to_vec();
            read = all.as_bytes().len();
            dumps.push(RenderedDump {
                data: PhpString::from(html),
                name: dump.name,
                file: dump.file,
                line: dump.line,
                file_excerpt: dump.file_excerpt,
                label: dump.label,
            });
        }
        Ok(dumps)
    }

    /// `__destruct()`: unless collected, the dumps are written to the
    /// output when the last copy goes.
    pub fn destruct(&mut self) {
        let flush = {
            let mut shared = self.shared();
            let last = shared.clones_count == 0;
            shared.clones_count -= 1;
            if last && !shared.is_collected && shared.data_count != 0 {
                shared.clones_count = 0;
                true
            } else {
                false
            }
        };
        if flush {
            self.flush();
        }
    }

    /// `flush()`.
    fn flush(&mut self) {
        self.shared().is_collected = true;

        let mut dumper = if self.web_mode {
            let mut dumper = HtmlDumper::new(Some(self.php_output()), Some(&self.charset), 0);
            self.apply_nonce_to(&mut dumper);
            CollectorDumper::Html(dumper)
        } else {
            CollectorDumper::Cli(CliDumper::new(
                Some(self.php_output()),
                Some(&self.charset),
                0,
            ))
        };
        self.set_file_link_format(&mut dumper);

        let count = self.shared().data.len();
        for i in 0..count {
            let entry = {
                let mut shared = self.shared();
                shared
                    .data
                    .get_mut(i)
                    .map(|e| std::mem::replace(e, Entry::Null))
            };
            if let Some(Entry::Dump(dump)) = entry {
                // a destructor reports no error
                let _ = self.do_dump(
                    &mut dumper,
                    &dump.data,
                    &dump.name,
                    &dump.file,
                    dump.line,
                    &dump.label,
                );
            }
        }

        let mut shared = self.shared();
        shared.data.clear();
        shared.data_count = 0;
    }

    /// `doDump()`: the source line, then the dump.
    fn do_dump(
        &self,
        dumper: &mut CollectorDumper,
        data: &Data,
        name: &PhpString,
        file: &PhpString,
        line: i64,
        label: &PhpString,
    ) -> Result<(), Thrown> {
        let cli = match dumper {
            CollectorDumper::Cli(dumper) => Some(dumper),
            CollectorDumper::Html(dumper) => Some(dumper.as_cli_mut()),
            CollectorDumper::Other(_) | CollectorDumper::Connection(_) => None,
        };
        if let Some(cli) = cli {
            self.dump_context(cli, name, file, line, label)?;
        } else if let CollectorDumper::Other(dumper) = dumper {
            let mut text = Vec::new();
            if !label.as_bytes().is_empty() {
                text.extend_from_slice(label.as_bytes());
                text.extend_from_slice(b" in ");
            }
            text.extend_from_slice(name.as_bytes());
            text.extend_from_slice(format!(" on line {line}:").as_bytes());
            let mut cloner = VarCloner::default();
            dumper.dump(&cloner.clone_var(&Value::string(text)), false)?;
        }
        match dumper {
            CollectorDumper::Cli(dumper) => dumper.dump(data, false).map(|_| ()),
            CollectorDumper::Html(dumper) => dumper.dump(data, false).map(|_| ()),
            CollectorDumper::Other(dumper) => dumper.dump(data, false).map(|_| ()),
            CollectorDumper::Connection(_) => Ok(()),
        }
    }

    /// The closure `doDump()` binds to a `CliDumper`.
    fn dump_context(
        &self,
        dumper: &mut CliDumper,
        name: &PhpString,
        file: &PhpString,
        line: i64,
        label: &PhpString,
    ) -> Result<(), Thrown> {
        let mut out = if label.as_bytes().is_empty() {
            Vec::new()
        } else {
            let mut out = dumper.style_text("meta", label.as_bytes());
            out.extend_from_slice(b" in ");
            out
        };
        let line_text = line.to_string();
        if dumper.is_html() {
            let name = if file.as_bytes().is_empty() {
                dumper.style_text("meta", name.as_bytes())
            } else {
                let f = strip_tags(&dumper.style_text("", file.as_bytes()));
                let name = strip_tags(&dumper.style_text("", name.as_bytes()));
                // sprintf($this->style('meta', '%s'), $name)
                let mut s = Vec::new();
                for (i, part) in dumper
                    .style_text("meta", b"%s")
                    .split(|b| *b == b'%')
                    .enumerate()
                {
                    if i == 0 {
                        s.extend_from_slice(part);
                    } else {
                        s.extend_from_slice(&name);
                        s.extend_from_slice(part.get(1..).unwrap_or_default());
                    }
                }
                if let Some(href) = self.file_link_format.link(file.as_bytes(), line) {
                    let href = strip_tags(&dumper.style_text("", &href));
                    let mut a = b"<a href=\"".to_vec();
                    a.extend(href);
                    a.extend_from_slice(b"\" title=\"");
                    a.extend(f);
                    a.extend_from_slice(b"\">");
                    a.extend(s);
                    a.extend_from_slice(b"</a>");
                    a
                } else {
                    let mut abbr = b"<abbr title=\"".to_vec();
                    abbr.extend(f);
                    abbr.extend_from_slice(b"\">");
                    abbr.extend(s);
                    abbr.extend_from_slice(b"</abbr>");
                    abbr
                }
            };
            out.extend(name);
        } else {
            out.extend(dumper.style_text("meta", name.as_bytes()));
        }
        out.extend_from_slice(b" on line ");
        out.extend(dumper.style_text("meta", line_text.as_bytes()));
        out.push(b':');
        dumper.write_line(out, 0)
    }
}

/// `strip_tags()` of a dumper's styled text: what is outside the tags.
fn strip_tags(html: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(html.len());
    let mut in_tag = false;
    for &b in html {
        match b {
            b'<' => in_tag = true,
            b'>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(b),
            _ => {}
        }
    }
    out
}

impl Drop for DumpDataCollector {
    fn drop(&mut self) {
        self.destruct();
    }
}

impl Clone for DumpDataCollector {
    /// `clone $collector` (`__clone()`): the clone shares the dumps.
    fn clone(&self) -> Self {
        let clones_index = {
            let mut shared = self.shared();
            shared.clones_count += 1;
            shared.clones_count
        };
        Self {
            shared: Arc::clone(&self.shared),
            clones_index,
            stopwatch: self.stopwatch.clone(),
            file_link_format: self.file_link_format.clone(),
            charset: self.charset.clone(),
            request_stack: self.request_stack.clone(),
            dumper: self.dumper.clone(),
            web_mode: self.web_mode,
            script_nonce: self.script_nonce.clone(),
            style_nonce: self.style_nonce.clone(),
            output: self.output.clone(),
        }
    }
}

impl DataCollectorInterface for DumpDataCollector {
    fn collect(&mut self, request: &Request, response: &Response, _exception: Option<&Throwable>) {
        let is_main = self
            .request_stack
            .as_ref()
            .and_then(RequestStack::get_main_request)
            .is_some_and(|main| main.with(|main| std::ptr::eq(main, request)));
        self.collect_request(request, is_main, response);
    }

    fn collect_handle(
        &mut self,
        request: &RequestHandle,
        response: &mut Response,
        _exception: Option<&Throwable>,
    ) {
        let is_main = self
            .request_stack
            .as_ref()
            .and_then(RequestStack::get_main_request)
            .is_some_and(|main| main.same(request));
        request.with(|r| self.collect_request(r, is_main, response));
    }

    fn get_name(&self) -> String {
        "dump".to_owned()
    }

    fn reset(&mut self) {
        if let Some(stopwatch) = &self.stopwatch {
            stopwatch.reset();
        }
        let mut shared = self.shared();
        shared.data.clear();
        shared.data_count = 0;
        shared.is_collected = true;
        shared.clones_count = 0;
        drop(shared);
        self.clones_index = 0;
        self.script_nonce = None;
        self.style_nonce = None;
    }
}

impl DataDumperInterface for DumpDataCollector {
    /// `dump($data)`: always `null`.
    #[track_caller]
    fn dump(&mut self, data: &Data, _return_dump: bool) -> Result<Option<PhpString>, Thrown> {
        let caller = Location::caller();
        self.dump_from(data, caller.file(), i64::from(caller.line()))?;
        Ok(None)
    }
}

impl ProfiledCollector for DumpDataCollector {
    fn class(&self) -> &str {
        CLASS
    }

    fn dumps_count(&self) -> Option<i64> {
        Some(self.get_dumps_count())
    }

    fn template_methods(&self) -> Vec<&'static str> {
        vec!["getDumpsCount", "getDumps"]
    }

    fn call_template_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, Thrown>> {
        let int = |i: usize| {
            arguments
                .get(i)
                .map_or(-1, php2rs_compatibility_tools::value::ops::to_int)
        };
        match name.to_ascii_lowercase().as_str() {
            "getdumpscount" => Some(Ok(Value::Int(self.get_dumps_count()))),
            "getdumps" => {
                let format = arguments.first().and_then(Value::to_php_string);
                let format = format.unwrap_or_default().to_string_lossy().into_owned();
                Some(self.get_dumps(&format, int(1), int(2)).map(|dumps| {
                    Value::Array(PhpArray::list(
                        dumps.into_iter().map(RenderedDump::into_value),
                    ))
                }))
            }
            _ => None,
        }
    }

    fn serialize(&self) -> PhpArray {
        Self::serialize(self)
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
