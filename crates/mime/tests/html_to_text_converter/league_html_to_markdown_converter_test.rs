//! LeagueHtmlToMarkdownConverterTest.php at symfony/mime v8.2.2 (feature
//! `html-to-markdown`).
//!
//! Upstream: symfony/mime Tests/HtmlToTextConverter/LeagueHtmlToMarkdownConverterTest.php

use php2rs_rustfony_mime::html_to_text_converter::{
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
