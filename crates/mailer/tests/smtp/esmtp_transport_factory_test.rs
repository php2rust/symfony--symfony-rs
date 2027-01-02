//! Upstream: symfony/mailer Tests/Transport/Smtp/EsmtpTransportFactoryTest.php
//! (and the tests of Test/AbstractTransportFactoryTestCase.php)
//!
//! `assertEquals()` of two transports compares their properties: here
//! their `Debug` text, which lists them.

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_mailer::transport::smtp::stream::SocketStream;
use php2rs_rustfony_mailer::transport::smtp::{EsmtpTransport, EsmtpTransportFactory};
use php2rs_rustfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};
use psr_log::NullLogger;
use rstest::rstest;

/// `self::USER`.
const USER: &str = "u$er";
/// `self::PASSWORD`.
const PASSWORD: &str = "pa$s";

/// `getFactory()`: `new EsmtpTransportFactory(null, new
/// MockHttpClient(), new NullLogger())`.
fn get_factory() -> EsmtpTransportFactory {
    EsmtpTransportFactory::new(AbstractTransportFactory::new(
        None,
        Some(Arc::new(NullLogger)),
    ))
}

fn dsn(scheme: &str, host: &str) -> Dsn {
    Dsn::new(scheme, host, None, None, None, PhpArray::new())
}

fn dsn_with(
    scheme: &str,
    host: &str,
    user: &str,
    password: &str,
    port: i64,
    options: PhpArray,
) -> Dsn {
    Dsn::new(
        scheme,
        host,
        Some(user.to_owned()),
        Some(password.to_owned()),
        Some(port),
        options,
    )
}

/// `new EsmtpTransport($host, $port, $tls, null, $logger)`.
fn esmtp(host: &str, port: i64, tls: bool) -> EsmtpTransport {
    EsmtpTransport::new(
        host,
        port,
        Some(tls),
        None,
        Some(Arc::new(NullLogger)),
        None,
        None,
    )
}

/// Changes the `SocketStream` of `transport`.
fn with_socket(transport: &EsmtpTransport, f: impl FnOnce(&mut SocketStream)) {
    transport.with_stream(|stream| {
        let stream: &mut dyn Any = stream;
        f(stream
            .downcast_mut::<SocketStream>()
            .expect("a SocketStream"));
    });
}

/// `$streamOptions['ssl'][$name] = $value` for each pair.
fn with_ssl(transport: &EsmtpTransport, pairs: &[(&str, Value)]) {
    with_socket(transport, |stream| {
        let mut options = stream.get_stream_options().clone();
        let mut ssl = PhpArray::new();
        for (name, value) in pairs {
            ssl.insert(*name, value.clone());
        }
        options.insert("ssl", Value::Array(ssl));
        stream.set_stream_options(options);
    });
}

fn no_verify() -> EsmtpTransport {
    let transport = esmtp("example.com", 465, true);
    with_ssl(
        &transport,
        &[
            ("verify_peer", Value::Bool(false)),
            ("verify_peer_name", Value::Bool(false)),
        ],
    );
    transport
}

fn fingerprint() -> EsmtpTransport {
    let transport = esmtp("example.com", 465, true);
    with_ssl(
        &transport,
        &[(
            "peer_fingerprint",
            Value::string("6A1CF3B08D175A284C30BC10DE19162307C7286E"),
        )],
    );
    transport
}

fn no_auto_tls(port: i64, tls: bool) -> EsmtpTransport {
    let transport = esmtp("example.com", port, tls);
    transport.set_auto_tls(false);
    transport
}

/// `$transport->getStream()->setTimeout($timeout)`.
fn with_timeout(port: i64, tls: bool, timeout: f64) -> EsmtpTransport {
    let transport = esmtp("example.com", port, tls);
    with_socket(&transport, |stream| stream.set_timeout(timeout));
    transport
}

