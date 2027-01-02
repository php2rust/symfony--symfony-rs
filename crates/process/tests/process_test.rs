//! Upstream: symfony/process Tests/ProcessTest.php
//!
//! `self::$phpBin` is the `php` stand-in this crate builds
//! (`support::php_bin()`, `src/bin/php.rs`): it does what each piece of
//! PHP code these tests pass does. `__DIR__` is this directory; the
//! fixture scripts (`NonStopableProcess.php`...) are matched by name by
//! the stand-in. A Process is dropped (and stopped, `__destruct()`) at the
//! end of each test, which is `tearDown()`'s `stop(0)`.
//!
//! n/a: testThatProcessDoesNotThrowWarningDuringRun (PHP's
//! `error_get_last()`), testAllOutputIsActuallyReadOnTermination (reads
//! the private `proc_open()` resource). testTTYInWindowsEnvironment,
//! testMsysEscapingOnWindows and testPathResolutionOnWindows run on
//! Windows only, as upstream's.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::stream::{
    CustomStream, Resource, fclose, fopen, fwrite, rewind,
};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
#[cfg(unix)]
use php2rs_rustfony_process::CHUNK_SIZE;
use php2rs_rustfony_process::exception::Class;
use php2rs_rustfony_process::process::{ERR, ITER_KEEP_OUTPUT, ITER_NON_BLOCKING, OUT};
use php2rs_rustfony_process::{Callback, Error, Input, InputStream, Process, Status};
use rstest::rstest;

use crate::support::{
    PHP_EOL, assert_error, callback, env, env_values, php_bin, put_php_in_path, temporary_name,
    tests_dir,
};

fn get_process(commandline: &str) -> Process {
    get_process_with(commandline, None, None, None, Some(60.0))
}

fn get_process_with(
    commandline: &str,
    cwd: Option<&str>,
    env: Option<PhpArray>,
    input: Option<Input>,
    timeout: Option<f64>,
) -> Process {
    Process::from_shell_commandline_with(commandline, cwd, env, input, timeout).unwrap()
}

fn get_process_array(commandline: &[&str]) -> Process {
    get_process_array_with(commandline, None, None, None, Some(60.0))
}

fn get_process_array_with(
    commandline: &[&str],
    cwd: Option<&str>,
    env: Option<PhpArray>,
    input: Option<Input>,
    timeout: Option<f64>,
) -> Process {
    Process::with(commandline.iter().copied(), cwd, env, input, timeout).unwrap()
}

fn get_process_for_code(code: &str) -> Process {
    get_process_for_code_with(code, None, None, None, Some(60.0))
}

fn get_process_for_code_with(
    code: &str,
    cwd: Option<&str>,
    env: Option<PhpArray>,
    input: Option<Input>,
    timeout: Option<f64>,
) -> Process {
    get_process_array_with(&[php_bin(), "-r", code], cwd, env, input, timeout)
}

fn microtime() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
}

fn usleep(microseconds: u64) {
    std::thread::sleep(std::time::Duration::from_micros(microseconds));
}

/// A closure's `&$data` capture.
fn shared<T: Default>() -> Arc<Mutex<T>> {
    Arc::new(Mutex::new(T::default()))
}

#[test]
fn testInvalidCwd() {
    // Check that it works fine if the CWD exists
    let cmd = Process::with(["echo", "test"], Some(&tests_dir()), None, None, Some(60.0)).unwrap();
    cmd.run().unwrap();

    let notfound = format!("{}/notfound/", tests_dir());
    let cmd = Process::with(["echo", "test"], Some(&notfound), None, None, Some(60.0)).unwrap();
    let error = assert_error(cmd.run(), Class::Runtime, "The provided cwd \"");
    assert!(error.message().ends_with("\" does not exist."), "{error}");
}

#[rstest]
#[case::array(Process::new(["invalid"]))]
#[case::shell(Process::from_shell_commandline("invalid"))]
fn testInvalidCommand(#[case] process: Process) {
    // An invalid command should not fail during start
    assert_eq!(if cfg!(windows) { 1 } else { 127 }, process.run().unwrap());
}

#[test]
fn testNegativeTimeoutFromConstructor() {
    assert_error(
        Process::from_shell_commandline_with("", None, None, None, Some(-1.0)),
        Class::InvalidArgument,
        "",
    );
}

#[test]
fn testNegativeTimeoutFromSetter() {
    let p = get_process("");
    assert_error(p.set_timeout(Some(-1.0)), Class::InvalidArgument, "");
}

#[test]
fn testFloatAndNullTimeout() {
    let p = get_process("");

    p.set_timeout(Some(10.0)).unwrap();
    assert_eq!(Some(10.0), p.get_timeout());

    p.set_timeout(None).unwrap();
    assert_eq!(None, p.get_timeout());

    p.set_timeout(Some(0.0)).unwrap();
    assert_eq!(None, p.get_timeout());
}

// Upstream skips it on Windows: "RequiresPhpExtension pcntl (not on Windows)"
#[cfg(unix)]
#[test]
fn testStopWithTimeoutIsActuallyWorking() {
    let script = format!("{}/NonStopableProcess.php", tests_dir());
    let p = get_process_array(&[php_bin(), &script, "30"]);
    p.start().unwrap();

    while p.is_running() && !p.get_output().unwrap().contains("received") {
        usleep(1000);
    }

    assert!(
        p.is_running(),
        "Process is not running: {}",
        p.get_error_output().unwrap()
    );

    let start = microtime();
    p.stop(0.1, None);

    p.wait().unwrap();

    assert!(microtime() - start < 15.0);
}

#[test]
fn testWaitUntilSpecificOutput() {
    let script = format!("{}/KillableProcessWithOutput.php", tests_dir());
    let p = get_process_array(&[php_bin(), &script]);
    p.start().unwrap();

    let start = microtime();

    let complete_output = shared::<String>();
    let output = Arc::clone(&complete_output);
    let result = p
        .wait_until(Box::new(move |_, data| {
            let mut output = output.lock().unwrap();
            output.push_str(&String::from_utf8_lossy(data));
            Ok(output.contains("One more"))
        }))
        .unwrap();
    assert!(result);
    assert!(microtime() - start < 20.0);
    assert!(
        complete_output
            .lock()
            .unwrap()
            .starts_with("First iteration output\nSecond iteration output\nOne more")
    );
    p.stop(10.0, None);
}

#[test]
fn testWaitUntilCanReturnFalse() {
    let p = get_process("echo foo");
    p.start().unwrap();
    assert!(!p.wait_until(Box::new(|_, _| Ok(false))).unwrap());
}

#[test]
fn testWaitWithCallbackDoesNotRestartIterationAfterTermination() {
    let p = get_process_for_code("exit(0);");
    p.run().unwrap();

    assert_eq!(0, p.wait_with(callback(|_, _| Ok(false))).unwrap());

    let iterations = p.get_iterator(ITER_NON_BLOCKING).take(10).count();
    assert!(
        iterations < 10,
        "The iterator should end once the process is terminated."
    );
}

/// A callback that appends the output to `output`.
fn append_to(output: &Arc<Mutex<String>>) -> Option<Callback> {
    let output = Arc::clone(output);
    callback(move |_, data| {
        output
            .lock()
            .unwrap()
            .push_str(&String::from_utf8_lossy(data));
        Ok(false)
    })
}

fn wait_for_file(marker: &Path) {
    let limit = microtime() + 30.0;
    while !marker.is_file() && microtime() < limit {
        usleep(10000);
    }
    assert!(marker.is_file());
}

/// `start()` launches the process, iterates over the input, then reads the
/// output: this input lets some output be written in between. Upstream
/// yields an empty string first; PHP runs the code after it at once, and a
/// Rust iterator does when its next value is asked for.
fn input_until_file(marker: &Path) -> Input {
    let marker = marker.to_owned();
    Input::generator(std::iter::from_fn(move || {
        wait_for_file(&marker);
        // the thread that reads the pipes needs a moment to give the output
        usleep(50_000);
        None
    }))
}

#[test]
fn testWaitCallbackReceivesPendingOutput() {
    let marker = temporary_name("sf_process_");
    std::fs::write(&marker, "").unwrap();
    let p = get_process_for_code_with(
        "while (file_exists(getenv(\"MARKER\"))) { clearstatcache(); usleep(1000); } echo \"ready\"; touch(getenv(\"MARKER\"));",
        None,
        Some(env([("MARKER", marker.display().to_string().as_str())])),
        None,
        Some(60.0),
    );
    p.start().unwrap();
    std::fs::remove_file(&marker).unwrap();
    wait_for_file(&marker);

    let output = shared::<String>();
    p.wait_with(append_to(&output)).unwrap();
    std::fs::remove_file(&marker).unwrap();

    assert_eq!("ready", *output.lock().unwrap());
}

#[rstest]
#[case::without(false)]
#[case::with(true)]
fn testCallbackReceivesOutputReadByStartOnce(#[case] start_with_callback: bool) {
    let marker = temporary_name("sf_process_");
    let output = shared::<String>();

    let p = get_process_for_code_with(
        "echo \"ready\"; touch(getenv(\"MARKER\"));",
        None,
        Some(env([("MARKER", marker.display().to_string().as_str())])),
        Some(input_until_file(&marker)),
        Some(60.0),
    );
    let start_callback = append_to(&output).filter(|_| start_with_callback);
    p.start_with(start_callback, PhpArray::new()).unwrap();
    wait_for_file(&marker);
    p.wait_with(append_to(&output)).unwrap();
    std::fs::remove_file(&marker).unwrap();

    assert_eq!("ready", *output.lock().unwrap());
}

#[test]
fn testWaitUntilSeesOutputReadByStart() {
    let marker = temporary_name("sf_process_");
    let p = get_process_for_code_with(
        "echo \"ready\"; touch(getenv(\"MARKER\")); sleep(1);",
        None,
        Some(env([("MARKER", marker.display().to_string().as_str())])),
        Some(input_until_file(&marker)),
        Some(60.0),
    );
    let start_output = shared::<String>();
    p.start_with(append_to(&start_output), PhpArray::new())
        .unwrap();
    wait_for_file(&marker);
    assert_eq!("ready", *start_output.lock().unwrap());

    let wait_until_output = shared::<String>();
    let output = Arc::clone(&wait_until_output);
    assert!(
        p.wait_until(Box::new(move |_, data| {
            let mut output = output.lock().unwrap();
            output.push_str(&String::from_utf8_lossy(data));
            Ok(output.contains("ready"))
        }))
        .unwrap()
    );
    assert_eq!("ready", *wait_until_output.lock().unwrap());
    assert_eq!("ready", *start_output.lock().unwrap());
    assert_eq!("ready", p.get_output().unwrap());

    p.stop(10.0, None);
    std::fs::remove_file(&marker).unwrap();
}

#[test]
fn testWaitUntilAfterWaitDoesNotSeeOutputReadByStart() {
    let marker = temporary_name("sf_process_");
    let p = get_process_for_code_with(
        "echo \"ready\"; touch(getenv(\"MARKER\"));",
        None,
        Some(env([("MARKER", marker.display().to_string().as_str())])),
        Some(input_until_file(&marker)),
        Some(60.0),
    );
    p.start().unwrap();
    p.wait().unwrap();

    assert_eq!("ready", p.get_output().unwrap());
    assert!(!p.wait_until(Box::new(|_, _| Ok(true))).unwrap());

    std::fs::remove_file(&marker).unwrap();
}

