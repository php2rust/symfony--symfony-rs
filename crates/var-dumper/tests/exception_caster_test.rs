//! Port of Symfony\Component\VarDumper\Tests\Caster\ExceptionCasterTest.php.
//!
//! An exception is an `ExceptionObject` created where upstream's helper
//! creates it, with the trace PHP records (the test method, then
//! PHPUnit's frames); its frames' excerpts are read from `upstream/`'s
//! test file, as upstream reads its own file. The Twig fixture template
//! is a Rust object with the PHP methods the caster calls.
//! [`traces_match_php`] checks the trace, frame and arguments
//! casters against dumps recorded from PHP
//! (`oracle/recorders/var_dumper_traces.php`).
//!
//! Upstream: symfony/var-dumper Tests/Caster/ExceptionCasterTest.php

use std::path::{Path, PathBuf};

use php2rs_compatibility_tools::value::reflection::{MethodInfo, ParameterInfo};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use php2rs_rustfony_var_dumper::HtmlDumper;
use php2rs_rustfony_var_dumper::caster::caster::Caster;
use php2rs_rustfony_var_dumper::caster::{args_stub, exception_caster, frame_stub, trace_stub};
use php2rs_rustfony_var_dumper::cloner::stub::TraceOptions;
use php2rs_rustfony_var_dumper::cloner::var_cloner::VarCloner;
use php2rs_rustfony_var_dumper::exception_object::ExceptionObject;
use php2rs_rustfony_var_dumper::reflection::{self, FunctionInfo};
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;
use symfony_error_handler::exception::silenced_error_context::SilencedErrorContext;
use symfony_error_handler::{FlattenException, Throwable};

use crate::common::assert_string_matches_format;

/// A directory of its own under the system's temporary directory,
/// removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sf_var_dumper_{name}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // `/` on every system, as the ported code shows paths
        let dir = php2rs_compatibility_tools::value::path::realpath(
            &php2rs_compatibility_tools::value::path::from_path(&dir),
        )
        .unwrap();
        Self(php2rs_compatibility_tools::value::path::to_path(&dir).unwrap())
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The path with `/`, as the ported code shows paths on every system.
fn shown(path: &Path) -> String {
    let path = path.to_str().unwrap();
    if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path.to_owned()
    }
}

fn path_value(path: &Path) -> Value {
    Value::from(shown(path))
}

fn frame(entries: &[(&str, Value)]) -> PhpArray {
    let mut frame = PhpArray::new();
    for (k, v) in entries {
        frame.insert(*k, v.clone());
    }
    frame
}

#[test]
fn testFrameWithCrlfLineEndings() {
    let dir = TempDir::new("crlf");
    let crlf = dir.0.join("sf_crlf");
    let cr = dir.0.join("sf_cr");
    std::fs::write(&crlf, "    foo\r\n        bar\r\n    baz\r\n").unwrap();
    std::fs::write(&cr, "    foo\r        bar\r    baz\r").unwrap();

    let expected_dump = concat!(
        "array:1 [\n",
        "  0 => {\n",
        "    src: {\n",
        "      %s:2 {\n",
        "        › foo\n",
        "        ›     bar\n",
        "        › baz\n",
        "      }\n",
        "    }\n",
        "  }\n",
        "]",
    );

    for file in [&crlf, &cr] {
        let stub = frame_stub::new(
            frame(&[("file", path_value(file)), ("line", Value::Int(2))]),
            true,
            false,
        );
        VarDumperTestTrait::new().assert_dump_matches_format(
            &Value::from(expected_dump),
            &Value::Array(PhpArray::list([stub.to_value()])),
            0,
            "",
        );
    }
}

const DEMO: &str = "Symfony\\Component\\VarDumper\\Tests\\Fixtures\\GeneratorDemo";
const BAR: &str = "Symfony\\Component\\VarDumper\\Tests\\Fixtures\\bar";

/// The recorded cases, run in the recorder's order on one thread: the
/// frames' source excerpts are cached (per thread here, per process in
/// PHP), and a trace that keeps arguments adds them to the cached
/// excerpt, which the later cases show.
#[test]
fn traces_match_php() {
    let upstream = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/var-dumper/Tests/Fixtures/GeneratorDemo.php");
    let Ok(source) = std::fs::read(&upstream) else {
        eprintln!("upstream/ is not fetched: traces_match_php skipped");
        return;
    };
    let recorded: serde_json::Map<String, serde_json::Value> = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/traces.json"),
        )
        .unwrap(),
    )
    .unwrap();

    // The repository layout under a root of its own, outside $PWD
    let root = TempDir::new("traces");
    let fixtures = root.0.join("upstream/symfony/var-dumper/Tests/Fixtures");
    std::fs::create_dir_all(&fixtures).unwrap();
    let file = fixtures.join("GeneratorDemo.php");
    std::fs::write(&file, source).unwrap();

    let file_bytes = shown(&file).into_bytes();
    let declared = |info: MethodInfo, line| FunctionInfo::new(info).declared_at(&file_bytes, line);
    reflection::register_function(
        Some(DEMO),
        "foo",
        declared(MethodInfo::new("foo").static_(), 7),
    );
    reflection::register_function(Some(DEMO), "baz", declared(MethodInfo::new("baz"), 12));
    reflection::register_function(None, BAR, declared(MethodInfo::new("bar"), 18));

    let missing = root.0.join("no/such/file.php");
    let root_text = shown(&root.0);
    for (name, data, context) in recorded_cases(&path_value(&file), &path_value(&missing)) {
        exception_caster::set_src_context(context);
        let expected = recorded[name]
            .as_str()
            .unwrap()
            .replace("{ROOT}", &root_text);
        let dump = VarDumperTestTrait::new().get_dump(&data, None, 0).unwrap();
        assert_eq!(dump.to_string_lossy(), expected, "case {name}");
    }
    exception_caster::set_src_context(1);
}

fn s(v: &str) -> Value {
    Value::from(v)
}

