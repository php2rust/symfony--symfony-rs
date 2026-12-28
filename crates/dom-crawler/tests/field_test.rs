//! Port of the tests in Symfony\Component\DomCrawler\Tests\Field:
//! FormFieldTestCase.php (helpers), FormFieldTest.php,
//! InputFormFieldTest.php, TextareaFormFieldTest.php,
//! ChoiceFormFieldTest.php and FileFormFieldTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Tests/Field/FormFieldTestCase.php Tests/Field/FormFieldTest.php Tests/Field/InputFormFieldTest.php Tests/Field/TextareaFormFieldTest.php Tests/Field/ChoiceFormFieldTest.php Tests/Field/FileFormFieldTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_dom_crawler::Error;
use php2rs_rustfony_dom_crawler::dom::{DomDocument, DomNode};
use php2rs_rustfony_dom_crawler::field::file_form_field::remove_temporary_files;
use php2rs_rustfony_dom_crawler::field::{
    ChoiceFormField, FileFormField, InputFormField, TextareaFormField,
};

use crate::form_test::{list, no_file, s};

/// Held by the tests that copy or remove temporary files.
static TEMPORARY_FILES: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// `FormFieldTestCase::createNode()`: `createElement($tag, $value)` with
/// the attributes.
fn create_node(tag: &str, value: &str, attributes: &[(&str, &str)]) -> DomNode {
    let document = DomDocument::new();
    let node = document.create_element(tag).unwrap();
    if !value.is_empty() {
        node.append_child(&document.create_text_node(value))
            .unwrap();
    }
    for (name, value) in attributes {
        node.set_attribute(name, value).unwrap();
    }
    node
}

fn create_select_node(
    options: &[(&str, bool)],
    attributes: &[(&str, &str)],
    selected_attr_text: &str,
    with_value: bool,
) -> DomNode {
    let document = DomDocument::new();
    let node = document.create_element("select").unwrap();
    for (name, value) in attributes {
        node.set_attribute(name, value).unwrap();
    }
    node.set_attribute("name", "name").unwrap();
    for (value, selected) in options {
        let option = document.create_element("option").unwrap();
        if !value.is_empty() {
            option
                .append_child(&document.create_text_node(value))
                .unwrap();
        }
        if with_value {
            option.set_attribute("value", value).unwrap();
        }
        if *selected {
            option
                .set_attribute("selected", selected_attr_text)
                .unwrap();
        }
        node.append_child(&option).unwrap();
    }
    node
}

fn select(options: &[(&str, bool)], attributes: &[(&str, &str)]) -> ChoiceFormField {
    ChoiceFormField::new(create_select_node(options, attributes, "selected", true)).unwrap()
}

fn load_html(html: &str) -> DomDocument {
    let dom = DomDocument::new();
    assert!(dom.load_html(html.as_bytes()));
    dom
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "takes the call's result as it is"
)]
fn is_logic<T: std::fmt::Debug>(result: Result<T, Error>) -> bool {
    matches!(result, Err(Error::Logic(_)))
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "takes the call's result as it is"
)]
fn is_invalid<T: std::fmt::Debug>(result: Result<T, Error>) -> bool {
    matches!(result, Err(Error::InvalidArgument(_)))
}

// FormFieldTest

#[test]
fn FormFieldTest_testGetName() {
    let node = create_node(
        "input",
        "",
        &[("type", "text"), ("name", "name"), ("value", "value")],
    );
    let field = InputFormField::new(node).unwrap();
    assert_eq!(
        php2rs_rustfony_dom_crawler::field::FormField::from(field).get_name(),
        "name"
    );
}

#[test]
fn FormFieldTest_testGetSetHasValue() {
    let node = create_node(
        "input",
        "",
        &[("type", "text"), ("name", "name"), ("value", "value")],
    );
    let mut field =
        php2rs_rustfony_dom_crawler::field::FormField::from(InputFormField::new(node).unwrap());
    assert_eq!(field.get_value(), &s("value"));
    field.set_value(&s("foo")).unwrap();
    assert_eq!(field.get_value(), &s("foo"));
    assert!(field.has_value(), "->hasValue() always returns true");
}

fn label_text(dom: &DomDocument, id: &str) -> Option<String> {
    let field = php2rs_rustfony_dom_crawler::field::FormField::from(
        InputFormField::new(dom.get_element_by_id(id).unwrap()).unwrap(),
    );
    field.get_label().map(|l| l.text_content())
}

#[test]
fn FormFieldTest_testLabelReturnsNullIfNoneIsDefined() {
    let dom = load_html(
        "<html><form><input type=\"text\" id=\"foo\" name=\"foo\" value=\"foo\" /><input type=\"submit\" /></form></html>",
    );
    assert_eq!(label_text(&dom, "foo"), None);
}

#[test]
fn FormFieldTest_testLabelIsAssignedByForAttribute() {
    let dom = load_html(
        "<html><form>\n<label for=\"foo\">Foo label</label>\n<input type=\"text\" id=\"foo\" name=\"foo\" value=\"foo\" />\n<input type=\"submit\" />\n</form></html>",
    );
    assert_eq!(label_text(&dom, "foo").as_deref(), Some("Foo label"));
}

