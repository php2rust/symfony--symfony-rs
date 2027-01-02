//! MessageConverterTest.php at symfony/mime v8.2.3. `assertSame()` of
//! the e-mail given back compares values; `$cachedBody` is not compared
//! by `Email`'s `PartialEq` (the test sets it to null on both sides).
//!
//! Upstream: symfony/mime Tests/MessageConverterTest.php

use php2rs_rustfony_mime::part::{Body, DataPart};
use php2rs_rustfony_mime::{Email, Message, MessageConverter};

use crate::common::{assert_matches_format, fixture};

fn gif() -> Vec<u8> {
    std::fs::read(String::from_utf8(fixture("mimetypes/test.gif")).unwrap()).unwrap()
}

fn part(name: &str, inline: bool) -> DataPart {
    let mut part = DataPart::new(gif(), Some(name.as_bytes()), Some("image/gif"), None).unwrap();
    if inline {
        part.as_inline();
    }
    part
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "a string body for text() and html()"
)]
fn body(value: &str) -> Option<Body> {
    Some(value.into())
}

const HTML: &str = "HTML content <img src=\"cid:test.jpg\" />";

#[test]
fn testToEmail() {
    let mut email = Email::default();
    email
        .from(["fabien@symfony.com"])
        .unwrap()
        .to(["you@example.com"])
        .unwrap();
    assert_eq!(
        email,
        MessageConverter::to_email(email.clone().into()).unwrap()
    );

    let with = |f: &dyn Fn(&mut Email)| {
        let mut e = email.clone();
        f(&mut e);
        assert_conversion(e);
    };
    with(&|e| {
        e.text(body("text content"), "utf-8").unwrap();
    });
    with(&|e| {
        e.html(body(HTML), "utf-8").unwrap();
    });
    with(&|e| {
        e.text(body("text content"), "utf-8").unwrap();
        e.html(body(HTML), "utf-8").unwrap();
    });
    with(&|e| {
        e.text(body("text content"), "utf-8").unwrap();
        e.html(body(HTML), "utf-8").unwrap();
        e.add_part(part("test.jpg", true));
    });
    with(&|e| {
        e.text(body("text content"), "utf-8").unwrap();
        e.html(body(HTML), "utf-8").unwrap();
        e.add_part(part("test_attached.jpg", false));
    });
    with(&|e| {
        e.text(body("text content"), "utf-8").unwrap();
        e.html(body(HTML), "utf-8").unwrap();
        e.add_part(part("test.jpg", true));
        e.add_part(part("test_attached.jpg", false));
    });
    with(&|e| {
        e.text(body("text content"), "utf-8").unwrap();
        e.add_part(part("test_attached.jpg", false));
    });
    with(&|e| {
        e.html(body(HTML), "utf-8").unwrap();
        e.add_part(part("test_attached.jpg", false));
    });
    with(&|e| {
        e.html(body(HTML), "utf-8").unwrap();
        e.add_part(part("test.jpg", true));
    });
    with(&|e| {
        e.text(body("text content"), "utf-8").unwrap();
        e.add_part(part("test_attached.jpg", true));
    });
}

fn assert_conversion(mut expected: Email) {
    let message = Message::new(
        Some(expected.get_headers().clone()),
        Some(expected.generate_body().unwrap()),
    );
    let mut converted = MessageConverter::to_email(message.into()).unwrap();
    if let Some(Body::String(html)) = expected.get_html_body()
        && !html.is_empty()
        && html.as_slice() != b"0"
    {
        let format = String::from_utf8(html.clone())
            .unwrap()
            .replace("cid:test.jpg", "cid:%s");
        let Some(Body::String(converted_html)) = converted.get_html_body() else {
            panic!("no HTML body");
        };
        assert_matches_format(&format, &String::from_utf8(converted_html.clone()).unwrap());
        expected.html(body("HTML content"), "utf-8").unwrap();
        converted.html(body("HTML content"), "utf-8").unwrap();
    }

    assert_eq!(expected, converted);
}