fn require_tls() -> EsmtpTransport {
    let transport = esmtp("example.com", 465, true);
    transport.set_require_tls(true);
    transport
}

#[rstest]
#[case::smtp(dsn("smtp", "example.com"), true)]
#[case::smtps(dsn("smtps", "example.com"), true)]
#[case::api(dsn("api", "example.com"), false)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, get_factory().supports(&dsn));
}

#[rstest]
#[case::smtp(dsn("smtp", "localhost"), esmtp("localhost", 25, false))]
#[case::auto_tls_empty(Dsn::from_string("smtp://localhost?auto_tls=").unwrap(), esmtp("localhost", 25, false))]
#[case::credentials(
    dsn_with("smtps", "example.com", USER, PASSWORD, 99, PhpArray::new()),
    {
        let t = esmtp("example.com", 99, true);
        t.set_username(USER);
        t.set_password(PASSWORD);
        t
    }
)]
#[case::credentials_equal_to_zero(Dsn::from_string("smtp://0:0@localhost").unwrap(), {
    let transport = esmtp("localhost", 25, false);
    transport.set_username("0");
    transport.set_password("0");
    transport
})]
#[case::smtps(dsn("smtps", "example.com"), esmtp("example.com", 465, true))]
#[case::smtps_465(
    dsn_with("smtps", "example.com", "", "", 465, PhpArray::new()),
    esmtp("example.com", 465, true)
)]
#[case::verify_peer_false(dsn_with("smtps", "example.com", "", "", 465, php_array!["verify_peer" => false]), no_verify())]
#[case::verify_peer_string_false(dsn_with("smtps", "example.com", "", "", 465, php_array!["verify_peer" => "false"]), no_verify())]
#[case::verify_peer_0(Dsn::from_string("smtps://:@example.com?verify_peer=0").unwrap(), no_verify())]
#[case::verify_peer_empty(Dsn::from_string("smtps://:@example.com?verify_peer=").unwrap(), esmtp("example.com", 465, true))]
#[case::peer_fingerprint(dsn_with("smtps", "example.com", "", "", 465, php_array!["peer_fingerprint" => "6A1CF3B08D175A284C30BC10DE19162307C7286E"]), fingerprint())]
#[case::peer_fingerprint_query(Dsn::from_string("smtps://:@example.com?peer_fingerprint=6A1CF3B08D175A284C30BC10DE19162307C7286E").unwrap(), fingerprint())]
#[case::local_domain(
    dsn_with("smtps", "example.com", "", "", 465, php_array!["local_domain" => "example.com"]),
    {
        let t = esmtp("example.com", 465, true);
        t.set_local_domain("example.com").unwrap();
        t
    }
)]
#[case::max_per_second(
    dsn_with("smtps", "example.com", "", "", 465, php_array!["max_per_second" => "2"]),
    {
        let t = esmtp("example.com", 465, true);
        t.base().set_max_per_second(2.0);
        t
    }
)]
#[case::restart_threshold(
    dsn_with("smtps", "example.com", "", "", 465, php_array!["restart_threshold" => "10", "restart_threshold_sleep" => "1"]),
    {
        let t = esmtp("example.com", 465, true);
        t.set_restart_threshold(10, 1);
        t
    }
)]
#[case::ping_threshold(
    dsn_with("smtps", "example.com", "", "", 465, php_array!["ping_threshold" => "10"]),
    {
        let t = esmtp("example.com", 465, true);
        t.set_ping_threshold(10);
        t
    }
)]
#[case::timeout(
    Dsn::from_string("smtps://:@example.com:465?timeout=10").unwrap(),
    with_timeout(465, true, 10.0)
)]
#[case::timeout_fraction(
    Dsn::from_string("smtp://:@example.com:25?timeout=2.5").unwrap(),
    with_timeout(25, false, 2.5)
)]
#[case::auto_tls_false(dsn_with("smtp", "example.com", "", "", 25, php_array!["auto_tls" => false]), no_auto_tls(25, false))]
#[case::auto_tls_false_port_0(dsn_with("smtp", "example.com", "", "", 0, php_array!["auto_tls" => false]), no_auto_tls(25, false))]
#[case::auto_tls_query(Dsn::from_string("smtp://:@example.com?auto_tls=false").unwrap(), no_auto_tls(25, false))]
#[case::auto_tls_port_465(Dsn::from_string("smtp://:@example.com:465?auto_tls=false").unwrap(), no_auto_tls(465, false))]
#[case::source_ip(
    Dsn::from_string("smtps://:@example.com:465?source_ip=0.0.0.0").unwrap(),
    {
        let t = esmtp("example.com", 465, true);
        with_socket(&t, |s| s.set_source_ip("0.0.0.0"));
        t
    }
)]
#[case::source_ip_v6(
    Dsn::from_string("smtps://:@example.com:465?source_ip=[2606:4700:20::681a:5fb]").unwrap(),
    {
        let t = esmtp("example.com", 465, true);
        with_socket(&t, |s| s.set_source_ip("[2606:4700:20::681a:5fb]"));
        t
    }
)]
#[case::require_tls(dsn_with("smtps", "example.com", "", "", 465, php_array!["require_tls" => true]), require_tls())]
#[case::require_tls_query(Dsn::from_string("smtps://:@example.com?require_tls=true").unwrap(), require_tls())]
fn testCreate(#[case] dsn: Dsn, #[case] transport: EsmtpTransport) {
    let created = get_factory().create_esmtp(&dsn).expect("a transport");
    assert_eq!(format!("{transport:?}"), format!("{created:?}"));
    // assertStringMatchesFormat($scheme.'://%S'.$host.'%S', (string) $transport)
    let name = transport.to_string();
    let rest = name
        .strip_prefix(&format!("{}://", dsn.get_scheme()))
        .expect("the scheme");
    assert!(rest.contains(dsn.get_host()), "{name}");
}

