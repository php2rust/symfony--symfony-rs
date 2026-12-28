//! Upstream: symfony/notifier Tests/Transport/AbstractTransportTest.php

use php2rs_rustfony_notifier::transport::AbstractTransport;

/// `new DummySchemeTransport(new MockHttpClient())`.
fn dummy_scheme_transport() -> AbstractTransport {
    AbstractTransport::new(None)
}

#[test]
fn testSchemeIsHttpsByDefault() {
    assert_eq!("https", dummy_scheme_transport().http_scheme());
}

#[test]
fn testSetSslSwitchesTheScheme() {
    let transport = dummy_scheme_transport();

    assert_eq!("http", transport.set_ssl(Some(false)).http_scheme());
    assert_eq!("https", transport.set_ssl(Some(true)).http_scheme());
}

#[test]
fn testSetSslNullRestoresTheTransportDefault() {
    let transport = dummy_scheme_transport();
    transport.set_ssl(Some(false));

    assert_eq!("https", transport.set_ssl(None).http_scheme());
}

#[test]
fn testTransportCanDefaultToHttp() {
    // `new DummyPlainHttpTransport(new MockHttpClient())`
    let transport = dummy_scheme_transport().without_ssl();

    assert_eq!("http", transport.http_scheme());
    assert_eq!("https", transport.set_ssl(Some(true)).http_scheme());
    assert_eq!("http", transport.set_ssl(None).http_scheme());
}
