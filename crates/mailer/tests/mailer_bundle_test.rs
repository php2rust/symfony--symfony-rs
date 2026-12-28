//! Port of Tests/MailerBundleTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Tests/MailerBundleTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_mailer::SharedMessage;
use php2rs_rustfony_mailer::bundle::MailerBundle;
use php2rs_rustfony_mailer::dependency_injection::{
    IN_MEMORY_PGP_PUBLIC_KEY_REPOSITORY, IN_MEMORY_SMIME_CERTIFICATE_REPOSITORY, mailer_of,
    message_logger_listener_of, register_classes, transport_factory_value,
};
use php2rs_rustfony_mailer::header::TrackingHeader;
use php2rs_rustfony_mailer::transport::smtp::SmtpTransport;
use php2rs_rustfony_mailer::transport::transport_factory_interface::TransportFactoryInterface;
use php2rs_rustfony_mailer::transport::{Dsn, SharedTransport};
use rstest::rstest;
use symfony_bundle_test::{
    TestKernel, VarDir, assert_equals, container, get, load as load_extension, public_aliases,
    reference_id, registry,
};
use symfony_config::definition::dumper::JsonSchemaDumper;
use symfony_config::definition::{Configuration, ConfigurationInterface as _};
use symfony_dependency_injection::bundle_support::tree;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::{
    AutowirePass, CompilerPassInterface as _, MergeExtensionConfigurationPass,
    RemoveMissingDependenciesPass as ContainerRemoveMissingDependenciesPass,
};
use symfony_dependency_injection::container_builder::{EnvFormat, GlobalsEnvVarResolver};
use symfony_dependency_injection::kernel::{BundleInterface as _, KernelInterface as _};
use symfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_dependency_injection::service_object::call_method;
use symfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, Reference, Result,
};
use symfony_mime::Email;
use symfony_mime::dependency_injection::mailer_objects::HeadersObject;
use symfony_mime::header::Headers;
use symfony_mime::part::Body;
use symfony_yaml::schema::{SchemaValidator, SchemaValidatorInterface as _};

use crate::smtp::dummy_stream::DummyStream;

const TEST_MAILER_KERNEL: &str = "Symfony\\Component\\Mailer\\Tests\\TestMailerKernel";
const TEST_SHUTDOWN_MAILER_KERNEL: &str =
    "Symfony\\Component\\Mailer\\Tests\\TestShutdownMailerKernel";
const DUMMY_SMTP_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Mailer\\Tests\\DummySmtpTransportFactory";
const MAILER_WEBHOOK_CONSUMER: &str = "Symfony\\Component\\Mailer\\Tests\\MailerWebhookConsumer";
const MAILGUN_REQUEST_PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailgun\\Webhook\\MailgunRequestParser";
const REQUEST_PARSER_INTERFACE: &str =
    "Symfony\\Component\\Webhook\\Client\\RequestParserInterface";
const TRANSPORT_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\Mailer\\Transport\\TransportFactoryInterface";
const INVALID_TYPE_EXCEPTION: &str =
    "Symfony\\Component\\Config\\Definition\\Exception\\InvalidTypeException";

/// The installed classes: the component's, those of the bridges, the
/// Console, Webhook, `RateLimiter` and Process components.
pub(crate) fn classes(registry: &mut ClassRegistry) {
    register_classes(registry);
    symfony_aha_send_mailer::dependency_injection::register_classes(registry);
    symfony_mailgun_mailer::dependency_injection::register_classes(registry);
    symfony_mailomat_mailer::dependency_injection::register_classes(registry);
    symfony_resend_mailer::dependency_injection::register_classes(registry);
    symfony_scaleway_mailer::dependency_injection::register_classes(registry);
    symfony_sendgrid_mailer::dependency_injection::register_classes(registry);
    symfony_sweego_mailer::dependency_injection::register_classes(registry);
    for class in [
        "stdClass",
        "Symfony\\Component\\Console\\Application",
        "Symfony\\Component\\Process\\Process",
        "Symfony\\Component\\Webhook\\Controller\\WebhookController",
    ] {
        if registry.class(class).is_none() {
            registry.add_class(ClassMetadata::class(class));
        }
    }
    registry.add_class(ClassMetadata::interface(
        "Symfony\\Component\\RateLimiter\\LimiterInterface",
    ));
    let mut target = ParameterMetadata::new("parser", Some(REQUEST_PARSER_INTERFACE));
    target.attributes = vec![AttributeMetadata {
        class: symfony_dependency_injection::attribute::TARGET.to_owned(),
        arguments: php_array!["mailer.mailgun"],
    }];
    registry.add_class(
        ClassMetadata::class(MAILER_WEBHOOK_CONSUMER)
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![target])),
    );
}

