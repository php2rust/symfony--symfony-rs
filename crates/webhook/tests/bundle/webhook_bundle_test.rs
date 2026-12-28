//! Port of `Tests/WebhookBundleTest.php`. The two bundles that
//! `WebhookBundle` requires are listed by the kernel.
//!
//! Upstream: symfony/webhook Tests/WebhookBundleTest.php Tests/Fixtures/TestConsumer.php Tests/Fixtures/TestRequestParser.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_webhook::bundle::WebhookBundle;
use php2rs_rustfony_webhook::bundle::services::{
    REQUEST_PARSER, REQUEST_PARSER_INTERFACE, controller_of, parser_value, register_classes,
    request_factory_of, traceable_transport_of, transport_of,
};
use php2rs_rustfony_webhook::client::{AbstractRequestParser, Parsed};
use php2rs_rustfony_webhook::exception::Exception;
use php2rs_rustfony_webhook::hash::hash_hmac;
use php2rs_rustfony_webhook::messenger::SendWebhookMessage;
use php2rs_rustfony_webhook::{ExceptionClass, Result, Subscriber};
use symfony_bundle_test::{
    TestKernel, get, load, public_aliases, reference_id, registry as bundle_registry,
};
use symfony_dependency_injection::bundle_support::config;
use symfony_dependency_injection::bundle_support::service::Service;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::{
    AutowirePass, CompilerPassInterface as _, RemoveMissingDependenciesPass,
};
use symfony_dependency_injection::kernel::AbstractKernel;
use symfony_dependency_injection::{ContainerBuilder, Reference};
use symfony_http_client::dependency_injection::services::{
    MOCK_HTTP_CLIENT, MOCK_RESPONSE, ResponseObject,
};
use symfony_http_client::response::mock_response::MockResponse;
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::request::{Content, ContentValue, Create, Request};
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_messenger::bundle::MessengerBundle;
use symfony_remote_event::attribute::AsRemoteEventConsumer;
use symfony_remote_event::bundle::RemoteEventBundle;
use symfony_remote_event::consumer::{CONSUMER_INTERFACE, Consumer};
use symfony_remote_event::{ConsumerInterface, Event, RemoteEvent};

const TEST_CONSUMER: &str = "Symfony\\Component\\Webhook\\Tests\\Fixtures\\TestConsumer";
const TEST_REQUEST_PARSER: &str = "Symfony\\Component\\Webhook\\Tests\\Fixtures\\TestRequestParser";
const WEBHOOK_CONSUMER: &str = "Symfony\\Component\\Webhook\\Tests\\WebhookConsumer";

/// `TestConsumer`: its public `$events`.
type Events = Arc<Mutex<Vec<Event>>>;

struct TestConsumer(Events);

impl ConsumerInterface for TestConsumer {
    fn consume(&self, event: &Event) -> symfony_remote_event::Result<()> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(event.clone());
        Ok(())
    }
}

struct TestRequestParser;

impl AbstractRequestParser for TestRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([]))
    }

    fn do_parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>> {
        if request.headers().get("X-Secret", None) != Some(secret.into()) {
            return Err(Exception::reject(406, "Invalid secret.").into());
        }
        let ContentValue::String(content) = request.get_content(false)? else {
            return Ok(None);
        };
        let payload = php2rs_compatibility_tools::value::json::decode_assoc(&content, 512, false)
            .ok()
            .and_then(|payload| payload.as_array().cloned())
            .unwrap_or_default();
        Ok(Some(RemoteEvent::new("parsed", "the-id", payload).into()))
    }
}

