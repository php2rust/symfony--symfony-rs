//! Port of Symfony\Component\HttpKernel\Tests\DataCollector\DumpDataCollectorTest.php.
//!
//! The source of a dump is the caller of `dump()`: this file as the
//! compiler names it (`file!()`), and the line of the call. `ob_start()`
//! around what goes to `php://output` is the collector's output stream,
//! read after each step. The ANSI codes upstream strips are not written:
//! a memory stream is not a terminal.
//!
//! Upstream: symfony/http-kernel Tests/DataCollector/DumpDataCollectorTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::stream::{Resource, stream_get_contents, temp_stream};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_http_kernel::data_collector::DataCollectorInterface;
use php2rs_rustfony_http_kernel::data_collector::dump_data_collector::{
    CollectorDumper, DumpDataCollector, FileLinkFormat, RenderedDump, ServerConnection,
};
use symfony_http_foundation::php::{self, OutputCall, with_output};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::response::Response;
use symfony_var_dumper::test::var_dumper_test_trait::string_matches_format;
use symfony_var_dumper::{CliDumper, Data, Output};

/// `new Data([[$value]])`.
fn data(value: i64) -> Data {
    let mut item = PhpArray::new();
    item.insert(0, Value::Int(value));
    Data::new(vec![item])
}

/// What `ob_start()` would catch: the stream the collector writes
/// `php://output` to, read from where the last read stopped.
struct Ob {
    stream: Resource,
    read: usize,
}

impl Ob {
    fn new() -> Self {
        Self {
            stream: temp_stream(b""),
            read: 0,
        }
    }

    fn get_clean(&mut self) -> String {
        let all = stream_get_contents(&self.stream, None, 0)
            .unwrap()
            .unwrap_or_default();
        let out = all.as_bytes().get(self.read..).unwrap_or_default().to_vec();
        self.read = all.as_bytes().len();
        String::from_utf8(out).unwrap()
    }
}

/// `preg_replace('/sf-dump-\d+/', 'sf-dump', $html)`.
fn without_dump_ids(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(at) = rest.find("sf-dump-") {
        let (head, tail) = rest.split_at(at + "sf-dump-".len());
        let digits = tail.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            out.push_str(head.strip_suffix('-').unwrap());
        } else {
            out.push_str(head);
        }
        rest = tail.get(digits..).unwrap();
    }
    out.push_str(rest);
    out
}

/// `preg_replace('#<(script|style).*?</\1>#s', '', $html)`.
fn without_scripts_and_styles(html: &str) -> String {
    let mut out = html.to_owned();
    for tag in ["script", "style"] {
        while let Some(start) = out.find(&format!("<{tag}")) {
            let close = format!("</{tag}>");
            let Some(end) = out.get(start..).and_then(|rest| rest.find(&close)) else {
                break;
            };
            out.replace_range(start..start + end + close.len(), "");
        }
    }
    out
}

/// `basename(__FILE__)`.
fn this_file_name() -> &'static str {
    file!().rsplit(['/', '\\']).next().unwrap()
}

#[test]
fn testDump() {
    let mut context = PhpArray::new();
    context.insert("label", Value::from("foo"));
    let data = data(123).with_context(context);

    let mut collector = DumpDataCollector::new(
        None,
        FileLinkFormat::Formatter(Arc::new(|_, _| None)),
        None,
        None,
        None,
        None,
    );

    let name = collector.get_name();

    let line = i64::from(line!()) + 1;
    collector.dump(&data).unwrap();
    let count = collector.get_dumps_count();

    let mut dump = collector.get_dumps("html", -1, -1).unwrap();
    let html = String::from_utf8(dump[0].data.as_bytes().to_vec()).unwrap();
    let html = html.get(html.find("<pre").unwrap()..).unwrap();
    dump[0].data = PhpString::from(without_dump_ids(html));

    let x_dump = vec![RenderedDump {
        data: PhpString::from(
            "<pre class=sf-dump id=sf-dump data-indent-pad=\"  \"><span class=sf-dump-num>123</span>\n</pre><script>Sfdump(\"sf-dump\")</script>\n",
        ),
        name: PhpString::from(this_file_name()),
        file: PhpString::from(file!()),
        line,
        file_excerpt: Value::Bool(false),
        label: PhpString::from("foo"),
    }];

    let first = collector.serialize_string();
    let count_after = collector.get_dumps_count();
    let serialized = collector.serialize_string();
    let mut data = PhpArray::new();
    data.insert(0, Value::Bool(false));
    data.insert(1, Value::from("UTF-8"));
    let mut state = PhpArray::new();
    state.insert("data", Value::Array(data));

    assert_eq!(
        (
            "dump",
            1,
            x_dump,
            true,
            0,
            "O:60:\"Symfony\\Component\\HttpKernel\\DataCollector\\DumpDataCollector\":1:{s:4:\"data\";a:2:{i:0;b:0;i:1;s:5:\"UTF-8\";}}",
            true,
        ),
        (
            name.as_str(),
            count,
            dump,
            string_matches_format(
                b"%a;a:%d:{i:0;a:6:{s:4:\"data\";%c:39:\"Symfony\\Component\\VarDumper\\Cloner\\Data\":%a",
                first.as_bytes(),
            ),
            count_after,
            String::from_utf8_lossy(serialized.as_bytes()).as_ref(),
            DumpDataCollector::from_serialized(&state).is_ok(),
        )
    );
}