fn try_load(config: PhpArray, debug: bool) -> Result<ContainerBuilder> {
    let container = container(&registry(classes), &php_array!["kernel.debug" => debug])?;
    load_extension(&MailerBundle::bundle(), &[Value::Array(config)], container)
}

/// `load($config)`.
#[track_caller]
fn load(config: PhpArray) -> ContainerBuilder {
    try_load(config, false).unwrap_or_else(|e| panic!("load(): {}: {}", e.class(), e.message()))
}

/// `$container->getDefinition($id)->getArgument($index)`.
#[track_caller]
fn argument(container: &ContainerBuilder, id: &str, index: i64) -> Value {
    container
        .get_definition(id)
        .unwrap()
        .argument(index)
        .unwrap_or_else(|e| panic!("{id}: {}", e.message()))
}

/// The method calls of the headers of the message listener.
#[track_caller]
fn header_calls(container: &ContainerBuilder) -> PhpArray {
    let headers = argument(container, "mailer.message_listener", 0);
    Definition::from_value(&headers)
        .expect("a definition")
        .method_calls()
}

fn email() -> SharedMessage {
    let mut email = Email::new(None, None);
    email.from(["from@example.org"]).unwrap();
    email.to(["to@example.org"]).unwrap();
    email.subject("Hello").unwrap();
    email.text(Some(Body::from("World")), "utf-8").unwrap();
    SharedMessage::from(email)
}

fn test_mailer_kernel(var_dir: &Arc<VarDir>) -> TestKernel {
    TestKernel::new(TEST_MAILER_KERNEL, &registry(classes), || {
        [Arc::new(MailerBundle::bundle()) as _]
    })
    .in_dir(var_dir)
    .with_configuration(|container| {
        container.extension(
            "mailer",
            php_array![
                "dsn" => "null://null",
                "envelope" => php_array![
                    "sender" => "sender@example.org",
                    "recipients" => php_array!["redirected@example.org"],
                ],
            ],
            false,
        )?;

        // the message logger is kept only when a profiler or the test client collects it
        container
            .services()?
            .set(Some("test.client"), Some("stdClass"))?;
        public_aliases(
            container,
            &[
                ("test.mailer", "mailer"),
                ("test.message_logger", "mailer.message_logger_listener"),
            ],
        )
    })
}

/// `DummySmtpTransportFactory`.
struct DummySmtpTransportFactory {
    stream: Mutex<DummyStream>,
}

impl TransportFactoryInterface for DummySmtpTransportFactory {
    fn create(&self, _dsn: &Dsn) -> php2rs_rustfony_mailer::Result<SharedTransport> {
        Ok(Arc::new(SmtpTransport::new(
            Some(self.stream.lock().unwrap().boxed()),
            None,
            None,
        )))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        dsn.get_scheme() == "dummy-smtp"
    }
}