#[test]
fn testStartCallbackSeesOutputReadByWaitUntil() {
    let p = get_process_for_code(
        "echo \"a\"; usleep(300000); echo \"b\"; usleep(300000); echo \"c\"; usleep(300000);",
    );

    let start_output = shared::<String>();
    p.start_with(append_to(&start_output), PhpArray::new())
        .unwrap();

    let wait_until_output = shared::<String>();
    let output = Arc::clone(&wait_until_output);
    assert!(
        p.wait_until(Box::new(move |_, data| {
            let mut output = output.lock().unwrap();
            output.push_str(&String::from_utf8_lossy(data));
            Ok(output.contains('c'))
        }))
        .unwrap()
    );
    assert_eq!("abc", *wait_until_output.lock().unwrap());
    assert_eq!("abc", *start_output.lock().unwrap());
    assert_eq!("abc", p.get_incremental_output().unwrap());

    p.wait().unwrap();
    assert_eq!("abc", *start_output.lock().unwrap());
    assert_eq!("abc", p.get_output().unwrap());
}

#[test]
fn testWaitUntilSeesOutputWrittenBeforeItIsCalled() {
    let marker = temporary_name("sf_process_");
    let marker_text = marker.display().to_string();

    let p = get_process_for_code_with(
        "echo \"ready\"; touch(getenv(\"MARKER\")); sleep(1);",
        None,
        Some(env([("MARKER", marker_text.as_str())])),
        None,
        Some(60.0),
    );
    p.start().unwrap();

    let limit = microtime() + 30.0;
    while !marker.is_file() && microtime() < limit {
        usleep(10000);
    }
    assert!(marker.is_file());

    assert!(
        p.wait_until(Box::new(|_, output| Ok(
            String::from_utf8_lossy(output).contains("ready")
        )))
        .unwrap()
    );

    p.stop(10.0, None);
    std::fs::remove_file(&marker).unwrap();
}

#[test]
fn testWaitUntilSeesOutputWrittenWhileItsCallbackRuns() {
    let p = get_process_for_code("echo \"first\"; usleep(500000); echo \"second\"; sleep(1);");
    p.start().unwrap();

    assert!(
        p.wait_until(Box::new(|_, output| {
            let output = String::from_utf8_lossy(output);
            if output.contains("first") {
                usleep(1_000_000);
            }
            Ok(output.contains("second"))
        }))
        .unwrap()
    );

    p.stop(10.0, None);
}

#[test]
fn testWaitUntilCallbackIsNotCalledAnymoreAfterItThrew() {
    let marker = temporary_name("sf_process_");
    let marker_text = marker.display().to_string();

    let p = get_process_for_code_with(
        "echo \"foo\"; touch(getenv(\"MARKER\")); usleep(500000); echo \"bar\";",
        None,
        Some(env([("MARKER", marker_text.as_str())])),
        None,
        Some(60.0),
    );
    p.start().unwrap();

    let limit = microtime() + 30.0;
    while !marker.is_file() && microtime() < limit {
        usleep(10000);
    }
    assert!(marker.is_file());

    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let result = p.wait_until(Box::new(move |_, _| {
        counter.fetch_add(1, Ordering::SeqCst);

        Err(Error::other("RuntimeException", "Callback failure."))
    }));
    let error = result.expect_err("The exception thrown by the callback should be propagated.");
    assert_eq!("Callback failure.", error.message());

    p.wait().unwrap();
    std::fs::remove_file(&marker).unwrap();

    assert_eq!(1, calls.load(Ordering::SeqCst));
    assert_eq!("foobar", p.get_output().unwrap());
}

#[test]
fn testIteratorEndsAfterWaitUntilTimedOut() {
    let p = get_process_for_code("sleep(5);");
    p.set_timeout(Some(0.5)).unwrap();
    p.start().unwrap();

    let error = p
        .wait_until(Box::new(|_, _| Ok(false)))
        .expect_err("A ProcessTimedOutException should have been thrown.");
    assert_eq!(&Class::ProcessTimedOut, error.class());

    let mut iterations = 0;
    for _data in p.get_iterator(ITER_NON_BLOCKING) {
        iterations += 1;
        assert!(
            iterations < 10,
            "The iterator should end once the process is terminated."
        );
    }
}

#[test]
fn testCallbacksAreExecutedWithStart() {
    let process = get_process("echo foo");
    let data = shared::<String>();
    let buffer = Arc::clone(&data);
    process
        .start_with(
            callback(move |_, data| {
                buffer
                    .lock()
                    .unwrap()
                    .push_str(&String::from_utf8_lossy(data));
                Ok(false)
            }),
            PhpArray::new(),
        )
        .unwrap();

    process.wait().unwrap();

    assert_eq!(format!("foo{PHP_EOL}"), *data.lock().unwrap());
}

#[test]
fn testReadSupportIsDisabledWithoutCallback() {
    let process = get_process("echo foo");
    // disabling output + not passing a callback to start() => read support
    // disabled
    process.disable_output().unwrap();
    process.start().unwrap();
    assert_error(
        process.wait_with(callback(|_, _| Ok(false))),
        Class::Logic,
        "Pass the callback to the \"Process::start\" method or call enableOutput to use a callback with \"Process::wait\".",
    );
}

/// tests results from sub processes.
#[rstest]
#[case::output("output", "echo 'output';")]
fn testProcessResponses(#[case] expected: &str, #[case] code: &str) {
    let p = get_process_for_code(code);
    p.run().unwrap();

    assert_eq!(expected, p.get_output().unwrap());
}

fn pipes_code(variation: usize) -> String {
    match variation {
        0 => "fwrite(STDOUT, $in = file_get_contents('php://stdin')); fwrite(STDERR, $in);"
            .to_owned(),
        _ => format!(
            "include '{}/PipeStdinInStdoutStdErrStreamSelect.php';",
            tests_dir()
        ),
    }
}

/// tests results from sub processes.
#[rstest]
#[case::read_1(0, 1)]
#[case::select_1(1, 1)]
#[case::read_16(0, 16)]
#[case::select_16(1, 16)]
#[case::read_64(0, 64)]
#[case::select_64(1, 64)]
#[case::read_1024(0, 1024)]
#[case::select_1024(1, 1024)]
#[case::read_4096(0, 4096)]
#[case::select_4096(1, 4096)]
fn testProcessPipes(#[case] variation: usize, #[case] size: usize) {
    let expected = format!("{}!", "*".repeat(1024).repeat(size));
    let expected_length = 1024 * size + 1;

    let p = get_process_for_code(&pipes_code(variation));
    p.set_input(Some(Input::from(expected))).unwrap();
    p.run().unwrap();

    assert_eq!(expected_length, p.get_output().unwrap().len());
    assert_eq!(expected_length, p.get_error_output().unwrap().len());
}

#[rstest]
#[case::read_1(0, 1)]
#[case::select_1(1, 1)]
#[case::read_16(0, 16)]
#[case::select_16(1, 16)]
#[case::read_64(0, 64)]
#[case::select_64(1, 64)]
#[case::read_1024(0, 1024)]
#[case::select_1024(1, 1024)]
#[case::read_4096(0, 4096)]
#[case::select_4096(1, 4096)]
fn testSetStreamAsInput(#[case] variation: usize, #[case] size: usize) {
    let expected = format!("{}!", "*".repeat(1024).repeat(size));
    let expected_length = 1024 * size + 1;

    let stream = fopen(b"php://temporary", b"w+").unwrap().unwrap();
    fwrite(&stream, expected.as_bytes()).unwrap();
    rewind(&stream).unwrap();

    let p = get_process_for_code(&pipes_code(variation));
    p.set_input(Some(Input::from(stream.clone()))).unwrap();
    p.run().unwrap();

    fclose(&stream).unwrap();

    assert_eq!(expected_length, p.get_output().unwrap().len());
    assert_eq!(expected_length, p.get_error_output().unwrap().len());
}

#[test]
fn testLiveStreamAsInput() {
    let stream = fopen(b"php://memory", b"r+").unwrap().unwrap();
    fwrite(&stream, b"hello").unwrap();
    rewind(&stream).unwrap();

    let p = get_process_for_code("stream_copy_to_stream(STDIN, STDOUT);");
    p.set_input(Some(Input::from(stream.clone()))).unwrap();
    let input = stream;
    p.start_with(
        callback(move |_, data| {
            if data == b"hello" {
                fclose(&input).unwrap();
            }
            Ok(false)
        }),
        PhpArray::new(),
    )
    .unwrap();
    p.wait().unwrap();

    assert_eq!("hello", p.get_output().unwrap());
}

#[test]
fn testSetInputWhileRunningThrowsAnException() {
    let process = get_process_for_code("sleep(30);");
    process.start().unwrap();
    let result = process.set_input(Some(Input::from("foobar")));
    process.stop(0.0, None);
    assert_error(
        result,
        Class::Logic,
        "Input cannot be set while the process is running.",
    );
}

#[rstest]
#[case::array(Value::Array(PhpArray::new()))]
#[case::object(Value::new_object(php2rs_compatibility_tools::value::object::StdClass::default()))]
fn testInvalidInput(#[case] value: Value) {
    let process = get_process("foo");

    assert_error(
        process.set_input_value(&value),
        Class::InvalidArgument,
        "\"Symfony\\Component\\Process\\Process::setInput\" only accepts strings, Traversable objects or stream resources.",
    );
}

#[rstest]
#[case::null(None, Value::Null)]
#[case::float(Some("24.5"), Value::Float(24.5))]
#[case::string(Some("input data"), Value::string("input data"))]
fn testValidInput(#[case] expected: Option<&str>, #[case] value: Value) {
    let process = get_process("foo");
    process.set_input_value(&value).unwrap();
    assert_eq!(
        expected.map(|e| e.as_bytes().to_vec()),
        process
            .get_input()
            .and_then(|i| i.as_text().map(<[u8]>::to_vec))
    );
}

/// `chainedCommandsOutputProvider()`: Windows has its own.
#[rstest]
#[cfg_attr(not(windows), case::semicolon("1\n1\n", ";", "1"))]
#[cfg_attr(not(windows), case::and("2\n2\n", "&&", "2"))]
#[cfg_attr(windows, case::and("2 \r\n2\r\n", "&&", "2"))]
fn testChainedCommandsOutput(#[case] expected: &str, #[case] operator: &str, #[case] input: &str) {
    let process = get_process(&format!("echo {input} {operator} echo {input}"));
    process.run().unwrap();
    assert_eq!(expected, process.get_output().unwrap());
}

#[test]
fn testCallbackIsExecutedForOutput() {
    let p = get_process_for_code("echo 'foo';");

    let called = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&called);
    p.run_with(
        callback(move |_, buffer| {
            flag.store(buffer == b"foo", Ordering::SeqCst);
            Ok(false)
        }),
        PhpArray::new(),
    )
    .unwrap();

    assert!(
        called.load(Ordering::SeqCst),
        "The callback should be executed with the output"
    );
}

