//! LeagueHtmlToMarkdownConverterTest.php at symfony/mime v8.1.10 (feature
//! `html-to-markdown`).
//!
//! Upstream: symfony/mime Tests/HtmlToTextConverter/LeagueHtmlToMarkdownConverterTest.php

use symfony_mime::html_to_text_converter::{
    HtmlToTextConverterInterface, LeagueHtmlToMarkdownConverter,
};

#[test]
fn testConvert() {
    let converter = LeagueHtmlToMarkdownConverter::new();
    assert_eq!(
        "**HTML**",
        String::from_utf8(
            converter
                .convert(
                    b"<head><meta charset=\"utf-8\"></head><b>HTML</b><style>css</style>",
                    "UTF-8"
                )
                .unwrap()
        )
        .unwrap()
    );
}