/// `TestShutdownMailerKernel`, whose transport factory has the stream
/// `stream`.
fn test_shutdown_mailer_kernel(var_dir: &Arc<VarDir>, stream: &DummyStream) -> TestKernel {
    let stream = Mutex::new(stream.clone());
    let registry = registry(|registry| {
        classes(registry);
        registry.add_class(
            ClassMetadata::class(DUMMY_SMTP_TRANSPORT_FACTORY)
                .with_interfaces(&[TRANSPORT_FACTORY_INTERFACE])
                .with_constructor(move |_| {
                    Ok(transport_factory_value(
                        DUMMY_SMTP_TRANSPORT_FACTORY,
                        Arc::new(DummySmtpTransportFactory {
                            stream: Mutex::new(stream.lock().unwrap().clone()),
                        }),
                    ))
                }),
        );
    });
    TestKernel::new(TEST_SHUTDOWN_MAILER_KERNEL, &registry, || {
        [Arc::new(MailerBundle::bundle()) as _]
    })
    .in_dir(var_dir)
    .with_configuration(|container| {
        container.extension(
            "mailer",
            php_array!["dsn" => "failover(dummy-smtp://default null://null)"],
            false,
        )?;

        let _ = container
            .services()?
            .set(
                Some("test.dummy_smtp_transport_factory"),
                Some(DUMMY_SMTP_TRANSPORT_FACTORY),
            )?
            .tag("mailer.transport_factory", PhpArray::new())?
            .public();
        public_aliases(
            container,
            &[
                ("test.mailer", "mailer"),
                ("test.mailer.transports", "mailer.transports"),
            ],
        )
    })
}

#[test]
fn testTheMailerSendsThroughTheConfiguredTransport() {
    let kernel = test_mailer_kernel(&Arc::new(VarDir::new())).boot();

    mailer_of(&get(&kernel, "test.mailer"))
        .expect("a mailer")
        .send(&email(), None)
        .unwrap();

    let logger = message_logger_listener_of(&get(&kernel, "test.message_logger"))
        .expect("the message logger");
    let events = logger.get_events();
    let sent: Vec<_> = events
        .get_events(None)
        .into_iter()
        .filter(|event| !event.is_queued())
        .collect();
    assert_eq!(1, sent.len());

    let envelope = sent[0].get_envelope().lock();
    assert_eq!(
        b"sender@example.org",
        envelope.get_sender().unwrap().get_address()
    );
    let recipients: Vec<Vec<u8>> = envelope
        .get_recipients()
        .iter()
        .map(|address| address.get_address().to_owned())
        .collect();
    assert_eq!(vec![b"redirected@example.org".to_vec()], recipients);
}

#[test]
fn testTheSmtpTransportsAreStoppedWhenTheKernelShutsDown() {
    let stream = DummyStream::default();
    let kernel = test_shutdown_mailer_kernel(&Arc::new(VarDir::new()), &stream).boot();
    // the transports outlive the kernel, as they would in a reference cycle
    let _transports = get(&kernel, "test.mailer.transports");

    mailer_of(&get(&kernel, "test.mailer"))
        .expect("a mailer")
        .send(&email(), None)
        .unwrap();
    assert!(!stream.is_closed());

    call_method(&get(&kernel, "services_resetter"), "reset", &[]).unwrap();
    assert!(!stream.is_closed());

    kernel.shutdown().unwrap();
    assert!(stream.is_closed());
}

#[test]
fn testTheTransportsAreRegisteredFromTheDsn() {
    let container = load(php_array!["dsn" => "smtp://example.com"]);

    assert!(container.has_alias("mailer"));
    assert!(container.has_alias("mailer.default_transport"));
    assert_eq!(
        Value::Array(php_array!["main" => "smtp://example.com"]),
        argument(&container, "mailer.transports", 0)
    );
    assert_eq!(
        php_array![php_array!["method" => "close", "on_shutdown" => "only"]],
        container
            .get_definition("mailer.transports")
            .unwrap()
            .tag("kernel.reset")
    );
}

#[test]
fn testTheTransportsAreRegisteredFromTheTransportsOption() {
    let transports = php_array![
        "transport1" => "smtp://example1.com",
        "transport2" => "smtp://example2.com",
    ];
    let container = load(php_array!["transports" => transports.clone()]);

    assert_eq!(
        Value::Array(transports),
        argument(&container, "mailer.transports", 0)
    );
}

#[test]
fn testTheEnvelopeListenerIsWiredWithTheConfiguredAddresses() {
    let container = load(php_array![
        "dsn" => "smtp://example.com",
        "envelope" => php_array![
            "sender" => "sender@example.org",
            "recipients" => php_array!["redirected@example.org"],
            "allowed_recipients" => php_array!["foobar@example\\.org"],
        ],
    ]);

    let argument = |index| argument(&container, "mailer.envelope_listener", index);
    assert_eq!(Value::from("sender@example.org"), argument(0));
    assert_eq!(
        Value::Array(php_array!["redirected@example.org"]),
        argument(1)
    );
    assert_eq!(
        Value::Array(php_array!["foobar@example\\.org"]),
        argument(2)
    );
}

