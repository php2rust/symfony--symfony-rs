//! Port of Symfony\Component\VarDumper\Tests\Caster\ExceptionCasterTest.php.
//!
//! The other tests dump PHP `\Exception`, `\Error` and `SilencedErrorContext`
//! objects, Twig templates and a real `FlattenException`, which are not
//! values here; they stay pending. [`traces_match_php`] checks the trace,
//! frame and arguments casters against dumps recorded from PHP
//! (`oracle/recorders/var_dumper_traces.php`).
//!
//! Upstream: symfony/var-dumper Tests/Caster/ExceptionCasterTest.php

use std::path::{Path, PathBuf};

use php_value::reflection::MethodInfo;
use php_value::{PhpArray, PhpString, Value};
use symfony_var_dumper::caster::{args_stub, exception_caster, frame_stub, trace_stub};
use symfony_var_dumper::cloner::stub::TraceOptions;
use symfony_var_dumper::reflection::{self, FunctionInfo};
use symfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;

/// A directory of its own under the system's temporary directory,
/// removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sf_var_dumper_{name}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn path_value(path: &Path) -> Value {
    Value::String(PhpString::from(path.to_str().unwrap()))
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

    let file_bytes = file.to_str().unwrap().as_bytes().to_vec();
    let declared = |info: MethodInfo, line| FunctionInfo::new(info).declared_at(&file_bytes, line);
    reflection::register_function(
        Some(DEMO),
        "foo",
        declared(MethodInfo::new("foo").static_(), 7),
    );
    reflection::register_function(Some(DEMO), "baz", declared(MethodInfo::new("baz"), 12));
    reflection::register_function(None, BAR, declared(MethodInfo::new("bar"), 18));

    let missing = root.0.join("no/such/file.php");
    let root_text = root.0.to_str().unwrap().to_owned();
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
                    php_value::object::StdClass::object(PhpArray::new()),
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