/// A `Connection` mock: `write()` is expected once and returns `true`.
struct MockConnection(Arc<Mutex<i64>>);

impl ServerConnection for MockConnection {
    fn write(&mut self, _data: &Data) -> bool {
        *self.0.lock().unwrap() += 1;
        true
    }
}

#[test]
fn testDumpWithServerConnection() {
    let data = data(123);

    // Server is up, server dumper is used
    let writes = Arc::new(Mutex::new(0));
    let server_dumper = MockConnection(Arc::clone(&writes));

    let mut collector = DumpDataCollector::new(
        None,
        FileLinkFormat::None,
        None,
        None,
        Some(CollectorDumper::Connection(Box::new(server_dumper))),
        None,
    );
    let mut ob = Ob::new();
    collector.set_output_stream(Some(ob.stream.clone()));
    collector.dump(&data).unwrap();

    // Collect doesn't re-trigger dump
    collector.collect(&Request::default(), &Response::default(), None);
    let output = ob.get_clean();
    let serialized = collector.serialize_string();

    assert_eq!(
        (1, "", true),
        (
            *writes.lock().unwrap(),
            output.as_str(),
            string_matches_format(
                b"%a;a:%d:{i:0;a:6:{s:4:\"data\";%c:39:\"Symfony\\Component\\VarDumper\\Cloner\\Data\":%a",
                serialized.as_bytes(),
            ),
        )
    );
}

#[test]
fn testCollectDefault() {
    let data = data(123);

    let mut collector = DumpDataCollector::default();
    let mut ob = Ob::new();
    collector.set_output_stream(Some(ob.stream.clone()));

    let line = line!() + 1;
    collector.dump(&data).unwrap();

    collector.collect(&Request::default(), &Response::default(), None);
    let output = ob.get_clean();
    let count = collector.get_dumps_count();
    collector.serialize_string();

    assert_eq!(
        (format!("{} on line {line}:\n123\n", this_file_name()), 1),
        (output, count)
    );
}

#[test]
fn testCollectHtml() {
    let data = data(123);

    let mut collector = DumpDataCollector::new(
        None,
        FileLinkFormat::Format("test://%f:%l".to_owned()),
        None,
        None,
        None,
        None,
    );
    let mut ob = Ob::new();
    collector.set_output_stream(Some(ob.stream.clone()));

    let line = line!() + 1;
    collector.dump(&data).unwrap();
    let file = file!();
    let x_output = format!(
        "<pre class=sf-dump id=sf-dump data-indent-pad=\"  \"><a href=\"test://{file}:{line}\" title=\"{file}\"><span class=sf-dump-meta>{}</span></a> on line <span class=sf-dump-meta>{line}</span>:\n<span class=sf-dump-num>123</span>\n</pre>",
        this_file_name()
    );

    let mut response = Response::default();
    response
        .headers_mut()
        .set(b"Content-Type", "text/html", true)
        .unwrap();
    collector.collect(&Request::default(), &response, None);
    let output = ob.get_clean();
    let output = without_dump_ids(&without_scripts_and_styles(&output));
    let count = collector.get_dumps_count();
    collector.serialize_string();

    assert_eq!((x_output.as_str(), 1), (output.trim(), count));
}

#[test]
fn testFlush() {
    let data = data(456);
    let mut collector = DumpDataCollector::default();
    let mut ob = Ob::new();
    collector.set_output_stream(Some(ob.stream.clone()));
    let line = line!() + 1;
    collector.dump(&data).unwrap();

    collector.destruct();
    let output = ob.get_clean();

    assert_eq!(
        format!("{} on line {line}:\n456\n", this_file_name()),
        output
    );
}