/// The classes of the kernels, with a `TestConsumer` that records in
/// `events` and a `MockResponse`.
fn registry_with(events: &Events, response: &Arc<MockResponse>) -> Arc<ClassRegistry> {
    bundle_registry(|registry| {
        symfony_http_client::dependency_injection::services::register_classes(registry);
        symfony_messenger::dependency_injection::services::register_classes(registry);
        symfony_remote_event::bundle::services::register_classes(registry);
        register_classes(registry);

        let events = Arc::clone(events);
        let mut consumer = ClassMetadata::class(TEST_CONSUMER)
            .with_interfaces(&[CONSUMER_INTERFACE])
            .with_constructor(move |_| {
                let consumer = Arc::new(TestConsumer(Arc::clone(&events)));
                Ok(Value::new_object(Consumer::new(TEST_CONSUMER, consumer)))
            });
        consumer.attributes.push(AttributeMetadata {
            class: AsRemoteEventConsumer::CLASS.to_owned(),
            arguments: php_array!["test"],
        });
        registry.add_class(consumer);
        registry.add_class(
            ClassMetadata::class(TEST_REQUEST_PARSER)
                .with_interfaces(&[REQUEST_PARSER_INTERFACE])
                .with_constructor(|_| {
                    Ok(parser_value(
                        TEST_REQUEST_PARSER,
                        Arc::new(TestRequestParser),
                    ))
                }),
        );
        let response = Arc::clone(response);
        registry.add_class(
            ClassMetadata::class(MOCK_RESPONSE).with_constructor(move |_| {
                Ok(ResponseObject::value(
                    MOCK_RESPONSE,
                    Arc::clone(&response) as _,
                ))
            }),
        );
        registry.add_class(
            ClassMetadata::class("stdClass")
                .with_constructor(|_| Ok(Service::new("stdClass", ()).into_value())),
        );

        let mut parser = ParameterMetadata::new("parser", Some(REQUEST_PARSER_INTERFACE));
        parser.attributes.push(AttributeMetadata {
            class: "Symfony\\Component\\DependencyInjection\\Attribute\\Target".to_owned(),
            arguments: php_array!["webhook"],
        });
        registry.add_class(
            ClassMetadata::class(WEBHOOK_CONSUMER)
                .with_method(MethodMetadata::public("__construct").with_parameters(vec![parser])),
        );
    })
}

/// The classes of the containers that make no service of the tests.
pub(super) fn registry() -> Arc<ClassRegistry> {
    registry_with(&Events::default(), &MockResponse::new("", PhpArray::new()))
}

/// `new TestWebhookKernel($env, true, $this->varDir)`, booted, with the
/// events of its consumer and its mock response.
struct TestWebhookKernel {
    kernel: Arc<AbstractKernel<TestKernel>>,
    events: Events,
    response: Arc<MockResponse>,
}

impl TestWebhookKernel {
    fn boot(env: &str) -> Self {
        let events = Events::default();
        let response = MockResponse::new("", PhpArray::new());
        let test_services = env == "test_services";
        let kernel = TestKernel::new(
            "Symfony\\Component\\Webhook\\Tests\\TestWebhookKernel",
            &registry_with(&events, &response),
            || {
                [
                    Arc::new(MessengerBundle::bundle()) as _,
                    Arc::new(RemoteEventBundle::bundle()) as _,
                    Arc::new(WebhookBundle::bundle()) as _,
                ]
            },
        )
        .with_configuration(move |container| {
            let custom =
                || php_array!["service" => "test.request_parser", "secret" => "the-secret"];
            let routing = if test_services {
                php_array![
                    "test" => php_array!["secret" => "the-secret"],
                    "custom" => custom(),
                ]
            } else {
                php_array!["test" => custom()]
            };
            container.extension("webhook", php_array!["routing" => routing], false)?;

            {
                let services = container.services()?;
                if test_services {
                    let _ = services.set(Some("test.service_container"), Some("stdClass"))?;
                }
                let _ = services.set(Some("test.request_parser"), Some(TEST_REQUEST_PARSER))?;
                let _ = services
                    .set(Some("test.consumer"), Some(TEST_CONSUMER))?
                    .autoconfigure(true)?
                    .public()?;
                let _ = services
                    .set(Some("test.mock_response"), Some(MOCK_RESPONSE))?
                    .public()?;
                let _ = services
                    .set(Some("http_client"), Some(MOCK_HTTP_CLIENT))?
                    .args(php_array![Reference::new("test.mock_response")])?;
            }
            if test_services {
                public_aliases(
                    container,
                    &[(
                        "test.webhook.traceable_transport",
                        "webhook.transport.traceable",
                    )],
                )?;
            }
            public_aliases(
                container,
                &[("test.webhook.transport", "webhook.transport")],
            )
        })
        .boot();
        Self {
            kernel,
            events,
            response,
        }
    }

