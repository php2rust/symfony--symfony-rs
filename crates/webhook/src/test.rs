//! `Test\AbstractRequestParserTestCase`, for the tests of request parsers
//! (the mailer and notifier bridges): the request it parses and the
//! fixtures it reads; and `Test\RequestFactory`.
//!
//! Upstream: symfony/webhook Test/AbstractRequestParserTestCase.php

mod request_factory;

use std::path::{Path, PathBuf};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_http_foundation::request::{Create, Request};

pub use self::request_factory::RequestFactory;
use crate::client::{Parsed, RequestParserInterface};
use crate::exception::Result;

/// `abstract class AbstractRequestParserTestCase`.
pub trait AbstractRequestParserTestCase {
    /// `createRequestParser()`.
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface>;

    /// `getSecret()`.
    fn get_secret(&self) -> String {
        String::new()
    }

    /// `createRequest($payload)`: a JSON `POST` to `/`.
    ///
    /// # Errors
    ///
    /// What `Request::create()` throws.
    fn create_request(&self, payload: &str) -> Result<Request> {
        default_request(payload)
    }

    /// `getFixtureExtension()`.
    fn get_fixture_extension(&self) -> &'static str {
        "json"
    }

    /// `testParse($payload, $expected)`'s parse: what the parser gives for
    /// the payload.
    ///
    /// # Errors
    ///
    /// What the parser throws.
    fn parse(&self, payload: &str) -> Result<Option<Parsed>> {
        let mut request = self.create_request(payload)?;
        self.create_request_parser()
            .parse(&mut request, &self.get_secret())
    }
}

/// `AbstractRequestParserTestCase::createRequest()`.
///
/// # Errors
///
/// What `Request::create()` throws.
pub fn default_request(payload: &str) -> Result<Request> {
    let mut server = PhpArray::new();
    server.insert("CONTENT_TYPE", Value::from("application/json"));
    Ok(Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("POST")),
            server,
            content: payload.into(),
            ..Create::default()
        },
    )?)
}

/// `getPayloads()`'s files: the fixtures under `dir` with the extension,
/// by their path from `dir`, sorted.
///
/// # Errors
///
/// What reading the directory gives.
pub fn fixtures(dir: &Path, extension: &str) -> std::io::Result<Vec<(String, PathBuf)>> {
    fn walk(dir: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                walk(&path, files)?;
            } else {
                files.push(path);
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(dir, &mut files)?;
    let mut fixtures: Vec<(String, PathBuf)> = files
        .into_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == extension))
        .filter_map(|path| {
            let name = path.strip_prefix(dir).ok()?.to_string_lossy().into_owned();
            Some((name, path))
        })
        .collect();
    fixtures.sort();
    Ok(fixtures)
}

/// A fixture of `getPayloads()`, as scripts/record.sh webhook-fixtures
/// records it.
#[cfg(feature = "fixtures")]
#[derive(Clone, Debug)]
pub struct RecordedFixture {
    /// The payload file's contents.
    pub payload: String,
    /// What the PHP file next to it returns (an event, a list of events or
    /// `null`), as typed JSON; compare with [`equals_recorded`].
    pub expected: serde_json::Value,
}

/// The fixtures of `getPayloads()` recorded in `path`, by the payload
/// file's path from `Fixtures/` (`delivered.json`), sorted.
///
/// # Panics
///
/// When the file cannot be read or is not what the recorder writes: the
/// test that reads it fails.
#[cfg(feature = "fixtures")]
#[must_use]
#[expect(
    clippy::expect_used,
    reason = "a test helper: a missing or broken recording fails the test"
)]
pub fn recorded_fixtures(path: &Path) -> Vec<(String, RecordedFixture)> {
    let text = std::fs::read_to_string(path).expect("the recorded webhook fixtures");
    let map: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&text).expect("recorded webhook fixtures as JSON");
    map.into_iter()
        .map(|(name, entry)| {
            let fixture = RecordedFixture {
                payload: entry["payload"]
                    .as_str()
                    .expect("a recorded payload")
                    .to_owned(),
                expected: entry["expected"].clone(),
            };
            (name, fixture)
        })
        .collect()
}

/// The recorded fixture `name` in `path` (see [`recorded_fixtures`]).
///
/// # Panics
///
/// When there is no such fixture.
#[cfg(feature = "fixtures")]
#[must_use]
pub fn recorded_fixture(path: &Path, name: &str) -> RecordedFixture {
    recorded_fixtures(path)
        .into_iter()
        .find_map(|(n, fixture)| (n == name).then_some(fixture))
        .unwrap_or_else(|| panic!("no recorded fixture {name}"))
}