#[test]
fn FormFieldTest_testLabelIsAssignedByForAttributeWithQuotesInId() {
    for (id, escaped) in [
        ("a\"b", "a&quot;b"),
        ("a'b", "a&#039;b"),
        ("a'b\"c", "a&#039;b&quot;c"),
    ] {
        let dom = load_html(&format!(
            "<html><form>\n<label for=\"{escaped}\">Foo label</label>\n<input type=\"text\" id=\"{escaped}\" name=\"foo\" value=\"foo\" />\n<input type=\"submit\" />\n</form></html>"
        ));
        assert_eq!(label_text(&dom, id).as_deref(), Some("Foo label"), "{id}");
    }
}

#[test]
fn FormFieldTest_testLabelIsAssignedByParentingRelation() {
    let dom = load_html(
        "<html><form>\n<label for=\"foo\">Foo label<input type=\"text\" id=\"foo\" name=\"foo\" value=\"foo\" /></label>\n<input type=\"submit\" />\n</form></html>",
    );
    assert_eq!(label_text(&dom, "foo").as_deref(), Some("Foo label"));
}

// InputFormFieldTest

#[test]
fn InputFormFieldTest_testInitialize() {
    let node = create_node(
        "input",
        "",
        &[("type", "text"), ("name", "name"), ("value", "value")],
    );
    assert_eq!(
        php2rs_rustfony_dom_crawler::field::FormField::from(InputFormField::new(node).unwrap())
            .get_value(),
        &s("value")
    );
    assert!(is_logic(InputFormField::new(create_node(
        "textarea",
        "",
        &[]
    ))));
    assert!(is_logic(InputFormField::new(create_node(
        "input",
        "",
        &[("type", "checkbox")]
    ))));
    assert!(is_logic(InputFormField::new(create_node(
        "input",
        "",
        &[("type", "file")]
    ))));
}

// TextareaFormFieldTest

fn textarea_value(node: DomNode) -> Value {
    php2rs_rustfony_dom_crawler::field::FormField::from(TextareaFormField::new(node).unwrap())
        .get_value()
        .clone()
}

#[test]
fn TextareaFormFieldTest_testInitialize() {
    assert_eq!(
        textarea_value(create_node("textarea", "foo bar", &[])),
        s("foo bar")
    );
    assert!(is_logic(TextareaFormField::new(create_node(
        "input",
        "",
        &[]
    ))));
    // Ensure that valid HTML can be used on a textarea.
    assert_eq!(
        textarea_value(create_node("textarea", "foo bar <h1>Baz</h1>", &[])),
        s("foo bar <h1>Baz</h1>")
    );
    // Ensure that we don't do any DOM manipulation/validation by passing in
    // "invalid" HTML.
    assert_eq!(
        textarea_value(create_node("textarea", "foo bar <h1>Baz</h2>", &[])),
        s("foo bar <h1>Baz</h2>")
    );
}

#[test]
fn TextareaFormFieldTest_testInitializeWithParsedContent() {
    let cases = [
        ("text", "foo bar", "foo bar"),
        ("empty", "", ""),
        ("entity", "a&amp;b", "a&b"),
        (
            "escaped markup",
            "foo bar &lt;h1&gt;Baz&lt;/h1&gt;",
            "foo bar <h1>Baz</h1>",
        ),
        ("comment", "a<!--c-->b", "ab"),
        ("element", "foo bar <h1>Baz</h1>", "foo bar Baz"),
        ("inline element", "a<b>c</b>", "ac"),
        ("nested elements", "a<div><p>b</p></div>c", "abc"),
    ];
    for (name, content, expected) in cases {
        let dom = load_html(&format!(
            "<html><body><form><textarea name=\"name\">{content}</textarea></form></body></html>"
        ));
        let node = dom.get_elements_by_tag_name("textarea").remove(0);
        assert_eq!(textarea_value(node), s(expected), "{name}");
    }
}

#[test]
fn TextareaFormFieldTest_testInitializeDoesNotRepeatAdjacentTextNodes() {
    let document = DomDocument::new();
    assert!(document.load_xml(b"<form><textarea name=\"name\">a<![CDATA[x]]>b</textarea></form>"));
    let node = document.get_elements_by_tag_name("textarea").remove(0);
    assert_eq!(textarea_value(node), s("axb"));
}

// ChoiceFormFieldTest

#[test]
fn ChoiceFormFieldTest_testInitialize() {
    assert!(is_logic(ChoiceFormField::new(create_node(
        "textarea",
        "",
        &[]
    ))));
    assert!(is_logic(ChoiceFormField::new(create_node(
        "input",
        "",
        &[("type", "text")]
    ))));
}

#[test]
fn ChoiceFormFieldTest_testGetType() {
    let field = ChoiceFormField::new(create_node(
        "input",
        "",
        &[("type", "radio"), ("name", "name"), ("value", "foo")],
    ))
    .unwrap();
    assert_eq!(field.get_type(), "radio");
    let field = ChoiceFormField::new(create_node(
        "input",
        "",
        &[("type", "checkbox"), ("name", "name"), ("value", "foo")],
    ))
    .unwrap();
    assert_eq!(field.get_type(), "checkbox");
    let field = ChoiceFormField::new(create_node("select", "", &[])).unwrap();
    assert_eq!(field.get_type(), "select");
}