fn list(values: impl IntoIterator<Item = Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

fn options(
    keep_args: bool,
    slice_offset: i64,
    slice_length: Option<i64>,
    numbering_offset: i64,
) -> TraceOptions {
    TraceOptions {
        keep_args,
        slice_offset,
        slice_length,
        numbering_offset,
        src_context: None,
    }
}

/// The recorder's `$trace`.
fn trace_frames(file: &Value, missing: &Value) -> Vec<PhpArray> {
    vec![
        frame(&[
            ("class", s("")),
            ("type", s("")),
            ("function", s("")),
            ("file", file.clone()),
            ("line", Value::Int(9)),
            ("args", list([])),
        ]),
        frame(&[
            ("class", s(DEMO)),
            ("type", s("::")),
            ("function", s("foo")),
            ("file", file.clone()),
            ("line", Value::Int(20)),
            (
                "args",
                list([Value::Int(1), s("a"), list([Value::Int(1), Value::Int(2)])]),
            ),
        ]),
        frame(&[
            ("function", s(BAR)),
            ("file", file.clone()),
            ("line", Value::Int(14)),
            ("args", list([])),
        ]),
        frame(&[
            ("class", s("App\\Unknown")),
            ("type", s("->")),
            ("function", s("run")),
            ("file", file.clone()),
            ("line", Value::Int(13)),
            (
                "args",
                list([
                    Value::Bool(true),
                    Value::Null,
                    php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new()),
                ]),
            ),
        ]),
        frame(&[
            ("class", s("App\\Unknown")),
            ("type", s("->")),
            ("function", s("noFile")),
            ("args", list([])),
        ]),
        frame(&[
            ("function", s("main")),
            ("file", missing.clone()),
            ("line", Value::Int(3)),
        ]),
    ]
}

/// The recorder's cases: name, value dumped and `ExceptionCaster::$srcContext`.
fn recorded_cases(file: &Value, missing: &Value) -> Vec<(&'static str, Value, i64)> {
    let trace = trace_frames(file, missing);
    let frames = |frames: &[PhpArray]| PhpArray::list(frames.iter().cloned().map(Value::Array));
    let traced = |frames: &[PhpArray], options| {
        list([trace_stub::new(
            PhpArray::list(frames.iter().cloned().map(Value::Array)),
            options,
        )
        .to_value()])
    };
    vec![
        ("trace", traced(&trace, TraceOptions::default()), 1),
        (
            "trace_without_args_sliced",
            traced(&trace, options(false, 1, Some(2), 3)),
            1,
        ),
        (
            "trace_negative_slice",
            traced(&trace, options(true, -3, Some(-1), 0)),
            1,
        ),
        (
            "trace_offset_out_of_range",
            traced(&trace, options(true, 10, None, 0)),
            1,
        ),
        (
            "trace_not_nested",
            trace_stub::new(frames(&trace), TraceOptions::default()).to_value(),
            1,
        ),
        (
            "frame",
            list([frame_stub::new(
                frame(&[
                    ("class", s("App\\Unknown")),
                    ("type", s("::")),
                    ("function", s("go")),
                    ("file", file.clone()),
                    ("line", Value::Int(7)),
                    ("args", list([Value::Bool(true), Value::Null])),
                ]),
                true,
                false,
            )
            .to_value()]),
            1,
        ),
        (
            "frame_in_trace",
            list([frame_stub::new(
                frame(&[
                    ("class", s(DEMO)),
                    ("type", s("->")),
                    ("function", s("baz")),
                    ("file", file.clone()),
                    ("line", Value::Int(1)),
                    ("args", list([Value::Int(1)])),
                ]),
                false,
                true,
            )
            .to_value()]),
            1,
        ),
        (
            "args_unknown_function",
            list([args_stub::new(
                &PhpArray::list([Value::Int(1), list([Value::Int(2)]), s("x")]),
                "nope",
                None,
            )
            .to_value()]),
            1,
        ),
        (
            "args_function",
            list([
                args_stub::new(&PhpArray::list([Value::Int(1), Value::Int(2)]), BAR, None)
                    .to_value(),
            ]),
            1,
        ),
        (
            "trace_src_context_0",
            traced(&trace[..3], TraceOptions::default()),
            0,
        ),
        (
            "trace_src_context_3",
            traced(&trace[..3], TraceOptions::default()),
            3,
        ),
        (
            "trace_src_context_minus_1",
            traced(&trace[..3], TraceOptions::default()),
            -1,
        ),
    ]
}

const TEST_CLASS: &str = "Symfony\\Component\\VarDumper\\Tests\\Caster\\ExceptionCasterTest";

/// The upstream test file, whose lines the frames' excerpts show; `None`
/// (with a note) when `upstream/` is not fetched.
fn upstream_test_file(test: &str) -> Option<Vec<u8>> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/var-dumper/Tests/Caster/ExceptionCasterTest.php");
    let file = php2rs_compatibility_tools::value::path::realpath(
        &php2rs_compatibility_tools::value::path::from_path(&file),
    );
    if file.is_none() {
        eprintln!("upstream/ is not fetched: {test} skipped");
    }
    file
}

/// The test class's private helper methods, as PHP declares them.
fn declare_helpers() {
    let helper = |name: &str, returns: Option<&str>| {
        let mut info = MethodInfo::new(name).parameter(ParameterInfo::new("msg"));
        if let Some(returns) = returns {
            info = info.returns(returns);
        }
        info
    };
    reflection::register_function(
        Some(TEST_CLASS),
        "getTestException",
        FunctionInfo::new(
            helper("getTestException", None)
                .parameter(ParameterInfo::new("ref").optional(Value::Null)),
        )
        .by_reference("ref"),
    );
    reflection::register_function(
        Some(TEST_CLASS),
        "getTestError",
        FunctionInfo::new(helper("getTestError", Some("Error"))),
    );
    reflection::register_function(
        Some(TEST_CLASS),
        "getTestErrorException",
        FunctionInfo::new(helper("getTestErrorException", Some("ErrorException"))),
    );
}

