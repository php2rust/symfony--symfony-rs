//! Port of `Tests/Controller/WebhookControllerTest.php`.
//!
//! Upstream: symfony/webhook Tests/Controller/WebhookControllerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_webhook::Result;
use php2rs_rustfony_webhook::client::{Parsed, RequestParserInterface};
use php2rs_rustfony_webhook::controller::{ParserEntry, WebhookController};
use rstest::{fixture, rstest};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::response::Response;
use symfony_messenger::stamp::Stamp;
use symfony_messenger::{Envelope, MessageBus, MessageBusInterface};
use symfony_remote_event::messenger::ConsumeRemoteEventMessage;
use symfony_remote_event::{Event, RemoteEvent};

const SECRET: &str = "1234";

/// `$this->createMock(RequestParserInterface::class)`: `parse()` gives
/// `returned`; the calls are recorded.
struct MockParser {
    returned: Option<Parsed>,
    calls: Mutex<Vec<String>>,
}

impl MockParser {
    fn new(returned: Option<Parsed>) -> Arc<Self> {
        Arc::new(Self {
            returned,
            calls: Mutex::new(Vec::new()),
        })
    }

    fn calls(&self) -> Vec<String> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn record(&self, call: String) {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(call);
    }
}

impl RequestParserInterface for MockParser {
    fn parse(&self, _request: &mut Request, secret: &str) -> Result<Option<Parsed>> {
        self.record(format!("parse({secret})"));
        Ok(self.returned.clone())
    }

    fn create_successful_response(&self, request: Option<&Request>) -> Result<Response> {
        self.record(format!("createSuccessfulResponse({})", request.is_some()));
        Ok(Response::new(Some(""), 202, ResponseHeaderBag::empty())?)
    }

    fn create_rejected_response(
        &self,
        reason: &str,
        request: Option<&Request>,
    ) -> Result<Response> {
        self.record(format!(
            "createRejectedResponse({reason}, {})",
            request.is_some()
        ));
        Ok(Response::new(
            Some(reason),
            406,
            ResponseHeaderBag::empty(),
        )?)
    }
}

/// `new class implements MessageBusInterface`: keeps the messages.
#[derive(Default)]
struct RecordingBus {
    messages: Mutex<Vec<Object>>,
}

impl RecordingBus {
    #[expect(
        clippy::expect_used,
        reason = "a test helper fails the test that calls it"
    )]
    fn messages(&self) -> Vec<(String, Event)> {
        self.messages
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|message| {
                let message = message
                    .downcast_ref::<ConsumeRemoteEventMessage>()
                    .expect("a ConsumeRemoteEventMessage");
                (message.get_type().to_owned(), message.get_event().clone())
            })
            .collect()
    }
}

impl MessageBusInterface for RecordingBus {
    fn dispatch(
        &self,
        message: Object,
        stamps: Vec<Stamp>,
    ) -> symfony_messenger::exception::Result<Envelope> {
        self.messages
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::clone(&message));
        Ok(Envelope::new(message, stamps))
    }
}

#[fixture]
fn request() -> Request {
    Request::new(Parameters::default()).unwrap_or_default()
}

fn controller(parser: Arc<MockParser>, bus: Arc<dyn MessageBusInterface>) -> WebhookController {
    WebhookController::new([("foo".to_owned(), ParserEntry::new(parser, SECRET))], bus)
}

fn event(name: &str, id: &str, payload: &str) -> RemoteEvent {
    RemoteEvent::new(name, id, PhpArray::list([Value::from(payload)]))
}

#[rstest]
fn test_no_parser_available(mut request: Request) {
    let controller = WebhookController::new([], Arc::new(MessageBus::new(Vec::new())));

    let response = controller.handle("foo", &mut request).expect("a response");

    assert_eq!(404, response.get_status_code());
}

#[rstest]
#[case::null(None)]
#[case::empty_array(Some(Parsed::List(Vec::new())))]
fn test_parser_ignores_payload(mut request: Request, #[case] returned: Option<Parsed>) {
    let parser = MockParser::new(returned);
    let bus = Arc::new(RecordingBus::default());
    let controller = controller(
        Arc::clone(&parser),
        Arc::clone(&bus) as Arc<dyn MessageBusInterface>,
    );

    let response = controller.handle("foo", &mut request).expect("a response");

    assert_eq!(
        (
            202,
            Some("".into()),
            vec![
                format!("parse({SECRET})"),
                "createSuccessfulResponse(true)".to_owned()
            ],
            0
        ),
        (
            response.get_status_code(),
            response.get_content().cloned(),
            parser.calls(),
            bus.messages().len()
        )
    );
}

#[rstest]
#[case::single_event(
    Parsed::from(event("name", "id", "payload")),
    vec![event("name", "id", "payload")]
)]
#[case::multiple_events(
    Parsed::List(vec![
        Event::from(event("name1", "id1", "payload1")),
        Event::from(event("name2", "id2", "payload2")),
    ]),
    vec![event("name1", "id1", "payload1"), event("name2", "id2", "payload2")]
)]
fn test_parser_accepts_payload_and_returns(
    mut request: Request,
    #[case] returned: Parsed,
    #[case] expected: Vec<RemoteEvent>,
) {
    let parser = MockParser::new(Some(returned));
    let bus = Arc::new(RecordingBus::default());
    let controller = controller(
        Arc::clone(&parser),
        Arc::clone(&bus) as Arc<dyn MessageBusInterface>,
    );

    let response = controller.handle("foo", &mut request).expect("a response");

    assert_eq!(
        (
            202,
            Some("".into()),
            vec![
                format!("parse({SECRET})"),
                "createSuccessfulResponse(true)".to_owned()
            ],
            expected
                .into_iter()
                .map(|event| ("foo".to_owned(), Event::from(event)))
                .collect::<Vec<_>>()
        ),
        (
            response.get_status_code(),
            response.get_content().cloned(),
            parser.calls(),
            bus.messages()
        )
    );
}
