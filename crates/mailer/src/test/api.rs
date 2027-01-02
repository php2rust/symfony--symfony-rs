//! Helpers for the tests of the mailer bridges' API transports: what a
//! `MockHttpClient` callback reads from the request options, and the
//! `JsonMockResponse` it returns.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_client::mock_http_client::Returned;
use symfony_http_client::response::{JsonMockResponse, MockResponse};
use symfony_mime::part::Body;
use symfony_mime::{Address, Email};

use crate::exception::Result;
use crate::header::TrackingHeader;
use crate::remote_template_email::{RemoteTemplateEmail, RemoteTemplateEmailExt as _};
use crate::transport::TransportInterface;
use crate::transport::abstract_http_transport::SharedHttpClient;
use crate::transport::api_support::text;
pub use crate::transport::api_support::{at, get};
use crate::{Envelope, EnvelopeRef, SentMessage, SharedMessage};

/// `$options['headers'][$index]`, as a string (`''` when not set).
#[must_use]
pub fn header_line(options: &PhpArray, index: i64) -> String {
    match at(options, "headers") {
        Value::Array(headers) => headers.get(&Key::Int(index)).map_or_default(text),
        _ => String::new(),
    }
}

/// `json_decode($options['body'], true)` (an empty array when the body
/// is not a JSON object).
#[must_use]
pub fn json_body(options: &PhpArray) -> PhpArray {
    match php2rs_compatibility_tools::value::json::decode_assoc(
        text(at(options, "body")).as_bytes(),
        512,
        false,
    ) {
        Ok(Value::Array(body)) => body,
        _ => PhpArray::new(),
    }
}

/// `json_decode($json, true)`: a literal PHP array.
///
/// # Panics
///
/// When it is not JSON (a test bug).
#[must_use]
pub fn array(json: &str) -> Value {
    #[expect(clippy::expect_used, reason = "test helper: bad JSON is a test bug")]
    php2rs_compatibility_tools::value::json::decode_assoc(json.as_bytes(), 512, false)
        .expect("JSON")
}

/// `isset($value[$key])` or a `null` element: `array_key_exists()`.
#[must_use]
pub fn has_key(value: &Value, key: &str) -> bool {
    matches!(value, Value::Array(array) if array.contains_key(&Key::from(key)))
}

/// `$value[$path[0]][$path[1]]...` with the parts split at `.` (a part
/// that is a number is a list index).
#[must_use]
pub fn path<'a>(value: &'a Value, path: &str) -> &'a Value {
    path.split('.').fold(value, |value, part| {
        part.parse::<i64>()
            .map_or_else(|_| get(value, part), |index| get(value, index))
    })
}

/// `(string) $value`.
#[must_use]
pub fn string_of(value: &Value) -> String {
    text(value)
}

/// The strings of a list (empty when the value is not an array).
#[must_use]
pub fn strings_of(value: &Value) -> Vec<String> {
    match value {
        Value::Array(list) => list.values().map(text).collect(),
        _ => Vec::new(),
    }
}

/// `new JsonMockResponse($body, ['http_code' => $http_code])`.
///
/// # Panics
///
/// When the body cannot be encoded as JSON (a test bug).
#[must_use]
pub fn json_response(body: &Value, http_code: i64) -> Returned {
    let mut info = PhpArray::new();
    info.insert("http_code", Value::from(http_code));
    #[expect(clippy::expect_used, reason = "test helper: a bad body is a test bug")]
    Returned::from(JsonMockResponse::new(body, info).expect("a JSON body"))
}

/// `new MockHttpClient()`.
#[must_use]
pub fn mock_client() -> SharedHttpClient {
    Arc::new(symfony_http_client::MockHttpClient::new(
        symfony_http_client::mock_http_client::ResponseFactory::None,
        None,
    ))
}

/// `new MockHttpClient($callback)`.
#[must_use]
pub fn callback_client(
    callback: impl Fn(&str, &str, &PhpArray) -> Returned + Send + Sync + 'static,
) -> SharedHttpClient {
    Arc::new(symfony_http_client::MockHttpClient::new(
        symfony_http_client::mock_http_client::ResponseFactory::callback(
            move |method, url, options| {
                Ok(callback(method, &String::from_utf8_lossy(url), options))
            },
        ),
        None,
    ))
}