#[test]
fn ChoiceFormFieldTest_testIsMultiple() {
    assert!(
        !ChoiceFormField::new(create_node(
            "input",
            "",
            &[("type", "radio"), ("name", "name"), ("value", "foo")]
        ))
        .unwrap()
        .is_multiple()
    );
    assert!(
        !ChoiceFormField::new(create_node(
            "input",
            "",
            &[("type", "checkbox"), ("name", "name"), ("value", "foo")]
        ))
        .unwrap()
        .is_multiple()
    );
    assert!(
        !ChoiceFormField::new(create_node("select", "", &[]))
            .unwrap()
            .is_multiple()
    );
    assert!(
        ChoiceFormField::new(create_node("select", "", &[("multiple", "multiple")]))
            .unwrap()
            .is_multiple()
    );
    assert!(
        ChoiceFormField::new(create_node("select", "", &[("multiple", "")]))
            .unwrap()
            .is_multiple()
    );
}

#[test]
fn ChoiceFormFieldTest_testSelects() {
    let field = select(&[("foo", false), ("bar", false)], &[]);
    assert!(field.has_value());
    assert_eq!(
        field.get_value(),
        &s("foo"),
        "->getValue() returns the first option if none are selected"
    );
    assert!(!field.is_multiple());

    let mut field = select(&[("foo", false), ("bar", true)], &[]);
    assert_eq!(field.get_value(), &s("bar"));
    field.set_value(&s("foo")).unwrap();
    assert_eq!(field.get_value(), &s("foo"));
    assert!(is_invalid(field.set_value(&s("foobar"))));
    assert!(is_invalid(field.set_value(&list(&["foobar"]))));
}

#[test]
fn ChoiceFormFieldTest_testAddChoiceToSingleSelect() {
    let mut field = select(&[("foo", false), ("bar", false)], &[]);
    field
        .add_choice(&create_node(
            "option",
            "Hello World",
            &[("value", "hello_world")],
        ))
        .unwrap();
    assert_ne!(field.get_value(), &s("hello_world"));
    field.set_value(&s("hello_world")).unwrap();
    assert_eq!(field.get_value(), &s("hello_world"));
    field
        .add_choice(&create_node(
            "option",
            "Mr. Robot",
            &[("value", "mr_robot"), ("selected", "1")],
        ))
        .unwrap();
    assert_eq!(field.get_value(), &s("mr_robot"));
}

#[test]
fn ChoiceFormFieldTest_testAddChoiceToMultipleSelectAppendsSelectedValue() {
    let mut field = select(
        &[("foo", true), ("bar", false)],
        &[("multiple", "multiple")],
    );
    assert_eq!(field.get_value(), &list(&["foo"]));
    field
        .add_choice(&create_node(
            "option",
            "",
            &[("value", "baz"), ("selected", "1")],
        ))
        .unwrap();
    assert_eq!(field.get_value(), &list(&["foo", "baz"]));
}

#[test]
fn ChoiceFormFieldTest_testAddChoiceRejectsMismatchedTagForSelect() {
    let mut field = select(&[("foo", false), ("bar", false)], &[]);
    let error = field
        .add_choice(&create_node("input", "", &[("value", "baz")]))
        .unwrap_err();
    assert!(
        matches!(&error, Error::Logic(m) if m.contains("expected an \"option\" tag, got \"input\"")),
        "{error:?}"
    );
}

#[test]
fn ChoiceFormFieldTest_testAddChoiceRejectsMismatchedTagForRadio() {
    let mut field = ChoiceFormField::new(create_node(
        "input",
        "",
        &[("type", "radio"), ("name", "name"), ("value", "foo")],
    ))
    .unwrap();
    let error = field
        .add_choice(&create_node("option", "", &[("value", "bar")]))
        .unwrap_err();
    assert!(
        matches!(&error, Error::Logic(m) if m.contains("expected an \"input\" tag, got \"option\"")),
        "{error:?}"
    );
}

#[test]
fn ChoiceFormFieldTest_testSelectWithEmptyBooleanAttribute() {
    let field = ChoiceFormField::new(create_select_node(
        &[("foo", false), ("bar", true)],
        &[],
        "",
        true,
    ))
    .unwrap();
    assert_eq!(field.get_value(), &s("bar"));
}

#[test]
fn ChoiceFormFieldTest_testSelectIsDisabled() {
    let field = select(
        &[("foo", false), ("bar", true)],
        &[("disabled", "disabled")],
    );
    assert!(field.is_disabled());
}

#[test]
fn ChoiceFormFieldTest_testAddChoiceOnMultipleSelectKeepsExistingValues() {
    let mut field = select(
        &[("foo", true), ("bar", false)],
        &[("multiple", "multiple")],
    );
    assert_eq!(field.get_value(), &list(&["foo"]));
    let new_option = create_node(
        "option",
        "baz",
        &[("value", "baz"), ("selected", "selected")],
    );
    field.add_choice(&new_option).unwrap();
    assert_eq!(field.get_value(), &list(&["foo", "baz"]));
}

#[test]
fn ChoiceFormFieldTest_testMultipleSelects() {
    let mut field = select(
        &[("foo", false), ("bar", false)],
        &[("multiple", "multiple")],
    );
    assert_eq!(field.get_value(), &Value::from(PhpArray::new()));
    field.set_value(&s("foo")).unwrap();
    assert_eq!(field.get_value(), &list(&["foo"]));
    field.set_value(&s("bar")).unwrap();
    assert_eq!(field.get_value(), &list(&["bar"]));
    field.set_value(&list(&["foo", "bar"])).unwrap();
    assert_eq!(field.get_value(), &list(&["foo", "bar"]));

    let mut field = select(&[("foo", true), ("bar", true)], &[("multiple", "multiple")]);
    assert_eq!(field.get_value(), &list(&["foo", "bar"]));
    assert!(is_invalid(field.set_value(&list(&["foobar"]))));
}

