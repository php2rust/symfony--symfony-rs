//! `Crawler::parseHtml5()` (`Dom\HTMLDocument` copied into a
//! `DOMDocument`), against PHP 8.4.27's trees and `saveHTML()`
//! (`tests/data/html5.json`, `scripts/record.sh dom-crawler-html5`).
//!
//! Upstream: none

use std::fs;

use php2rs_compatibility_tools::dom_html::{Document, Kind, save_html};
use php2rs_rustfony_dom_crawler::html5;
use serde_json::{Value as Json, json};

fn dump(doc: &Document, node: usize, out: &mut Vec<Json>) {
    for c in doc.children(node) {
        match doc.kind(*c) {
            Kind::Element { name, attributes } => {
                let attrs: Vec<Json> = attributes
                    .iter()
                    .map(|a| json!([a.name, String::from_utf8_lossy(a.value())]))
                    .collect();
                out.push(json!(["element", name, attrs, doc.children(*c).len()]));
                dump(doc, *c, out);
            }
            Kind::Text(t) => out.push(json!(["text", t])),
            Kind::Cdata(t) => out.push(json!(["cdata", t])),
            Kind::Comment(t) => out.push(json!(["comment", t])),
            Kind::ProcessingInstruction { target, data } => {
                out.push(json!(["pi", target, data.clone().unwrap_or_default()]));
            }
            other => out.push(json!(["other", format!("{other:?}")])),
        }
    }
}

#[test]
fn parses_as_php() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/html5.json");
    let cases: Vec<Json> = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let mut failures = Vec::new();
    for case in &cases {
        let html = case["html"].as_str().unwrap();
        let doc = html5::parse(html);
        let mut tree = Vec::new();
        dump(&doc, 0, &mut tree);
        let saved = String::from_utf8_lossy(&save_html(&doc, false).unwrap()).into_owned();
        if Json::Array(tree.clone()) != case["tree"] {
            failures.push(format!(
                "{html:?}\n  want {}\n  got  {}",
                case["tree"],
                Json::Array(tree)
            ));
        } else if saved != case["saveHTML"].as_str().unwrap() {
            failures.push(format!(
                "{html:?} saveHTML\n  want {:?}\n  got  {saved:?}",
                case["saveHTML"].as_str().unwrap()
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