#[test]
fn testCallbackIsExecutedForOutputWheneverOutputIsDisabled() {
    let p = get_process_for_code("echo 'foo';");
    p.disable_output().unwrap();

    let called = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&called);
    p.run_with(
        callback(move |_, buffer| {
            flag.store(buffer == b"foo", Ordering::SeqCst);
            Ok(false)
        }),
        PhpArray::new(),
    )
    .unwrap();

    assert!(
        called.load(Ordering::SeqCst),
        "The callback should be executed with the output"
    );
}

#[test]
fn testGetErrorOutput() {
    let p = get_process_for_code(
        "$n = 0; while ($n < 3) { file_put_contents('php://stderr', 'ERROR'); $n++; }",
    );

    p.run().unwrap();
    assert_eq!(3, p.get_error_output().unwrap().matches("ERROR").count());
}

#[test]
fn testFlushErrorOutput() {
    let p = get_process_for_code(
        "$n = 0; while ($n < 3) { file_put_contents('php://stderr', 'ERROR'); $n++; }",
    );

    p.run().unwrap();
    p.clear_error_output();
    assert_eq!("", p.get_error_output().unwrap());
}

#[rstest]
#[case::output(false, "php://stdout")]
#[case::error_output(true, "php://stderr")]
fn testIncrementalOutput(#[case] error_output: bool, #[case] uri: &str) {
    let lock = temporary_name("testIncrementalOutput");
    std::fs::write(&lock, "").unwrap();

    let p = get_process_for_code(&format!(
        "file_put_contents($s = '{uri}', 'foo'); flock(fopen('{}', 'r'), LOCK_EX); file_put_contents($s, 'bar');",
        lock.display()
    ));

    let h = std::fs::File::create(&lock).unwrap();
    h.lock().unwrap();

    p.start().unwrap();

    let get_output = |p: &Process| {
        if error_output {
            p.get_error_output().unwrap()
        } else {
            p.get_output().unwrap()
        }
    };
    let get_incremental_output = |p: &Process| {
        if error_output {
            p.get_incremental_error_output().unwrap()
        } else {
            p.get_incremental_output().unwrap()
        }
    };
    for s in ["foo", "bar"] {
        while !get_output(&p).contains(s) {
            usleep(1000);
        }

        assert_eq!(s, get_incremental_output(&p));
        assert_eq!("", get_incremental_output(&p));

        // flock(LOCK_UN): the second one fails on Windows, which PHP ignores
        let _ = h.unlock();
    }

    drop(h);
    let _ = std::fs::remove_file(&lock);
}

#[test]
fn testGetOutput() {
    let p = get_process_for_code("$n = 0; while ($n < 3) { echo ' foo '; $n++; }");

    p.run().unwrap();
    assert_eq!(3, p.get_output().unwrap().matches("foo").count());
}

#[test]
fn testFlushOutput() {
    let p = get_process_for_code("$n=0;while ($n<3) {echo ' foo ';$n++;}");

    p.run().unwrap();
    p.clear_output();
    assert_eq!("", p.get_output().unwrap());
}

#[test]
fn testZeroAsOutput() {
    let p = get_process("printf 0");

    p.run().unwrap();
    assert_eq!("0", p.get_output().unwrap());
}

// Upstream skips it on Windows: "Windows does not support POSIX exit code"
#[cfg(unix)]
#[test]
fn testExitCodeCommandFailed() {
    // such command run in bash return an exitcode 127
    let process = get_process("nonexistingcommandIhopeneversomeonewouldnameacommandlikethis");
    process.run().unwrap();

    assert!(process.get_exit_code().unwrap() > 0);
}

#[test]
fn testTTYCommand() {
    if !Process::is_tty_supported() {
        // markTestSkipped('There is no TTY support')
        return;
    }

    let process = get_process(&format!(
        "echo \"foo\" >> /dev/null && {}",
        get_process_for_code("usleep(100000);").get_command_line()
    ));
    process.set_tty(true).unwrap();
    process.start().unwrap();
    assert!(process.is_running());
    process.wait().unwrap();

    assert_eq!(Status::Terminated, process.get_status());
}

#[test]
fn testTTYCommandExitCode() {
    if !Process::is_tty_supported() {
        // markTestSkipped('There is no TTY support')
        return;
    }

    let process = get_process("echo \"foo\" >> /dev/null");
    process.set_tty(true).unwrap();
    process.run().unwrap();

    assert!(process.is_successful());
}

/// The command that runs `InheritStdioProcess.php` with `arguments`.
fn inherit_stdio_process(arguments: &[&str], input: Option<Input>) -> Process {
    let script = format!("{}/InheritStdioProcess.php", tests_dir());
    let mut commandline = vec![php_bin(), &script, "-e", php_bin()];
    commandline.extend_from_slice(arguments);
    get_process_array_with(&commandline, None, None, input, Some(60.0))
}

#[test]
fn testInheritStdio() {
    let process = inherit_stdio_process(
        &[
            "-c",
            "echo \"out: \".stream_get_contents(STDIN); fwrite(STDERR, \"err\"); exit(3);",
        ],
        Some("stdin of the parent".into()),
    );
    process.run().unwrap();

    assert_eq!(
        format!("out: stdin of the parent{PHP_EOL}exit code: 3{PHP_EOL}captured output: \"\""),
        process.get_output().unwrap()
    );
    assert_eq!("err", process.get_error_output().unwrap());
}

#[test]
fn testInheritStdioWithInput() {
    let process = inherit_stdio_process(
        &[
            "-c",
            "echo \"out: \".stream_get_contents(STDIN);",
            "-i",
            "input of the child",
        ],
        Some("stdin of the parent".into()),
    );
    process.run().unwrap();

    assert_eq!(
        format!("out: input of the child{PHP_EOL}exit code: 0{PHP_EOL}captured output: \"\""),
        process.get_output().unwrap()
    );
}

#[test]
fn testInheritStdioKeepsTheTerminal() {
    if !Process::is_pty_supported() {
        // markTestSkipped('PTY is not supported on this operating system.')
        return;
    }

    let process = inherit_stdio_process(
        &[
            "-c",
            "echo stream_isatty(STDOUT) ? \"STDOUT is a TTY\" : \"STDOUT is not a TTY\";",
        ],
        None,
    );
    process.set_pty(true);
    process.run().unwrap();

    assert!(process.get_output().unwrap().contains("STDOUT is a TTY"));
}

/// Runs a shell command line with the `php`, `script` and `file` values.
fn run_inherit_stdio_shell(commandline: &str, file: &Path) -> Process {
    let script = format!("{}/InheritStdioProcess.php", tests_dir());
    let process = get_process(commandline);
    process
        .run_with(
            None,
            env([
                ("php", php_bin()),
                ("script", &script),
                ("file", file.to_str().unwrap()),
            ]),
        )
        .unwrap();
    process
}

#[test]
fn testInheritStdioWritesAfterWhatTheCurrentProcessWroteToAFile() {
    let file = temporary_name("sf_process_");
    run_inherit_stdio_shell(
        "\"${:php}\" \"${:script}\" -e \"${:php}\" -c \"echo 1;\" -c \"echo 2;\" > \"${:file}\"",
        &file,
    );

    let content = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(
        format!(
            "1{PHP_EOL}exit code: 0{PHP_EOL}captured output: \"\"2{PHP_EOL}exit code: 0{PHP_EOL}captured output: \"\""
        ),
        content
    );
}

#[test]
fn testInheritStdioDoesNotReadAnInputFileTwice() {
    let file = temporary_name("sf_process_");
    std::fs::write(&file, "input file").unwrap();
    let process = run_inherit_stdio_shell(
        "\"${:php}\" \"${:script}\" -e \"${:php}\" -c \"echo stream_get_contents(STDIN);\" -c \"echo stream_get_contents(STDIN);\" < \"${:file}\"",
        &file,
    );
    std::fs::remove_file(&file).unwrap();

    assert_eq!(
        format!(
            "input file{PHP_EOL}exit code: 0{PHP_EOL}captured output: \"\"{PHP_EOL}exit code: 0{PHP_EOL}captured output: \"\""
        ),
        process.get_output().unwrap()
    );
}

#[test]
fn testStdioIsNotInheritedByDefault() {
    let process = get_process("foo");
    assert!(!process.is_stdio_inherited());
    assert!(std::ptr::eq(
        &raw const process,
        process.inherit_stdio().unwrap()
    ));
    assert!(process.is_stdio_inherited());
}

#[test]
fn testInheritStdioWhileRunning() {
    let process = get_process_for_code("sleep(30);");
    process.start().unwrap();

    assert_error(
        process.inherit_stdio().map(|_| ()),
        Class::Runtime,
        "Inheriting the standard streams while the process is running is not possible.",
    );
}

#[test]
fn testGetIteratorWhileStdioIsInherited() {
    let process = get_process_for_code("sleep(30);");
    process.inherit_stdio().unwrap();
    process.start().unwrap();

    assert_error(
        process.get_iterator(0).next().unwrap(),
        Class::Logic,
        "The output cannot be read while the standard streams are inherited.",
    );
}

#[test]
fn testWaitUntilWhileStdioIsInherited() {
    let process = get_process_for_code("sleep(30);");
    process.inherit_stdio().unwrap();
    process.start().unwrap();

    assert_error(
        process.wait_until(Box::new(|_, _| Ok(true))),
        Class::Logic,
        "The output cannot be read while the standard streams are inherited.",
    );
}

#[test]
fn testInheritStdioWhileTtyIsEnabled() {
    if !Process::is_tty_supported() {
        // markTestSkipped('There is no TTY support')
        return;
    }

    let process = get_process("foo");
    process.set_tty(true).unwrap();

    assert_error(
        process.inherit_stdio().map(|_| ()),
        Class::Logic,
        "The standard streams cannot be inherited while the TTY mode is enabled.",
    );
}

// Upstream skips it on Windows: "Windows does not have /dev/tty support"
#[cfg(unix)]
#[test]
fn testTtyWhileStdioIsInherited() {
    let process = get_process("foo");
    process.inherit_stdio().unwrap();

    assert_error(
        process.set_tty(true).map(|_| ()),
        Class::Logic,
        "TTY mode cannot be enabled while the standard streams are inherited.",
    );
}

#[test]
fn testInheritStdioWhileIdleTimeoutIsSet() {
    let process = get_process("foo");
    process.set_idle_timeout(Some(1.0)).unwrap();

    assert_error(
        process.inherit_stdio().map(|_| ()),
        Class::Logic,
        "The standard streams cannot be inherited while an idle timeout is set.",
    );
}

#[test]
fn testSetIdleTimeoutWhileStdioIsInherited() {
    let process = get_process("foo");
    process.inherit_stdio().unwrap();
    assert!(std::ptr::eq(
        &raw const process,
        process.set_idle_timeout(None).unwrap()
    ));

    assert_error(
        process.set_idle_timeout(Some(1.0)).map(|_| ()),
        Class::Logic,
        "Idle timeout cannot be set while the standard streams are inherited.",
    );
}

#[test]
fn testExitCodeTextIsNullWhenExitCodeIsNull() {
    let process = get_process("");
    assert_eq!(None, process.get_exit_code_text());
}