fn radio(attributes: &[(&str, &str)]) -> DomNode {
    let mut all = vec![("type", "radio"), ("name", "name")];
    all.extend_from_slice(attributes);
    create_node("input", "", &all)
}

#[test]
fn ChoiceFormFieldTest_testRadioButtons() {
    let mut field = ChoiceFormField::new(radio(&[("value", "foo")])).unwrap();
    field.add_choice(&radio(&[("value", "bar")])).unwrap();
    assert!(!field.has_value());
    assert_eq!(field.get_value(), &Value::Null);
    assert!(!field.is_multiple());

    let mut field = ChoiceFormField::new(radio(&[("value", "foo")])).unwrap();
    field
        .add_choice(&radio(&[("value", "bar"), ("checked", "checked")]))
        .unwrap();
    assert!(field.has_value());
    assert_eq!(field.get_value(), &s("bar"));
    field.set_value(&s("foo")).unwrap();
    assert_eq!(field.get_value(), &s("foo"));
    assert!(is_invalid(field.set_value(&s("foobar"))));
}

#[test]
fn ChoiceFormFieldTest_testRadioButtonsWithEmptyBooleanAttribute() {
    let mut field = ChoiceFormField::new(radio(&[("value", "foo")])).unwrap();
    field
        .add_choice(&radio(&[("value", "bar"), ("checked", "")]))
        .unwrap();
    assert!(field.has_value());
    assert_eq!(field.get_value(), &s("bar"));
}

#[test]
fn ChoiceFormFieldTest_testRadioButtonIsDisabled() {
    let mut field =
        ChoiceFormField::new(radio(&[("value", "foo"), ("disabled", "disabled")])).unwrap();
    field.add_choice(&radio(&[("value", "bar")])).unwrap();
    field
        .add_choice(&radio(&[("value", "baz"), ("disabled", "")]))
        .unwrap();

    field.select(&s("foo")).unwrap();
    assert_eq!(field.get_value(), &s("foo"));
    assert!(field.is_disabled());

    field.select(&s("bar")).unwrap();
    assert_eq!(field.get_value(), &s("bar"));
    assert!(!field.is_disabled());

    field.select(&s("baz")).unwrap();
    assert_eq!(field.get_value(), &s("baz"));
    assert!(field.is_disabled());
}

fn checkbox(attributes: &[(&str, &str)]) -> ChoiceFormField {
    let mut all = vec![("type", "checkbox"), ("name", "name")];
    all.extend_from_slice(attributes);
    ChoiceFormField::new(create_node("input", "", &all)).unwrap()
}

#[test]
fn ChoiceFormFieldTest_testCheckboxes() {
    let mut field = checkbox(&[]);
    assert!(!field.has_value());
    assert_eq!(field.get_value(), &Value::Null);
    assert!(!field.is_multiple());
    assert!(is_logic(field.add_choice(&create_node("input", "", &[]))));

    let field = checkbox(&[("checked", "checked")]);
    assert!(field.has_value());
    assert_eq!(field.get_value(), &s("on"));

    let field = checkbox(&[("checked", "checked"), ("value", "foo")]);
    assert_eq!(field.get_value(), &s("foo"));

    let mut field = checkbox(&[("checked", "checked"), ("value", "foo")]);
    field.set_value(&Value::Bool(false)).unwrap();
    assert_eq!(field.get_value(), &Value::Null);
    field.set_value(&Value::Bool(true)).unwrap();
    assert_eq!(field.get_value(), &s("foo"));
    assert!(is_invalid(field.set_value(&s("bar"))));
}

#[test]
fn ChoiceFormFieldTest_testCheckboxWithEmptyBooleanAttribute() {
    let field = checkbox(&[("value", "foo"), ("checked", "")]);
    assert!(field.has_value());
    assert_eq!(field.get_value(), &s("foo"));
}

#[test]
fn ChoiceFormFieldTest_testCheckboxIsDisabled() {
    let mut field = checkbox(&[("disabled", "")]);
    assert!(field.is_disabled());
    field.tick().unwrap();
    assert!(field.is_disabled());
}

#[test]
fn ChoiceFormFieldTest_testTick() {
    let mut field = select(&[("foo", false), ("bar", false)], &[]);
    assert!(is_logic(field.tick()));
    let mut field = checkbox(&[]);
    field.tick().unwrap();
    assert_eq!(field.get_value(), &s("on"));
}

#[test]
fn ChoiceFormFieldTest_testUntick() {
    let mut field = select(&[("foo", false), ("bar", false)], &[]);
    assert!(is_logic(field.untick()));
    let mut field = checkbox(&[("checked", "checked")]);
    field.untick().unwrap();
    assert_eq!(field.get_value(), &Value::Null);
}

#[test]
fn ChoiceFormFieldTest_testSelect() {
    let mut field = checkbox(&[("checked", "checked")]);
    field.select(&Value::Bool(true)).unwrap();
    assert_eq!(field.get_value(), &s("on"));
    field.select(&Value::Bool(false)).unwrap();
    assert_eq!(field.get_value(), &Value::Null);

    let mut field = select(&[("foo", false), ("bar", false)], &[]);
    field.select(&s("foo")).unwrap();
    assert_eq!(field.get_value(), &s("foo"));
}

