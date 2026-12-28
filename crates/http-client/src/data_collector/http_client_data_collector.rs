//! Port of Symfony\Component\HttpClient\DataCollector\HttpClientDataCollector.php:
//! the profiler's view of the requests that the registered
//! [`TraceableHttpClient`]s traced, with a curl command for each.
//!
//! `ImgStub` is not ported in symfony-var-dumper, so an image body is
//! kept as `[content]`, as upstream does when that class is missing.
//!
//! Upstream: symfony/http-client DataCollector/HttpClientDataCollector.php

use std::sync::Arc;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::numeric::{float_cast, int_cast, is_numeric};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{
    DataCollector, DataCollectorInterface, LateDataCollectorInterface,
};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::collector::ProfiledCollector;
use symfony_http_kernel::template_getters;

use crate::contracts::HttpClientInterface;
use crate::http_client_trait::{json_encode, normalize_body};
use crate::traceable_http_client::TraceableHttpClient;

/// What the collector reads from a `TraceableHttpClient`.
pub trait TracedClient: Send + Sync {
    /// `getTracedRequests()`.
    fn get_traced_requests(&self) -> PhpArray;

    /// `reset()`.
    fn reset(&self);
}

impl<C: HttpClientInterface + 'static> TracedClient for TraceableHttpClient<C> {
    fn get_traced_requests(&self) -> PhpArray {
        Self::get_traced_requests(self)
    }

    fn reset(&self) {
        HttpClientInterface::reset(self);
    }
}

/// `HttpClientDataCollector`.
#[derive(Default, Clone)]
pub struct HttpClientDataCollector {
    base: DataCollector,
    clients: Vec<(String, Arc<dyn TracedClient>)>,
}