/// `assertEquals($expected, $wh)` of `testParse()`, with the expected value
/// recorded by [`recorded_fixtures`]: the class and the properties of each
/// event, and their dates by instant.
#[cfg(feature = "fixtures")]
pub fn equals_recorded(expected: &serde_json::Value, actual: Option<&Parsed>) -> bool {
    match (expected[0].as_str(), actual) {
        (Some("null"), None) => true,
        (Some("array"), Some(Parsed::List(events))) => {
            expected[1].as_array().is_some_and(|pairs| {
                pairs.len() == events.len()
                    && pairs
                        .iter()
                        .zip(events)
                        .all(|(pair, event)| event_equals(&pair[1], event))
            })
        }
        (Some("object"), Some(Parsed::Event(event))) => event_equals(expected, event),
        _ => false,
    }
}

/// The mangled name of `AbstractMailerEvent`'s `$date`.
#[cfg(feature = "fixtures")]
const DATE_PROPERTY: &str =
    "\0Symfony\\Component\\RemoteEvent\\Event\\Mailer\\AbstractMailerEvent\0date";

#[cfg(feature = "fixtures")]
fn event_equals(expected: &serde_json::Value, event: &symfony_remote_event::Event) -> bool {
    use php2rs_compatibility_tools::value::PhpObject;
    use php2rs_compatibility_tools::value::vectors::{base64, decode, phpunit_equals};
    use serde_json::{Value as Json, json};
    use symfony_remote_event::event::AbstractMailerEvent;

    if expected[1].as_str() != Some(event.class()) {
        return false;
    }
    let Some(pairs) = expected[2].as_array() else {
        return false;
    };
    let is_date = |pair: &Json| {
        pair[0][1]
            .as_str()
            .and_then(|name| base64(name).ok())
            .is_some_and(|name| name == DATE_PROPERTY.as_bytes())
    };
    let expected_date = pairs.iter().find(|pair| is_date(pair)).map(|pair| &pair[1]);
    let properties: Vec<Json> = pairs
        .iter()
        .filter(|pair| !is_date(pair))
        .cloned()
        .collect();
    let Ok(properties) = decode(&json!(["array", properties])) else {
        return false;
    };
    if !phpunit_equals(&properties, &Value::Array(event.properties())) {
        return false;
    }

    let date = event.mailer().and_then(AbstractMailerEvent::get_date);
    match (expected_date, date) {
        (None, None) => true,
        // ["datetime", "Y-m-d\TH:i:s.uP", zone, U]: the instant is U and the
        // microseconds of the first field.
        (Some(expected), Some(date)) => {
            let micro = expected[1]
                .as_str()
                .and_then(|full| full.split_once('.'))
                .map(|(_, rest)| &rest[..6.min(rest.len())]);
            expected[3].as_str() == Some(date.format("U").as_str())
                && micro == Some(date.format("u").as_str())
        }
        _ => false,
    }
}

/// `new MockClock('@'.$timestamp)`.
///
/// # Panics
///
/// When the timestamp is not a date (a test bug).
#[must_use]
pub fn mock_clock(timestamp: i64) -> symfony_clock::SharedClock {
    #[expect(clippy::expect_used, reason = "test helper: a bad date is a test bug")]
    std::sync::Arc::new(
        symfony_clock::MockClock::new(format!("@{timestamp}").as_str(), None)
            .expect("a mock clock"),
    )
}

/// `array_map(static fn ($event) => $event->getName(), $events)`.
#[must_use]
pub fn event_names(parsed: Option<&Parsed>) -> Vec<String> {
    let events = match parsed {
        None => &[],
        Some(Parsed::Event(event)) => std::slice::from_ref(event),
        Some(Parsed::List(events)) => events.as_slice(),
    };
    events
        .iter()
        .map(|event| event.remote_event().get_name().to_owned())
        .collect()
}

/// `parse()` throws a `RejectWebhookException` with this message.
///
/// # Panics
///
/// When it does not.
#[track_caller]
#[expect(
    clippy::expect_used,
    reason = "test helper: an accepted request fails the test"
)]
pub fn assert_rejected(parsed: Result<Option<Parsed>>, message: &str) {
    let error = parsed.expect_err("a RejectWebhookException");
    assert_eq!(
        Some(crate::ExceptionClass::RejectWebhook),
        error.as_webhook().map(crate::Exception::class)
    );
    assert_eq!(message, error.message());
}