#[test]
fn ChoiceFormFieldTest_testOptionWithNoValue() {
    let field = ChoiceFormField::new(create_select_node(
        &[("foo", false), ("bar", false)],
        &[],
        "selected",
        false,
    ))
    .unwrap();
    assert_eq!(field.get_value(), &s("foo"));

    let mut field = ChoiceFormField::new(create_select_node(
        &[("foo", false), ("bar", true)],
        &[],
        "selected",
        false,
    ))
    .unwrap();
    assert_eq!(field.get_value(), &s("bar"));
    field.select(&s("foo")).unwrap();
    assert_eq!(field.get_value(), &s("foo"));
}

#[test]
fn ChoiceFormFieldTest_testDisableValidation() {
    let mut field = select(&[("foo", false), ("bar", false)], &[]);
    field.disable_validation();
    field.set_value(&s("foobar")).unwrap();
    assert_eq!(field.get_value(), &s("foobar"));

    let mut field = select(
        &[("foo", false), ("bar", false)],
        &[("multiple", "multiple")],
    );
    field.disable_validation();
    field.set_value(&list(&["foobar"])).unwrap();
    assert_eq!(field.get_value(), &list(&["foobar"]));
}

#[test]
fn ChoiceFormFieldTest_testSelectWithEmptyValue() {
    let field = ChoiceFormField::new(create_select_node(
        &[("", true), ("Female", false), ("Male", false)],
        &[],
        "selected",
        false,
    ))
    .unwrap();
    assert_eq!(field.get_value(), &s(""));
}

// FileFormFieldTest

fn file_field() -> FileFormField {
    FileFormField::new(create_node("input", "", &[("type", "file")])).unwrap()
}

fn file_value(field: &FileFormField) -> PhpArray {
    match php2rs_rustfony_dom_crawler::field::FormField::from(field.clone()).get_value() {
        Value::Array(a) => a.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn FileFormFieldTest_testInitialize() {
    assert_eq!(Value::from(file_value(&file_field())), no_file());
    assert!(is_logic(FileFormField::new(create_node(
        "textarea",
        "",
        &[]
    ))));
    assert!(is_logic(FileFormField::new(create_node(
        "input",
        "",
        &[("type", "text")]
    ))));
}

#[test]
#[expect(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "assertStringEndsWith(), as upstream"
)]
fn FileFormFieldTest_testSetValue() {
    let _guard = TEMPORARY_FILES.lock().unwrap();
    let this_file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/field_test.rs");
    let no_extension = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/no-extension");
    for method in ["setValue", "upload"] {
        let mut field = file_field();
        let call = |field: &mut FileFormField, value: Value| match method {
            "setValue" => field.set_value(&value).unwrap(),
            _ => field.upload(&value).unwrap(),
        };
        call(&mut field, Value::Null);
        assert_eq!(
            Value::from(file_value(&field)),
            no_file(),
            "->{method}() clears the uploaded file if the value is null"
        );

        call(&mut field, s(this_file));
        let value = file_value(&field);
        let get = |k: &str| value.get(&Key::from_bytes(k.as_bytes())).cloned().unwrap();
        assert_eq!(get("name"), s("field_test.rs"));
        assert_eq!(get("type"), s(""));
        let Value::String(tmp_name) = get("tmp_name") else {
            panic!()
        };
        let tmp_name = String::from_utf8(tmp_name.as_bytes().to_vec()).unwrap();
        assert!(
            std::path::Path::new(&tmp_name).exists(),
            "->{method}() creates a copy of the file at the tmp_name path"
        );
        assert_eq!(get("error"), Value::Int(0));
        assert_eq!(
            get("size"),
            Value::Int(i64::try_from(std::fs::metadata(this_file).unwrap().len()).unwrap())
        );
        assert!(
            tmp_name.ends_with(".rs"),
            "->{method}() keeps the same file extension in the tmp_name copy"
        );
        let _ = std::fs::remove_file(&tmp_name);

        call(&mut field, s(no_extension));
        let value = file_value(&field);
        let Some(Value::String(tmp_name)) = value.get(&Key::from_bytes(b"tmp_name")).cloned()
        else {
            panic!()
        };
        let tmp_name = String::from_utf8(tmp_name.as_bytes().to_vec()).unwrap();
        let base = tmp_name.rsplit('/').next().unwrap();
        assert!(
            !base.contains('.'),
            "->{method}() does not add a file extension in the tmp_name copy"
        );
        let _ = std::fs::remove_file(&tmp_name);
    }
}

#[test]
fn FileFormFieldTest_testSetErrorCode() {
    let mut field = file_field();
    field.set_error_code(2).unwrap();
    assert_eq!(
        file_value(&field).get(&Key::from_bytes(b"error")),
        Some(&Value::Int(2))
    );
    assert!(is_invalid(field.set_error_code(12345)));
}

#[test]
fn FileFormFieldTest_testSetRawFilePath() {
    let this_file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/field_test.rs");
    let mut field = file_field();
    field.set_file_path(this_file).unwrap();
    assert_eq!(
        php2rs_rustfony_dom_crawler::field::FormField::from(field).get_value(),
        &s(this_file)
    );
}

fn option_of(document: &DomDocument, value: &str, attributes: &[&str]) -> DomNode {
    let option = document.create_element("option").unwrap();
    option.set_attribute("value", value).unwrap();
    for attribute in attributes {
        option.set_attribute(attribute, "").unwrap();
    }
    option
}

#[test]
fn ChoiceFormFieldTest_testAddChoiceTracksSelectedDuplicateOption() {
    let mut field = select(&[("duplicate", true)], &[]);
    let document = DomDocument::new();
    for (attributes, disabled) in [
        (&["selected", "disabled"][..], true),
        (&[], true),
        (&["selected"], false),
        (&["disabled"], false),
    ] {
        field
            .add_choice(&option_of(&document, "duplicate", attributes))
            .unwrap();
        assert_eq!(*field.get_value(), s("duplicate"));
        assert_eq!(field.is_disabled(), disabled);
    }
}