#[test]
fn testFlushNothingWhenDataDumperIsProvided() {
    let data = data(456);
    let mut ob = Ob::new();
    let dumper = CliDumper::new(Some(Output::Stream(ob.stream.clone())), None, 0);
    let mut collector = DumpDataCollector::new(
        None,
        FileLinkFormat::None,
        None,
        None,
        Some(CollectorDumper::Cli(dumper)),
        None,
    );
    collector.set_output_stream(Some(ob.stream.clone()));

    let line = line!() + 1;
    collector.dump(&data).unwrap();
    let output = ob.get_clean();

    collector.destruct();
    let after = ob.get_clean();

    assert_eq!(
        (format!("{} on line {line}:\n456\n", this_file_name()), ""),
        (output, after.as_str())
    );
}

#[test]
fn testNullContentTypeWithNoDebugEnv() {
    let request = php2rs_compatibility_tools::value::Handle::new(Request::default());
    let request_stack = RequestStack::default();
    request_stack.push(request.clone());

    let mut response = Response::default();
    response
        .set_content(Some(PhpString::from(
            "<html><head></head><body></body></html>",
        )))
        .unwrap();
    response
        .headers_mut()
        .set(b"Content-Type", None::<&str>, true)
        .unwrap();
    response
        .headers_mut()
        .set(b"X-Debug-Token", "xxxxxxxx", true)
        .unwrap();

    let mut collector = DumpDataCollector::new(
        None,
        FileLinkFormat::None,
        None,
        Some(request_stack),
        None,
        None,
    );
    let mut ob = Ob::new();
    collector.set_output_stream(Some(ob.stream.clone()));
    collector.collect_handle(&request, &mut response, None);

    collector.destruct();

    assert_eq!("", ob.get_clean());
}

#[test]
fn testNonceIsForwardedToHtmlDumperOnGetDumps() {
    let data = data(123);

    let mut collector = DumpDataCollector::default();
    collector.set_nonce(Some("script-abc"), Some("style-xyz"));
    collector.dump(&data).unwrap();

    let dumps = collector.get_dumps("html", -1, -1).unwrap();
    let html = String::from_utf8_lossy(dumps[0].data.as_bytes()).into_owned();

    assert_eq!(
        (1, true, true),
        (
            dumps.len(),
            html.contains("<script nonce=\"script-abc\">"),
            html.contains("<style nonce=\"style-xyz\">"),
        )
    );
}

#[test]
fn testNonceFallsBackToScriptNonceForStyle() {
    let data = data(123);

    let mut collector = DumpDataCollector::default();
    collector.set_nonce(Some("shared-nonce"), None);
    collector.dump(&data).unwrap();

    let dumps = collector.get_dumps("html", -1, -1).unwrap();
    let html = String::from_utf8_lossy(dumps[0].data.as_bytes()).into_owned();

    assert_eq!(
        (true, true),
        (
            html.contains("<script nonce=\"shared-nonce\">"),
            html.contains("<style nonce=\"shared-nonce\">"),
        )
    );
}

#[test]
fn testResetClearsNonces() {
    let data = data(123);

    let mut collector = DumpDataCollector::default();
    collector.set_nonce(Some("script-abc"), Some("style-xyz"));
    collector.dump(&data).unwrap();

    collector.reset();

    collector.dump(&data).unwrap();
    let dumps = collector.get_dumps("html", -1, -1).unwrap();
    collector.reset();

    assert_eq!(1, dumps.len());
    let html = dumps[0].data.to_string_lossy();
    for text in ["script-abc", "style-xyz", "nonce="] {
        assert!(!html.contains(text), "{text} in {html}");
    }
}

/// Not upstream's: in a web SAPI, `php://output` is the request's output,
/// and `$webMode` is on.
#[test]
fn dumps_go_to_the_output_of_a_web_request() {
    fn echoed() -> String {
        with_output(|o| std::mem::take(&mut o.calls))
            .into_iter()
            .map(|call| match call {
                OutputCall::Echo(text) => text.to_string_lossy().into_owned(),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    let globals = php::take_globals();
    with_output(|o| o.sapi = PhpString::from("fpm-fcgi"));

    let mut collector = DumpDataCollector::default();
    collector.dump(&data(123)).unwrap();
    let line = line!() - 1;
    collector.collect(&Request::default(), &Response::default(), None);
    assert_eq!(
        format!("{} on line {line}:\n123\n", this_file_name()),
        echoed()
    );

    let mut collector = DumpDataCollector::default();
    collector.dump(&data(456)).unwrap();
    collector.destruct();
    let html = echoed();
    assert!(html.contains("<pre class=sf-dump"), "{html}");
    assert!(html.contains("456"), "{html}");

    php::set_globals(globals);
}