#[test]
fn testTheDefaultMessageBusIsUsed() {
    let container = load(PhpArray::new());

    assert_equals(
        &Value::from(Reference::with_behavior(
            "messenger.default_bus",
            InvalidBehavior::Null,
        )),
        &argument(&container, "mailer.mailer", 1),
        "the bus",
    );
}

#[test]
fn testTheConfiguredMessageBusIsUsed() {
    let container = load(php_array!["message_bus" => "app.another_bus"]);

    assert_equals(
        &Value::from(Reference::new("app.another_bus")),
        &argument(&container, "mailer.mailer", 1),
        "the bus",
    );
}

#[test]
fn testTheMessageBusCanBeDisabled() {
    let container = load(php_array!["message_bus" => false]);

    assert_eq!(Value::Null, argument(&container, "mailer.mailer", 1));
}

#[test]
fn testTheRateLimiterOfATransportIsWired() {
    let container = load(php_array![
        "transports" => php_array![
            "main" => php_array![
                "dsn" => "smtp://example.com",
                "rate_limiter" => "foo_limiter",
            ],
        ],
    ]);

    let locators = argument(&container, "mailer.rate_limiter_locator", 0);
    assert_equals(
        &Value::from(Reference::new("limiter.foo_limiter")),
        tree::get(&locators, "main").unwrap(),
        "the limiter",
    );
}

#[test]
fn testTheRateLimiterLocatorIsDroppedWhenNoTransportIsLimited() {
    let container = load(php_array!["dsn" => "smtp://example.com"]);

    assert!(!container.has_definition("mailer.rate_limiter_locator"));
}

#[test]
fn testTheHeadersAreAddedToTheMessageListener() {
    let container = load(php_array![
        "dsn" => "smtp://example.com",
        "headers" => php_array!["from" => "from@example.org", "X-Custom" => "foo"],
    ]);

    assert_eq!(
        php_array![
            php_array!["addHeader", php_array!["from", "from@example.org"]],
            php_array!["addHeader", php_array!["X-Custom", "foo"]],
        ],
        header_calls(&container)
    );
}

#[test]
fn testAHeaderAcceptsAListOfAddresses() {
    let container = load(php_array![
        "dsn" => "smtp://example.com",
        "headers" => php_array![
            "bcc" => php_array!["bcc1@example.org", "bcc2@example.org"],
        ],
    ]);

    assert_eq!(
        php_array![php_array![
            "addHeader",
            php_array!["bcc", php_array!["bcc1@example.org", "bcc2@example.org"]],
        ],],
        header_calls(&container)
    );
}

#[test]
fn testTheHeadersAcceptEnvVars() {
    let mut container = ContainerBuilder::with_parameter_bag(
        ParameterBag::env_placeholder(&php_array![
            "kernel.debug" => false,
            "env(MAILER_FROM)" => "from@example.org",
            "env(MAILER_BCC)" => "[\"bcc1@example.org\", \"bcc2@example.org\"]",
        ])
        .unwrap(),
    );
    container.set_class_registry(registry(classes));
    container.set_env_var_resolver(Arc::new(GlobalsEnvVarResolver(Arc::new(Mutex::new(
        symfony_dotenv::Globals::default(),
    )))));
    let extension = MailerBundle::bundle()
        .get_container_extension()
        .unwrap()
        .expect("an extension");
    let alias = extension.get_alias();
    container.register_extension(extension);
    container
        .load_from_extension(
            &alias,
            Some(php_array![
                "dsn" => "smtp://example.com",
                "headers" => php_array![
                    "From" => "%env(MAILER_FROM)%",
                    "Bcc" => "%env(json:MAILER_BCC)%",
                ],
            ]),
        )
        .unwrap();
    MergeExtensionConfigurationPass::new()
        .process(&mut container)
        .unwrap();

    let headers = Value::new_object(HeadersObject::default());
    for call in header_calls(&container).values() {
        let method = tree::get_index(call, 0).expect("a method name");
        let arguments = tree::get_index(call, 1).cloned().expect("arguments");
        let arguments = container
            .resolve_env_placeholders(arguments, &EnvFormat::Resolve, None)
            .unwrap();
        let arguments: Vec<Value> = arguments
            .as_array()
            .expect("an array")
            .values()
            .cloned()
            .collect();
        let method = method.to_php_string().unwrap();
        call_method(&headers, &method.to_string_lossy(), &arguments).unwrap();
    }

    let headers = HeadersObject::of(&headers).expect("headers");
    let body = |headers: &Headers, name: &str| {
        let body = headers.get(name).expect("a header").get_body_as_string();
        String::from_utf8(body.unwrap()).unwrap()
    };
    assert_eq!("from@example.org", body(&headers, "From"));
    assert_eq!("bcc1@example.org, bcc2@example.org", body(&headers, "Bcc"));
}