    fn get(&self, id: &str) -> Value {
        get(&self.kernel, id)
    }

    /// `$container->get('webhook.controller')->handle($type,
    /// $request)->getStatusCode()`.
    fn handle(&self, ty: &str, request: &mut Request) -> i64 {
        let controller = self.get("webhook.controller");
        controller_of(&controller)
            .expect("a WebhookController")
            .handle(ty, request)
            .expect("a response")
            .get_status_code()
    }

    /// `$container->get('test.webhook.transport')->send($subscriber,
    /// $event)`.
    fn send(&self, subscriber: &Subscriber, event: &RemoteEvent) {
        transport_of(&self.get("test.webhook.transport"))
            .expect("a transport")
            .send(subscriber, event)
            .expect("the webhook is sent");
    }

    /// `$container->get('test.consumer')->events`.
    fn events(&self) -> Vec<Event> {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

fn subscriber() -> Subscriber {
    Subscriber::new("https://example.com/hook", "the-secret").expect("a subscriber")
}

fn the_event() -> RemoteEvent {
    RemoteEvent::new("the-event", "the-id", php_array!["foo" => "bar"])
}

#[test]
fn testIncomingWebhooksReachTheirConsumer() {
    let kernel = TestWebhookKernel::boot("test");

    let mut request = Request::create_with(
        "/webhook/test",
        Create {
            method: Some("POST".into()),
            server: php_array!["HTTP_X_SECRET" => "the-secret"],
            content: Content::String("{\"foo\":\"bar\"}".into()),
            ..Create::default()
        },
    )
    .expect("a request");

    assert_eq!(202, kernel.handle("test", &mut request));
    let events = kernel.events();
    assert_eq!(1, events.len());
    assert_eq!("parsed", events[0].get_name());
    assert_eq!(&php_array!["foo" => "bar"], events[0].get_payload());
}

#[test]
fn testWebhooksAreSentWithSignedHeaders() {
    let kernel = TestWebhookKernel::boot("send");

    kernel.send(&subscriber(), &the_event());

    let options = kernel.response.get_request_options();
    let headers = config::get(&options, "headers");
    let header = |name: &str| {
        headers
            .as_array()
            .into_iter()
            .flat_map(PhpArray::values)
            .map(config::string)
            .find_map(|header| {
                let (given, value) = header.split_once(": ")?;
                given.eq_ignore_ascii_case(name).then(|| value.to_owned())
            })
    };
    assert_eq!(Some("the-event"), header("webhook-event").as_deref());
    assert_eq!(Some("the-id"), header("webhook-id").as_deref());
    assert_eq!(
        &Value::from("{\"foo\":\"bar\"}"),
        config::get(&options, "body")
    );
    let signature =
        hash_hmac("sha256", b"the-eventthe-id{\"foo\":\"bar\"}", b"the-secret").expect("a hash");
    assert_eq!(
        Some(format!("sha256={}", String::from_utf8_lossy(&signature))),
        header("webhook-signature")
    );
}

/// `new WebhookBundle()->getContainerExtension()->load([$config], new
/// ContainerBuilder())`.
fn loaded(config: PhpArray) -> ContainerBuilder {
    let container =
        symfony_bundle_test::container(&registry(), &PhpArray::new()).expect("a container");
    load(&WebhookBundle::bundle(), &[Value::Array(config)], container).expect("the extension")
}

#[test]
fn testNothingIsRegisteredWhenDisabled() {
    let container = loaded(php_array!["enabled" => false]);

    assert!(!container.has_definition("webhook.controller"));
    assert!(!container.has_definition("webhook.transport"));
    assert!(!container.has_definition("webhook.request_parser"));
}

#[test]
fn testRoutingEntriesUseTheRequestParserOfTheComponentByDefault() {
    let container = loaded(php_array![
        "routing" => php_array!["payments" => php_array!["secret" => "the-secret"]],
    ]);

    let parsers = container
        .get_definition("webhook.controller")
        .and_then(|controller| controller.argument(0))
        .expect("the parsers");
    let parsers = parsers.as_array().expect("an array");
    assert_eq!(1, parsers.len());
    let payments = config::array(parsers, "payments");
    assert_eq!(2, payments.len());
    assert_eq!(
        "webhook.request_parser",
        reference_id(config::get(&payments, "parser"))
    );
    assert_eq!(&Value::from("the-secret"), config::get(&payments, "secret"));
}

#[test]
fn testTestsCanSignIncomingWebhooks() {
    let kernel = TestWebhookKernel::boot("test_services");
    let factory = kernel.get("webhook.test.request_factory");
    let factory = request_factory_of(&factory).expect("a RequestFactory");

    let mut request = factory
        .create_request(
            "/webhook/test",
            "test",
            "order.paid",
            php_array!["order" => 42],
            None,
        )
        .expect("a request");
    assert_eq!(202, kernel.handle("test", &mut request));
    let events = kernel.events();
    assert_eq!(1, events.len());
    assert_eq!("order.paid", events[0].get_name());
    assert_eq!(&php_array!["order" => 42], events[0].get_payload());

    let error = factory
        .create_request(
            "/webhook/custom",
            "custom",
            "order.paid",
            PhpArray::new(),
            None,
        )
        .map(drop)
        .expect_err("an InvalidArgumentException");
    assert_eq!(
        Some(ExceptionClass::InvalidArgument),
        error.as_webhook().map(Exception::class)
    );
    assert!(
        error.message().contains(
            "Cannot sign webhooks of type \"custom\": only the routing entries that use the generic request parser of the Webhook component can be signed (\"test\"). Create the requests of the other entries by hand."
        ),
        "{error}"
    );
}

#[test]
fn testTestsCanSeeTheSentWebhooks() {
    let kernel = TestWebhookKernel::boot("test_services");

    kernel.send(&subscriber(), &the_event());

    let traceable = traceable_transport_of(&kernel.get("test.webhook.traceable_transport"))
        .expect("a TraceableTransport");
    assert_eq!(
        vec![SendWebhookMessage::new(subscriber(), the_event())],
        traceable.get_sent_webhooks()
    );
    assert_eq!(
        &Value::from("{\"foo\":\"bar\"}"),
        config::get(&kernel.response.get_request_options(), "body")
    );
}

#[test]
fn testTheTestServicesAreRemovedOutsideOfTests() {
    let mut container = loaded(PhpArray::new());

    RemoveMissingDependenciesPass
        .process(&mut container)
        .expect("the container's pass");

    assert!(container.has_definition("webhook.transport"));
    assert!(!container.has_definition("webhook.transport.traceable"));
    assert!(!container.has_definition("webhook.test.request_factory"));
}

#[test]
fn testTheRequestParserIsAutowiredByTarget() {
    let mut container = loaded(PhpArray::new());
    container
        .register("test.consumer", Some(WEBHOOK_CONSUMER))
        .expect("a definition")
        .set_autowired(true);

    AutowirePass::default()
        .process(&mut container)
        .expect("the autowiring");

    let parser = container
        .get_definition("test.consumer")
        .and_then(|consumer| consumer.argument(0))
        .expect("the parser");
    let parser = container
        .find_definition(&reference_id(&parser))
        .expect("the parser's definition");
    assert_eq!(Some(REQUEST_PARSER), parser.class().as_deref());
    assert!(
        container
            .get_alias(REQUEST_PARSER)
            .expect("the alias of the class")
            .is_deprecated()
    );
}
