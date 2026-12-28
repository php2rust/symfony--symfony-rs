//! `Tests/httprecorder.phpt` runs PHPUnit with `SymfonyExtension` on three
//! fixture test cases and compares its output. Here the
//! [`RecorderSubscriber`] gets the same tests and attributes, and the
//! warnings are compared.
//!
//! Upstream: symfony/phpunit-bridge Tests/Fixtures/httprecorder/tests/HttpRecorded.php Tests/Fixtures/httprecorder/tests/RecordMode.php Tests/Fixtures/httprecorder/tests/RecordsDirectory.php

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, json};
use php2rs_rustfony_phpunit_bridge::attribute::UseRecord;
use php2rs_rustfony_phpunit_bridge::extension::{RecorderSubscriber, TestMethod};
use php2rs_rustfony_phpunit_bridge::http_recorder::HttpRecorder;
use symfony_http_client::{
    Exception, HttpClientInterface, MockHttpClient, MockResponse, RecorderHttpClient, Response,
    ResponseFactory, ResponseStream, Result,
};

const NAMESPACE: &str = "Symfony\\Bridge\\PhpUnit\\Tests\\Fixtures\\httprecorder\\tests";

/// `Tests/Fixtures/httprecorder/$path`.
fn fixture(path: &str) -> Vec<u8> {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/Fixtures/httprecorder");
    php2rs_compatibility_tools::value::path::from_path(&directory.join(path))
}

/// The run of a test case, with the warnings that PHPUnit shows.
struct Runner {
    subscriber: RecorderSubscriber,
    warnings: Arc<Mutex<Vec<String>>>,
    class: &'static str,
}

impl Runner {
    fn new(class: &'static str, directory: Option<Vec<u8>>, recorder: &str) -> Self {
        let warnings: Arc<Mutex<Vec<String>>> = Arc::default();
        let sink = Arc::clone(&warnings);
        let subscriber = RecorderSubscriber::new(directory, recorder, move |warning| {
            sink.lock()
                .unwrap()
                .push(String::from_utf8_lossy(warning).into_owned());
        });
        Self {
            subscriber,
            warnings,
            class,
        }
    }

    /// Runs a test with its attributes.
    fn run(
        &mut self,
        method: &str,
        data_set_name: Option<&str>,
        attributes: &[UseRecord],
        test: impl FnOnce(),
    ) {
        let method = TestMethod {
            class_name: format!("{NAMESPACE}\\{}", self.class),
            method_name: method.to_owned(),
            file: fixture(&format!("tests/{}.php", self.class)),
            data_set_name: data_set_name.map(|name| name.as_bytes().to_vec()),
        };
        self.subscriber.notify(&method, attributes);
        test();
    }

    /// `ExecutionFinished`: the warnings of the run.
    fn finish(mut self) -> Vec<String> {
        self.subscriber.report_misses();
        std::mem::take(&mut *self.warnings.lock().unwrap())
    }
}

/// `new MockHttpClient(static fn () => throw new \LogicException(...))`.
struct NoNetwork;

impl HttpClientInterface for NoNetwork {
    fn request(&self, _method: &str, _url: &[u8], _options: PhpArray) -> Result<Response> {
        Err(Exception::other(
            "LogicException",
            "The network must not be reached.",
        ))
    }

    fn stream(&self, _responses: Vec<Response>, _timeout: Option<f64>) -> ResponseStream {
        unreachable!("no response was made")
    }

    fn with_options(&self, _options: PhpArray) -> Result<Self> {
        Ok(Self)
    }
}

fn get<C: HttpClientInterface + 'static>(client: C, url: &str) -> Result<String> {
    let client =
        RecorderHttpClient::new(client, Some(Arc::new(HttpRecorder)), None, PhpArray::new())?;
    let response = client.request("GET", url.as_bytes(), PhpArray::new())?;
    Ok(response.get_content(true)?.to_string())
}

/// `$this->request()`.
fn request() -> String {
    get(NoNetwork, "https://example.com/").unwrap()
}

fn recorded(recorder: &str) -> Runner {
    Runner::new("HttpRecorded", None, recorder)
}

/// The attribute of the class `HttpRecorded`.
fn shared() -> UseRecord {
    UseRecord::new("../records/shared.har")
}

#[test]
fn testClassLevelRecord() {
    let mut runner = recorded("");

    runner.run("testClassLevelRecord", None, &[shared()], || {
        assert_eq!("shared", request());
    });

    assert_eq!(Vec::<String>::new(), runner.finish());
}

#[test]
fn testMethodLevelRecord() {
    let mut runner = recorded("");

    let attributes = [shared(), UseRecord::default()];
    runner.run("testMethodLevelRecord", None, &attributes, || {
        assert_eq!("method", request());
    });

    assert_eq!(Vec::<String>::new(), runner.finish());
}