#[rstest]
#[case::null(dsn("null", ""))]
fn testUnsupportedSchemeException(#[case] dsn: Dsn) {
    let Err(error) = get_factory().create(&dsn) else {
        panic!("an unsupported scheme");
    };
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\UnsupportedSchemeException"));
}

#[rstest]
#[case::zero("0")]
#[case::negative("-1")]
#[case::text("abc")]
fn testInvalidTimeout(#[case] timeout: &str) {
    let dsn = Dsn::from_string(&format!("smtp://example.com?timeout={timeout}")).unwrap();

    let error = get_factory().create_esmtp(&dsn).expect_err("not valid");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException"));
    assert_eq!(
        format!(
            "The \"timeout\" option is not valid: it must be a positive number of seconds, \"{timeout}\" given."
        ),
        error.message()
    );
}

/// The transport of the DSN, and the deprecation for the option.
fn create_with_deprecation(dsn: &str, option: &str) -> EsmtpTransport {
    let dsn = Dsn::from_string(dsn).unwrap();
    let (transport, deprecations) =
        symfony_deprecation_contracts::collect(|| get_factory().create_esmtp(&dsn));
    assert_eq!(
        vec![format!(
            "Since symfony/mailer 8.2: Value \"ture\" of the \"{option}\" DSN option is not a boolean; reading it as false is deprecated and will throw in 9.0."
        )],
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message).into_owned())
            .collect::<Vec<_>>()
    );
    transport.expect("a transport")
}

#[test]
fn testNonBooleanVerifyPeerOption() {
    let transport = create_with_deprecation("smtps://example.com?verify_peer=ture", "verify_peer");

    assert_eq!(format!("{:?}", no_verify()), format!("{transport:?}"));
}

#[test]
fn testNonBooleanAutoTlsOption() {
    let transport = create_with_deprecation("smtp://example.com?auto_tls=ture", "auto_tls");

    assert!(!transport.is_auto_tls());
}
