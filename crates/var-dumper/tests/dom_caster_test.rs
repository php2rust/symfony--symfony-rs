//! Port of Symfony\Component\VarDumper\Tests\Caster\DOMCasterTest.php.
//!
//! Upstream: symfony/var-dumper Tests/Caster/DOMCasterTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_var_dumper::dom;
use php2rs_rustfony_var_dumper::exception_object::ExceptionObject;
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;

fn assert_dump_equals(expected: &str, data: &Value) {
    VarDumperTestTrait::new().assert_dump_equals(&Value::from(expected), data, 0, "");
}

fn assert_dump_matches_format(expected: &str, data: &Value) {
    VarDumperTestTrait::new().assert_dump_matches_format(&Value::from(expected), data, 0, "");
}

/// `new $class(...$arguments)`.
fn new(class: &str, arguments: &[Value]) -> Value {
    dom::new_object(class, arguments).unwrap()
}

/// `$object->$name`.
fn read(object: &Value, name: &str) -> Value {
    object
        .as_object()
        .unwrap()
        .property(name.as_bytes())
        .unwrap()
}

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Value {
    object
        .as_object()
        .unwrap()
        .call_method(method, arguments)
        .unwrap()
        .unwrap()
}

#[test]
fn testCastImplementation() {
    let implementation = new("DOMImplementation", &[]);

    assert_dump_equals(
        r#"DOMImplementation {
  Core: "1.0"
  XML: "2.0"
}"#,
        &implementation,
    );
}

#[test]
fn testCastModernImplementation() {
    let implementation = new("Dom\\Implementation", &[]);

    assert_dump_equals(
        r#"Dom\Implementation {
  Core: "1.0"
  XML: "2.0"
}"#,
        &implementation,
    );
}

#[test]
fn testCastNode() {
    let doc = dom::load_xml(b"<foo><bar/></foo>").unwrap();
    let node = read(&read(&doc, "documentElement"), "firstChild");

    assert_dump_matches_format(
        r"DOMElement {%A
  +parentNode: DOMElement {%a…}
%A}",
        &node,
    );
}

#[test]
fn testCastModernNode() {
    let doc = dom::xml_document_from_string(b"<foo><bar/></foo>").unwrap();
    let node = read(&read(&doc, "documentElement"), "firstChild");

    assert_dump_matches_format(
        r"Dom\Element {%A
  +parentElement: Dom\Element {#1 …}
%A}",
        &node,
    );
}

#[test]
fn testCastDocument() {
    let doc = dom::load_xml(b"<foo><bar/></foo>").unwrap();

    assert_dump_matches_format(
        r#"DOMDocument {%A
  xml: """
    <?xml version="1.0"?>\n
    <foo>\n
      <bar/>\n
    </foo>\n
    """
}"#,
        &doc,
    );
}

#[test]
fn testCastXMLDocument() {
    let doc = dom::xml_document_from_string(b"<foo><bar/></foo>").unwrap();

    assert_dump_matches_format(
        r#"Dom\XMLDocument {%A
  xml: """
    <?xml version="1.0" encoding="UTF-8"?>\n
    <foo>\n
      <bar/>\n
    </foo>
    """
}"#,
        &doc,
    );
}

#[test]
fn testCastHTMLDocument() {
    let doc = dom::html_document_from_string("<!DOCTYPE html><html><body><p>foo</p></body></html>");

    assert_dump_matches_format(
        r#"Dom\HTMLDocument {%A
  html: "<!DOCTYPE html><html><head></head><body><p>foo</p></body></html>"
}"#,
        &doc,
    );
}

#[test]
fn testCastText() {
    let doc = new("DOMText", &[Value::from("foo")]);

    assert_dump_matches_format(
        r##"DOMText {%A
  +nodeName: "#text"
%A}"##,
        &doc,
    );
}

#[test]
fn testCastModernText() {
    let text = call(
        &dom::html_document_create_empty(),
        "createTextNode",
        &[Value::from("foo")],
    );

    assert_dump_matches_format(
        r##"Dom\Text {%A
  +nodeName: "#text"
%A}"##,
        &text,
    );
}