#[test]
fn testStderrNotMixedWithStdout() {
    if !Process::is_pty_supported() {
        // markTestSkipped('PTY is not supported on this operating system.')
        return;
    }

    let process = get_process("echo \"foo\" && echo \"bar\" >&2");
    process.set_pty(true);
    process.run().unwrap();

    assert_eq!("foo\r\n", process.get_output().unwrap());
    assert_eq!("bar\n", process.get_error_output().unwrap());
}

#[test]
fn testPTYCommand() {
    if !Process::is_pty_supported() {
        // markTestSkipped('PTY is not supported on this operating system.')
        return;
    }

    let process = get_process("echo \"foo\"");
    process.set_pty(true);
    process.run().unwrap();

    assert_eq!(Status::Terminated, process.get_status());
    assert_eq!("foo\r\n", process.get_output().unwrap());
}

#[test]
fn testMustRun() {
    let process = get_process("echo foo");

    assert!(process.same(process.must_run().unwrap()));
    assert_eq!(format!("foo{PHP_EOL}"), process.get_output().unwrap());
}

#[test]
fn testSuccessfulMustRunHasCorrectExitCode() {
    let process = get_process("echo foo");
    let process = process.must_run().unwrap();
    assert_eq!(Some(0), process.get_exit_code());
}

#[test]
fn testMustRunThrowsException() {
    let process = get_process("exit 1");

    assert_error(process.must_run(), Class::ProcessFailed, "");
}

#[test]
fn testExitCodeText() {
    let process = get_process("");
    process.set_exit_code_for_test(Some(2));
    assert_eq!(
        Some("Misuse of shell builtins".to_owned()),
        process.get_exit_code_text()
    );
}

#[test]
fn testStartIsNonBlocking() {
    let process = get_process_for_code("sleep(10);");
    let start = microtime();
    process.start().unwrap();
    let end = microtime();
    assert!(end - start < 5.0);
    process.stop(10.0, None);
}

#[test]
fn testUpdateStatus() {
    let process = get_process("echo foo");
    process.run().unwrap();
    assert_ne!(0, process.get_output().unwrap().len());
}

#[test]
fn testGetExitCodeIsNullOnStart() {
    let process = get_process_for_code("usleep(100000);");
    assert_eq!(None, process.get_exit_code());
    process.start().unwrap();
    assert_eq!(None, process.get_exit_code());
    process.wait().unwrap();
    assert_eq!(Some(0), process.get_exit_code());
}

#[test]
fn testGetExitCodeIsNullOnWhenStartingAgain() {
    let process = get_process_for_code("usleep(100000);");
    process.run().unwrap();
    assert_eq!(Some(0), process.get_exit_code());
    process.start().unwrap();
    assert_eq!(None, process.get_exit_code());
    process.wait().unwrap();
    assert_eq!(Some(0), process.get_exit_code());
}

#[test]
fn testGetExitCode() {
    let process = get_process("echo foo");
    process.run().unwrap();
    assert_eq!(Some(0), process.get_exit_code());
}

#[test]
fn testStatus() {
    let process = get_process_for_code("usleep(100000);");
    assert!(!process.is_running());
    assert!(!process.is_started());
    assert!(!process.is_terminated());
    assert_eq!(Status::Ready, process.get_status());
    process.start().unwrap();
    assert!(process.is_running());
    assert!(process.is_started());
    assert!(!process.is_terminated());
    assert_eq!(Status::Started, process.get_status());
    process.wait().unwrap();
    assert!(!process.is_running());
    assert!(process.is_started());
    assert!(process.is_terminated());
    assert_eq!(Status::Terminated, process.get_status());
}

#[test]
fn testStop() {
    let process = get_process_for_code("sleep(31);");
    process.start().unwrap();
    assert!(process.is_running());
    process.stop(10.0, None);
    assert!(!process.is_running());
}

// Upstream skips it on Windows: "Broken pipe notices are specific to Unix-like platforms."
#[cfg(unix)]
#[test]
fn testStopDoesNotThrowAfterBrokenPipe() {
    let input = "*".repeat(CHUNK_SIZE * 32);
    let process = get_process_array_with(
        &[php_bin(), "-r", "exit(0);"],
        None,
        None,
        Some(Input::from(input)),
        Some(60.0),
    );

    process.run().unwrap();
    assert_eq!(Some(0), process.get_exit_code());

    process.stop(0.0, None);

    // __destruct() should not trigger a broken pipe notice
    drop(process);
}

#[test]
fn testIsSuccessful() {
    let process = get_process("echo foo");
    process.run().unwrap();
    assert!(process.is_successful());
}

#[test]
fn testIsSuccessfulOnlyAfterTerminated() {
    let process = get_process_for_code("usleep(100000);");
    process.start().unwrap();

    assert!(!process.is_successful());

    process.wait().unwrap();

    assert!(process.is_successful());
}

#[test]
fn testIsNotSuccessful() {
    let process = get_process_for_code("throw new \\Exception('BOUM');");
    process.run().unwrap();
    assert!(!process.is_successful());
}

// Upstream skips it on Windows: "Windows does not support POSIX signals"
#[cfg(unix)]
#[test]
fn testProcessIsNotSignaled() {
    let process = get_process("echo foo");
    process.run().unwrap();
    assert!(!process.has_been_signaled().unwrap());
}

// Upstream skips it on Windows: "Windows does not support POSIX signals"
#[cfg(unix)]
#[test]
fn testProcessWithoutTermSignal() {
    let process = get_process("echo foo");
    process.run().unwrap();
    assert_eq!(0, process.get_term_signal().unwrap());
}

// Upstream skips it on Windows: "Windows does not support POSIX signals"
#[cfg(unix)]
#[test]
fn testProcessIsSignaledIfStopped() {
    let process = get_process_for_code("sleep(32);");
    process.start().unwrap();
    process.stop(10.0, None);
    assert!(process.has_been_signaled().unwrap());
    assert_eq!(15, process.get_term_signal().unwrap()); // SIGTERM
}

/// `posix_kill($pid, $signal)`.
#[cfg(unix)]
fn posix_kill(pid: u32, signal: i64) {
    let status = std::process::Command::new("kill")
        .arg(format!("-{signal}"))
        .arg(pid.to_string())
        .status()
        .unwrap();
    assert!(status.success());
}

// Upstream skips it on Windows: "Function posix_kill is required."
#[cfg(unix)]
#[test]
fn testProcessThrowsExceptionWhenExternallySignaled() {
    let process = get_process_for_code("sleep(32.1);");
    process.start().unwrap();
    posix_kill(process.get_pid().unwrap(), 9); // SIGKILL

    assert_error(
        process.wait(),
        Class::ProcessSignaled,
        "The process has been signaled with signal \"9\".",
    );
}

#[test]
fn testRestart() {
    let process1 = get_process_for_code("echo getmypid();");
    process1.run().unwrap();
    let process2 = process1.restart(None, PhpArray::new()).unwrap();

    process2.wait().unwrap(); // wait for output

    // Ensure that both processed finished and the output is numeric
    assert!(!process1.is_running());
    assert!(!process2.is_running());
    assert!(process1.get_output().unwrap().parse::<u32>().is_ok());
    assert!(process2.get_output().unwrap().parse::<u32>().is_ok());

    // Ensure that restart returned a new process by check that the output
    // is different
    assert_ne!(
        process1.get_output().unwrap(),
        process2.get_output().unwrap()
    );
}

#[test]
fn testRunProcessWithTimeout() {
    let process = get_process_for_code("sleep(30);");
    process.set_timeout(Some(0.1)).unwrap();
    let start = microtime();
    let result = process.run();

    assert!(microtime() - start < 15.0);

    assert_error(
        result,
        Class::ProcessTimedOut,
        "exceeded the timeout of 0.1 seconds.",
    );
}

#[test]
fn testIterateOverProcessWithTimeout() {
    let process = get_process_for_code("sleep(30);");
    process.set_timeout(Some(0.1)).unwrap();
    let start = microtime();
    // the try block has start() too, which can take longer than the
    // timeout (cmd.exe on a busy Windows)
    let result = process.start().and_then(|()| {
        process
            .get_iterator(0)
            .try_for_each(|item| item.map(|_| ()))
    });

    assert!(microtime() - start < 15.0);

    assert_error(
        result,
        Class::ProcessTimedOut,
        "exceeded the timeout of 0.1 seconds.",
    );
}

#[test]
fn testCheckTimeoutOnNonStartedProcess() {
    let process = get_process("echo foo");
    assert!(process.check_timeout().is_ok());
}

#[test]
fn testCheckTimeoutOnTerminatedProcess() {
    let process = get_process("echo foo");
    process.run().unwrap();
    assert!(process.check_timeout().is_ok());
}

#[test]
fn testCheckTimeoutOnStartedProcess() {
    let process = get_process_for_code("sleep(33);");
    process.set_timeout(Some(0.1)).unwrap();

    // start() checks the timeout too: when starting takes longer than
    // 0.1 seconds (cmd.exe on a busy Windows), it throws the exception
    // the test expects, as it would in PHP.
    let result = process.start().and_then(|()| {
        let start = microtime();

        let result = (|| {
            while process.is_running() {
                process.check_timeout()?;
                usleep(100_000);
            }
            panic!("A ProcessTimedOutException should have been raised");
        })();

        assert!(microtime() - start < 15.0);

        result
    });

    assert_error::<()>(
        result,
        Class::ProcessTimedOut,
        "exceeded the timeout of 0.1 seconds.",
    );
}

#[test]
fn testIdleTimeout() {
    let process = get_process_for_code("sleep(34);");
    process.set_timeout(Some(60.0)).unwrap();
    process.set_idle_timeout(Some(0.1)).unwrap();

    let error = process
        .run()
        .expect_err("A timeout exception was expected.");
    assert_eq!(&Class::ProcessTimedOut, error.class());
    assert!(error.is_idle_timeout());
    assert!(!error.is_general_timeout());
    assert_eq!(Some(0.1), error.get_exceeded_timeout().unwrap());
}

#[test]
fn testIdleTimeoutNotExceededWhenOutputIsSent() {
    let process = get_process_for_code("while (true) {echo 'foo '; usleep(1000);}");
    process.start().unwrap();

    while !process.get_output().unwrap().contains("foo") {
        usleep(1000);
    }

    // the general timeout ends just after the idle one, so that only a stall that starts in between can exceed the latter
    let timeout = process.get_last_output_time().unwrap() - process.get_start_time().unwrap() + 1.1;
    process.set_timeout(Some(timeout)).unwrap();
    process.set_idle_timeout(Some(1.0)).unwrap();

    let error = process
        .wait()
        .expect_err("A timeout exception was expected.");
    assert_eq!(&Class::ProcessTimedOut, error.class());
    assert!(error.is_general_timeout(), "A general timeout is expected.");
    assert!(!error.is_idle_timeout(), "No idle timeout is expected.");
    assert_eq!(Some(timeout), error.get_exceeded_timeout().unwrap());
}

#[test]
fn testStartAfterATimeout() {
    let process = get_process_for_code("sleep(35);");
    process.set_timeout(Some(0.1)).unwrap();

    let result = process.run();
    assert!(!process.is_running());
    // when starting takes longer than the timeout (cmd.exe on a busy
    // Windows), start() throws the exception that upstream expects
    let result = match process.start() {
        Ok(()) => {
            assert!(process.is_running());
            process.stop(0.0, None);
            result.map(|_| ())
        }
        Err(error) => Err(error),
    };

    assert_error(
        result,
        Class::ProcessTimedOut,
        "exceeded the timeout of 0.1 seconds.",
    );
}