fn get(array: &PhpArray, name: &str) -> Value {
    array.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

fn array(value: Value) -> PhpArray {
    match value {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    }
}

fn bytes(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}

/// `$a ?? $b`.
fn coalesce(value: Value, default: Value) -> Value {
    if value.is_null() { default } else { value }
}

/// `$a + $b` on an integer count.
fn add(value: &Value, n: i64) -> Value {
    match value {
        Value::Int(v) => Value::Int(v + n),
        #[expect(clippy::cast_precision_loss, reason = "PHP's int + float")]
        Value::Float(v) => Value::Float(v + n as f64),
        other => Value::Int(php2rs_compatibility_tools::value::numeric::int_cast(other) + n),
    }
}

/// `array_diff_key($a, $b)`.
fn array_diff_key(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut diff = PhpArray::new();
    for (key, value) in a.iter() {
        if b.get(key).is_none() {
            diff.insert(key.clone(), value.clone());
        }
    }
    diff
}

/// `$a + $b`.
fn union(mut a: PhpArray, b: &PhpArray) -> PhpArray {
    a.union(b);
    a
}

/// `escapeArgument()`: the value in single quotes for a POSIX shell.
fn escape_argument(value: &[u8]) -> Vec<u8> {
    let mut escaped = vec![b'\''];
    for &b in value {
        if b == b'\'' {
            escaped.extend_from_slice(b"'\\''");
        } else {
            escaped.push(b);
        }
    }
    escaped.push(b'\'');
    escaped
}

fn pcre(pattern: &str) -> Option<Pcre> {
    Pcre::new(pattern.as_bytes()).ok()
}

impl HttpClientDataCollector {
    /// `HttpClientDataCollector::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpClient\\DataCollector\\HttpClientDataCollector";

    /// `new HttpClientDataCollector()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The collector of a profile a storage read back: `$data` of its
    /// `__serialize()` properties, no clients.
    pub fn from_serialized(data: &PhpArray) -> Self {
        let mut collector = Self::new();
        collector.base.unserialize(data);
        collector
    }

    /// `registerClient($name, $client)`.
    pub fn register_client(&mut self, name: &str, client: Arc<dyn TracedClient>) {
        if let Some(entry) = self.clients.iter_mut().find(|(n, _)| n == name) {
            entry.1 = client;
        } else {
            self.clients.push((name.to_owned(), client));
        }
    }

    fn data(&self) -> PhpArray {
        array(self.base.data.clone())
    }

    /// `getClients()`.
    pub fn get_clients(&self) -> PhpArray {
        array(get(&self.data(), "clients"))
    }

    /// `getRequestCount()`.
    pub fn get_request_count(&self) -> i64 {
        php2rs_compatibility_tools::value::numeric::int_cast(&get(&self.data(), "request_count"))
    }

    /// `getErrorCount()`.
    pub fn get_error_count(&self) -> i64 {
        php2rs_compatibility_tools::value::numeric::int_cast(&get(&self.data(), "error_count"))
    }

    /// `getTotalTime()`: the sum of the durations of all requests, in
    /// seconds.
    ///
    /// Concurrent requests are each counted in full, so this total can
    /// exceed the wall time actually spent waiting for them.
    pub fn get_total_time(&self) -> f64 {
        float_cast(&get(&self.data(), "total_time"))
    }

    /// `collectOnClient()`: the error count and the traces, with their
    /// info and options cloned for the profiler.
    #[expect(clippy::too_many_lines, reason = "upstream's method")]
    fn collect_on_client(&mut self, client: &dyn TracedClient) -> (i64, PhpArray) {
        let traces = client.get_traced_requests();
        let mut collected = PhpArray::new();
        let mut error_count = 0;
        let mut base_info = PhpArray::new();
        for name in [
            "response_headers",
            "retry_count",
            "redirect_count",
            "redirect_url",
            "user_data",
            "error",
            "url",
        ] {
            base_info.insert(name, Value::Int(1));
        }

        for (i, trace) in traces.iter() {
            let trace = array(trace.clone());
            let mut info = array(get(&trace, "info"));
            let http_code = coalesce(get(&info, "http_code"), Value::Int(0));
            if matches!(http_code, Value::Int(_) | Value::Float(_))
                && 400.0 <= float_cast(&http_code)
            {
                error_count += 1;
            }

            let mut collected_trace = trace.clone();
            collected_trace.insert("http_code", http_code);

            let total_time = get(&info, "total_time");
            if 0.0 < float_cast(&total_time) {
                collected_trace.insert("total_time", Value::Float(float_cast(&total_time)));
            }

            // an empty response body is worth reporting, an empty request body is the default for most requests
            let size_download = get(&info, "size_download");
            if !size_download.is_null() {
                collected_trace.insert("size_download", Value::Int(int_cast(&size_download)));
            }

            let size_upload = get(&info, "size_upload");
            if 0.0 < float_cast(&size_upload) {
                collected_trace.insert("size_upload", Value::Int(int_cast(&size_upload)));
            }

            for name in [
                "filetime",
                "http_code",
                "ssl_verify_result",
                "content_type",
                "total_time",
                "size_download",
                "size_upload",
            ] {
                info.remove(&Key::from(name));
            }

            if get(&info, "http_method").identical(&get(&trace, "method")) {
                info.remove(&Key::from("http_method"));
            }

            if get(&info, "url").identical(&get(&trace, "url")) {
                info.remove(&Key::from("url"));
            }

            let empty: Vec<Key> = info
                .iter()
                .filter(|(_, v)| {
                    !v.is_truthy()
                        || (is_numeric(&bytes(v))
                            && !matches!(v, Value::Bool(_))
                            && 0.0 > float_cast(v))
                })
                .map(|(k, _)| k.clone())
                .collect();
            for key in empty {
                info.remove(&key);
            }

            let mut content = match get(&trace, "content") {
                Value::String(body) => {
                    let mut wrapped = PhpArray::new();
                    let _ = wrapped.push(Value::String(body));
                    let mut content = PhpArray::new();
                    content.insert("response_content", Value::Array(wrapped));
                    content
                }
                Value::Array(json) => {
                    let mut content = PhpArray::new();
                    content.insert("response_json", Value::Array(json));
                    content
                }
                _ => PhpArray::new(),
            };

            if info
                .get(&Key::from("retry_count"))
                .is_some_and(|v| !v.is_null())
            {
                content.insert("retries", get(&info, "previous_info"));
                info.remove(&Key::from("previous_info"));
            }

            let debug_info = array_diff_key(&info, &base_info);
            let mut head = PhpArray::new();
            head.insert("info", Value::Array(debug_info.clone()));
            let info = union(union(head, &array_diff_key(&info, &debug_info)), &content);

            // break PHP reference used by TraceableHttpClient
            collected_trace.remove(&Key::from("info"));
            let info = self.base.clone_var(&Value::Array(info)).to_value();
            collected_trace.insert("info", info);
            let options = self.base.clone_var(&get(&trace, "options")).to_value();
            collected_trace.insert("options", options);
            let curl_command =
                get_curl_command(&trace).map_or(Value::Null, |c| Value::String(c.into()));
            collected_trace.insert("curlCommand", curl_command);

            collected.insert(i.clone(), Value::Array(collected_trace));
        }

        (error_count, collected)
    }
}

/// `getCurlCommand()`: the request as a curl command, from the request
/// head the `debug` info shows; `None` when it cannot be rebuilt.
fn get_curl_command(trace: &PhpArray) -> Option<Vec<u8>> {
    let info = array(get(trace, "info"));
    let debug = get(&info, "debug");
    if debug.is_null() {
        return None;
    }

    let url = coalesce(
        coalesce(get(&info, "original_url"), get(&info, "url")),
        get(trace, "url"),
    );
    let url = bytes(&url);
    let mut command: Vec<Vec<u8>> = vec![b"curl".to_vec(), b"--compressed".to_vec()];
    let options = array(get(trace, "options"));

    let resolve = get(&options, "resolve");
    if !resolve.is_null() {
        let port = php2rs_compatibility_tools::value::url::parse_url(&url)
            .and_then(|parts| parts.port)
            .filter(|&port| port != 0)
            // str_starts_with('http:', $url), as upstream writes it
            .unwrap_or_else(|| if b"http:".starts_with(&url) { 80 } else { 443 });
        if let Value::Array(resolve) = resolve {
            for (host, ip) in resolve.iter() {
                if ip.is_null() {
                    continue;
                }
                let host = match host {
                    Key::Int(n) => n.to_string().into_bytes(),
                    Key::Str(s) => s.as_bytes().to_vec(),
                };
                let arg = [
                    host.as_slice(),
                    b":",
                    port.to_string().as_bytes(),
                    b":",
                    &bytes(ip),
                ]
                .concat();
                command.push([b"--resolve ".as_slice(), &escape_argument(&arg)].concat());
            }
        }
    }

    let mut data_arg: Vec<Vec<u8>> = Vec::new();

    let json = get(&options, "json");
    let body = get(&options, "body");
    if json.is_truthy() {
        // the request encoded it already
        let encoded = json_encode(&json, None, 512).ok()?;
        data_arg.push(
            [
                b"--data-raw ".as_slice(),
                &escape_argument(encoded.as_bytes()),
            ]
            .concat(),
        );
    } else if body.is_truthy() {
        match body {
            Value::String(body) => {
                data_arg
                    .push([b"--data-raw ".as_slice(), &escape_argument(body.as_bytes())].concat());
            }
            Value::Array(_) => {
                // catch (TransportException): no command. The request
                // normalized this body already, so nothing else is thrown.
                let body = normalize_body(body, &mut PhpArray::new()).ok()?;
                let Value::String(body) = body else {
                    return None;
                };
                for value in body.as_bytes().split(|&b| b == b'&') {
                    let value = php2rs_compatibility_tools::value::url::urldecode(value);
                    data_arg.push([b"--data-raw ".as_slice(), &escape_argument(&value)].concat());
                }
            }
            _ => return None,
        }
    }

    let data_arg = (!data_arg.is_empty()).then(|| data_arg.join(b" ".as_slice()));

    let skipped = pcre("/^[*<]|(Host: )/")?;
    let request_line = pcre("/^> ([A-Z]+)/")?;
    for line in bytes(&debug).split(|&b| b == b'\n') {
        // substr($line, 0, -1)
        let line = &line[..line.len().saturating_sub(1)];

        // str_starts_with('< ', $line), as upstream writes it
        if b"< ".starts_with(line) {
            // End of the request, beginning of the response. Stop parsing.
            break;
        }

        if b"Due to a bug in curl ".starts_with(line) {
            // When the curl client disables debug info due to a curl bug, we cannot build the command.
            return None;
        }

        if line.is_empty() || skipped.is_match(line).ok()? {
            continue;
        }

        if let Some(groups) = request_line.captures_from(line, 0).ok()? {
            let (start, end) = groups.get(1).copied().flatten()?;
            command.push([b"--request ".as_slice(), &line[start..end]].concat());
            command.push([b"--url ".as_slice(), &escape_argument(&url)].concat());
            continue;
        }

        command.push([b"--header ".as_slice(), &escape_argument(line)].concat());
    }

    if let Some(data_arg) = data_arg {
        command.push(data_arg);
    }

    Some(command.join(b" \\\n  ".as_slice()))
}

impl LateDataCollectorInterface for HttpClientDataCollector {
    fn late_collect(&mut self) {
        let mut data = self.data();
        if get(&data, "request_count").is_null() {
            data.insert("request_count", Value::Int(0));
        }
        if get(&data, "error_count").is_null() {
            data.insert("error_count", Value::Int(0));
        }
        if get(&data, "total_time").is_null() {
            data.insert("total_time", Value::Float(0.0));
        }
        if data.get(&Key::from("clients")).is_none() {
            data.insert("clients", Value::Array(PhpArray::new()));
        }

        for (name, client) in self.clients.clone() {
            let (error_count, traces) = self.collect_on_client(&*client);

            let mut clients = array(get(&data, "clients"));
            let key = Key::from(PhpString::from(name.as_str()));
            let mut entry = match clients.get(&key) {
                Some(Value::Array(entry)) => entry.clone(),
                Some(_) => PhpArray::new(),
                None => {
                    let mut entry = PhpArray::new();
                    entry.insert("traces", Value::Array(PhpArray::new()));
                    entry.insert("error_count", Value::Int(0));
                    entry
                }
            };

            // array_merge(): the traces are a list
            let mut merged = array(get(&entry, "traces"));
            for trace in traces.values() {
                let _ = merged.push(trace.clone());
            }
            entry.insert("traces", Value::Array(merged));
            let request_count = add(
                &get(&data, "request_count"),
                i64::try_from(traces.len()).unwrap_or(i64::MAX),
            );
            data.insert("request_count", request_count);
            let total = add(&get(&data, "error_count"), error_count);
            data.insert("error_count", total);
            let time: f64 = traces
                .values()
                .map(|trace| float_cast(&get(&array(trace.clone()), "total_time")))
                .sum();
            let total_time = float_cast(&get(&data, "total_time")) + time;
            data.insert("total_time", Value::Float(total_time));
            let count = add(&get(&entry, "error_count"), error_count);
            entry.insert("error_count", count);
            clients.insert(key, Value::Array(entry));
            data.insert("clients", Value::Array(clients));

            if !traces.is_empty() {
                client.reset();
            }
        }

        self.base.data = Value::Array(data);
    }
}

impl DataCollectorInterface for HttpClientDataCollector {
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
        LateDataCollectorInterface::late_collect(self);
    }

    fn get_name(&self) -> String {
        "http_client".to_owned()
    }

    fn reset(&mut self) {
        let mut data = PhpArray::new();
        data.insert("clients", Value::Array(PhpArray::new()));
        data.insert("request_count", Value::Int(0));
        data.insert("error_count", Value::Int(0));
        data.insert("total_time", Value::Float(0.0));
        self.base.data = Value::Array(data);
    }
}

impl ProfiledCollector for HttpClientDataCollector {
    fn class(&self) -> &str {
        Self::CLASS
    }

    template_getters! { self, _arguments;
        "getClients" => Value::Array(self.get_clients()),
        "getRequestCount" => Value::Int(self.get_request_count()),
        "getErrorCount" => Value::Int(self.get_error_count()),
        "getTotalTime" => Value::Float(self.get_total_time()),
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn late_collect(&mut self) -> bool {
        LateDataCollectorInterface::late_collect(self);
        true
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