/// `new Envelope(new Address($sender), $recipients)`.
///
/// # Panics
///
/// When an address is not valid (a test bug).
#[must_use]
#[expect(
    clippy::expect_used,
    reason = "test helper: a bad address is a test bug"
)]
pub fn envelope(sender: &str, recipients: &[&str]) -> EnvelopeRef {
    let address = |address: &str| Address::new(address, "").expect("an address");
    EnvelopeRef::new(
        Envelope::new(
            address(sender),
            recipients
                .iter()
                .map(|recipient| address(recipient))
                .collect(),
        )
        .expect("an envelope"),
    )
}

/// What a transport did with one email: the request that its
/// `MockHttpClient` got, and what `send()` gave.
#[derive(Debug)]
pub struct Exchange {
    /// `$method`.
    pub method: String,
    /// `$url`.
    pub url: String,
    /// `$options`.
    pub options: PhpArray,
    /// `json_decode($options['body'], true)`.
    pub body: Value,
    /// The result of `send()`.
    pub sent: Result<Option<SentMessage>>,
}

impl Exchange {
    /// `$options['headers']`.
    #[must_use]
    pub fn headers(&self) -> Vec<String> {
        strings_of(at(&self.options, "headers"))
    }

    /// `$sentMessage->getMessageId()`.
    ///
    /// # Panics
    ///
    /// When the email was not sent.
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "test helper: an email that was not sent fails the test"
    )]
    pub fn message_id(&self) -> &str {
        self.sent
            .as_ref()
            .expect("sent")
            .as_ref()
            .expect("a message")
            .get_message_id()
    }
}

/// Sends `$email` with the transport `make` gives for a mock client that
/// answers `$body` with the status `$http_code`.
///
/// The request is empty when the transport threw before it.
pub fn exchange<T: TransportInterface>(
    make: impl FnOnce(SharedHttpClient) -> T,
    email: Email,
    envelope: Option<&EnvelopeRef>,
    (body, http_code): (&str, i64),
) -> Exchange {
    let request = Arc::new(Mutex::new((String::new(), String::new(), PhpArray::new())));
    let seen = Arc::clone(&request);
    let body = body.to_owned();
    let client = callback_client(move |method, url, options| {
        *seen.lock().unwrap_or_else(PoisonError::into_inner) =
            (method.to_owned(), url.to_owned(), options.clone());
        let mut info = PhpArray::new();
        info.insert("http_code", Value::from(http_code));
        Returned::from(MockResponse::new(body.clone(), info))
    });
    let sent = make(client).send(&SharedMessage::new(email), envelope);
    let (method, url, options) = request
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    Exchange {
        body: Value::Array(json_body(&options)),
        method,
        url,
        options,
        sent,
    }
}

/// `(new Email())->from($from)->to(...$to)`.
///
/// # Panics
///
/// When an address is not valid (a test bug).
#[must_use]
#[expect(
    clippy::expect_used,
    reason = "test helper: a bad address is a test bug"
)]
pub fn mail(from: &str, to: &[&str]) -> Email {
    let mut email = Email::new(None, None);
    email.from([from]).expect("from");
    if !to.is_empty() {
        email.to(to.iter().copied()).expect("to");
    }
    email
}

/// An email with the header `new TrackingHeader($opens, $clicks)`.
///
/// # Panics
///
/// When the header cannot be added (a test bug).
#[must_use]
#[expect(
    clippy::expect_used,
    reason = "test helper: a bad header is a test bug"
)]
pub fn tracked_email(opens: Option<bool>, clicks: Option<bool>) -> Email {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add(TrackingHeader::create(opens, clicks).expect("a tracking header"))
        .expect("a header");
    email
}