/// An element `name` with the namespace `uri` and a text child.
fn namespaced(document: &DomDocument, name: &str, uri: &str, text: &str) -> DomNode {
    let node = document.create_element(name).unwrap();
    if !uri.is_empty() {
        let declaration = name.split_once(':').map_or_else(
            || "xmlns".to_owned(),
            |(prefix, _)| format!("xmlns:{prefix}"),
        );
        node.set_attribute(&declaration, uri).unwrap();
    }
    node.append_child(&document.create_text_node(text)).unwrap();
    node
}

#[test]
fn ChoiceFormFieldTest_testAddChoiceUsesExternalOptionText() {
    let mut field = select(&[("initial", true)], &[]);
    let document = DomDocument::new();
    let option = document.create_element("option").unwrap();
    option.set_attribute("selected", "").unwrap();
    let add = |node: DomNode| option.append_child(&node).unwrap();
    add(document.create_text_node(" \tfoo\n"));
    for uri in [
        "",
        "http://www.w3.org/1999/xhtml",
        "http://www.w3.org/2000/svg",
    ] {
        add(namespaced(&document, "script", uri, "hidden"));
    }
    add(namespaced(&document, "script", "urn:example", " retained "));
    add(document.create_text_node("\rbar\x0C \t"));

    field.add_choice(&option).unwrap();

    assert_eq!(*field.get_value(), s("foo retained bar"));
}

#[test]
fn ChoiceFormFieldTest_testSelectSizeUsesIntegerPrefix() {
    for (size, expected) in [
        ("1e2", Some("foo")),
        ("+1e2", Some("foo")),
        ("0001e2", Some("foo")),
        ("2junk", None),
        ("2.5", None),
        ("1.9", Some("foo")),
        ("-2", Some("foo")),
        ("+ 2", Some("foo")),
        ("invalid", Some("foo")),
        ("", Some("foo")),
    ] {
        let field = select(&[("foo", false), ("bar", false)], &[("size", size)]);
        assert_eq!(
            *field.get_value(),
            expected.map_or(Value::Null, s),
            "{size}"
        );
    }
}

#[test]
fn ChoiceFormFieldTest_testSelectSizeSkipsOnlyAsciiWhitespace() {
    for (size, expected) in [
        (" \t\n\x0C\r+2", Value::Null),
        ("\x0B2", s("foo")),
        ("\u{A0}2", s("foo")),
    ] {
        let field = select(&[("foo", false), ("bar", false)], &[("size", size)]);
        assert_eq!(*field.get_value(), expected, "{size:?}");
    }
}

#[test]
fn ChoiceFormFieldTest_testAddChoiceReadsTextFromAnotherDocument() {
    let mut field = select(&[("foo", true)], &[("multiple", "multiple")]);
    let document = DomDocument::new();
    let option = document.create_element("option").unwrap();
    let add = |node: DomNode| option.append_child(&node).unwrap();
    add(document.create_text_node(" \tbar\n"));
    add(namespaced(&document, "script", "", "ignored"));
    add(document.create_text_node("\rbaz\x0C "));

    field.add_choice(&option).unwrap();

    assert_eq!(field.available_option_values(), ["foo", "bar baz"]);
    assert_eq!(*field.get_value(), list(&["foo"]));

    field.select(&s("bar baz")).unwrap();

    assert_eq!(*field.get_value(), list(&["bar baz"]));
}

/// `new ChoiceFormField($document->getElementsByTagName('select')->item(0))`.
fn html_select(html: &str) -> ChoiceFormField {
    let document = load_html(html);
    ChoiceFormField::new(document.get_elements_by_tag_name("select").remove(0)).unwrap()
}

#[test]
fn ChoiceFormFieldTest_testOptionWithNoValueUsesTextWithWhitespaceCollapsed() {
    let field = html_select(
        "<select name=\"name\"><option>0</option><option selected>\n  Two \t\n  words  </option></select>",
    );
    assert_eq!(*field.get_value(), s("Two words"));
    assert_eq!(field.available_option_values(), ["0", "Two words"]);
}

#[test]
fn ChoiceFormFieldTest_testSelectWithoutSelectedOptionTakesFirstEnabledOption() {
    let field = html_select(
        "<select name=\"name\"><option disabled>foo</option><optgroup disabled><option>bar</option></optgroup><optgroup><option>baz</option></optgroup></select>",
    );
    assert_eq!(
        *field.get_value(),
        s("baz"),
        "->getValue() returns the first option that is not disabled if none are selected"
    );
    assert!(!field.is_disabled());

    let field = html_select(
        "<select name=\"name\" size=\"2\"><option disabled>foo</option><option>bar</option></select>",
    );
    assert_eq!(
        *field.get_value(),
        Value::Null,
        "->getValue() returns null for an unselected list box"
    );
}

#[test]
fn ChoiceFormFieldTest_testSelectDefaultWithSizeUsesHtmlIntegerPrefix() {
    for size in ["1e2", "+1e2", "0001e2", "\x0B2", "\u{A0}2", "-2", "+ 2"] {
        let node = create_select_node(
            &[("foo", false), ("bar", false)],
            &[("size", size)],
            "selected",
            true,
        );
        node.first_child()
            .unwrap()
            .set_attribute("disabled", "")
            .unwrap();
        let field = ChoiceFormField::new(node).unwrap();

        assert_eq!(*field.get_value(), s("bar"), "{size:?}");
        assert!(!field.is_disabled());
    }
}

