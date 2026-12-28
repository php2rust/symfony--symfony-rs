//! `DOMXPath::evaluate()` on HTML documents, against PHP 8.4.27's answers
//! (`tests/data/xpath.json`, `scripts/record.sh dom-xpath`).
//!
//! Upstream: none

use std::fs;

use php2rs_compatibility_tools::dom_html::{Document, Kind, load_html};
use php2rs_dom_xpath::{DomXPath, NodeId, Value, XNode};
use serde_json::Value as Json;

/// The nodes in pre-order: what the recorder numbers.
fn pre_order(doc: &Document) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut stack = vec![0];
    while let Some(n) = stack.pop() {
        out.push(n);
        stack.extend(doc.children(n).iter().rev());
    }
    out
}

fn reference(doc: &Document, order: &[NodeId], node: XNode) -> Json {
    let index = |n: NodeId| order.iter().position(|o| *o == n).unwrap();
    match node {
        XNode::Node(n) => serde_json::json!(["node", index(n)]),
        XNode::Attribute(n, i) => {
            let Kind::Element { attributes, .. } = doc.kind(n) else {
                panic!("attribute of a non-element");
            };
            serde_json::json!(["attribute", index(n), attributes[i].name])
        }
        XNode::Namespace(n, _) => serde_json::json!(["namespace", index(n), "xml"]),
    }
}

fn context(doc: &Document, order: &[NodeId], json: &Json) -> Option<XNode> {
    let parts = json.as_array()?;
    let node = order[usize::try_from(parts[1].as_u64().unwrap()).unwrap()];
    Some(match parts[0].as_str().unwrap() {
        "node" => XNode::Node(node),
        "attribute" => {
            let Kind::Element { attributes, .. } = doc.kind(node) else {
                panic!("attribute of a non-element");
            };
            let name = parts[2].as_str().unwrap();
            XNode::Attribute(
                node,
                attributes.iter().position(|a| a.name == name).unwrap(),
            )
        }
        _ => XNode::Namespace(node, 0),
    })
}

fn actual(doc: &Document, order: &[NodeId], xpath: &DomXPath<'_, Document>, case: &Json) -> Json {
    let ctx = context(doc, order, &case["context"]);
    let expression = case["expression"].as_str().unwrap();
    match xpath.evaluate(expression.as_bytes(), ctx) {
        Err(e) => serde_json::json!({ "warnings": e.warnings() }),
        Ok(Value::NodeSet(nodes)) => serde_json::json!({ "nodes": nodes
            .iter()
            .map(|n| serde_json::json!({
                "ref": reference(doc, order, *n),
                "string": xpath.string_value(*n),
            }))
            .collect::<Vec<_>>() }),
        Ok(Value::Boolean(b)) => serde_json::json!({ "boolean": b }),
        Ok(Value::String(s)) => serde_json::json!({ "string": s }),
        Ok(Value::Number(n)) if n.is_nan() => serde_json::json!({ "number": "NAN" }),
        Ok(Value::Number(n)) if n.is_infinite() => {
            serde_json::json!({ "number": if n > 0.0 { "INF" } else { "-INF" } })
        }
        Ok(Value::Number(n)) => serde_json::json!({
            "number": n,
            "negative_zero": n == 0.0 && n.is_sign_negative(),
        }),
    }
}

fn expected(case: &Json) -> Json {
    let mut e = case.clone();
    let map = e.as_object_mut().unwrap();
    for key in ["document", "expression", "context"] {
        map.remove(key);
    }
    e
}

#[test]
fn evaluates_as_php() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/xpath.json");
    let data: Json = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let documents: Vec<Document> = data["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| load_html(d.as_str().unwrap().as_bytes()).unwrap())
        .collect();
    let mut failures = Vec::new();
    let cases = data["cases"].as_array().unwrap();
    for case in cases {
        let doc = &documents[usize::try_from(case["document"].as_u64().unwrap()).unwrap()];
        let order = pre_order(doc);
        let xpath = DomXPath::new(doc);
        let got = actual(doc, &order, &xpath, case);
        let want = expected(case);
        if got != want {
            failures.push(format!(
                "{} (context {}):\n  want {want}\n  got  {got}",
                case["expression"], case["context"]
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