/// `(new RemoteTemplateEmail())->template($reference, $variables)`, with
/// the variables as a JSON object.
///
/// # Panics
///
/// When the variables are not JSON (a test bug).
#[must_use]
#[expect(clippy::expect_used, reason = "test helper: bad JSON is a test bug")]
pub fn template_email(reference: &str, variables: &str) -> Email {
    let variables = match array(variables) {
        Value::Array(variables) => variables,
        _ => PhpArray::new(),
    };
    let mut email = RemoteTemplateEmail::create(None, None);
    email
        .remote_template(Some(reference), variables)
        .expect("a remote template email");
    email
}

/// `$email->getHeaders()->get($name)->toString()`, or an empty string
/// when the email has no such header.
///
/// # Panics
///
/// When the header cannot be rendered.
#[must_use]
#[expect(
    clippy::expect_used,
    reason = "test helper: a bad header is a test bug"
)]
pub fn native_line(email: &Email, name: &str) -> String {
    email
        .get_headers()
        .get(name)
        .map_or_else(String::new, |header| {
            String::from_utf8_lossy(&header.to_string().expect("a line")).into_owned()
        })
}

/// `iterator_count($email->getHeaders()->all($name))`.
#[must_use]
pub fn count_headers(email: &Email, name: &str) -> usize {
    email
        .get_headers()
        .all()
        .filter(|(header, _)| header.eq_ignore_ascii_case(name))
        .count()
}

/// The two flags of a bridge's own tracking headers: the header names of
/// the opens and the clicks, and their texts `[on, off]`.
#[derive(Debug, Clone, Copy)]
pub struct NativeTracking {
    pub opens: &'static str,
    pub clicks: &'static str,
    pub opens_texts: [&'static str; 2],
    pub clicks_texts: [&'static str; 2],
}

impl NativeTracking {
    /// The bridges' `testTrackingHeader()`: both flags on, and both off.
    ///
    /// # Panics
    ///
    /// When a header is not the expected one.
    pub fn assert_both(&self, add: impl Fn(&mut Email)) {
        for (index, flag) in [true, false].into_iter().enumerate() {
            let mut email = tracked_email(Some(flag), Some(flag));
            add(&mut email);
            assert_eq!(
                format!("{}: {}", self.opens, self.opens_texts[index]),
                native_line(&email, self.opens)
            );
            assert_eq!(
                format!("{}: {}", self.clicks, self.clicks_texts[index]),
                native_line(&email, self.clicks)
            );
            assert!(!email.get_headers().has(TrackingHeader::NAME));
        }
    }

    /// `testTrackingHeaderControlsOpensAndClicksIndependently()`: one flag
    /// is off and the other is not set.
    ///
    /// # Panics
    ///
    /// When a header is not the expected one.
    pub fn assert_one_off(&self, opens: bool, add: impl Fn(&mut Email)) {
        let (set, text, unset) = if opens {
            (self.opens, self.opens_texts[1], self.clicks)
        } else {
            (self.clicks, self.clicks_texts[1], self.opens)
        };
        let mut email = tracked_email(opens.then_some(false), (!opens).then_some(false));
        add(&mut email);
        assert_eq!(format!("{set}: {text}"), native_line(&email, set));
        assert_eq!("", native_line(&email, unset));
    }

    /// `testExplicit...TrackingHeaderWinsOverTrackingHeader()`: the
    /// provider's own header `native` is there first, and off.
    ///
    /// # Panics
    ///
    /// When a header is not the expected one.
    #[expect(
        clippy::expect_used,
        reason = "test helper: a bad header is a test bug"
    )]
    pub fn assert_native_wins(&self, opens: bool, add: impl Fn(&mut Email)) {
        let ((native, off), (other, on)) = if opens {
            (
                (self.opens, self.opens_texts[1]),
                (self.clicks, self.clicks_texts[0]),
            )
        } else {
            (
                (self.clicks, self.clicks_texts[1]),
                (self.opens, self.opens_texts[0]),
            )
        };
        let mut email = Email::new(None, None);
        email
            .get_headers_mut()
            .add_text_header(native, off)
            .expect("a header")
            .add(TrackingHeader::create(Some(true), Some(true)).expect("a tracking header"))
            .expect("a header");
        add(&mut email);
        assert_eq!(1, count_headers(&email, native));
        assert_eq!(format!("{native}: {off}"), native_line(&email, native));
        assert_eq!(format!("{other}: {on}"), native_line(&email, other));
        assert!(!email.get_headers().has(TrackingHeader::NAME));
    }
}

