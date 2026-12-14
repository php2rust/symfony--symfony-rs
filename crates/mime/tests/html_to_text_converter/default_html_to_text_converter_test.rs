//! DefaultHtmlToTextConverterTest.php at symfony/mime v8.1.10.
//!
//! Upstream: symfony/mime Tests/HtmlToTextConverter/DefaultHtmlToTextConverterTest.php

use symfony_mime::html_to_text_converter::{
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