/// The trace of `$this->{helper}(...$args)` called by the test method
/// `test` at line `call_line`, itself called by PHPUnit.
fn helper_trace(
    file: &[u8],
    helper: &str,
    args: Vec<Value>,
    test: &str,
    call_line: i64,
) -> Vec<PhpArray> {
    let file = Value::String(PhpString::from(file));
    vec![
        frame(&[
            ("file", file),
            ("line", Value::Int(call_line)),
            ("function", Value::from(helper)),
            ("class", Value::from(TEST_CLASS)),
            ("type", Value::from("->")),
            ("args", Value::Array(PhpArray::list(args))),
        ]),
        frame(&[
            (
                "file",
                Value::from("/vendor/phpunit/phpunit/src/Framework/TestCase.php"),
            ),
            ("line", Value::Int(1)),
            ("function", Value::from(test)),
            ("class", Value::from(TEST_CLASS)),
            ("type", Value::from("->")),
            ("args", Value::Array(PhpArray::new())),
        ]),
    ]
}

/// `$this->getTestException($msg)` called by `test` at `call_line`.
fn test_exception(file: &[u8], msg: Value, test: &str, call_line: i64) -> ExceptionObject {
    declare_helpers();
    ExceptionObject::exception(&crate_string(&msg)).created_at(
        file,
        32,
        helper_trace(file, "getTestException", vec![msg], test, call_line),
    )
}

fn crate_string(v: &Value) -> String {
    match v {
        Value::Int(i) => i.to_string(),
        Value::String(s) => s.to_string_lossy().into_owned(),
        _ => String::new(),
    }
}

fn object(e: ExceptionObject) -> Value {
    Value::new_object(e)
}

fn assert_dump_matches_format(expected: &str, data: &Value, filter: i64) {
    VarDumperTestTrait::new().assert_dump_matches_format(&Value::from(expected), data, filter, "");
}