/// `(new Email())->from('foo@example.com')->to('bar@example.com')
/// ->text('0')->html('0')`.
///
/// # Panics
///
/// When a body is refused (a bug of the port).
#[must_use]
#[expect(clippy::expect_used, reason = "test helper: a literal email")]
pub fn zero_bodies() -> Email {
    let mut email = mail("foo@example.com", &["bar@example.com"]);
    email
        .text(Some(Body::from("0")), "utf-8")
        .expect("text")
        .html(Some(Body::from("0")), "utf-8")
        .expect("html");
    email
}

/// `(new Email())->from(new Address('foo@example.com', '0'))
/// ->to(new Address('bar@example.com', '0'))->text('foo')`.
///
/// # Panics
///
/// When an address is refused (a bug of the port).
#[must_use]
#[expect(clippy::expect_used, reason = "test helper: a literal email")]
pub fn zero_names() -> Email {
    let mut email = Email::new(None, None);
    email
        .from([Address::new("foo@example.com", "0").expect("an address")])
        .expect("from")
        .to([Address::new("bar@example.com", "0").expect("an address")])
        .expect("to")
        .text(Some(Body::from("foo")), "utf-8")
        .expect("text");
    email
}

/// The value is exactly `json_decode($expected, true)`.
///
/// # Panics
///
/// When it is not.
#[track_caller]
pub fn assert_json(expected: &str, actual: &Value) {
    assert!(
        array(expected).identical(actual),
        "expected {expected}, got {actual:?}"
    );
}

/// `testSendThrowsForErrorResponseWithoutMessage()`: the server answers
/// `{"error":"Internal Server Error"}` with the status 500.
///
/// # Panics
///
/// When the transport does not throw `$message`.
#[track_caller]
#[expect(
    clippy::expect_used,
    reason = "test helper: an email that was sent fails the test"
)]
pub fn assert_error_without_message<T: TransportInterface>(
    make: impl FnOnce(SharedHttpClient) -> T,
    message: &str,
) {
    let mut email = mail("fabpot@symfony.com", &["saif.gmati@symfony.com"]);
    email
        .subject("Hello!")
        .expect("subject")
        .text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");
    let error = exchange(
        make,
        email,
        None,
        (r#"{"error":"Internal Server Error"}"#, 500),
    )
    .sent
    .expect_err("an HttpTransportException");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert_eq!(message, error.message());
}

/// `testInlineAttachmentWithoutContentId()`: the content id that the
/// attachment `$name`, embedded without one, has in the payload
/// (`content_id` takes it from the body) is `expected`, or a generated one.
///
/// # Panics
///
/// When it is another one.
#[track_caller]
#[expect(clippy::expect_used, reason = "test helper: a literal email")]
pub fn assert_inline_content_id<T: TransportInterface>(
    make: impl FnOnce(SharedHttpClient) -> T,
    content_id: impl FnOnce(&Value) -> String,
    name: Option<&str>,
    expected: Option<&str>,
) {
    let mut email = mail("fabpot@symfony.com", &["bob@symfony.com"]);
    email
        .subject("Hello!")
        .expect("subject")
        .html(
            Some(Body::from(format!(
                "<img src=\"cid:{}\">",
                name.unwrap_or_default()
            ))),
            "utf-8",
        )
        .expect("html")
        .embed("content", name.map(str::as_bytes), Some("image/png"))
        .expect("an attachment");
    let actual = content_id(&exchange(make, email, None, ("{}", 202)).body);
    if let Some(expected) = expected {
        assert_eq!(expected, actual);
    } else {
        // /^[0-9a-f]{32}@symfony$/D
        let id = actual.strip_suffix("@symfony").expect("a generated id");
        assert_eq!(32, id.len());
        assert!(id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
    }
}
