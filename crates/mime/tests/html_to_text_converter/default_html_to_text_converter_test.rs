//! DefaultHtmlToTextConverterTest.php at symfony/mime v8.2.3.
//!
//! Upstream: symfony/mime Tests/HtmlToTextConverter/DefaultHtmlToTextConverterTest.php

use std::time::{Duration, Instant};

use php2rs_rustfony_mime::html_to_text_converter::{
    DefaultHtmlToTextConverter, HtmlToTextConverterInterface,
};

#[test]
fn testConvert() {
    let converter = DefaultHtmlToTextConverter::new();
    assert_eq!(
        b"HTML".as_slice(),
        converter
            .convert(
                b"<head><meta charset=\"utf-8\"></head><b>HTML</b><style>css</style>",
                "UTF-8"
            )
            .unwrap()
    );
}

fn convert(html: &[u8], charset: &str) -> Vec<u8> {
    DefaultHtmlToTextConverter::new()
        .convert(html, charset)
        .unwrap()
}

#[test]
fn testConvertDecodesEntities() {
    assert_eq!(
        "Tom & Jerry's \"café\" © <b>".as_bytes(),
        convert(
            b"<p>Tom &amp; Jerry&#039;s &quot;caf&eacute;&quot; &copy; &lt;b&gt;</p>",
            "UTF-8"
        )
    );
}

#[test]
fn testConvertDecodesEntitiesInTheCharsetOfTheHtml() {
    // mb_convert_encoding($string, 'ISO-8859-2', 'UTF-8')
    let latin2 = |text: &str| encoding_rs::ISO_8859_2.encode(text).0.into_owned();
    assert_eq!(
        latin2("Zażółć & gęślą jaźń"),
        convert(
            &latin2("<p>Zażółć &amp; gęślą ja&zacute;ń</p>"),
            "iso-8859-2"
        )
    );
}

#[test]
fn testConvertKeepsEntitiesInACharsetUnknownToMbstring() {
    assert_eq!(
        b"Tom &amp; Jerry".to_vec(),
        convert(b"<p>Tom &amp; Jerry</p>", "windows-1250")
    );
}

#[test]
fn testConvertWithManyUnclosedTags() {
    let html = format!("{}<head>head</head><b>HTML</b>", "<style>".repeat(40_000));

    let start = Instant::now();
    let text = convert(html.as_bytes(), "UTF-8");

    assert!(start.elapsed() < Duration::from_secs(1));
    assert_eq!(b"HTML".to_vec(), text);
}