/// The dump of `getTestException('foo')` with its default settings.
const DEFAULT_DUMP: &str = r#"Exception {
  #message: "foo"
  #code: 0
  #file: "%sExceptionCasterTest.php"
  #line: %d
  trace: {
    %s%eTests%eCaster%eExceptionCasterTest.php:%d {
      Symfony\Component\VarDumper\Tests\Caster\ExceptionCasterTest->getTestException($msg, &$ref = null)
      › {
      ›     return new \Exception(''.$msg);
      › }
    }
    %s%eTests%eCaster%eExceptionCasterTest.php:%d { …}
%A"#;

#[test]
fn testDefaultSettings() {
    let Some(file) = upstream_test_file("testDefaultSettings") else {
        return;
    };
    let reference = Value::Array(PhpArray::list(vec![Value::from("foo")]));
    let mut e = test_exception(&file, Value::from("foo"), "testDefaultSettings", 59);
    e.trace = PhpArray::list(
        helper_trace(
            &file,
            "getTestException",
            vec![Value::from("foo"), reference],
            "testDefaultSettings",
            59,
        )
        .into_iter()
        .map(Value::Array),
    );

    assert_dump_matches_format(DEFAULT_DUMP, &object(e), 0);
}

/// `assertDumpWithExtraFrameValue()`: the first frame gets `locals`.
fn assert_dump_with_extra_frame_value(value: Value, test: &str) {
    let Some(file) = upstream_test_file(test) else {
        return;
    };
    let mut e = test_exception(&file, Value::from("foo"), test, 439);
    let mut trace: Vec<Value> = e.trace.values().cloned().collect();
    if let Some(Value::Array(first)) = trace.first_mut() {
        first.insert("locals", value);
    }
    e.trace = PhpArray::list(trace);

    assert_dump_matches_format(DEFAULT_DUMP, &object(e), 0);
}

#[test]
fn testFrameWithArrayValue() {
    let mut value = PhpArray::new();
    value.insert("foo", Value::from("bar"));
    assert_dump_with_extra_frame_value(Value::Array(value), "testFrameWithArrayValue");
}

#[test]
fn testFrameWithObjectValue() {
    assert_dump_with_extra_frame_value(
        Value::new_object(php2rs_compatibility_tools::value::object::StdClass::default()),
        "testFrameWithObjectValue",
    );
}

/// `new class implements \Stringable`, whose `__toString()` throws.
#[derive(Debug)]
struct ThrowingStringable;

impl PhpObject for ThrowingStringable {
    fn class(&self) -> &'static str {
        "Stringable@anonymous\0/upstream/Tests/Caster/ExceptionCasterTest.php:94$0"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case("Stringable")
    }

    fn methods(&self) -> Vec<String> {
        vec!["__toString".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("__toString").then(|| {
            Err(Thrown::new(
                "LogicException",
                "__toString() should not be called.",
                0,
            ))
        })
    }
}

#[test]
fn testFrameWithStringableValue() {
    assert_dump_with_extra_frame_value(
        Value::new_object(ThrowingStringable),
        "testFrameWithStringableValue",
    );
}

#[test]
fn testDefaultSettingsOnError() {
    let Some(file) = upstream_test_file("testDefaultSettingsOnError") else {
        return;
    };
    declare_helpers();
    let e = ExceptionObject::error("foo").created_at(
        &file,
        37,
        helper_trace(
            &file,
            "getTestError",
            vec![Value::from("foo")],
            "testDefaultSettingsOnError",
            104,
        ),
    );

    assert_dump_matches_format(
        r#"Error {
  #message: "foo"
  #code: 0
  #file: "%sExceptionCasterTest.php"
  #line: %d
  trace: {
    %s%eTests%eCaster%eExceptionCasterTest.php:%d {
      Symfony\Component\VarDumper\Tests\Caster\ExceptionCasterTest->getTestError($msg): Error
      › {
      ›     return new \Error(''.$msg);
      › }
    }
    %s%eTests%eCaster%eExceptionCasterTest.php:%d { …}
%A"#,
        &object(e),
        0,
    );
}

#[test]
fn testDefaultSettingsOnErrorException() {
    let Some(file) = upstream_test_file("testDefaultSettingsOnErrorException") else {
        return;
    };
    declare_helpers();
    let e = ExceptionObject::error_exception("foo").created_at(
        &file,
        42,
        helper_trace(
            &file,
            "getTestErrorException",
            vec![Value::from("foo")],
            "testDefaultSettingsOnErrorException",
            128,
        ),
    );

    assert_dump_matches_format(
        r#"ErrorException {
  #message: "foo"
  #code: 0
  #file: "%sExceptionCasterTest.php"
  #line: %d
  #severity: E_ERROR
  trace: {
    %s%eTests%eCaster%eExceptionCasterTest.php:%d {
      Symfony\Component\VarDumper\Tests\Caster\ExceptionCasterTest->getTestErrorException($msg): ErrorException
      › {
      ›     return new \ErrorException(''.$msg);
      › }
    }
    %s%eTests%eCaster%eExceptionCasterTest.php:%d { …}
%A"#,
        &object(e),
        0,
    );
}

#[test]
fn testSeek() {
    let Some(file) = upstream_test_file("testSeek") else {
        return;
    };
    let e = object(test_exception(&file, Value::Int(2), "testSeek", 175));

    let dump = VarDumperTestTrait::new()
        .get_dump(&e, Some(&Key::from("trace")), 0)
        .unwrap_or_default();
    assert_string_matches_format(
        r"{
  %s%eTests%eCaster%eExceptionCasterTest.php:%d {
    Symfony\Component\VarDumper\Tests\Caster\ExceptionCasterTest->getTestException($msg, &$ref = null)
    › {
    ›     return new \Exception(''.$msg);
    › }
  }
  %s%eTests%eCaster%eExceptionCasterTest.php:%d { …}
%A"
        .as_bytes(),
        dump.as_bytes(),
    );
}

#[test]
fn testNoArgs() {
    let Some(file) = upstream_test_file("testNoArgs") else {
        return;
    };
    let e = object(test_exception(&file, Value::Int(1), "testNoArgs", 194));
    exception_caster::set_trace_args(false);

    assert_dump_matches_format(
        r#"Exception {
  #message: "1"
  #code: 0
  #file: "%sExceptionCasterTest.php"
  #line: %d
  trace: {
    %sExceptionCasterTest.php:%d {
      Symfony\Component\VarDumper\Tests\Caster\ExceptionCasterTest->getTestException($msg, &$ref = null)
      › {
      ›     return new \Exception(''.$msg);
      › }
    }
    %s%eTests%eCaster%eExceptionCasterTest.php:%d { …}
%A"#,
        &e,
        0,
    );
    exception_caster::set_trace_args(true);
}

#[test]
fn testNoSrcContext() {
    let Some(file) = upstream_test_file("testNoSrcContext") else {
        return;
    };
    let e = object(test_exception(
        &file,
        Value::Int(1),
        "testNoSrcContext",
        219,
    ));
    exception_caster::set_src_context(-1);

    assert_dump_matches_format(
        r#"Exception {
  #message: "1"
  #code: 0
  #file: "%sExceptionCasterTest.php"
  #line: %d
  trace: {
    %s%eTests%eCaster%eExceptionCasterTest.php:%d
    %s%eTests%eCaster%eExceptionCasterTest.php:%d
%A"#,
        &e,
        0,
    );
    exception_caster::set_src_context(1);
}

/// upstream's `%s%eVarDumper` is the component's directory: its name is
/// `var-dumper` in this checkout's `upstream/`.
#[test]
fn testHtmlDump() {
    let Some(file) = upstream_test_file("testHtmlDump") else {
        return;
    };
    let e = object(test_exception(&file, Value::Int(1), "testHtmlDump", 267));
    exception_caster::set_src_context(-1);

    let mut cloner = VarCloner::default();
    cloner.set_max_items(1);
    let mut dumper = HtmlDumper::new(None, None, 0);
    dumper.set_dump_header(Some("<foo></foo>"));
    dumper.set_dump_boundaries("<bar>", "</bar>");
    let data = cloner.clone_var_filtered(&e, 0).with_ref_handles(false);
    let dump = dumper
        .dump_with_options(&data, true, PhpArray::new())
        .ok()
        .flatten()
        .unwrap_or_default();
    exception_caster::set_src_context(1);

    assert_string_matches_format(
        br#"<foo></foo><bar><span class=sf-dump-note>Exception</span> {<samp data-depth=1 class=sf-dump-expanded>
  #<span class=sf-dump-protected title="Protected property">message</span>: "<span class=sf-dump-str>1</span>"
  #<span class=sf-dump-protected title="Protected property">code</span>: <span class=sf-dump-num>0</span>
  #<span class=sf-dump-protected title="Protected property">file</span>: "<span class="sf-dump-str sf-dump-ellipsization" title="%sExceptionCasterTest.php
%d characters"><span class="sf-dump-ellipsis sf-dump-ellipsis-path">%s%evar-dumper</span><span class="sf-dump-ellipsis sf-dump-ellipsis-path">%e</span><span class="sf-dump-ellipsis-tail">Tests%eCaster%eExceptionCasterTest.php</span></span>"
  #<span class=sf-dump-protected title="Protected property">line</span>: <span class=sf-dump-num>%d</span>
  <span class=sf-dump-meta>trace</span>: {<samp data-depth=2 class=sf-dump-compact>
    <span class="sf-dump-meta sf-dump-ellipsization" title="%sExceptionCasterTest.php
Stack level %d."><span class="sf-dump-ellipsis sf-dump-ellipsis-path">%s%evar-dumper</span><span class="sf-dump-ellipsis sf-dump-ellipsis-path">%e</span><span class="sf-dump-ellipsis-tail">Tests%eCaster%eExceptionCasterTest.php</span></span>:<span class=sf-dump-num>%d</span>
     &#8230;%d
  </samp>}
</samp>}
</bar>
"#,
        dump.as_bytes(),
    );
}

#[test]
fn testExcludeVerbosity() {
    let Some(file) = upstream_test_file("testExcludeVerbosity") else {
        return;
    };
    let e = object(test_exception(
        &file,
        Value::from("foo"),
        "testExcludeVerbosity",
        378,
    ));

    assert_dump_matches_format(
        r#"Exception {
  #message: "foo"
  #code: 0
  #file: "%sExceptionCasterTest.php"
  #line: %d
}"#,
        &e,
        Caster::EXCLUDE_VERBOSE,
    );
}

#[test]
fn testAnonymous() {
    let Some(file) = upstream_test_file("testAnonymous") else {
        return;
    };
    // `(new class('Foo') extends \Exception {})::class`, declared at line 394
    let class = format!(
        "Exception@anonymous\0{}:394$0",
        String::from_utf8_lossy(&file)
    );
    reflection::register_class(&class, &file, 394);
    let message = format!("Boo \"{class}\" ba.");
    let e = ExceptionObject::exception(&message).created_at(&file, 394, Vec::new());

    assert_dump_matches_format(
        r#"Exception {
  #message: "Boo "Exception@anonymous" ba."
  #code: 0
  #file: "%sExceptionCasterTest.php"
  #line: %d
}"#,
        &object(e),
        Caster::EXCLUDE_VERBOSE,
    );
}

#[test]
fn testCastSilencedErrorContext() {
    let Some(file) = upstream_test_file("testCastSilencedErrorContext") else {
        return;
    };
    // `new SilencedErrorContext(\E_ERROR, __FILE__, __LINE__)`
    let e = Value::new_object(SilencedErrorContext::new(1, file, 47));

    assert_dump_matches_format(
        r"Symfony\Component\ErrorHandler\Exception\SilencedErrorContext {
  +count: 1
  -severity: E_ERROR
  trace: {
    %s%eTests%eCaster%eExceptionCasterTest.php:%d {
      › {
      ›     return new SilencedErrorContext(\E_ERROR, __FILE__, __LINE__);
      › }
    }
  }
}",
        &e,
        0,
    );
}

/// `new \Exception('Hello')` as `FlattenException::createFromThrowable()`
/// reads it.
struct Hello<'a>(&'a ExceptionObject);