#[test]
fn ChoiceFormFieldTest_testOptionWithNoValueSkipsScriptText() {
    for (html, expected) in [
        (
            "<option>A<script type=\"application/json\">ignored</script>B</option>",
            "AB",
        ),
        ("<option><script>ignored</script></option>", ""),
        (
            "<option>A<span>B</span><script>ignored</script>C</option>",
            "ABC",
        ),
        (
            "<option>A<span><script>ignored</script>B</span>C</option>",
            "ABC",
        ),
        (
            "<option value=\"explicit\">A<script>ignored</script>B</option>",
            "explicit",
        ),
        ("<option value=\"\">A<script>ignored</script>B</option>", ""),
    ] {
        let field = html_select(&format!("<select name=\"name\">{html}</select>"));
        assert_eq!(*field.get_value(), s(expected), "{html}");
        assert_eq!(field.available_option_values(), [expected]);
    }
}

#[test]
fn ChoiceFormFieldTest_testOptionWithNoValueSkipsNamespacedScriptText() {
    let document = DomDocument::new();
    let select = document.create_element("select").unwrap();
    select.set_attribute("name", "name").unwrap();
    let option = document.create_element("option").unwrap();
    select.append_child(&option).unwrap();
    let add = |node: DomNode| option.append_child(&node).unwrap();
    add(document.create_text_node("A"));
    for (name, uri, text) in [
        ("html:script", "http://www.w3.org/1999/xhtml", "ignored"),
        ("svg:script", "http://www.w3.org/2000/svg", "ignored"),
        ("other:script", "urn:other", "kept"),
    ] {
        add(namespaced(&document, name, uri, text));
    }
    add(document.create_text_node("B"));
    let field = ChoiceFormField::new(select).unwrap();

    assert_eq!(*field.get_value(), s("AkeptB"));
}

/// Upstream runs a PHP process and looks at the files after its end; this
/// port has a function for the end of the program. The other tests that
/// copy files look at them before, under the same lock.
#[test]
fn FileFormFieldTest_testTemporaryUploadsAreRemovedAtShutdown() {
    let _guard = TEMPORARY_FILES.lock().unwrap();
    let this_file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/field_test.rs");
    let upload = |field: &mut FileFormField| {
        field.upload(&s(this_file)).unwrap();
        let Some(Value::String(path)) = file_value(field).get(&"tmp_name".into()).cloned() else {
            panic!("a temporary file")
        };
        std::path::PathBuf::from(String::from_utf8_lossy(path.as_bytes()).into_owned())
    };
    let mut field = file_field();
    let mut files = vec![upload(&mut field), upload(&mut field)];
    drop(field);
    files.push(upload(&mut file_field()));
    assert!(files.iter().all(|file| file.is_file()));

    remove_temporary_files();

    assert!(files.iter().all(|file| !file.exists()));
    assert!(std::path::Path::new(this_file).is_file());
}

/// `createSelectNodeWithLabels()`: `(value, text, disabled)` options.
fn select_with_labels(
    options: &[(&str, &str, bool)],
    attributes: &[(&str, &str)],
) -> ChoiceFormField {
    let document = DomDocument::new();
    let node = document.create_element("select").unwrap();
    for (name, value) in attributes {
        node.set_attribute(name, value).unwrap();
    }
    node.set_attribute("name", "name").unwrap();
    for (value, text, disabled) in options {
        let option = document.create_element("option").unwrap();
        if !text.is_empty() {
            option
                .append_child(&document.create_text_node(text))
                .unwrap();
        }
        option.set_attribute("value", value).unwrap();
        if *disabled {
            option.set_attribute("disabled", "disabled").unwrap();
        }
        node.append_child(&option).unwrap();
    }
    ChoiceFormField::new(node).unwrap()
}

const OK_KO: [(&str, &str, bool); 2] = [("ok", "This is ok", false), ("ko", "This is ko", false)];

fn assert_invalid_contains(result: Result<(), Error>, expected: &str) -> String {
    match result {
        Err(Error::InvalidArgument(message)) => {
            assert!(message.contains(expected), "{message}");
            message
        }
        other => panic!("expected an InvalidArgumentException, got {other:?}"),
    }
}

#[test]
fn ChoiceFormFieldTest_testSelectByText() {
    let mut field = select_with_labels(&OK_KO, &[]);
    field.select_by_text(&s("This is ok")).unwrap();
    assert_eq!(*field.get_value(), s("ok"));
    field.select_by_text(&s("This is ko")).unwrap();
    assert_eq!(*field.get_value(), s("ko"));
}

#[test]
fn ChoiceFormFieldTest_testSelectByTextWithValueEqualToText() {
    let mut field = select(&[("foo", false), ("bar", false)], &[]);
    field.select_by_text(&s("bar")).unwrap();
    assert_eq!(*field.get_value(), s("bar"));
}

#[test]
fn ChoiceFormFieldTest_testSelectByTextNormalizesWhitespace() {
    let mut field = select_with_labels(&[("ok", "  This  is\n\tok  ", false)], &[]);
    field.select_by_text(&s("This is ok")).unwrap();
    assert_eq!(*field.get_value(), s("ok"));
    field.select_by_text(&s("\tThis\nis  ok\n")).unwrap();
    assert_eq!(*field.get_value(), s("ok"));
}