#[test]
fn testCursorSurvivesTheClientBeingRecreated() {
    let mut runner = recorded("");

    let test = "testCursorSurvivesTheClientBeingRecreated";
    runner.run(test, None, &[shared()], || {
        assert_eq!("shared", request());
        assert_eq!("shared again", request());
    });

    assert_eq!(Vec::<String>::new(), runner.finish());
}

#[test]
fn testDataSet() {
    let mut runner = recorded("");

    let attributes = [shared(), UseRecord::default()];
    runner.run("testDataSet", Some("first"), &attributes, || {
        assert_eq!("first data set", request());
    });

    assert_eq!(Vec::<String>::new(), runner.finish());
}

#[test]
fn testMissIsReportedEvenWhenCaught() {
    let mut runner = recorded("");

    let test = "testMissIsReportedEvenWhenCaught";
    runner.run(test, None, &[shared()], || {
        let url = "https://example.com/missing?access_token=s3cr3t";
        let error = get(NoNetwork, url).unwrap_err();
        assert!(
            error.is_a("Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface")
        );
    });

    assert_eq!(
        vec![
            "No recorded response for GET https://example.com/missing?access_token=%5BREDACTED%5D in \"Symfony\\Bridge\\PhpUnit\\Tests\\Fixtures\\httprecorder\\tests\\HttpRecorded::testMissIsReportedEvenWhenCaught\": run the test with SYMFONY_HTTP_RECORDER=missing to record it."
        ],
        runner.finish()
    );
}

/// The second run of the `.phpt` file.
#[test]
fn an_invalid_recorder_mode_replays_with_a_warning() {
    let mut runner = recorded("nope");

    runner.run("testClassLevelRecord", None, &[shared()], || {
        assert_eq!("shared", request());
    });

    assert_eq!(
        vec![
            "Invalid value \"nope\" for the SYMFONY_HTTP_RECORDER env var, expected one of \"replay\", \"record\", \"missing\", \"passthrough\": HTTP calls are replayed."
        ],
        runner.finish()
    );
}

/// The third run, with `http-recorder-directory` set to `records`.
#[test]
fn testRelativePathsStartFromTheRecordsDirectory() {
    let mut runner = Runner::new("RecordsDirectory", Some(fixture("records")), "");

    let test = "testRelativePathsStartFromTheRecordsDirectory";
    runner.run(test, None, &[UseRecord::new("shared.har")], || {
        assert_eq!("shared", request());
    });

    assert_eq!(Vec::<String>::new(), runner.finish());
}

/// The directory `Fixtures/httprecorder/var`, removed at the end.
struct Var(PathBuf);

impl Var {
    fn new(name: &str) -> Self {
        let name = format!("httprecorder_{name}_{}", std::process::id());
        let directory = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&directory).unwrap();
        Self(directory)
    }

    /// `#[UseRecord('../var/$file')]`.
    fn record(&self, file: &str) -> UseRecord {
        UseRecord::new(php2rs_compatibility_tools::value::path::from_path(
            &self.0.join(file),
        ))
    }

    fn read(&self, file: &str) -> Vec<u8> {
        std::fs::read(self.0.join(file)).unwrap()
    }
}

impl Drop for Var {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A skipped test does not change its file in record mode.
#[test]
fn testSkipped() {
    let var = Var::new("skipped");
    std::fs::write(var.0.join("skipped.har"), "kept").unwrap();
    let mut runner = Runner::new("RecordMode", None, "record");

    runner.run("testSkipped", None, &[var.record("skipped.har")], || {});

    assert_eq!(Vec::<String>::new(), runner.finish());
    assert_eq!(b"kept".to_vec(), var.read("skipped.har"));
}

/// `$value[$key]`.
fn at<'v>(value: &'v Value, key: &str) -> &'v Value {
    value.as_array().unwrap().get(&key.into()).unwrap()
}

#[test]
fn testRecorded() {
    let var = Var::new("recorded");
    let mut runner = Runner::new("RecordMode", None, "record");

    runner.run("testRecorded", None, &[var.record("recorded.har")], || {
        let live = ResponseFactory::response(MockResponse::new("live", PhpArray::new()));
        let client = MockHttpClient::with_factory(live);
        assert_eq!("live", get(client, "https://example.com/").unwrap());
    });

    assert_eq!(Vec::<String>::new(), runner.finish());
    let har = json::decode_assoc(&var.read("recorded.har"), 512, false).unwrap();
    let entries = at(at(&har, "log"), "entries").as_array().unwrap();
    let content = at(at(entries.first().unwrap().1, "response"), "content");
    assert_eq!(&Value::from("live"), at(content, "text"));
}