impl Throwable for Hello<'_> {
    fn class(&self) -> String {
        self.0.class.to_owned()
    }

    fn message(&self) -> PhpString {
        self.0.message.clone()
    }

    fn file(&self) -> PhpString {
        self.0.file.clone()
    }

    fn line(&self) -> i64 {
        self.0.line
    }

    fn trace(&self) -> Vec<PhpArray> {
        self.0
            .trace
            .values()
            .filter_map(|frame| match frame {
                Value::Array(frame) => Some(frame.clone()),
                _ => None,
            })
            .collect()
    }

    fn trace_as_string(&self) -> PhpString {
        PhpString::from(
            "#0 /vendor/phpunit/phpunit/src/Framework/TestCase.php(1): Symfony\\Component\\VarDumper\\Tests\\Caster\\ExceptionCasterTest->testFlattenException()\n#1 {main}",
        )
    }
}

#[test]
fn testFlattenException() {
    let Some(file) = upstream_test_file("testFlattenException") else {
        return;
    };
    let e = ExceptionObject::exception("Hello").created_at(
        &file,
        412,
        vec![frame(&[
            (
                "file",
                Value::from("/vendor/phpunit/phpunit/src/Framework/TestCase.php"),
            ),
            ("line", Value::Int(1)),
            ("function", Value::from("testFlattenException")),
            ("class", Value::from(TEST_CLASS)),
            ("type", Value::from("->")),
            ("args", Value::Array(PhpArray::new())),
        ])],
    );
    let f = FlattenException::create_from_throwable(&Hello(&e), None, PhpArray::new());

    assert_dump_matches_format(
        r#"array:1 [
  0 => Symfony\Component\ErrorHandler\Exception\FlattenException {
    -message: "Hello"
    -code: 0
    -previous: null
    -trace: array:%d %a
    -traceAsString: ""…%d
    -class: "Exception"
    -statusCode: 500
    -statusText: "Internal Server Error"
    -headers: []
    -file: "%sExceptionCasterTest.php"
    -line: %d
    -asString: null
    -dataRepresentation: ? Symfony\Component\VarDumper\Cloner\Data
  }
]"#,
        &Value::Array(PhpArray::list(vec![Value::new_object(f)])),
        Caster::EXCLUDE_VERBOSE,
    );
}

const TWIG_TEMPLATE: &str = "__TwigTemplate_VarDumperFixture_u75a09";

/// `upstream/`'s `Tests/Fixtures/Twig.php`, the file of the fixture
/// template classes.
fn twig_fixture_file() -> Vec<u8> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/var-dumper/Tests/Fixtures/Twig.php");
    php2rs_compatibility_tools::value::path::realpath(
        &php2rs_compatibility_tools::value::path::from_path(&file),
    )
    .unwrap_or_default()
}

/// `new Twig\Source($code, $name, $path)`.
#[derive(Debug)]
struct TwigSource {
    code: &'static str,
    name: &'static str,
    path: Vec<u8>,
}

impl PhpObject for TwigSource {
    fn class(&self) -> &'static str {
        "Twig\\Source"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getcode" => Value::from(self.code),
            "getname" => Value::from(self.name),
            "getpath" => Value::String(PhpString::from(self.path.as_slice())),
            _ => return None,
        }))
    }
}

/// `class __TwigTemplate_VarDumperFixture_u75a09 extends
/// AbstractTwigTemplate` (`Fixtures/Twig.php`), whose source is in its
/// `$path`, else in `Twig.php`.
#[derive(Debug)]
struct FixtureTemplate {
    path: Option<Vec<u8>>,
}

impl PhpObject for FixtureTemplate {
    fn class(&self) -> &'static str {
        TWIG_TEMPLATE
    }

    fn properties(&self) -> PhpArray {
        let mut a = PhpArray::new();
        a.insert(Key::from_bytes(b"\0*\0parent"), Value::Bool(false));
        a.insert(
            Key::from_bytes(b"\0*\0blocks"),
            Value::Array(PhpArray::new()),
        );
        a.insert(
            Key::from_bytes(format!("\0{TWIG_TEMPLATE}\0path").as_bytes()),
            self.path.as_ref().map_or(Value::Null, |p| {
                Value::String(PhpString::from(p.as_slice()))
            }),
        );
        a
    }

    fn instance_of(&self, class: &str) -> bool {
        ["Twig\\Template", "AbstractTwigTemplate", TWIG_TEMPLATE]
            .iter()
            .any(|c| class.trim_start_matches('\\').eq_ignore_ascii_case(c))
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "gettemplatename" => Value::from("foo.twig"),
            "getdebuginfo" => {
                let mut info = PhpArray::new();
                info.insert(33, Value::Int(1));
                info.insert(34, Value::Int(2));
                Value::Array(info)
            }
            "getsourcecontext" => Value::new_object(TwigSource {
                code: "   foo bar\n     twig source\n\n",
                name: "foo.twig",
                path: self.path.clone().unwrap_or_else(twig_fixture_file),
            }),
            _ => return None,
        }))
    }
}