#[test]
fn testGetPid() {
    let process = get_process_for_code("sleep(36);");
    process.start().unwrap();
    assert!(process.get_pid().unwrap() > 0);
    process.stop(0.0, None);
}

#[test]
fn testGetPidIsNullBeforeStart() {
    let process = get_process("foo");
    assert_eq!(None, process.get_pid());
}

#[test]
fn testGetPidIsNullAfterRun() {
    let process = get_process("echo foo");
    process.run().unwrap();
    assert_eq!(None, process.get_pid());
}

// Upstream skips it on Windows: "RequiresPhpExtension pcntl (not on Windows)"
#[cfg(unix)]
#[test]
fn testSignal() {
    let script = format!("{}/SignalListener.php", tests_dir());
    let process = get_process_array(&[php_bin(), &script]);
    process.start().unwrap();

    while !process.get_output().unwrap().contains("Caught") {
        usleep(1000);
    }
    process.signal(10).unwrap(); // SIGUSR1
    process.wait().unwrap();

    assert_eq!("Caught SIGUSR1", process.get_output().unwrap());
}

// Upstream skips it on Windows: "RequiresPhpExtension pcntl (not on Windows)"
#[cfg(unix)]
#[test]
fn testExitCodeIsAvailableAfterSignal() {
    let process = get_process("sleep 4");
    process.start().unwrap();
    process.signal(9).unwrap(); // SIGKILL

    while process.is_running() {
        usleep(10000);
    }

    assert!(!process.is_running());
    assert!(process.has_been_signaled().unwrap());
    assert!(!process.is_successful());
    assert_eq!(Some(137), process.get_exit_code());
}

#[test]
fn testSignalProcessNotRunning() {
    let process = get_process("foo");

    assert_error(
        process.signal(1), // SIGHUP
        Class::Logic,
        "Cannot send signal on a non running process.",
    );
}

#[rstest]
#[case::get_output("getOutput")]
#[case::get_incremental_output("getIncrementalOutput")]
#[case::get_error_output("getErrorOutput")]
#[case::get_incremental_error_output("getIncrementalErrorOutput")]
#[case::wait("wait")]
fn testMethodsThatNeedARunningProcess(#[case] method: &str) {
    let process = get_process("foo");

    let result = match method {
        "getOutput" => process.get_output().map(|_| ()),
        "getIncrementalOutput" => process.get_incremental_output().map(|_| ()),
        "getErrorOutput" => process.get_error_output().map(|_| ()),
        "getIncrementalErrorOutput" => process.get_incremental_error_output().map(|_| ()),
        _ => process.wait().map(|_| ()),
    };
    assert_error(
        result,
        Class::Logic,
        &format!("Process must be started before calling \"{method}()\"."),
    );
}

#[rstest]
#[case::has_been_signaled("hasBeenSignaled")]
#[case::get_term_signal("getTermSignal")]
#[case::has_been_stopped("hasBeenStopped")]
#[case::get_stop_signal("getStopSignal")]
fn testMethodsThatNeedATerminatedProcess(#[case] method: &str) {
    let process = get_process_for_code("sleep(37);");
    process.start().unwrap();
    let result = match method {
        "hasBeenSignaled" => process.has_been_signaled().map(|_| ()),
        "getTermSignal" => process.get_term_signal().map(|_| ()),
        "hasBeenStopped" => process.has_been_stopped().map(|_| ()),
        _ => process.get_stop_signal().map(|_| ()),
    };
    process.stop(0.0, None);

    assert_error(
        result,
        Class::Logic,
        "Process must be terminated before calling",
    );
}

// Upstream skips it on Windows: "POSIX signals do not work on Windows"
#[cfg(unix)]
#[test]
fn testWrongSignal() {
    let process = get_process_for_code("sleep(38);");
    process.start().unwrap();
    let result = process.signal(-4);
    process.stop(0.0, None);

    assert_error(result, Class::Runtime, "");
}

#[test]
fn testDisableOutputDisablesTheOutput() {
    let p = get_process("foo");
    assert!(!p.is_output_disabled());
    p.disable_output().unwrap();
    assert!(p.is_output_disabled());
    p.enable_output().unwrap();
    assert!(!p.is_output_disabled());
}

/// Not upstream: a dropped process has ended before another one uses its
/// output files (`WindowsPipes`).
#[cfg(windows)]
#[test]
fn a_dropped_process_does_not_hold_the_output_files() {
    for _ in 0..10 {
        let dropped = get_process_for_code("sleep(39);");
        dropped.start().unwrap();
        drop(dropped);

        let process = get_process("echo foo");
        process.must_run().unwrap();
        assert_eq!("foo\r\n", process.get_output().unwrap());
    }
}

#[test]
fn testDisableOutputWhileRunningThrowsException() {
    let p = get_process_for_code("sleep(39);");
    p.start().unwrap();

    assert_error(
        p.disable_output(),
        Class::Runtime,
        "Disabling output while the process is running is not possible.",
    );
}

#[test]
fn testEnableOutputWhileRunningThrowsException() {
    let p = get_process_for_code("sleep(40);");
    p.disable_output().unwrap();
    p.start().unwrap();

    assert_error(
        p.enable_output(),
        Class::Runtime,
        "Enabling output while the process is running is not possible.",
    );
}

#[test]
fn testEnableOrDisableOutputAfterRunDoesNotThrowException() {
    let p = get_process("echo foo");
    p.disable_output().unwrap();
    p.run().unwrap();
    p.enable_output().unwrap();
    p.disable_output().unwrap();
    assert!(p.is_output_disabled());
}

#[test]
fn testDisableOutputWhileIdleTimeoutIsSet() {
    let process = get_process("foo");
    process.set_idle_timeout(Some(1.0)).unwrap();

    assert_error(
        process.disable_output(),
        Class::Logic,
        "Output cannot be disabled while an idle timeout is set.",
    );
}

#[test]
fn testSetIdleTimeoutWhileOutputIsDisabled() {
    let process = get_process("foo");
    process.disable_output().unwrap();

    assert_error(
        process.set_idle_timeout(Some(1.0)),
        Class::Logic,
        "timeout cannot be set while the output is disabled.",
    );
}

#[test]
fn testSetNullIdleTimeoutWhileOutputIsDisabled() {
    let process = get_process("foo");
    process.disable_output().unwrap();
    assert!(process.same(process.set_idle_timeout(None).unwrap()));
}

#[rstest]
#[case::get_output("getOutput")]
#[case::get_incremental_output("getIncrementalOutput")]
#[case::get_error_output("getErrorOutput")]
#[case::get_incremental_error_output("getIncrementalErrorOutput")]
fn testGetOutputWhileDisabled(#[case] fetch_method: &str) {
    let p = get_process_for_code("sleep(41);");
    p.disable_output().unwrap();
    p.start().unwrap();

    let result = match fetch_method {
        "getOutput" => p.get_output(),
        "getIncrementalOutput" => p.get_incremental_output(),
        "getErrorOutput" => p.get_error_output(),
        _ => p.get_incremental_error_output(),
    };
    assert_error(result, Class::Logic, "Output has been disabled.");
}

#[test]
fn testStopTerminatesProcessCleanly() {
    let process = get_process_for_code("echo 123; sleep(42);");
    let handle = process.clone();
    process
        .run_with(
            callback(move |_, _| {
                handle.stop(10.0, None);
                Ok(false)
            }),
            PhpArray::new(),
        )
        .unwrap();
    // A call to stop() is not expected to cause wait() to throw a
    // RuntimeException
}

#[test]
fn testKillSignalTerminatesProcessCleanly() {
    let process = get_process_for_code("echo 123; sleep(43);");
    let handle = process.clone();
    process
        .run_with(
            callback(move |_, _| {
                handle.signal(9)?; // SIGKILL
                Ok(false)
            }),
            PhpArray::new(),
        )
        .unwrap();
    // A call to signal() is not expected to cause wait() to throw a
    // RuntimeException
}

#[test]
fn testTermSignalTerminatesProcessCleanly() {
    let process = get_process_for_code("echo 123; sleep(44);");
    let handle = process.clone();
    process
        .run_with(
            callback(move |_, _| {
                handle.signal(15)?; // SIGTERM
                Ok(false)
            }),
            PhpArray::new(),
        )
        .unwrap();
    // A call to signal() is not expected to cause wait() to throw a
    // RuntimeException
}

#[rstest]
#[case::stdout("php://stdout", "getIncrementalOutput")]
#[case::stderr("php://stderr", "getIncrementalErrorOutput")]
fn testIncrementalOutputDoesNotRequireAnotherCall(#[case] stream: &str, #[case] method: &str) {
    let process = get_process_for_code_with(
        &format!(
            "$n = 0; while ($n < 3) {{ file_put_contents('{stream}', $n, 1); $n++; usleep(1000); }}"
        ),
        None,
        None,
        None,
        None,
    );
    process.start().unwrap();
    let mut result = String::new();
    let limit = microtime() + 30.0;
    let expected = "012";

    while result != expected && microtime() < limit {
        let output = if method == "getIncrementalOutput" {
            process.get_incremental_output()
        } else {
            process.get_incremental_error_output()
        };
        result.push_str(&output.unwrap());
    }

    assert_eq!(expected, result);
    process.stop(10.0, None);
}

#[test]
fn testIteratorInput() {
    let input = Input::generator(["ping", "pong"].into_iter().map(|s| Ok(Value::string(s))));

    let process = get_process_for_code_with(
        "stream_copy_to_stream(STDIN, STDOUT);",
        None,
        None,
        Some(input),
        Some(60.0),
    );
    process.run().unwrap();
    assert_eq!("pingpong", process.get_output().unwrap());
}

/// A stream that a PHP `current()` would open again on each call is opened
/// once by a Rust iterator: what is left to test is the partial writes.
#[test]
fn testIteratorStreamIsNotReopenedAfterPartialWrites() {
    let input = Input::iterator(
        std::iter::once_with(|| {
            let stream = fopen(b"php://memory", b"w+").unwrap().unwrap();
            fwrite(&stream, "12345678".repeat(262_144).as_bytes()).unwrap();
            rewind(&stream).unwrap();
            Ok(Value::Resource(stream))
        }),
        "ArrayIterator",
    );

    let process = get_process_for_code_with(
        "echo strlen(stream_get_contents(STDIN, 2097153));",
        None,
        None,
        Some(input),
        Some(60.0),
    );
    process.must_run().unwrap();

    assert_eq!("2097152", process.get_output().unwrap());
}

#[test]
fn testCheckingProcessStatusWhileReadingInputDoesNotSkipOrRepeatChunks() {
    let checked = shared::<Option<Process>>();
    let to_check = Arc::clone(&checked);
    let input = Input::iterator(
        ["a", "b", "c"].into_iter().map(move |value| {
            let process = to_check.lock().unwrap().take();
            if let Some(process) = process {
                process.is_running();
            }
            Ok(Value::string(value))
        }),
        "ArrayIterator",
    );
    let process = get_process_for_code_with(
        "stream_copy_to_stream(STDIN, STDOUT);",
        None,
        None,
        Some(input),
        Some(60.0),
    );
    *checked.lock().unwrap() = Some(process.clone());
    process.must_run().unwrap();

    assert_eq!("abc", process.get_output().unwrap());
}