#[test]
fn testCastAttr() {
    let attr = new("DOMAttr", &[Value::from("attr"), Value::from("value")]);

    assert_dump_matches_format(
        r#"DOMAttr {%A
  +nodeName: "attr"
%A}"#,
        &attr,
    );
}

#[test]
fn testCastModernAttr() {
    let attr = call(
        &dom::html_document_create_empty(),
        "createAttribute",
        &[Value::from("attr")],
    );

    assert_dump_matches_format(
        r#"Dom\Attr {%A
  +nodeName: "attr"
%A}"#,
        &attr,
    );
}

#[test]
fn testCastElement() {
    let attr = new("DOMElement", &[Value::from("foo")]);

    assert_dump_matches_format(
        r#"DOMElement {%A
  +tagName: "foo"
%A}"#,
        &attr,
    );
}

#[test]
fn testCastModernElement() {
    let attr = call(
        &dom::html_document_create_empty(),
        "createElement",
        &[Value::from("foo")],
    );

    assert_dump_matches_format(
        r#"Dom\HTMLElement {%A
  +tagName: "FOO"
%A}"#,
        &attr,
    );
}

#[test]
fn testCastDocumentType() {
    let implementation = new("DOMImplementation", &[]);
    let r#type = call(
        &implementation,
        "createDocumentType",
        &[
            Value::from("html"),
            Value::from("publicId"),
            Value::from("systemId"),
        ],
    );

    assert_dump_matches_format(
        r#"DOMDocumentType {
  +nodeName: "html"
  +nodeValue: null
  +nodeType: XML_DOCUMENT_TYPE_NODE
%A}"#,
        &r#type,
    );
}

#[test]
fn testCastModernDocumentType() {
    let implementation = new("Dom\\Implementation", &[]);
    let r#type = call(
        &implementation,
        "createDocumentType",
        &[
            Value::from("html"),
            Value::from("publicId"),
            Value::from("systemId"),
        ],
    );

    assert_dump_matches_format(
        r"Dom\DocumentType {
  +nodeType: XML_DOCUMENT_TYPE_NODE
%A}",
        &r#type,
    );
}

#[test]
fn testCastProcessingInstruction() {
    let entity = new(
        "DOMProcessingInstruction",
        &[Value::from("target"), Value::from("data")],
    );

    assert_dump_matches_format(
        r#"DOMProcessingInstruction {%A
  +data: "data"
}"#,
        &entity,
    );
}

#[test]
fn testCastModernProcessingInstruction() {
    let entity = call(
        &dom::html_document_create_empty(),
        "createProcessingInstruction",
        &[Value::from("target"), Value::from("data")],
    );

    assert_dump_matches_format(
        r#"Dom\ProcessingInstruction {%A
  +target: "target"
}"#,
        &entity,
    );
}

#[test]
fn testCastXPath() {
    let xpath = new("DOMXPath", &[new("DOMDocument", &[])]);

    assert_dump_equals(
        r"DOMXPath {
  +document: DOMDocument { …}
  +registerNodeNamespaces: true
}",
        &xpath,
    );
}

#[test]
fn testCastModernXPath() {
    let entity = new("Dom\\XPath", &[dom::html_document_create_empty()]);

    assert_dump_equals(
        r"Dom\XPath {
  +document: Dom\HTMLDocument { …}
  +registerNodeNamespaces: true
}",
        &entity,
    );
}

#[test]
fn testCastException() {
    let mut e = ExceptionObject::exception("Invalid Character Error")
        .of_class("DOMException")
        .created_at(
            b"/upstream/Tests/Caster/DOMCasterTest.php",
            290,
            vec![php_array![
                "function" => "testCastException",
                "class" => "Symfony\\Component\\VarDumper\\Tests\\Caster\\DOMCasterTest",
                "type" => "->",
                "args" => PhpArray::new()
            ]],
        );
    e.code = 5;

    assert_dump_matches_format(
        r#"DOMException {
  #message: "Invalid Character Error"
  #file: "%sDOMCasterTest.php"
  #line: %d
  +code: 5
  trace: {%A}
}"#,
        &Value::new_object(e),
    );
}