#[rstest]
#[case(Value::Null, "null")]
#[case(Value::Bool(true), "bool")]
fn testAHeaderWithoutAValueIsRejected(#[case] value: Value, #[case] r#type: &str) {
    let error = try_load(
        php_array!["dsn" => "smtp://example.com", "headers" => php_array!["X-Foo" => value]],
        false,
    )
    .map(drop)
    .expect_err("the header has no value");

    assert_eq!(INVALID_TYPE_EXCEPTION, error.class());
    let expected = format!(
        "Invalid type for path \"mailer.headers.X-Foo\". Expected \"array\", but got \"{type}\""
    );
    assert!(error.message().contains(&expected), "{}", error.message());
}

#[rstest]
#[case::string(php_array!["From" => "from@example.org", "X-Custom" => "foo"], true)]
#[case::list_of_addresses(php_array![
    "Bcc" => php_array!["bcc1@example.org", "bcc2@example.org"],
], true)]
#[case::value_key(php_array![
    "Bcc" => php_array!["value" => php_array!["bcc1@example.org"]],
], true)]
#[case::integer(php_array!["X-Priority" => 1], false)]
#[case::null(php_array!["X-Foo" => Value::Null], false)]
#[case::boolean(php_array!["X-Foo" => true], false)]
#[case::scalar("from@example.org", false)]
fn testTheJsonSchemaDescribesTheShapesOfHeaders(
    #[case] headers: impl Into<Value>,
    #[case] valid: bool,
) {
    let tree = Configuration::new(Arc::new(MailerBundle), None, "mailer")
        .get_config_tree_builder()
        .expect("a tree builder")
        .build_tree()
        .expect("a tree");
    let schema = JsonSchemaDumper::default()
        .dump(&tree, &PhpArray::new())
        .expect("a schema");
    let dir = VarDir::new();
    std::fs::create_dir_all(dir.path()).unwrap();
    let schema_file = format!("{}/schema.json", dir.path());
    let json = php2rs_compatibility_tools::value::json::encode(&Value::Array(schema), 0, 512)
        .expect("JSON");
    std::fs::write(&schema_file, json.json.expect("JSON")).unwrap();

    let data = Value::Array(php_array!["headers" => headers.into()]);
    let errors = SchemaValidator::new()
        .validate(&data, &PhpString::from(schema_file.as_str()), None)
        .expect("a schema");

    assert_eq!(valid, errors.is_empty(), "{errors:?}");
}

#[test]
fn testTheMessageListenerIsDroppedWhenNoHeaderIsConfigured() {
    let container = load(php_array!["dsn" => "smtp://example.com"]);

    assert!(!container.has_definition("mailer.message_listener"));
}

#[test]
fn testTrackingAddsATrackingHeader() {
    let container = load(php_array![
        "tracking" => php_array!["opens" => false, "clicks" => false],
    ]);

    let calls = header_calls(&container);
    assert_eq!(1, calls.len());
    let call = calls.get(&Key::Int(0)).expect("a call");
    assert_eq!(Some(&Value::from("add")), tree::get_index(call, 0));
    let header = tree::get_index(call, 1)
        .and_then(|arguments| tree::get_index(arguments, 0))
        .and_then(Definition::from_value)
        .expect("a definition");
    assert_eq!(Some(TrackingHeader::CLASS), header.class().as_deref());
    assert_eq!(php_array![false, false], header.arguments());
}