#[test]
fn ChoiceFormFieldTest_testSelectByTextWithDuplicatesPicksFirst() {
    let mut field = select_with_labels(
        &[
            ("first", "Same label", false),
            ("second", "Same label", false),
        ],
        &[],
    );
    field.select_by_text(&s("Same label")).unwrap();
    assert_eq!(*field.get_value(), s("first"));
}

#[test]
fn ChoiceFormFieldTest_testSelectByTextAllowsDisabledOption() {
    let mut field = select_with_labels(
        &[("ok", "This is ok", true), ("ko", "This is ko", false)],
        &[],
    );
    field.select_by_text(&s("This is ok")).unwrap();
    assert_eq!(*field.get_value(), s("ok"));
}

#[test]
fn ChoiceFormFieldTest_testSelectByTextOnMultipleSelect() {
    let mut field = select_with_labels(&OK_KO, &[("multiple", "multiple")]);
    field.select_by_text(&s("This is ok")).unwrap();
    assert_eq!(*field.get_value(), list(&["ok"]));
    field.select_by_text(&s("This is ko")).unwrap();
    assert_eq!(*field.get_value(), list(&["ko"]));
}

#[test]
fn ChoiceFormFieldTest_testSelectByTextOnMultipleSelectWithArray() {
    let mut field = select_with_labels(&OK_KO, &[("multiple", "multiple")]);
    field
        .select_by_text(&list(&["This is ok", "This is ko"]))
        .unwrap();
    assert_eq!(*field.get_value(), list(&["ok", "ko"]));
}

#[test]
fn ChoiceFormFieldTest_testSelectByTextRejectsArrayOnSingleSelect() {
    let mut field = select_with_labels(&OK_KO[..1], &[]);
    assert_invalid_contains(
        field.select_by_text(&list(&["This is ok"])),
        "cannot be an array",
    );
}

#[test]
fn ChoiceFormFieldTest_testSelectByTextOnOptionWithoutValueAttribute() {
    let node = create_select_node(&[("Foo", false), ("Bar", false)], &[], "selected", false);
    let mut field = ChoiceFormField::new(node).unwrap();
    field.select_by_text(&s("Bar")).unwrap();
    assert_eq!(*field.get_value(), s("Bar"));
}

#[test]
fn ChoiceFormFieldTest_testSelectByTextRejectsRawValueWhenItDiffersFromText() {
    let mut field = select_with_labels(&[("ok", "Visible", false)], &[]);
    assert_invalid_contains(field.select_by_text(&s("ok")), "has no option with text");
}

#[test]
fn ChoiceFormFieldTest_testSelectByTextWithEmptyText() {
    let mut field = select_with_labels(&[("x", "", false), ("y", "Y label", false)], &[]);
    field.select_by_text(&s("")).unwrap();
    assert_eq!(*field.get_value(), s("x"));
}

#[test]
fn ChoiceFormFieldTest_testSelectByTextWithHtmlEntities() {
    let mut field =
        html_select("<select name=\"name\"><option value=\"tj\">Tom &amp; Jerry</option></select>");
    field.select_by_text(&s("Tom & Jerry")).unwrap();
    assert_eq!(*field.get_value(), s("tj"));
}

#[test]
fn ChoiceFormFieldTest_testSelectByTextStillThrowsAfterDisableValidation() {
    let mut field = select_with_labels(&[("ok", "Label", false)], &[]);
    field.disable_validation();
    assert_invalid_contains(
        field.select_by_text(&s("Unknown")),
        "has no option with text",
    );
}

#[test]
fn ChoiceFormFieldTest_testSelectByTextWithOptgroup() {
    let document = DomDocument::new();
    let node = document.create_element("select").unwrap();
    node.set_attribute("name", "name").unwrap();
    let group = document.create_element("optgroup").unwrap();
    group.set_attribute("label", "Group A").unwrap();
    let option = document.create_element("option").unwrap();
    option
        .append_child(&document.create_text_node("Nested label"))
        .unwrap();
    option.set_attribute("value", "nested").unwrap();
    group.append_child(&option).unwrap();
    node.append_child(&group).unwrap();

    let mut field = ChoiceFormField::new(node).unwrap();
    field.select_by_text(&s("Nested label")).unwrap();
    assert_eq!(*field.get_value(), s("nested"));
}

#[test]
fn ChoiceFormFieldTest_testSelectByTextThrowsForUnknownText() {
    let mut field = select_with_labels(&[("opt-value", "Visible label", false)], &[]);
    let message = assert_invalid_contains(
        field.select_by_text(&s("Does not exist")),
        "has no option with text",
    );
    assert!(message.contains("Visible label"), "{message}");
    assert!(!message.contains("opt-value"), "{message}");
}

fn assert_not_a_select(kind: &str) {
    let node = create_node(
        "input",
        "",
        &[("type", kind), ("name", "name"), ("value", "foo")],
    );
    let mut field = ChoiceFormField::new(node).unwrap();
    match field.select_by_text(&s("foo")) {
        Err(Error::Logic(message)) => assert!(message.contains("not a select"), "{message}"),
        other => panic!("expected a LogicException, got {other:?}"),
    }
}

#[test]
fn ChoiceFormFieldTest_testSelectByTextThrowsForRadio() {
    assert_not_a_select("radio");
}

#[test]
fn ChoiceFormFieldTest_testSelectByTextThrowsForCheckbox() {
    assert_not_a_select("checkbox");
}
