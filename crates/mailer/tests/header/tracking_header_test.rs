//! Upstream: symfony/mailer Tests/Header/TrackingHeaderTest.php

use php2rs_rustfony_mailer::header::TrackingHeader;
use symfony_mime::header::{Header, Headers};

/// `new TrackingHeader($opens, $clicks)` in new `Headers`.
fn headers(opens: Option<bool>, clicks: Option<bool>) -> Headers {
    let mut headers = Headers::default();
    headers
        .add(Header::Unstructured(
            TrackingHeader::create(opens, clicks).expect("header"),
        ))
        .expect("header");
    headers
}

/// The header's name and its text.
fn name_and_text(headers: &Headers) -> (String, String) {
    let header = headers.get("X-Track").expect("the header");
    assert!(TrackingHeader::is(header));
    (
        header.get_name().to_owned(),
        String::from_utf8(header.to_string().expect("text")).expect("ASCII"),
    )
}

fn plain(value: &str) -> TrackingHeader {
    let mut headers = Headers::default();
    headers.add_text_header("X-Track", value).expect("header");
    TrackingHeader::from_headers(&headers).expect("the header")
}

#[test]
fn testBothFlagsDefaultToNull() {
    let headers = headers(None, None);
    let header = TrackingHeader::from_headers(&headers).expect("the header");

    assert_eq!(None, header.get_opens());
    assert_eq!(None, header.get_clicks());
    assert_eq!(
        (
            "X-Track".to_owned(),
            "X-Track: opens=default; clicks=default".to_owned()
        ),
        name_and_text(&headers)
    );
}

#[test]
fn testFlagsAreExposedAndSerialized() {
    let headers = headers(Some(true), Some(false));
    let header = TrackingHeader::from_headers(&headers).expect("the header");

    assert_eq!(Some(true), header.get_opens());
    assert_eq!(Some(false), header.get_clicks());
    assert_eq!(
        "X-Track: opens=true; clicks=false",
        name_and_text(&headers).1
    );
}

#[test]
fn testFromHeadersReturnsNullWithoutHeader() {
    assert_eq!(None, TrackingHeader::from_headers(&Headers::default()));
}

#[test]
fn testFromHeadersReturnsTheInstance() {
    assert_eq!(
        Some(TrackingHeader::new(Some(true), None)),
        TrackingHeader::from_headers(&headers(Some(true), None))
    );
}

#[test]
fn testFromHeadersParsesAPlainTextHeader() {
    let header = plain("opens=false; clicks=default");

    assert_eq!(Some(false), header.get_opens());
    assert_eq!(None, header.get_clicks());
}

#[test]
fn testFromHeadersToleratesMalformedValues() {
    let header = plain("yes please");

    assert_eq!(None, header.get_opens());
    assert_eq!(None, header.get_clicks());
}