#[test]
fn testTrackingYieldsToAnExplicitTrackingHeader() {
    let container = load(php_array![
        "tracking" => php_array!["opens" => true],
        "headers" => php_array!["X-Track" => "opens=true; clicks=default"],
    ]);

    assert_eq!(
        php_array![php_array![
            "addHeader",
            php_array!["X-Track", "opens=true; clicks=default"],
        ],],
        header_calls(&container)
    );
}

#[test]
fn testTheSmimeEncrypterIsWiredWithAnInMemoryRepository() {
    let container = load(php_array![
        "smime_encrypter" => php_array![
            "certificates" => php_array!["r1@example.com" => "/path/to/r1.crt"],
            "on_missing_certificate" => "fail",
            "encrypt_for_sender" => true,
        ],
    ]);

    let repository = container
        .get_definition("mailer.smime_encrypter.repository")
        .unwrap();
    assert_eq!(
        Some(IN_MEMORY_SMIME_CERTIFICATE_REPOSITORY),
        repository.class().as_deref()
    );
    assert_eq!(
        Value::Array(php_array!["r1@example.com" => "/path/to/r1.crt"]),
        repository.argument(0).unwrap()
    );

    let listener = "mailer.smime_encrypter.listener";
    assert_eq!(Value::from("fail"), argument(&container, listener, 2));
    assert_eq!(Value::Bool(true), argument(&container, listener, 3));
}

#[test]
fn testTheSmimeEncrypterIsWiredWithTheConfiguredRepository() {
    let container = load(php_array![
        "smime_encrypter" => php_array!["repository" => "my_repository"],
    ]);

    assert_eq!(
        "my_repository",
        container
            .get_alias("mailer.smime_encrypter.repository")
            .unwrap()
            .id()
    );

    let listener = "mailer.smime_encrypter.listener";
    assert_eq!(
        Value::from("send_unencrypted"),
        argument(&container, listener, 2)
    );
    assert_eq!(Value::Bool(false), argument(&container, listener, 3));
}

#[test]
fn testThePgpSignerAndEncrypterAreWired() {
    let container = load(php_array![
        "pgp_signer" => php_array![
            "secret_key" => "/path/to/secret.asc",
            "public_key" => "/path/to/public.asc",
            "passphrase" => "passphrase",
            "digest_algorithm" => "SHA256",
        ],
        "pgp_encrypter" => php_array![
            "keys" => php_array!["r1@example.com" => "/path/to/r1.asc"],
            "cipher_algorithm" => "AES192",
            "hide_recipients" => true,
            "on_missing_key" => "skip",
            "encrypt_for_sender" => true,
        ],
    ]);

    let signer = |index| argument(&container, "mailer.pgp_signer", index);
    assert_eq!(Value::from("/path/to/secret.asc"), signer(0));
    assert_eq!(Value::from("/path/to/public.asc"), signer(1));
    assert_eq!(Value::from("passphrase"), signer(2));
    assert_eq!(
        Value::Array(php_array!["binary" => "gpg", "digest_algorithm" => "SHA256"]),
        signer(3)
    );

    let repository = container
        .get_definition("mailer.pgp_encrypter.repository")
        .unwrap();
    assert_eq!(
        Some(IN_MEMORY_PGP_PUBLIC_KEY_REPOSITORY),
        repository.class().as_deref()
    );
    assert_eq!(
        Value::Array(php_array!["r1@example.com" => "/path/to/r1.asc"]),
        repository.argument(0).unwrap()
    );

    assert_eq!(
        Value::Array(php_array![
            "binary" => "gpg",
            "cipher_algorithm" => "AES192",
            "timeout" => 60.0,
            "hide_recipients" => true,
        ]),
        argument(&container, "mailer.pgp_encrypter", 0)
    );

    let listener = "mailer.pgp_encrypter.listener";
    assert_eq!(Value::from("skip"), argument(&container, listener, 2));
    assert_eq!(Value::Bool(true), argument(&container, listener, 3));
}