/// PHP's stream filter that fails is a stream whose reads fail here.
#[test]
fn testInputReadFailureIsNotTreatedAsEndOfInput() {
    struct FailedRead;

    impl CustomStream for FailedRead {
        fn read(&mut self, _length: usize) -> std::result::Result<Option<Vec<u8>>, Thrown> {
            Ok(None)
        }

        fn write(&mut self, _data: &[u8]) -> std::result::Result<Option<i64>, Thrown> {
            Ok(None)
        }

        fn eof(&mut self) -> std::result::Result<bool, Thrown> {
            Ok(true)
        }

        fn tell(&mut self) -> Option<i64> {
            None
        }

        fn seek(&mut self, _offset: i64, _whence: i64) -> std::result::Result<i64, Thrown> {
            Ok(-1)
        }

        fn contents(
            &mut self,
            _length: Option<usize>,
        ) -> std::result::Result<Option<Vec<u8>>, Thrown> {
            Ok(None)
        }

        fn meta_data(&mut self) -> PhpArray {
            PhpArray::new()
        }
    }

    let stream = Resource::custom(FailedRead);

    let process = get_process_for_code_with(
        "stream_get_contents(STDIN);",
        None,
        None,
        Some(Input::from(stream)),
        Some(60.0),
    );
    assert_error(
        process.run(),
        Class::Runtime,
        "Failed to read the process input stream.",
    );
}

#[test]
fn testUnreadableInputDoesNotPreventRunningTheProcess() {
    let file = temporary_name("sf_process_");
    let stream = fopen(file.display().to_string().as_bytes(), b"w")
        .unwrap()
        .unwrap();

    let process = get_process_for_code_with(
        "echo \"done\";",
        None,
        None,
        Some(Input::from(stream.clone())),
        Some(60.0),
    );
    process.run().unwrap();
    fclose(&stream).unwrap();
    std::fs::remove_file(&file).unwrap();

    assert_eq!("done", process.get_output().unwrap());
}

#[test]
fn testIteratorInputDoesNotWaitForOutput() {
    let writes = shared::<Vec<f64>>();
    let recorded = Arc::clone(&writes);
    let input = Input::generator((0..20).map(move |_| {
        recorded.lock().unwrap().push(microtime());
        Ok(Value::string("x"))
    }));

    let process = get_process_for_code_with(
        "while (!feof(STDIN)) { fread(STDIN, 1024); }",
        None,
        None,
        Some(input),
        Some(60.0),
    );
    process.run().unwrap();

    let writes = writes.lock().unwrap();
    assert_eq!(20, writes.len());
    // 0.75 * Process::TIMEOUT_PRECISION
    let waits = writes.windows(2).filter(|w| w[1] - w[0] >= 0.15).count();
    assert!(waits < 4, "{writes:?}");
}

#[test]
fn testSimpleInputStream() {
    let input = InputStream::new();

    let process = get_process_for_code("echo 'ping'; echo fread(STDIN, 4); echo fread(STDIN, 4);");
    process.set_input(Some(Input::from(input.clone()))).unwrap();

    let stream = input;
    process
        .start_with(
            callback(move |_, data| {
                if data == b"ping" {
                    stream.write(Some(Input::from("pang")))?;
                } else if !stream.is_closed() {
                    stream.write(Some(Input::from("pong")))?;
                    stream.close();
                }
                Ok(false)
            }),
            PhpArray::new(),
        )
        .unwrap();

    process.wait().unwrap();
    assert_eq!("pingpangpong", process.get_output().unwrap());
}

#[test]
fn testInputStreamWithCallable() {
    let i = Arc::new(AtomicUsize::new(0));
    let stream = fopen(b"php://memory", b"w+").unwrap().unwrap();
    let counter = Arc::clone(&i);
    let next_stream = move || -> Option<Input> {
        if counter.load(Ordering::SeqCst) < 3 {
            rewind(&stream).unwrap();
            let n = counter.fetch_add(1, Ordering::SeqCst) + 1;
            fwrite(&stream, n.to_string().as_bytes()).unwrap();
            rewind(&stream).unwrap();

            return Some(Input::from(stream.clone()));
        }

        None
    };

    let input = InputStream::new();
    let first = next_stream();
    input.on_empty(Some(Box::new(move |_| Ok(next_stream()))));
    input.write(first).unwrap();

    let process = get_process_for_code("echo fread(STDIN, 3);");
    process.set_input(Some(Input::from(input.clone()))).unwrap();
    let stream = input;
    process
        .start_with(
            callback(move |_, _| {
                stream.close();
                Ok(false)
            }),
            PhpArray::new(),
        )
        .unwrap();

    process.wait().unwrap();
    assert_eq!("123", process.get_output().unwrap());
}

#[test]
fn testInputStreamWithGenerator() {
    let input = InputStream::new();
    input.on_empty(Some(Box::new(|input: &InputStream| {
        let input = input.clone();
        // yield 'pong'; $input->close();
        let generator =
            std::iter::once(Ok(Value::string("pong"))).chain(std::iter::from_fn(move || {
                input.close();
                None
            }));
        Ok(Some(Input::generator(generator)))
    })));

    let process = get_process_for_code("stream_copy_to_stream(STDIN, STDOUT);");
    process.set_input(Some(Input::from(input.clone()))).unwrap();
    process.start().unwrap();
    input.write(Some(Input::from("ping"))).unwrap();
    process.wait().unwrap();
    assert_eq!("pingpong", process.get_output().unwrap());
}

#[test]
fn testInputStreamClosedBeforeTheProcessStarts() {
    let input = InputStream::new();
    input.write(Some(Input::from("ping"))).unwrap();
    input.write(Some(Input::from("pong"))).unwrap();
    input.close();

    let process = get_process_for_code_with(
        "stream_copy_to_stream(STDIN, STDOUT);",
        None,
        None,
        Some(Input::from(input)),
        Some(10.0),
    );
    process.run().unwrap();

    assert_eq!("pingpong", process.get_output().unwrap());
}

#[test]
fn testInputStreamCanFeedAnotherProcess() {
    let input = InputStream::new();

    for data in ["ping", "pong"] {
        let process = get_process_for_code_with(
            "stream_copy_to_stream(STDIN, STDOUT);",
            None,
            None,
            Some(Input::from(input.clone())),
            Some(10.0),
        );
        process.start().unwrap();
        input.write(Some(Input::from(data))).unwrap();
        input.close();
        process.wait().unwrap();

        assert_eq!(data, process.get_output().unwrap());
    }
}

#[test]
fn testProcessExitsDuringInputCallback() {
    let input = InputStream::new();
    let process = get_process_for_code_with(
        "echo \"done\";",
        None,
        None,
        Some(Input::from(input.clone())),
        Some(60.0),
    );
    input.write(Some(Input::from("ping"))).unwrap();
    let running = process.clone();
    input.on_empty(Some(Box::new(move |_| {
        while running.is_running() {
            usleep(1000);
        }
        Ok(None)
    })));

    process.must_run().unwrap();

    assert_eq!("done", process.get_output().unwrap());
}

#[test]
fn testInputStreamOnEmpty() {
    let i = Arc::new(AtomicUsize::new(0));
    let input = InputStream::new();
    let counter = Arc::clone(&i);
    input.on_empty(Some(Box::new(move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
        Ok(None)
    })));

    let process = get_process_for_code("echo 123; echo fread(STDIN, 1); echo 456;");
    process.set_input(Some(Input::from(input.clone()))).unwrap();
    let stream = input;
    process
        .start_with(
            callback(move |_, data| {
                if data == b"123" {
                    stream.close();
                }
                Ok(false)
            }),
            PhpArray::new(),
        )
        .unwrap();
    process.wait().unwrap();

    assert_eq!(
        0,
        i.load(Ordering::SeqCst),
        "InputStream->onEmpty callback should be called only when the input *becomes* empty"
    );
    assert_eq!("123456", process.get_output().unwrap());
}

/// `provideOnEmptyResultsWithoutInput()`.
#[rstest]
#[case::empty_iterator(|| Some(Input::generator(Vec::new().into_iter())))]
#[case::empty_generator(|| Some(Input::generator(std::iter::empty())))]
#[case::empty_string(|| Some(Input::from("")))]
#[case::null(|| None)]
fn testTimeoutWhenInputStreamOnEmptyProvidesNoInput(#[case] on_empty: fn() -> Option<Input>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let input = InputStream::new();
    input.on_empty(Some(Box::new(move |_| {
        assert!(
            counter.fetch_add(1, Ordering::SeqCst) < 1000,
            "The onEmpty callback is called in a busy loop."
        );
        Ok(on_empty())
    })));
    input.write(Some(Input::from("ping"))).unwrap();

    let process = get_process_for_code("echo fread(STDIN, 4); fread(STDIN, 1);");
    process.set_input(Some(Input::from(input))).unwrap();
    process.start().unwrap();
    process.wait_until(Box::new(|_, _| Ok(true))).unwrap();
    // Don't count the time that the child took to start
    let timeout = microtime() - process.get_start_time().unwrap() + 0.5;
    process.set_timeout(Some(timeout)).unwrap();

    let error = process
        .wait()
        .expect_err("A ProcessTimedOutException should have been thrown.");
    assert_eq!(&Class::ProcessTimedOut, error.class());
    assert_eq!("ping", process.get_output().unwrap());
}

/// Output files are polled on Windows, so the size of a piece depends on the time between two polls.
#[test]
#[cfg(unix)]
fn testIteratorOutputComesInBoundedPiecesWhenWrittenFasterThanRead() {
    let process = get_process_for_code("echo str_repeat(\"*\", 8 << 20);");
    process.start().unwrap();

    let mut total = 0;
    let mut max = 0;
    for item in process.get_iterator(0) {
        let (_, data) = item.unwrap();
        total += data.len();
        max = max.max(data.len());
    }

    assert_eq!(8 << 20, total);
    // a piece stops growing once it reaches 1 MiB, the read that crosses that size can add up to one chunk
    assert!(max < (1 << 20) + CHUNK_SIZE, "{max}");
}

#[test]
fn testReadingBothOutputsDoesNotConsumeTheIterator() {
    let process = get_process_for_code("echo \"result\"; fwrite(STDERR, \"warning\");");
    process.run().unwrap();

    assert_eq!("result", process.get_output().unwrap());
    assert_eq!("warning", process.get_error_output().unwrap());
    let items = || -> Vec<_> { process.get_iterator(0).map(Result::unwrap).collect() };
    assert_eq!(
        vec![(OUT, b"result".to_vec()), (ERR, b"warning".to_vec())],
        items()
    );
    assert!(items().is_empty());
}