#[test]
fn testFrameWithTwig() {
    let Some(test_file) = upstream_test_file("testFrameWithTwig") else {
        return;
    };
    let twig = Value::String(PhpString::from(twig_fixture_file()));
    reflection::register_twig_template(TWIG_TEMPLATE, || {
        php2rs_compatibility_tools::value::value::new_object(FixtureTemplate { path: None })
    });

    let f = Value::Array(PhpArray::list(vec![
        frame_stub::new(
            frame(&[
                ("file", twig.clone()),
                ("line", Value::Int(33)),
                ("class", Value::from(TWIG_TEMPLATE)),
            ]),
            true,
            false,
        )
        .to_value(),
        frame_stub::new(
            frame(&[
                ("file", twig),
                ("line", Value::Int(34)),
                ("class", Value::from(TWIG_TEMPLATE)),
                (
                    "object",
                    Value::new_object(FixtureTemplate {
                        path: Some(test_file),
                    }),
                ),
            ]),
            true,
            false,
        )
        .to_value(),
    ]));

    assert_dump_matches_format(
        r#"array:2 [
  0 => {
    class: "__TwigTemplate_VarDumperFixture_u75a09"
    src: {
      %sTwig.php:1 {
        ›%s
        › foo bar
        ›   twig source
      }
    }
  }
  1 => {
    class: "__TwigTemplate_VarDumperFixture_u75a09"
    object: __TwigTemplate_VarDumperFixture_u75a09 {
    %A
    }
    src: {
      %sExceptionCasterTest.php:2 {
        › foo bar
        ›   twig source
        ›%s
      }
    }
  }
]"#,
        &f,
        0,
    );
}