#[test]
fn testTheSignersAreDroppedWhenDisabled() {
    let container = load(PhpArray::new());

    for signer in ["dkim_signer", "smime_signer", "pgp_signer", "pgp_encrypter"] {
        assert!(
            !container.has_definition(&format!("mailer.{signer}")),
            "{signer}"
        );
        assert!(
            !container.has_definition(&format!("mailer.{signer}.listener")),
            "{signer}"
        );
    }

    assert!(!container.has_definition("mailer.smime_encrypter.listener"));
}

#[test]
fn testTheWebhookRequestParsersAreRegistered() {
    let container = load(PhpArray::new());

    assert!(container.has_definition("mailer.webhook.request_parser.mailgun"));
}

#[test]
fn testTheWebhookRequestParsersAreAutowiredByTarget() {
    let mut container = load(PhpArray::new());
    container
        .register("test.consumer", Some(MAILER_WEBHOOK_CONSUMER))
        .unwrap()
        .set_autowired(true);

    AutowirePass::new(true).process(&mut container).unwrap();

    let parser = reference_id(&argument(&container, "test.consumer", 0));
    assert_eq!(
        Some(MAILGUN_REQUEST_PARSER),
        container
            .find_definition(&parser)
            .unwrap()
            .class()
            .as_deref()
    );
    assert!(
        container
            .get_alias(MAILGUN_REQUEST_PARSER)
            .unwrap()
            .is_deprecated()
    );
}

#[test]
fn testTheWebhookRequestParsersAreGivenTheClock() {
    let container = load(PhpArray::new());
    let clock = Value::from(Reference::with_behavior("clock", InvalidBehavior::Null));

    let parser = |provider: &str| {
        container
            .get_definition(&format!("mailer.webhook.request_parser.{provider}"))
            .unwrap()
    };
    for (provider, index) in [
        ("ahasend", 1),
        ("mailgun", 1),
        ("mailomat", 2),
        ("resend", 1),
        ("sendgrid", 1),
        ("sweego", 1),
    ] {
        assert_equals(&clock, &parser(provider).argument(index).unwrap(), provider);
    }
    assert_equals(
        &clock,
        &parser("scaleway").argument("$clock").unwrap(),
        "scaleway",
    );
}

#[test]
fn testTheScalewayRequestParserCachesTheCertificatesInTheWebhookPool() {
    let container = load(PhpArray::new());

    assert_equals(
        &Value::from(Reference::with_behavior(
            "cache.mailer.webhook",
            InvalidBehavior::Null,
        )),
        &argument(&container, "mailer.webhook.request_parser.scaleway", 2),
        "the cache",
    );

    let pool = container.get_definition("cache.mailer.webhook").unwrap();
    assert_eq!(Some("cache.app"), pool.parent().as_deref());
    assert_eq!(
        php_array![
            "cache.pool" => php_array![PhpArray::new()],
            "kernel.test_state" => php_array![php_array!["method" => "clear"]],
            "container.remove_if_missing" => php_array![php_array!["service" => "cache.app"]],
        ],
        pool.tags()
    );
}

#[rstest]
#[case(false)]
#[case(true)]
fn testTheDataCollectorGoesWithTheProfiler(#[case] debug: bool) {
    let mut container = try_load(PhpArray::new(), debug).unwrap();
    ContainerRemoveMissingDependenciesPass
        .process(&mut container)
        .unwrap();
    assert!(!container.has_definition("mailer.data_collector"));

    let mut container = try_load(PhpArray::new(), debug).unwrap();
    container.register("profiler", Some("stdClass")).unwrap();
    ContainerRemoveMissingDependenciesPass
        .process(&mut container)
        .unwrap();
    assert!(container.has_definition("mailer.data_collector"));
}

#[test]
fn testNothingIsRegisteredWhenDisabled() {
    let container = load(php_array!["enabled" => false]);

    assert!(!container.has_definition("mailer.mailer"));
    assert!(!container.has_definition("mailer.transports"));
    assert!(!container.has_definition("console.command.mailer_test"));
}