#[test]
fn testIteratorOutput() {
    let input = InputStream::new();

    let process = get_process_for_code(
        "fwrite(STDOUT, 123); fwrite(STDERR, 234); flush(); usleep(10000); fwrite(STDOUT, fread(STDIN, 3)); fwrite(STDERR, 456);",
    );
    process.set_input(Some(Input::from(input.clone()))).unwrap();
    process.start().unwrap();
    let mut output: Vec<(&str, String)> = Vec::new();

    if let Some(item) = process.get_iterator(0).next() {
        let (kind, data) = item.unwrap();
        output.push((kind, String::from_utf8_lossy(&data).into_owned()));
    }
    assert_eq!(1, output.len());

    input.write_value(&Value::Int(345)).unwrap();

    for item in process.get_iterator(0) {
        let (kind, data) = item.unwrap();
        output.push((kind, String::from_utf8_lossy(&data).into_owned()));
    }

    assert_eq!("", process.get_output().unwrap());
    assert!(!process.is_running());

    let expected_output = vec![
        (OUT, "123".to_owned()),
        (ERR, "234".to_owned()),
        (OUT, "345".to_owned()),
        (ERR, "456".to_owned()),
    ];
    assert_eq!(expected_output, output);
}

#[test]
fn testNonBlockingNorClearingIteratorOutput() {
    let input = InputStream::new();

    let process = get_process_for_code("fwrite(STDOUT, fread(STDIN, 3));");
    process.set_input(Some(Input::from(input.clone()))).unwrap();
    process.start().unwrap();
    let mut output: Vec<(&str, String)> = Vec::new();

    if let Some(item) = process
        .get_iterator(ITER_NON_BLOCKING | ITER_KEEP_OUTPUT)
        .next()
    {
        let (kind, data) = item.unwrap();
        output.push((kind, String::from_utf8_lossy(&data).into_owned()));
    }
    let expected_output = vec![(OUT, String::new())];
    assert_eq!(expected_output, output);

    input.write_value(&Value::Int(123)).unwrap();

    for item in process.get_iterator(ITER_NON_BLOCKING | ITER_KEEP_OUTPUT) {
        let (kind, data) = item.unwrap();
        if !data.is_empty() {
            output.push((kind, String::from_utf8_lossy(&data).into_owned()));
        }
    }

    assert_eq!("123", process.get_output().unwrap());
    assert!(!process.is_running());

    let expected_output = vec![(OUT, String::new()), (OUT, "123".to_owned())];
    assert_eq!(expected_output, output);
}

#[test]
fn testChainedProcesses() {
    let p1 = get_process_for_code("fwrite(STDERR, 123); fwrite(STDOUT, 456);");
    let p2 = get_process_for_code("stream_copy_to_stream(STDIN, STDOUT);");
    p2.set_input(Some(Input::from(p1.clone()))).unwrap();

    p1.start().unwrap();
    p2.run().unwrap();

    assert_eq!("123", p1.get_error_output().unwrap());
    assert_eq!("", p1.get_output().unwrap());
    assert_eq!("", p2.get_error_output().unwrap());
    assert_eq!("456", p2.get_output().unwrap());
}

#[test]
fn testSetBadEnv() {
    let process = get_process("echo hello");
    process.set_env(env([("bad%%", "123")]));

    process.run().unwrap();

    assert_eq!(format!("hello{PHP_EOL}"), process.get_output().unwrap());
    assert_eq!("", process.get_error_output().unwrap());
}

#[test]
fn testEnvBackupDoesNotDeleteExistingVars() {
    put_php_in_path();
    php2rs_rustfony_process::env::putenv("existing_var", Some("foo"));
    php2rs_rustfony_process::env::set_env("existing_var", Some(Value::string("foo")));
    let process = get_process("php -r \"echo getenv('new_test_var');\"");
    process.set_env(env([("existing_var", "bar"), ("new_test_var", "foo")]));

    process.run().unwrap();

    assert_eq!("foo", process.get_output().unwrap());
    assert_eq!(
        Some(b"foo".to_vec()),
        php2rs_rustfony_process::env::getenv("existing_var")
    );
    assert_eq!(None, php2rs_rustfony_process::env::getenv("new_test_var"));

    php2rs_rustfony_process::env::putenv("existing_var", None);
    php2rs_rustfony_process::env::set_env("existing_var", None);
}

#[test]
fn testEnvIsInherited() {
    let process = get_process_for_code_with(
        "echo serialize($_SERVER);",
        None,
        Some(env([("BAR", "BAZ"), ("EMPTY", "")])),
        None,
        Some(60.0),
    );

    php2rs_rustfony_process::env::putenv("FOO", Some("BAR"));
    php2rs_rustfony_process::env::set_env("FOO", Some(Value::string("BAR")));

    process.run().unwrap();

    let output = process.get_output_bytes().unwrap();
    let Some(Value::Array(server)) = php2rs_compatibility_tools::value::serialize::unserialize(
        &output,
        &php2rs_compatibility_tools::value::serialize::Classes::default(),
        &php2rs_compatibility_tools::value::constants::Registry::default(),
    ) else {
        panic!("unserialize() failed: {}", String::from_utf8_lossy(&output));
    };
    let mut env = Vec::new();
    for key in ["BAR", "EMPTY", "FOO"] {
        let value = server
            .get(&php2rs_compatibility_tools::value::Key::from(key))
            .and_then(Value::to_php_string);
        env.push((key, value.map(|v| v.to_string_lossy().into_owned())));
    }

    assert_eq!(
        vec![
            ("BAR", Some("BAZ".to_owned())),
            ("EMPTY", Some(String::new())),
            ("FOO", Some("BAR".to_owned())),
        ],
        env
    );

    php2rs_rustfony_process::env::putenv("FOO", None);
    php2rs_rustfony_process::env::set_env("FOO", None);
}

/// `var_export($value, true)` for a string or `false`.
fn var_export(value: Option<&str>) -> String {
    match value {
        None => "false".to_owned(),
        Some(text) => format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'")),
    }
}

#[rstest]
#[case::inherited_as_is(None, env([]), Some("FOO,BAR,BAZ"))]
#[case::var_passed_to_the_constructor(Some(env([("FOO", "explicit")])), env([]), Some("BAR,BAZ"))]
#[case::var_passed_to_start(None, env([("BAR", "explicit")]), Some("FOO,BAZ"))]
#[case::var_removed_explicitly(Some(env_values([("BAZ", Value::Bool(false))])), env([]), Some("FOO,BAR"))]
#[case::unrelated_var(Some(env([("QUX", "explicit")])), env([]), Some("FOO,BAR,BAZ"))]
#[case::all_vars_passed(Some(env([("FOO", "a"), ("BAR", "b"), ("BAZ", "c")])), env([]), Some(""))]
#[case::symfony_dotenv_vars_passed_explicitly(
    Some(env([("FOO", "explicit"), ("SYMFONY_DOTENV_VARS", "FOO")])),
    env([]),
    Some("FOO")
)]
#[case::symfony_dotenv_vars_removed_explicitly(
    Some(env_values([("SYMFONY_DOTENV_VARS", Value::Bool(false))])),
    env([]),
    None
)]
fn testSymfonyDotenvVarsDoesNotListExplicitlyPassedVars(
    #[case] constructor_env: Option<PhpArray>,
    #[case] start_env: PhpArray,
    #[case] expected: Option<&str>,
) {
    php2rs_rustfony_process::env::putenv("SYMFONY_DOTENV_VARS", Some("FOO,BAR,BAZ"));
    php2rs_rustfony_process::env::set_env(
        "SYMFONY_DOTENV_VARS",
        Some(Value::string("FOO,BAR,BAZ")),
    );

    let process = get_process_for_code_with(
        "echo var_export(getenv(\"SYMFONY_DOTENV_VARS\"), true);",
        None,
        constructor_env,
        None,
        Some(60.0),
    );
    process.start_with(None, start_env).unwrap();
    process.wait().unwrap();

    assert!(
        process.is_successful(),
        "{}",
        process.get_error_output().unwrap()
    );
    assert_eq!(var_export(expected), process.get_output().unwrap());

    php2rs_rustfony_process::env::putenv("SYMFONY_DOTENV_VARS", None);
    php2rs_rustfony_process::env::set_env("SYMFONY_DOTENV_VARS", None);
}

#[test]
fn testGetCommandLine() {
    let p = Process::new(["/usr/bin/php"]);

    let expected = if cfg!(windows) {
        "/usr/bin/php"
    } else {
        "'/usr/bin/php'"
    };
    assert_eq!(expected, p.get_command_line());

    let p = Process::new(["cd", "/d"]);

    let expected = if cfg!(windows) { "cd /d" } else { "'cd' '/d'" };
    assert_eq!(expected, p.get_command_line());
}

/// `provideEscapeArgument()`: `null`, `1` and `1.1` are passed as PHP's
/// `strval()` gives them.
#[rstest]
#[case::percent("a\"b%c%")]
#[case::caret("a\"b^c^")]
#[case::newline_quote("a\nb'c")]
#[case::caret_space("a^b c!")]
#[case::tab("a!b\tc")]
#[case::backslashes("a\\\\\"\\\"")]
#[case::accents("éÉèÈàÀöä")]
#[case::null("")]
#[case::int("1")]
#[case::float("1.1")]
fn testEscapeArgument(#[case] arg: &str) {
    let p = Process::new([php_bin(), "-r", "echo $argv[1];", arg]);
    let exit_code = p.run().unwrap();

    let error_output = p.get_error_output().unwrap();
    assert_eq!(
        arg,
        p.get_output().unwrap(),
        "exit code {exit_code}, error output {error_output:?}"
    );
}

#[test]
fn testRawCommandLine() {
    let p = Process::from_shell_commandline(format!(
        "\"{}\" -r {} \"a\" \"\" \"b\"",
        php_bin(),
        // escapeshellarg()
        if cfg!(windows) {
            "\"print_r($argv);\""
        } else {
            "'print_r($argv);'"
        }
    ));
    p.run().unwrap();

    let expected = "Array\n(\n    [0] => -\n    [1] => a\n    [2] => \n    [3] => b\n)\n";
    assert_eq!(
        expected,
        p.get_output().unwrap().replace("Standard input code", "-")
    );
}

#[cfg(windows)]
#[test]
fn testTTYInWindowsEnvironment() {
    let process = get_process("echo \"foo\" >> /dev/null");
    process.set_tty(false).unwrap();
    assert_error(
        process.set_tty(true).map(|_| ()),
        Class::Runtime,
        "TTY mode is not supported on Windows platform.",
    );
}

#[cfg(windows)]
#[test]
fn testMsysEscapingOnWindows() {
    std::fs::write("=foo.txt", "This is a test file.").unwrap();
    let cwd = std::env::current_dir().unwrap().display().to_string();
    let drive = &cwd[..2];

    let p = get_process_array(&["type", &format!("{drive}=foo.txt")]);
    let result = p.must_run();
    let _ = std::fs::remove_file("=foo.txt");
    result.unwrap();
    assert_eq!("This is a test file.", p.get_output().unwrap());

    assert_eq!(format!("type \"{drive}=foo.txt\""), p.get_command_line());
}

/// Upstream expects `C:\Windows\system32\where.EXE`: `PATH` and
/// `PATHEXT` give the case, so it is compared without case here.
#[cfg(windows)]
#[test]
fn testPathResolutionOnWindows() {
    let process = get_process_array(&["where"]);

    assert_eq!(
        "c:\\windows\\system32\\where.exe",
        process.get_command_line().to_lowercase()
    );
}

