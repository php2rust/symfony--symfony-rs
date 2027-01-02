//! `html_encoding::decode()` and the parse after it, against the encodings
//! and the text of the documents that `Crawler::parseHtml5()` builds in PHP
//! 8.4.27 (`tests/data/encodings.json`, `scripts/record.sh
//! dom-crawler-encodings`).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::base64;
use php2rs_rustfony_dom_crawler::{DomDocument, html_encoding};
use serde_json::Value as Json;

#[test]
fn reads_the_encodings_as_php() {
    let cases: &Json =
        php2rs_compatibility_tools::test_support::vectors!("encodings.json").unwrap();
    let cases = cases.as_array().unwrap();
    let mut failures = Vec::new();
    for case in cases {
        let content = base64::decode(case["content"].as_str().unwrap().as_bytes());
        let charset = case["charset"].as_str().unwrap();
        let (html, encoding) = html_encoding::decode(&content, charset);
        let document = DomDocument::from_html5(&html);
        let text = document.document_element().unwrap().text_content();
        if case["encoding"].as_str() != Some(encoding.name())
            || case["text"].as_str() != Some(&text)
        {
            failures.push(format!(
                "{} {charset:?} {:?}\n  want {} {}\n  got  {:?} {text:?}",
                case["name"],
                content.escape_ascii().to_string(),
                case["encoding"],
                case["text"],
                encoding.name(),
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}
