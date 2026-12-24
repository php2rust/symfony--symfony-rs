//! The DOM objects as PHP 8.4 dumps them: every property `castDom()`
//! reads, `saveXML()` and `saveHTML()`, against
//! `tests/data/dom_dumps.json` (`scripts/record.sh var-dumper-dom`).
//!
//! Upstream: none

use std::collections::HashMap;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_var_dumper::dom;
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;
use rstest::{fixture, rstest};

const SIMPLE: &[u8] = b"<foo><bar/></foo>";
const RICH: &[u8] = b"<r xmlns:a=\"urn:a\" id=\"x\" class=\"c d\"><a:b a:at=\"1\">t<i/></a:b><!--c--><?p d?><![CDATA[z]]><e>u</e></r>";
const HTML: &str = "<!DOCTYPE html><title> A  b </title><p class=\"a b a\" id=q>x&amp;<br>y<script>1<2</script></p>";

/// The recorded dumps, by case.
#[fixture]
fn dumps() -> HashMap<String, String> {
    serde_json::from_str(include_str!("data/dom_dumps.json")).unwrap()
}

fn new(class: &str, arguments: &[Value]) -> Value {
    dom::new_object(class, arguments).unwrap()
}

fn read(object: &Value, name: &str) -> Value {
    object
        .as_object()
        .unwrap()
        .property(name.as_bytes())
        .unwrap()
}

fn call(object: &Value, method: &str, arguments: &[Value]) -> Value {
    object
        .as_object()
        .unwrap()
        .call_method(method, arguments)
        .unwrap()
        .unwrap()
}

fn s(value: &str) -> Value {
    Value::from(value)
}

/// The object of a case, made as the recorder makes it.
fn value(case: &str) -> Value {
    let empty_html = dom::html_document_create_empty;
    let doctype = |class| {
        call(
            &new(class, &[]),
            "createDocumentType",
            &[s("html"), s("publicId"), s("systemId")],
        )
    };
    match case {
        "implementation" => new("DOMImplementation", &[]),
        "node" => read(
            &read(&dom::load_xml(SIMPLE).unwrap(), "documentElement"),
            "firstChild",
        ),
        "document" => dom::load_xml(SIMPLE).unwrap(),
        "modern_node" => read(
            &read(
                &dom::xml_document_from_string(SIMPLE).unwrap(),
                "documentElement",
            ),
            "firstChild",
        ),
        "xml_document" => dom::xml_document_from_string(SIMPLE).unwrap(),
        "html_document" => {
            dom::html_document_from_string("<!DOCTYPE html><html><body><p>foo</p></body></html>")
        }
        "text" => new("DOMText", &[s("foo")]),
        "modern_text" => call(&empty_html(), "createTextNode", &[s("foo")]),
        "attr" => new("DOMAttr", &[s("attr"), s("value")]),
        "modern_attr" => call(&empty_html(), "createAttribute", &[s("attr")]),
        "element" => new("DOMElement", &[s("foo")]),
        "modern_element" => call(&empty_html(), "createElement", &[s("foo")]),
        "document_type" => doctype("DOMImplementation"),
        "modern_document_type" => doctype("Dom\\Implementation"),
        "processing_instruction" => new("DOMProcessingInstruction", &[s("target"), s("data")]),
        "modern_processing_instruction" => call(
            &empty_html(),
            "createProcessingInstruction",
            &[s("target"), s("data")],
        ),
        "xpath" => new("DOMXPath", &[new("DOMDocument", &[])]),
        "modern_xpath" => new("Dom\\XPath", &[empty_html()]),
        "rich_document" => dom::load_xml(RICH).unwrap(),
        "rich_element" => read(&dom::load_xml(RICH).unwrap(), "documentElement"),
        "rich_prefixed_element" => read(
            &read(&dom::load_xml(RICH).unwrap(), "documentElement"),
            "firstChild",
        ),
        "rich_text" => read(
            &read(
                &read(&dom::load_xml(RICH).unwrap(), "documentElement"),
                "firstChild",
            ),
            "firstChild",
        ),
        "rich_attributes" => read(
            &read(&dom::load_xml(RICH).unwrap(), "documentElement"),
            "attributes",
        ),
        "rich_xml_document" => dom::xml_document_from_string(RICH).unwrap(),
        "rich_modern_element" => read(
            &dom::xml_document_from_string(RICH).unwrap(),
            "documentElement",
        ),
        "rich_html_document" => dom::html_document_from_string(HTML),
        "rich_html_element" => read(
            &read(&dom::html_document_from_string(HTML), "body"),
            "firstChild",
        ),
        _ => panic!("no case {case}"),
    }
}

#[rstest]
#[case::implementation("implementation")]
#[case::node("node")]
#[case::document("document")]
#[case::modern_node("modern_node")]
#[case::xml_document("xml_document")]
#[case::html_document("html_document")]
#[case::text("text")]
#[case::modern_text("modern_text")]
#[case::attr("attr")]
#[case::modern_attr("modern_attr")]
#[case::element("element")]
#[case::modern_element("modern_element")]
#[case::document_type("document_type")]
#[case::modern_document_type("modern_document_type")]
#[case::processing_instruction("processing_instruction")]
#[case::modern_processing_instruction("modern_processing_instruction")]
#[case::xpath("xpath")]
#[case::modern_xpath("modern_xpath")]
#[case::rich_document("rich_document")]
#[case::rich_element("rich_element")]
#[case::rich_prefixed_element("rich_prefixed_element")]
#[case::rich_text("rich_text")]
#[case::rich_attributes("rich_attributes")]
#[case::rich_xml_document("rich_xml_document")]
#[case::rich_modern_element("rich_modern_element")]
#[case::rich_html_document("rich_html_document")]
#[case::rich_html_element("rich_html_element")]
fn dumps_as_php(dumps: HashMap<String, String>, #[case] case: &str) {
    // the recorder runs in /; a string load's URI is the working directory
    let cwd = std::env::current_dir().unwrap();
    let uri = format!("{}/", cwd.display());
    // getDump() leaves out the dump's final newline
    let expected = dumps[case].replace(": \"/\"\n", &format!(": \"{uri}\"\n"));
    let expected = expected.strip_suffix('\n').unwrap_or(&expected);
    let actual = VarDumperTestTrait::new()
        .get_dump(&value(case), None, 0)
        .unwrap();
    assert_eq!(expected, String::from_utf8_lossy(actual.as_bytes()));
}