#[test]
fn testPreparedCommand() {
    let p = Process::from_shell_commandline("echo \"${:abc}\"DEF");
    p.run_with(None, env([("abc", "ABC")])).unwrap();

    assert_eq!("ABCDEF", p.get_output().unwrap().trim_end());
}

#[test]
fn testPreparedCommandMulti() {
    let p = Process::from_shell_commandline("echo \"${:abc}\"\"${:def}\"");
    p.run_with(None, env([("abc", "ABC"), ("def", "DEF")]))
        .unwrap();

    assert_eq!("ABCDEF", p.get_output().unwrap().trim_end());
}

#[test]
fn testPreparedCommandWithQuoteInIt() {
    put_php_in_path();
    let p = Process::from_shell_commandline("php -r \"${:code}\" \"${:def}\"");
    p.run_with(None, env([("code", "echo $argv[1];"), ("def", "\"DEF\"")]))
        .unwrap();

    assert_eq!("\"DEF\"", p.get_output().unwrap().trim_end());
}

#[test]
fn testPreparedCommandWithMissingValue() {
    let p = Process::from_shell_commandline("echo \"${:abc}\"");

    assert_error(
        p.run_with(None, env([("bcd", "BCD")])),
        Class::InvalidArgument,
        "Command line is missing a value for parameter \"abc\": echo \"${:abc}\"",
    );
}

#[test]
fn testPreparedCommandWithNoValues() {
    let p = Process::from_shell_commandline("echo \"${:abc}\"");

    assert_error(
        p.run_with(None, env([])),
        Class::InvalidArgument,
        "Command line is missing a value for parameter \"abc\": echo \"${:abc}\"",
    );
}

#[test]
fn testEnvArgument() {
    let cmd = if cfg!(windows) {
        "echo !FOO! !BAR! !BAZ!"
    } else {
        "echo $FOO $BAR $BAZ"
    };
    let p = Process::from_shell_commandline(cmd);
    assert!(p.get_env().is_empty());

    let environment = env([("FOO", "Foo"), ("BAR", "Bar")]);
    let p = Process::from_shell_commandline_with(
        cmd,
        None,
        Some(environment.clone()),
        None,
        Some(60.0),
    )
    .unwrap();
    p.run_with(None, env([("BAR", "baR"), ("BAZ", "baZ")]))
        .unwrap();

    assert_eq!("Foo baR baZ", p.get_output().unwrap().trim_end());
    assert_eq!(environment, p.get_env());
}

#[test]
fn testEnvNonScalarValuesAreIgnored() {
    php2rs_rustfony_process::env::set_env(
        "BAD_ARRAY_ENV",
        Some(Value::Array(PhpArray::list([
            Value::string("foo"),
            Value::string("bar"),
        ]))),
    );
    php2rs_rustfony_process::env::set_env(
        "BAD_OBJECT_ENV",
        Some(Value::new_object(
            php2rs_compatibility_tools::value::object::StdClass::default(),
        )),
    );

    let process = get_process_for_code("echo \"OK\";");
    process.must_run().unwrap();

    assert_eq!("OK", process.get_output().unwrap());

    php2rs_rustfony_process::env::set_env("BAD_ARRAY_ENV", None);
    php2rs_rustfony_process::env::set_env("BAD_OBJECT_ENV", None);
}

#[test]
fn testEnvVarNamesCastToString() {
    let process = get_process("echo hello");
    let mut environment = PhpArray::new();
    environment.insert(
        php2rs_compatibility_tools::value::Key::Int(123),
        Value::string("value"),
    );
    process.set_env(environment);

    process.run().unwrap();

    assert_eq!(format!("hello{PHP_EOL}"), process.get_output().unwrap());
}

#[test]
fn testEnvVarNamesWithEqualsSigns() {
    let process = get_process("echo hello");
    process.set_env(env([("VAR=NAME", "value")]));

    process.run().unwrap();

    assert_eq!(format!("hello{PHP_EOL}"), process.get_output().unwrap());
}

#[test]
fn testEnvVarNamesWithNullBytes() {
    let process = get_process("echo hello");
    process.set_env(env([("VAR\0NAME", "value")]));

    process.run().unwrap();

    assert_eq!(format!("hello{PHP_EOL}"), process.get_output().unwrap());
}

#[test]
fn testEnvVarNamesEmpty() {
    let process = get_process("echo hello");
    process.set_env(env([("", "value")]));

    process.run().unwrap();

    assert_eq!(format!("hello{PHP_EOL}"), process.get_output().unwrap());
}

#[test]
fn testWaitStoppedDeadProcess() {
    let process = get_process(&format!(
        "{} {}/ErrorProcessInitiator.php -e {}",
        php_bin(),
        tests_dir(),
        php_bin()
    ));
    process.start().unwrap();
    process.set_timeout(Some(20.0)).unwrap();
    process.wait().unwrap();
    assert!(!process.is_running());

    assert_eq!(Some(0), process.get_exit_code());
}

#[test]
fn testEnvCaseInsensitiveOnWindows() {
    let p = get_process_for_code_with(
        "print_r([$_SERVER['PATH'] ?? 1, $_SERVER['Path'] ?? 2]);",
        None,
        Some(env([("PATH", "bar/baz")])),
        None,
        Some(60.0),
    );
    p.run_with(None, env([("Path", "foo/bar")])).unwrap();

    let output = p.get_output().unwrap();
    let collapsed = output.split_whitespace().collect::<Vec<_>>().join(" ");
    if cfg!(windows) {
        assert_eq!("Array ( [0] => 1 [1] => foo/bar )", collapsed);
    } else {
        assert_eq!("Array ( [0] => bar/baz [1] => foo/bar )", collapsed);
    }
}

#[test]
fn testMultipleCallsToProcGetStatus() {
    let process = get_process("echo foo");
    let handle = process.clone();
    process
        .start_with(
            callback(move |_, _| Ok(handle.is_running())),
            PhpArray::new(),
        )
        .unwrap();
    while process.is_running() {
        usleep(1000);
    }
    assert_eq!(Some(0), process.get_exit_code());
}

#[test]
fn testFailingProcessWithMultipleCallsToProcGetStatus() {
    let process = get_process("exit 123");
    let handle = process.clone();
    process
        .start_with(
            callback(move |_, _| Ok(handle.is_running())),
            PhpArray::new(),
        )
        .unwrap();
    while process.is_running() {
        usleep(1000);
    }
    assert_eq!(Some(123), process.get_exit_code());
}

#[test]
fn testLongRunningProcessWithMultipleCallsToProcGetStatus() {
    put_php_in_path();
    let process = get_process("sleep 1 && echo \"done\" && php -r \"exit(0);\"");
    let handle = process.clone();
    process
        .start_with(
            callback(move |_, _| Ok(handle.is_running())),
            PhpArray::new(),
        )
        .unwrap();
    while process.is_running() {
        usleep(1000);
    }
    assert_eq!(Some(0), process.get_exit_code());
}

#[test]
fn testLongRunningProcessWithMultipleCallsToProcGetStatusError() {
    put_php_in_path();
    let process = get_process("sleep 1 && echo \"failure\" && php -r \"exit(123);\"");
    let handle = process.clone();
    process
        .start_with(
            callback(move |_, _| Ok(handle.is_running())),
            PhpArray::new(),
        )
        .unwrap();
    while process.is_running() {
        usleep(1000);
    }
    assert_eq!(Some(123), process.get_exit_code());
}

#[test]
fn testNotTerminableInputPipe() {
    let process = get_process("echo foo");
    process
        .set_input(Some(Input::reader(std::io::stdin())))
        .unwrap();
    process.start().unwrap();
    process.set_timeout(Some(2.0)).unwrap();
    process.wait().unwrap();
    assert!(!process.is_running());
}

// Upstream skips it on Windows: "pnctl extension is required."
#[cfg(unix)]
#[test]
fn testIgnoringSignal() {
    let process = get_process_array(&["sleep", "10"]);
    process.set_ignored_signals(vec![15]).unwrap(); // SIGTERM

    process.start().unwrap();
    process.stop(0.2, None);

    assert_ne!(15, process.get_term_signal().unwrap());
}

// This test ensure that the previous test is reliable, in case of the
// sleep command ignoring the SIGTERM signal
// Upstream skips it on Windows: "pnctl extension is required."
#[cfg(unix)]
#[test]
fn testNotIgnoringSignal() {
    let process = get_process_array(&["sleep", "10"]);

    process.start().unwrap();
    process.stop(0.2, None);

    assert_eq!(15, process.get_term_signal().unwrap()); // SIGTERM
}

#[cfg(unix)]
#[test]
fn testWaitDoesNotThrowWhenTheProcessDiesFromAnEarlierSignal() {
    const SIGUSR1: i64 = 10;
    const SIGUSR2: i64 = 12;

    let input = InputStream::new();
    let process = get_process_for_code(
        "pcntl_sigprocmask(SIG_BLOCK, [SIGUSR2]); pcntl_signal(SIGUSR1, SIG_IGN); echo \"ready\"; fgets(STDIN); pcntl_sigprocmask(SIG_UNBLOCK, [SIGUSR2]); sleep(34);",
    );
    process.set_input(Some(Input::from(input.clone()))).unwrap();
    process.start().unwrap();
    process
        .wait_until(Box::new(|_, output| {
            Ok(String::from_utf8_lossy(output).contains("ready"))
        }))
        .unwrap();

    process.signal(SIGUSR2).unwrap();
    process.signal(SIGUSR1).unwrap();
    input.write(Some(Input::from("\n"))).unwrap();
    process.wait().unwrap();

    assert_eq!(SIGUSR2, process.get_term_signal().unwrap());
}

/// The port reads the pipes with `poll()`, which has no limit like
/// `FD_SETSIZE`.
#[cfg(target_os = "linux")]
#[test]
fn testPipesWithHighFileDescriptors() {
    let limits = std::fs::read_to_string("/proc/self/limits").unwrap();
    let open_files = limits
        .lines()
        .find_map(|line| line.strip_prefix("Max open files"))
        .and_then(|line| line.split_whitespace().next()?.parse().ok());
    if open_files.is_some_and(|limit: u64| limit < 4096) {
        // markTestSkipped('The open file limit is too low to allocate high file descriptors.')
        return;
    }
    let _files: Vec<_> = (0..1024)
        .map(|_| std::fs::File::open("/dev/null").unwrap())
        .collect();

    let input = "hello".repeat(30000);
    let process = Process::with(
        [
            php_bin(),
            "-r",
            "stream_copy_to_stream(STDIN, STDOUT); fwrite(STDERR, str_repeat(\"e\", 131072));",
        ],
        None,
        None,
        Some(Input::from(input.as_str())),
        Some(3.0),
    )
    .unwrap();

    assert_eq!(0, process.run().unwrap());
    assert_eq!(input, process.get_output().unwrap());
    assert_eq!("e".repeat(131_072), process.get_error_output().unwrap());
}

#[test]
fn testDestructUnstartedProcessWithCreateNewConsole() {
    let process = Process::new([php_bin(), "-r", "echo \"ok\";"]);
    process
        .set_options(&env_values([("create_new_console", Value::Bool(true))]))
        .unwrap();
    drop(process);
}