#[test]
fn testShouldReturnTraceForConcreteTwigWithError() {
    let Some(test_file) = upstream_test_file("testShouldReturnTraceForConcreteTwigWithError")
    else {
        return;
    };
    let twig = Value::String(PhpString::from(twig_fixture_file()));
    reflection::register_function(
        Some("AbstractTwigTemplate"),
        "provideError",
        FunctionInfo::new(MethodInfo::new("provideError")),
    );
    // `(new __TwigTemplate_VarDumperFixture_u75a09(null, __FILE__))
    // ->provideError()`: `getTrace()` of the exception `createError()`
    // creates
    let trace = PhpArray::list(vec![
        Value::Array(frame(&[
            ("file", twig),
            ("line", Value::Int(12)),
            ("function", Value::from("createError")),
            ("class", Value::from("AbstractTwigTemplate")),
            ("type", Value::from("->")),
            ("args", Value::Array(PhpArray::new())),
        ])),
        Value::Array(frame(&[
            ("file", Value::String(PhpString::from(test_file))),
            ("line", Value::Int(241)),
            ("function", Value::from("provideError")),
            ("class", Value::from("AbstractTwigTemplate")),
            ("type", Value::from("->")),
            ("args", Value::Array(PhpArray::new())),
        ])),
        Value::Array(frame(&[
            (
                "file",
                Value::from("/vendor/phpunit/phpunit/src/Framework/TestCase.php"),
            ),
            ("line", Value::Int(1)),
            (
                "function",
                Value::from("testShouldReturnTraceForConcreteTwigWithError"),
            ),
            ("class", Value::from(TEST_CLASS)),
            ("type", Value::from("->")),
            ("args", Value::Array(PhpArray::new())),
        ])),
    ]);
    let mut properties = PhpArray::new();
    properties.insert(
        "trace",
        trace_stub::new(trace, TraceOptions::default()).to_value(),
    );
    let wrapper = php2rs_compatibility_tools::value::object::StdClass::object(properties);

    assert_dump_matches_format(
        r#"{
  +"trace": {
    %sTwig.php:%d {
      AbstractTwigTemplate->provideError()
      › {
      ›     return $this->createError();
      › }
    }
    %sExceptionCasterTest.php:%d { …}
%A"#,
        &wrapper,
        0,
    );
}

/// Runs `test` with `ExceptionCaster::$srcContext = -1`.
fn without_source(test: impl FnOnce()) {
    exception_caster::set_src_context(-1);
    test();
    exception_caster::set_src_context(1);
}

fn html_dump(data: &Value, ref_handles: bool) -> String {
    let mut options = PhpArray::new();
    options.insert("fileLinkFormat", Value::from("file://%f#L%l"));
    let mut dumper = HtmlDumper::new(None, None, 0);
    dumper.set_dump_header(Some(""));
    dumper.set_dump_boundaries("", "");
    dumper.set_display_options(&options);
    let mut data = VarCloner::default().clone_var_filtered(data, 0);
    if !ref_handles {
        data = data.with_ref_handles(false);
    }
    dumper
        .dump_with_options(&data, true, PhpArray::new())
        .unwrap()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[test]
fn testTraceStubSrcContext() {
    let Some(file) = upstream_test_file("testTraceStubSrcContext") else {
        return;
    };
    // a stub made by hand starts with the test method's call, with its signature
    reflection::register_function(
        Some(TEST_CLASS),
        "testTraceStubSrcContext",
        FunctionInfo::new(MethodInfo::new("testTraceStubSrcContext")),
    );
    let e = test_exception(&file, Value::Int(1), "testTraceStubSrcContext", 239);
    let mut data = PhpArray::new();
    data.insert(
        "src",
        trace_stub::new(e.trace.clone(), TraceOptions::default()).to_value(),
    );
    data.insert(
        "noSrc",
        trace_stub::new(
            e.trace,
            TraceOptions {
                src_context: Some(-1),
                ..TraceOptions::default()
            },
        )
        .to_value(),
    );

    // upstream nests the stubs in an \stdClass
    assert_dump_matches_format(
        r#"{
  +"src": {
    %sExceptionCasterTest.php:%d {
      Symfony\Component\VarDumper\Tests\Caster\ExceptionCasterTest->testTraceStubSrcContext()
      › %A
  }
  +"noSrc": {
    %sExceptionCasterTest.php:%d
    %s:%d
%A"#,
        &php2rs_compatibility_tools::value::object::StdClass::object(data),
        0,
    );
}

#[test]
fn testHtmlDumpLinksFramesWithoutSrcContext() {
    let Some(file) = upstream_test_file("testHtmlDumpLinksFramesWithoutSrcContext") else {
        return;
    };
    let line = 264;
    let e = object(test_exception(
        &file,
        Value::Int(1),
        "testHtmlDumpLinksFramesWithoutSrcContext",
        line,
    ));
    without_source(|| {
        let dump = html_dump(&e, false);
        let anchor = format!(
            r#"<a href="file://{}#L{line}" rel="noopener noreferrer"><span class="sf-dump-meta"#,
            String::from_utf8_lossy(&file)
        );
        assert!(dump.contains(&anchor), "{dump}");
        assert!(!dump.contains("&#8250;"), "{dump}");
    });
}

#[test]
fn testFrameWithTwigWithoutSrcContext() {
    let Some(test_file) = upstream_test_file("testFrameWithTwigWithoutSrcContext") else {
        return;
    };
    let twig = Value::String(PhpString::from(twig_fixture_file()));
    reflection::register_twig_template(TWIG_TEMPLATE, || {
        php2rs_compatibility_tools::value::value::new_object(FixtureTemplate { path: None })
    });
    let stub = |entries: &[(&str, Value)]| {
        frame_stub::with_src_context(frame(entries), true, false, Some(-1)).to_value()
    };

    let f = Value::Array(PhpArray::list(vec![
        stub(&[
            ("file", twig.clone()),
            ("line", Value::Int(33)),
            ("class", Value::from(TWIG_TEMPLATE)),
        ]),
        stub(&[
            ("file", twig),
            ("line", Value::Int(34)),
            ("class", Value::from(TWIG_TEMPLATE)),
            (
                "object",
                Value::new_object(FixtureTemplate {
                    path: Some(test_file.clone()),
                }),
            ),
        ]),
    ]));

    assert_dump_matches_format(
        r#"array:2 [
  0 => {
    class: "__TwigTemplate_VarDumperFixture_u75a09"
    src: {
      %sTwig.php:1
    }
  }
  1 => {
    class: "__TwigTemplate_VarDumperFixture_u75a09"
    object: __TwigTemplate_VarDumperFixture_u75a09 {
    %A
    }
    src: {
      %sExceptionCasterTest.php:2
    }
  }
]"#,
        &f,
        0,
    );

    let dump = html_dump(&f, true);
    let anchor = format!(
        r#"<a href="file://{}#L2" rel="noopener noreferrer">"#,
        String::from_utf8_lossy(&test_file)
    );
    assert!(dump.contains(&anchor), "{dump}");
}

/// `getChainedException()` called by `test` at `call_line`: a
/// `\RuntimeException` around the `\ErrorException` that
/// `throwErrorException()` threw.
fn chained_exception(file: &[u8], test: &str, call_line: i64) -> (ExceptionObject, Value) {
    let shared = helper_trace(file, "getChainedException", Vec::new(), test, call_line);
    let mut trace = vec![frame(&[
        ("file", Value::String(PhpString::from(file))),
        ("line", Value::Int(730)),
        ("function", Value::from("throwErrorException")),
        ("class", Value::from(TEST_CLASS)),
        ("type", Value::from("->")),
        ("args", Value::Array(PhpArray::new())),
    ])];
    trace.extend(shared.iter().cloned());
    let mut previous = ExceptionObject::error_exception("bar").created_at(file, 738, trace);
    previous.severity = Some(2); // E_WARNING
    let previous = object(previous);
    let mut e = ExceptionObject::exception("foo")
        .of_class("RuntimeException")
        .created_at(file, 732, shared);
    e.previous = previous.clone();
    (e, previous)
}

/// `$this->getDump($data, $key)`.
fn get_dump(data: &Value, key: Option<&Key>) -> String {
    VarDumperTestTrait::new()
        .get_dump(data, key, 0)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn previous_key() -> Key {
    Key::from_bytes(b"\0Exception\0previous")
}

#[test]
fn testPreviousExceptionWithoutTheFramesItSharesWithItsWrapper() {
    let Some(file) = upstream_test_file("testPreviousExceptionWithoutTheFrames") else {
        return;
    };
    let (e, _) = chained_exception(
        &file,
        "testPreviousExceptionWithoutTheFramesItSharesWithItsWrapper",
        501,
    );
    let shared_frames = e.trace.len();
    without_source(|| {
        assert_dump_matches_format(
            &format!(
                r#"RuntimeException {{
  #message: "foo"
  #code: 0
  #file: "%sExceptionCasterTest.php"
  #line: %d
  -previous: ErrorException {{
    #message: "bar"
    #code: 0
    #file: "%sExceptionCasterTest.php"
    #line: %d
    #severity: E_WARNING
    trace: {{
      %sExceptionCasterTest.php:%d
      %sExceptionCasterTest.php:%d
       …{shared_frames}
    }}
  }}
  trace: {{
    %sExceptionCasterTest.php:%d
    %sExceptionCasterTest.php:%d
%A"#
            ),
            &object(e),
            0,
        );
    });
}

#[test]
fn testPreviousExceptionKeepsItsTraceWhereItIsDumpedOnItsOwn() {
    let Some(file) =
        upstream_test_file("testPreviousExceptionKeepsItsTraceWhereItIsDumpedOnItsOwn")
    else {
        return;
    };
    let (e, previous) = chained_exception(
        &file,
        "testPreviousExceptionKeepsItsTraceWhereItIsDumpedOnItsOwn",
        533,
    );
    let e = object(e);
    let nested = list([list([previous.clone()])]);

    assert_eq!(
        get_dump(&previous, None),
        get_dump(&list([e.clone(), previous.clone()]), Some(&Key::Int(1)))
    );
    assert_eq!(
        get_dump(&previous, None),
        get_dump(&list([previous.clone(), e.clone()]), Some(&Key::Int(0)))
    );
    assert_eq!(
        get_dump(&e, None),
        get_dump(&list([previous, e.clone()]), Some(&Key::Int(1)))
    );
    assert_eq!(
        get_dump(&nested, None),
        get_dump(&list([e.clone(), nested.clone()]), Some(&Key::Int(1)))
    );
    assert_eq!(
        get_dump(&e, None),
        get_dump(&list([list([nested]), e.clone()]), Some(&Key::Int(1)))
    );
}

#[test]
fn testPreviousExceptionKeepsItsTraceWhenItSharesNoFrameWithItsWrapper() {
    let test = "testPreviousExceptionKeepsItsTraceWhenItSharesNoFrameWithItsWrapper";
    let Some(file) = upstream_test_file(test) else {
        return;
    };
    let (mut e, previous) = chained_exception(&file, test, 545);
    // make the wrapper look like it was created by another call from the
    // main script
    let mut trace: Vec<Value> = e.trace.values().cloned().collect();
    if let Some(Value::Array(last)) = trace.last_mut() {
        last.insert("line", Value::Int(2));
    }
    e.trace = PhpArray::list(trace);

    assert_eq!(
        get_dump(&previous, None),
        get_dump(&object(e), Some(&previous_key()))
    );
}

#[test]
fn testPreviousExceptionWhenTheClonerIsReused() {
    let test = "testPreviousExceptionWhenTheClonerIsReused";
    let Some(file) = upstream_test_file(test) else {
        return;
    };
    let e = object(chained_exception(&file, test, 556).0);
    let mut cloner = VarCloner::default();
    cloner.clone_var_filtered(&e, 0);

    assert_eq!(
        Some("ErrorException".to_owned()),
        cloner
            .clone_var_filtered(&e, 0)
            .seek(&previous_key())
            .unwrap()
            .get_type()
    );
}

/// An exception whose previous exception is set after its creation.
#[derive(Debug)]
struct CircularException {
    exception: ExceptionObject,
    previous: std::sync::OnceLock<std::sync::Weak<dyn PhpObject>>,
}

impl PhpObject for CircularException {
    fn class(&self) -> &str {
        self.exception.class()
    }

    fn properties(&self) -> PhpArray {
        let mut exception = self.exception.clone();
        if let Some(previous) = self.previous.get().and_then(std::sync::Weak::upgrade) {
            exception.previous = Value::Object(previous);
        }
        exception.properties()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.exception.instance_of(class)
    }
}

#[test]
fn testCircularPreviousExceptions() {
    let test = "testCircularPreviousExceptions";
    let Some(file) = upstream_test_file(test) else {
        return;
    };
    let (mut e, previous) = chained_exception(&file, test, 566);
    let previous = std::sync::Arc::new(CircularException {
        exception: previous
            .as_object()
            .unwrap()
            .downcast_ref::<ExceptionObject>()
            .unwrap()
            .clone(),
        previous: std::sync::OnceLock::new(),
    });
    e.previous = Value::Object(previous.clone());
    let shared_frames = e.trace.len();
    let e: php2rs_compatibility_tools::value::Object = std::sync::Arc::new(e);
    previous
        .previous
        .set(std::sync::Arc::downgrade(&e))
        .unwrap();

    without_source(|| {
        assert_dump_matches_format(
            &format!(
                r#"RuntimeException {{
  #message: "foo"
  #code: 0
  #file: "%sExceptionCasterTest.php"
  #line: %d
  -previous: ErrorException {{#1
    #message: "bar"
    #code: 0
    #file: "%sExceptionCasterTest.php"
    #line: %d
    -previous: RuntimeException {{
      #message: "foo"
      #code: 0
      #file: "%sExceptionCasterTest.php"
      #line: %d
      -previous: ErrorException {{#1}}
      trace: {{
        %sExceptionCasterTest.php:%d
         …{shared_frames}
      }}
    }}
    #severity: E_WARNING
    trace: {{
      %sExceptionCasterTest.php:%d
      %sExceptionCasterTest.php:%d
       …{shared_frames}
    }}
  }}
  trace: {{
    %sExceptionCasterTest.php:%d
    %sExceptionCasterTest.php:%d
%A"#
            ),
            &Value::Object(e),
            0,
        );
    });
}

#[test]
fn testPreviousExceptionWithExcludeVerbosity() {
    let test = "testPreviousExceptionWithExcludeVerbosity";
    let Some(file) = upstream_test_file(test) else {
        return;
    };
    let (e, previous) = chained_exception(&file, test, 610);

    assert_dump_matches_format(
        r#"array:2 [
  0 => RuntimeException {
    #message: "foo"
    #code: 0
    #file: "%sExceptionCasterTest.php"
    #line: %d
    -previous: ErrorException {#1
      #message: "bar"
      #code: 0
      #file: "%sExceptionCasterTest.php"
      #line: %d
      #severity: E_WARNING
    }
  }
  1 => ErrorException {#1}
]"#,
        &list([object(e), previous]),
        Caster::EXCLUDE_VERBOSE,
    );
}

#[test]
fn testPreviousExceptionWithTracesThatAreNotLists() {
    let Some(file) = upstream_test_file("testPreviousExceptionWithTracesThatAreNotLists") else {
        return;
    };
    let trace = frame(&[
        ("file", Value::String(PhpString::from(file.as_slice()))),
        ("line", Value::Int(123)),
    ]);
    let mut previous = ExceptionObject::error("bar").created_at(&file, 637, Vec::new());
    previous.trace = trace.clone();
    let mut e = ExceptionObject::exception("foo").created_at(&file, 637, Vec::new());
    e.trace = trace;
    e.previous = object(previous);

    without_source(|| {
        assert_dump_matches_format(
            r#"Exception {
  #message: "foo"
  #code: 0
  #file: "%sExceptionCasterTest.php"
  #line: %d
  -previous: Error {
    #message: "bar"
    #code: 0
    #file: "%sExceptionCasterTest.php"
    #line: %d
    trace: {
      %sExceptionCasterTest.php:%d
    }
  }
  trace: {
    %sExceptionCasterTest.php:%d
  }
}"#,
            &object(e),
            0,
        );
    });
}
