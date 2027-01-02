//! Port of Symfony\Component\DomCrawler\Tests\FormTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Tests/FormTest.php
//!
//! The `FormFieldRegistry` tests use real `InputFormField`s where upstream
//! uses mocks, and check the values that the mocks' `setValue()`
//! expectations name.

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_dom_crawler::dom::{DomDocument, DomNode};
use php2rs_rustfony_dom_crawler::field::{ChoiceFormField, FormField, InputFormField};
use php2rs_rustfony_dom_crawler::form_field_registry::{Entry, FormFieldRegistry};
use php2rs_rustfony_dom_crawler::{Crawler, Error, Form, UriElement};

/// PHPUnit's `assertEquals()` of arrays: `==`, which ignores the order
/// of keys.
macro_rules! assert_php_eq {
    ($left:expr, $right:expr $(, $($message:tt)+)?) => {{
        let (left, right): (&PhpArray, &PhpArray) = (&$left, &$right);
        assert!(
            php2rs_compatibility_tools::value::compare::loose_equals(&Value::from(left.clone()), &Value::from(right.clone())),
            "{left:?} != {right:?} {}",
            <[String]>::join(&[$(format!($($message)+))?], "")
        );
    }};
}

pub fn arr(pairs: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (k, v) in pairs {
        array.insert(Key::from_bytes(k.as_bytes()), v);
    }
    array
}

pub fn list(values: &[&str]) -> Value {
    Value::from(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

pub fn s(v: &str) -> Value {
    Value::from(v)
}

pub fn no_file() -> Value {
    Value::from(arr(vec![
        ("name", s("")),
        ("type", s("")),
        ("tmp_name", s("")),
        ("error", Value::Int(4)),
        ("size", Value::Int(0)),
    ]))
}

fn load_html(html: &str) -> DomDocument {
    let dom = DomDocument::new();
    assert!(dom.load_html(html.as_bytes()));
    dom
}

fn create_form(form: &str, method: Option<&str>, current_uri: Option<&str>) -> Form {
    let dom = load_html(&format!("<html>{form}</html>"));
    let nodes = dom.xpath_query(b"//input | //button", None, &[]).unwrap();
    let current_uri = current_uri.unwrap_or("http://example.com/");
    Form::new(
        nodes.last().unwrap().clone(),
        Some(current_uri),
        method,
        None,
    )
    .unwrap()
}

fn create_test_html5_form() -> DomDocument {
    load_html(
        r#"
        <html>
            <h1>Hello form</h1>
            <form id="form-1" action="" method="POST">
                <div><input type="checkbox" name="apples[]" value="1" checked /></div>
                <input form="form_2" type="checkbox" name="oranges[]" value="1" checked />
                <div><label></label><input form="form-1" type="hidden" name="form_name" value="form-1" /></div>
                <input form="form-1" type="submit" name="button_1" value="Capture fields" />
                <button form="form_2" type="submit" name="button_2">Submit form_2</button>
            </form>
            <input form="form-1" type="checkbox" name="apples[]" value="2" checked />
            <form id="form_2" action="" method="POST">
                <div><div><input type="checkbox" name="oranges[]" value="2" checked />
                <input type="checkbox" name="oranges[]" value="3" checked /></div></div>
                <input form="form_2" type="hidden" name="form_name" value="form_2" />
                <input form="form-1" type="hidden" name="outer_field" value="success" />
                <button form="form-1" type="submit" name="button_3">Submit from outside the form</button>
                <div>
                    <label for="app_frontend_form_type_contact_form_type_contactType">Message subject</label>
                    <div>
                        <select name="app_frontend_form_type_contact_form_type[contactType]" id="app_frontend_form_type_contact_form_type_contactType"><option selected="selected" value="">Please select subject</option><option id="1">Test type</option></select>
                    </div>
                </div>
                <div>
                    <label for="app_frontend_form_type_contact_form_type_firstName">Firstname</label>
                    <input type="text" name="app_frontend_form_type_contact_form_type[firstName]" value="John" id="app_frontend_form_type_contact_form_type_firstName"/>
                </div>
            </form>
            <button />
        </html>"#,
    )
}

fn create_test_multiple_form() -> DomDocument {
    load_html(
        r#"
        <html>
            <h1>Hello form</h1>
            <form action="" method="POST">
                <div><input type="checkbox" name="apples[]" value="1" checked /></div>
                <input type="checkbox" name="oranges[]" value="1" checked />
                <div><label></label><input type="hidden" name="form_name" value="form-1" /></div>
                <input type="submit" name="button_1" value="Capture fields" />
                <button type="submit" name="button_2">Submit form_2</button>
            </form>
            <form action="" method="POST">
                <div><div><input type="checkbox" name="oranges[]" value="2" checked />
                <input type="checkbox" name="oranges[]" value="3" checked /></div></div>
                <input type="hidden" name="form_name" value="form_2" />
                <input type="hidden" name="outer_field" value="success" />
                <button type="submit" name="button_3">Submit from outside the form</button>
            </form>
            <button />
        </html>"#,
    )
}

/// `json_encode($values)`, to compare arrays with their order and types.
pub fn json(values: &PhpArray) -> String {
    json_value(&Value::from(values.clone()))
}

pub fn json_value(value: &Value) -> String {
    // JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE
    php2rs_compatibility_tools::value::json::encode(value, 64 | 256, 512)
        .unwrap()
        .json
        .unwrap()
}

/// The strings of the numbers, one after the other.
pub fn numbered(numbers: std::ops::Range<usize>, string: impl Fn(usize) -> String) -> String {
    numbers.map(string).collect::<Vec<_>>().concat()
}

/// `createForm($html)`.
fn form_of(html: &str) -> Form {
    create_form(
        &format!("<form>{html}<input type=\"submit\" /></form>"),
        None,
        None,
    )
}

fn choice_mut(form: &mut Form) -> &mut ChoiceFormField {
    let entry = form.get_mut("choice").unwrap();
    entry
        .as_field_mut()
        .and_then(FormField::as_choice_mut)
        .unwrap()
}

/// `$form['choice']->getValue()`, as JSON.
fn choice_value(form: &mut Form) -> String {
    json_value(choice_mut(form).get_value())
}

/// `$form['choice']->select($value)`.
fn choose(form: &mut Form, value: impl Into<Value>) {
    choice_mut(form).select(&value.into()).unwrap();
}

fn field<'a>(form: &'a Form, name: &str) -> &'a FormField {
    form.get(name).unwrap().as_field().unwrap()
}

fn names(form: &Form) -> Vec<String> {
    form.all().into_iter().map(|(n, _)| n).collect()
}

#[test]
fn testConstructorThrowsExceptionIfTheNodeHasNoFormAncestor() {
    let dom = load_html(
        "
            <html>
                <input type=\"submit\" />
                <form>
                    <input type=\"foo\" />
                </form>
                <button />
            </html>
        ",
    );
    let nodes = dom.get_elements_by_tag_name("input");
    assert!(matches!(
        Form::new(nodes[0].clone(), Some("http://example.com"), None, None),
        Err(Error::Logic(_))
    ));
    assert!(matches!(
        Form::new(nodes[1].clone(), Some("http://example.com"), None, None),
        Err(Error::Logic(_))
    ));
    let nodes = dom.get_elements_by_tag_name("button");
    assert!(matches!(
        Form::new(nodes[0].clone(), Some("http://example.com"), None, None),
        Err(Error::Logic(_))
    ));
}

#[test]
fn testConstructorThrowsExceptionIfNoRelatedForm() {
    let dom = load_html(
        "
            <html>
                <form id=\"bar\">
                    <input type=\"submit\" form=\"nonexistent\" />
                </form>
                <input type=\"text\" form=\"nonexistent\" />
                <button />
            </html>
        ",
    );
    for node in dom.get_elements_by_tag_name("input").into_iter().take(2) {
        assert!(matches!(
            Form::new(node, Some("http://example.com"), None, None),
            Err(Error::Logic(_))
        ));
    }
}

#[test]
fn testConstructorLoadsOnlyFieldsOfTheRightForm() {
    let dom = create_test_multiple_form();
    let nodes = dom.get_elements_by_tag_name("form");
    let buttons = dom.get_elements_by_tag_name("button");

    let form = Form::new(nodes[0].clone(), Some("http://example.com"), None, None).unwrap();
    assert_eq!(form.all().len(), 3);

    let form = Form::new(buttons[1].clone(), Some("http://example.com"), None, None).unwrap();
    assert_eq!(form.all().len(), 5);
}

#[test]
#[expect(clippy::similar_names, reason = "upstream's $form1 and $form2")]
fn testConstructorHandlesFormAttribute() {
    let dom = create_test_html5_form();
    let inputs = dom.get_elements_by_tag_name("input");
    let buttons = dom.get_elements_by_tag_name("button");
    let forms = dom.get_elements_by_tag_name("form");

    // Tests if submit buttons are correctly assigned to forms
    let form1 = Form::new(buttons[1].clone(), Some("http://example.com"), None, None).unwrap();
    assert_eq!(
        &forms[0],
        form1.get_form_node(),
        "HTML5-compliant form attribute handled incorrectly"
    );

    let form1 = Form::new(inputs[3].clone(), Some("http://example.com"), None, None).unwrap();
    assert_eq!(
        &forms[0],
        form1.get_form_node(),
        "HTML5-compliant form attribute handled incorrectly"
    );

    let form2 = Form::new(buttons[0].clone(), Some("http://example.com"), None, None).unwrap();
    assert_eq!(
        &forms[1],
        form2.get_form_node(),
        "HTML5-compliant form attribute handled incorrectly"
    );
}

#[test]
fn testConstructorHandlesFormValues() {
    let dom = create_test_html5_form();
    let inputs = dom.get_elements_by_tag_name("input");
    let buttons = dom.get_elements_by_tag_name("button");

    let form1 = Form::new(inputs[3].clone(), Some("http://example.com"), None, None).unwrap();
    let form2 = Form::new(buttons[0].clone(), Some("http://example.com"), None, None).unwrap();

    let values1 = arr(vec![
        ("apples", list(&["1", "2"])),
        ("form_name", s("form-1")),
        ("button_1", s("Capture fields")),
        ("outer_field", s("success")),
    ]);
    let values2 = arr(vec![
        ("oranges", list(&["1", "2", "3"])),
        ("form_name", s("form_2")),
        ("button_2", s("")),
        (
            "app_frontend_form_type_contact_form_type",
            Value::from(arr(vec![("contactType", s("")), ("firstName", s("John"))])),
        ),
    ]);
    assert_php_eq!(
        form1.get_php_values(),
        values1,
        "HTML5-compliant form attribute handled incorrectly"
    );
    assert_php_eq!(
        form2.get_php_values(),
        values2,
        "HTML5-compliant form attribute handled incorrectly"
    );
}

#[test]
fn testMultiValuedFields() {
    let mut form = create_form(
        r#"<form>
            <input type="text" name="foo[4]" value="foo" disabled="disabled" />
            <input type="text" name="foo" value="foo" disabled="disabled" />
            <input type="text" name="foo[2]" value="foo" disabled="disabled" />
            <input type="text" name="foo[]" value="foo" disabled="disabled" />
            <input type="text" name="bar[foo][]" value="foo" disabled="disabled" />
            <input type="text" name="bar[foo][foobar]" value="foo" disabled="disabled" />
            <input type="submit" />
        </form>
        "#,
        None,
        None,
    );

    assert_eq!(
        names(&form),
        ["foo[2]", "foo[3]", "bar[foo][0]", "bar[foo][foobar]"]
    );

    for name in ["foo[2]", "foo[3]", "bar[foo][0]", "bar[foo][foobar]"] {
        assert_eq!(field(&form, name).get_value(), &s("foo"), "{name}");
    }

    form.offset_set("foo[2]", &s("bar")).unwrap();
    form.offset_set("foo[3]", &s("bar")).unwrap();
    assert_eq!(field(&form, "foo[2]").get_value(), &s("bar"));
    assert_eq!(field(&form, "foo[3]").get_value(), &s("bar"));

    form.offset_set(
        "bar",
        &Value::from(arr(vec![(
            "foo",
            Value::from(arr(vec![("0", s("bar")), ("foobar", s("foobar"))])),
        )])),
    )
    .unwrap();
    assert_eq!(field(&form, "bar[foo][0]").get_value(), &s("bar"));
    assert_eq!(field(&form, "bar[foo][foobar]").get_value(), &s("foobar"));
}

#[test]
#[expect(clippy::type_complexity, reason = "upstream's provider rows")]
fn testConstructor() {
    let cases: Vec<(&str, &str, Vec<(&str, &str, Value)>)> = vec![
        (
            "does not take into account input fields without a name attribute",
            "<input type=\"text\" value=\"foo\" />\n <input type=\"submit\" />",
            vec![],
        ),
        (
            "does not take into account input fields with an empty name attribute value",
            "<input type=\"text\" name=\"\" value=\"foo\" />\n <input type=\"submit\" />",
            vec![],
        ),
        (
            "takes into account disabled input fields",
            "<input type=\"text\" name=\"foo\" value=\"foo\" disabled=\"disabled\" />\n <input type=\"submit\" />",
            vec![("foo", "InputFormField", s("foo"))],
        ),
        (
            "appends the submitted button value",
            "<input type=\"submit\" name=\"bar\" value=\"bar\" />",
            vec![("bar", "InputFormField", s("bar"))],
        ),
        (
            "appends the submitted button value for Button element",
            "<button type=\"submit\" name=\"bar\" value=\"bar\">Bar</button>",
            vec![("bar", "InputFormField", s("bar"))],
        ),
        (
            "appends the submitted button value but not other submit buttons",
            "<input type=\"submit\" name=\"bar\" value=\"bar\" />\n <input type=\"submit\" name=\"foobar\" value=\"foobar\" />",
            vec![("foobar", "InputFormField", s("foobar"))],
        ),
        (
            "turns an image input into x and y fields",
            "<input type=\"image\" name=\"bar\" />",
            vec![
                ("bar.x", "InputFormField", s("0")),
                ("bar.y", "InputFormField", s("0")),
            ],
        ),
        (
            "returns textareas",
            "<textarea name=\"foo\">foo</textarea>\n <input type=\"submit\" />",
            vec![("foo", "TextareaFormField", s("foo"))],
        ),
        (
            "returns inputs",
            "<input type=\"text\" name=\"foo\" value=\"foo\" />\n <input type=\"submit\" />",
            vec![("foo", "InputFormField", s("foo"))],
        ),
        (
            "returns checkboxes",
            "<input type=\"checkbox\" name=\"foo\" value=\"foo\" checked=\"checked\" />\n <input type=\"submit\" />",
            vec![("foo", "ChoiceFormField", s("foo"))],
        ),
        // upstream compares `false` with assertEquals: the value is null.
        (
            "returns not-checked checkboxes",
            "<input type=\"checkbox\" name=\"foo\" value=\"foo\" />\n <input type=\"submit\" />",
            vec![("foo", "ChoiceFormField", Value::Null)],
        ),
        (
            "returns radio buttons",
            "<input type=\"radio\" name=\"foo\" value=\"foo\" />\n <input type=\"radio\" name=\"foo\" value=\"bar\" checked=\"bar\" />\n <input type=\"submit\" />",
            vec![("foo", "ChoiceFormField", s("bar"))],
        ),
        (
            "returns file inputs",
            "<input type=\"file\" name=\"foo\" />\n <input type=\"submit\" />",
            vec![("foo", "FileFormField", no_file())],
        ),
    ];
    for (message, html, expected) in cases {
        let form = create_form(&format!("<form>{html}</form>"), None, None);
        let actual: Vec<(String, &str, Value)> = form
            .all()
            .into_iter()
            .map(|(name, f)| (name, f.class_name(), f.get_value().clone()))
            .collect();
        let expected: Vec<(String, &str, Value)> = expected
            .into_iter()
            .map(|(n, c, v)| (n.to_owned(), c, v))
            .collect();
        assert_eq!(actual, expected, "->getDefaultValues() {message}");
    }
}

#[test]
fn testGetFormNode() {
    let dom = load_html("<html><form><input type=\"submit\" /></form></html>");
    let form = Form::new(
        dom.get_elements_by_tag_name("input")[0].clone(),
        Some("http://example.com"),
        None,
        None,
    )
    .unwrap();
    assert_eq!(
        &dom.get_elements_by_tag_name("form")[0],
        form.get_form_node()
    );
}

#[test]
fn testGetFormNodeFromNamedForm() {
    let dom = load_html("<html><form name=\"my_form\"><input type=\"submit\" /></form></html>");
    let form = Form::new(
        dom.get_elements_by_tag_name("form")[0].clone(),
        Some("http://example.com"),
        None,
        None,
    )
    .unwrap();
    assert_eq!(
        &dom.get_elements_by_tag_name("form")[0],
        form.get_form_node()
    );
}

#[test]
fn testGetMethod() {
    assert_eq!(
        create_form("<form><input type=\"submit\" /></form>", None, None).get_method(),
        "GET"
    );
    assert_eq!(
        create_form(
            "<form method=\"post\"><input type=\"submit\" /></form>",
            None,
            None
        )
        .get_method(),
        "POST"
    );
    assert_eq!(
        create_form(
            "<form method=\"post\"><input type=\"submit\" /></form>",
            Some("put"),
            None
        )
        .get_method(),
        "PUT"
    );
    assert_eq!(
        create_form(
            "<form method=\"post\"><input type=\"submit\" /></form>",
            Some("delete"),
            None
        )
        .get_method(),
        "DELETE"
    );
    assert_eq!(
        create_form(
            "<form method=\"post\"><input type=\"submit\" /></form>",
            Some("patch"),
            None
        )
        .get_method(),
        "PATCH"
    );
}

#[test]
fn testGetMethodWithOverride() {
    let form = create_form(
        "<form method=\"get\"><input type=\"submit\" formmethod=\"post\" /></form>",
        None,
        None,
    );
    assert_eq!(form.get_method(), "POST");
}

#[test]
fn testGetName() {
    assert_eq!(
        create_form(
            "<form name=\"foo\"><input type=\"submit\" /></form>",
            None,
            None
        )
        .get_name(),
        "foo"
    );
}

#[test]
fn testGetNameOnFormWithoutName() {
    assert_eq!(
        create_form("<form><input type=\"submit\" /></form>", None, None).get_name(),
        ""
    );
}

#[test]
fn testGetSetValue() {
    let mut form = create_form(
        "<form><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert_eq!(
        form.offset_get("foo")
            .unwrap()
            .as_field()
            .unwrap()
            .get_value(),
        &s("foo")
    );
    form.offset_set("foo", &s("bar")).unwrap();
    assert_eq!(
        form.offset_get("foo")
            .unwrap()
            .as_field()
            .unwrap()
            .get_value(),
        &s("bar")
    );
    assert!(matches!(
        form.offset_set("foobar", &s("bar")),
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        form.offset_get("foobar"),
        Err(Error::InvalidArgument(_))
    ));
}

#[test]
fn testDisableValidation() {
    let mut form = create_form(
        r#"<form>
            <select name="foo[bar]">
                <option value="bar">bar</option>
            </select>
            <select name="foo[baz]">
                <option value="foo">foo</option>
            </select>
            <input type="submit" />
        </form>"#,
        None,
        None,
    );
    form.disable_validation();
    let choice = |form: &mut Form, name: &str, value: &str| {
        form.get_mut(name)
            .unwrap()
            .as_field_mut()
            .unwrap()
            .as_choice_mut()
            .unwrap()
            .select(&s(value))
            .unwrap();
    };
    choice(&mut form, "foo[bar]", "foo");
    choice(&mut form, "foo[baz]", "bar");
    assert_eq!(field(&form, "foo[bar]").get_value(), &s("foo"));
    assert_eq!(field(&form, "foo[baz]").get_value(), &s("bar"));
}

#[test]
fn testOffsetUnset() {
    let mut form = create_form(
        "<form><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    form.offset_unset("foo");
    assert!(
        !form.offset_exists("foo"),
        "->offsetUnset() removes a field"
    );
}

#[test]
fn testOffsetExists() {
    let form = create_form(
        "<form><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert!(form.offset_exists("foo"));
    assert!(!form.offset_exists("bar"));
}

#[test]
fn testGetValues() {
    let all = arr(vec![
        ("foo[bar]", s("foo")),
        ("bar", s("bar")),
        ("baz", Value::from(PhpArray::new())),
    ]);
    let bar = arr(vec![("bar", s("bar"))]);

    let form = create_form(
        "<form><input type=\"text\" name=\"foo[bar]\" value=\"foo\" /><input type=\"text\" name=\"bar\" value=\"bar\" /><select multiple=\"multiple\" name=\"baz[]\"></select><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_values(),
        all,
        "->getValues() returns all form field values"
    );

    let form = create_form(
        "<form><input type=\"checkbox\" name=\"foo\" value=\"foo\" /><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_values(),
        bar,
        "->getValues() does not include not-checked checkboxes"
    );

    let form = create_form(
        "<form><input type=\"file\" name=\"foo\" value=\"foo\" /><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_values(),
        bar,
        "->getValues() does not include file input fields"
    );

    let form = create_form(
        "<form><input type=\"text\" name=\"foo\" value=\"foo\" disabled=\"disabled\" /><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_values(),
        bar,
        "->getValues() does not include disabled fields"
    );

    let form = create_form(
        "<form><template><input type=\"text\" name=\"foo\" value=\"foo\" /></template><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_values(),
        bar,
        "->getValues() does not include template fields"
    );
    assert!(!form.has("foo"));

    let form = create_form(
        "<turbo-stream><template><form><input type=\"text\" name=\"foo[bar]\" value=\"foo\" /><input type=\"text\" name=\"bar\" value=\"bar\" /><select multiple=\"multiple\" name=\"baz[]\"></select><input type=\"submit\" /></form></template></turbo-stream>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_values(),
        all,
        "->getValues() returns all form field values from template field inside a turbo-stream"
    );
}

#[test]
fn testSetValues() {
    let mut form = create_form(
        "<form><input type=\"checkbox\" name=\"foo\" value=\"foo\" checked=\"checked\" /><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    form.set_values(&arr(vec![("foo", Value::Bool(false)), ("bar", s("foo"))]))
        .unwrap();
    assert_php_eq!(form.get_values(), arr(vec![("bar", s("foo"))]));
}

#[test]
fn testMultiselectSetValues() {
    let mut form = create_form(
        "<form><select multiple=\"multiple\" name=\"multi\"><option value=\"foo\">foo</option><option value=\"bar\">bar</option></select><input type=\"submit\" /></form>",
        None,
        None,
    );
    form.set_values(&arr(vec![("multi", list(&["foo", "bar"]))]))
        .unwrap();
    assert_php_eq!(
        form.get_values(),
        arr(vec![("multi", list(&["foo", "bar"]))])
    );
}

#[test]
fn testGetPhpValues() {
    let form = create_form(
        "<form><input type=\"text\" name=\"foo[bar]\" value=\"foo\" /><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_php_values(),
        arr(vec![
            ("foo", Value::from(arr(vec![("bar", s("foo"))]))),
            ("bar", s("bar"))
        ])
    );

    let form = create_form(
        "<form><input type=\"text\" name=\"fo.o[ba.r]\" value=\"foo\" /><input type=\"text\" name=\"ba r\" value=\"bar\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_php_values(),
        arr(vec![
            ("fo.o", Value::from(arr(vec![("ba.r", s("foo"))]))),
            ("ba r", s("bar"))
        ])
    );

    let form = create_form(
        "<form><input type=\"text\" name=\"fo.o[ba.r][]\" value=\"foo\" /><input type=\"text\" name=\"fo.o[ba.r][ba.z]\" value=\"bar\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_php_values(),
        arr(vec![(
            "fo.o",
            Value::from(arr(vec![(
                "ba.r",
                Value::from(arr(vec![("0", s("foo")), ("ba.z", s("bar"))]))
            )]))
        )])
    );

    let form = create_form(
        "<form><input type=\"text\" name=\"foo[bar]\" value=\"foo\" /><input type=\"text\" name=\"bar\" value=\"bar\" /><select multiple=\"multiple\" name=\"baz[]\"></select><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_php_values(),
        arr(vec![
            ("foo", Value::from(arr(vec![("bar", s("foo"))]))),
            ("bar", s("bar"))
        ])
    );
}

#[test]
fn testGetFiles() {
    let files = arr(vec![("foo[bar]", no_file())]);

    let form = create_form(
        "<form><input type=\"file\" name=\"foo[bar]\" /><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_files(),
        PhpArray::new(),
        "->getFiles() returns an empty array if method is get"
    );

    let html = "<form method=\"post\"><input type=\"file\" name=\"foo[bar]\" /><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form>";
    for method in [None, Some("put"), Some("delete"), Some("patch")] {
        assert_eq!(
            create_form(html, method, None).get_files(),
            files,
            "{method:?}"
        );
    }

    let form = create_form(
        "<form method=\"post\"><input type=\"file\" name=\"foo[bar]\" disabled=\"disabled\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_files(),
        PhpArray::new(),
        "->getFiles() does not include disabled file fields"
    );

    let form = create_form(
        "<form method=\"post\"><template><input type=\"file\" name=\"foo\"/></template><input type=\"text\" name=\"bar\" value=\"bar\"/><input type=\"submit\"/></form>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_files(),
        PhpArray::new(),
        "->getFiles() does not include template file fields"
    );
    assert!(!form.has("foo"));

    let form = create_form(
        "<turbo-stream><template><form method=\"post\"><input type=\"file\" name=\"foo[bar]\" /><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form></template></turbo-stream>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_files(),
        files,
        "->getFiles() return files fields from template inside turbo-stream"
    );
}

#[test]
fn testGetPhpFiles() {
    let form = create_form(
        "<form method=\"post\"><input type=\"file\" name=\"foo[bar]\" /><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_php_files(),
        arr(vec![("foo", Value::from(arr(vec![("bar", no_file())])))])
    );

    let form = create_form(
        "<form method=\"post\"><input type=\"file\" name=\"f.o o[bar]\" /><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_php_files(),
        arr(vec![("f.o o", Value::from(arr(vec![("bar", no_file())])))])
    );

    let form = create_form(
        "<form method=\"post\"><input type=\"file\" name=\"f.o o[bar][ba.z]\" /><input type=\"file\" name=\"f.o o[bar][]\" /><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_php_files(),
        arr(vec![(
            "f.o o",
            Value::from(arr(vec![(
                "bar",
                Value::from(arr(vec![("ba.z", no_file()), ("0", no_file())]))
            )]))
        )])
    );

    let form = create_form(
        "<form method=\"post\"><input type=\"file\" name=\"size[error]\" /><input type=\"text\" name=\"error\" value=\"error\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert_php_eq!(
        form.get_php_files(),
        arr(vec![("size", Value::from(arr(vec![("error", no_file())])))])
    );
}

#[test]
#[expect(
    clippy::type_complexity,
    clippy::too_many_lines,
    reason = "upstream's provider rows"
)]
fn testGetUri() {
    let cases: [(&str, &str, Vec<(&str, Value)>, &str, Option<&str>); 15] = [
        (
            "returns the URI of the form",
            "<form action=\"/foo\"><input type=\"submit\" /></form>",
            vec![],
            "/foo",
            None,
        ),
        (
            "appends the form values if the method is get",
            "<form action=\"/foo\"><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"submit\" /></form>",
            vec![],
            "/foo?foo=foo",
            None,
        ),
        (
            "preserves numeric field names and query keys",
            "<form action=\"/foo?7=bar&amp;42=red\"><input name=\"42\" value=\"blue\" /><input type=\"submit\" /></form>",
            vec![],
            "/foo?7=bar&42=blue",
            None,
        ),
        (
            "appends the form values and merges the submitted values",
            "<form action=\"/foo\"><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"submit\" /></form>",
            vec![("foo", s("bar"))],
            "/foo?foo=bar",
            None,
        ),
        (
            "does not append values if the method is post",
            "<form action=\"/foo\" method=\"post\"><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"submit\" /></form>",
            vec![],
            "/foo",
            None,
        ),
        (
            "does not append values if the method is patch",
            "<form action=\"/foo\" method=\"post\"><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"submit\" /></form>",
            vec![],
            "/foo",
            Some("PUT"),
        ),
        (
            "does not append values if the method is delete",
            "<form action=\"/foo\" method=\"post\"><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"submit\" /></form>",
            vec![],
            "/foo",
            Some("DELETE"),
        ),
        (
            "does not append values if the method is put",
            "<form action=\"/foo\" method=\"post\"><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"submit\" /></form>",
            vec![],
            "/foo",
            Some("PATCH"),
        ),
        (
            "appends the form values to an existing query string",
            "<form action=\"/foo?bar=bar\"><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"submit\" /></form>",
            vec![],
            "/foo?bar=bar&foo=foo",
            None,
        ),
        (
            "replaces query values with the form values",
            "<form action=\"/foo?bar=bar\"><input type=\"text\" name=\"bar\" value=\"foo\" /><input type=\"submit\" /></form>",
            vec![],
            "/foo?bar=foo",
            None,
        ),
        (
            "returns an empty URI if the action is empty",
            "<form><input type=\"submit\" /></form>",
            vec![],
            "/",
            None,
        ),
        (
            "appends the form values even if the action is empty",
            "<form><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"submit\" /></form>",
            vec![],
            "/?foo=foo",
            None,
        ),
        (
            "chooses the path if the action attribute value is a sharp (#)",
            "<form action=\"#\" method=\"post\"><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"submit\" /></form>",
            vec![],
            "/#",
            None,
        ),
        (
            "inserts the form values before the fragment",
            "<form action=\"/foo#section?details\"><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"submit\" /></form>",
            vec![],
            "/foo?foo=foo#section?details",
            None,
        ),
        (
            "preserves the fragment when merging the form values with an existing query",
            "<form action=\"/foo?bar=bar#section\"><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"submit\" /></form>",
            vec![],
            "/foo?bar=bar&foo=foo#section",
            None,
        ),
    ];
    for (message, html, values, uri, method) in cases {
        let mut form = create_form(html, method, None);
        form.set_values(&arr(values)).unwrap();
        assert_eq!(
            form.get_uri().unwrap(),
            format!("http://example.com{uri}"),
            "->getUri() {message}"
        );
    }
}

#[test]
fn testGetBaseUri() {
    let dom = load_html(
        "<form method=\"post\" action=\"foo.php\"><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form>",
    );
    let nodes = dom.get_elements_by_tag_name("input");
    let form = Form::new(
        nodes.last().unwrap().clone(),
        Some("http://www.foo.com/"),
        None,
        None,
    )
    .unwrap();
    assert_eq!(form.get_uri().unwrap(), "http://www.foo.com/foo.php");
}

#[test]
fn testGetUriWithAnchor() {
    let form = create_form(
        "<form action=\"#foo\"><input type=\"submit\" /></form>",
        None,
        Some("http://example.com/id/123"),
    );
    assert_eq!(form.get_uri().unwrap(), "http://example.com/id/123#foo");
}

#[test]
fn testGetUriActionAbsolute() {
    let html = "<form id=\"login_form\" action=\"https://login.foo.com/login.php?login_attempt=1\" method=\"POST\"><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"submit\" /></form>";
    for current in [
        None,
        Some("https://login.foo.com"),
        Some("https://login.foo.com/bar/"),
        Some("https://www.foo.com"),
        Some("https://www.foo.com/bar/"),
    ] {
        let form = create_form(html, None, current);
        assert_eq!(
            form.get_uri().unwrap(),
            "https://login.foo.com/login.php?login_attempt=1",
            "{current:?}"
        );
    }
}

#[test]
fn testGetUriAbsolute() {
    let form = create_form(
        "<form action=\"foo\"><input type=\"submit\" /></form>",
        None,
        Some("http://localhost/foo/"),
    );
    assert_eq!(form.get_uri().unwrap(), "http://localhost/foo/foo");
    let form = create_form(
        "<form action=\"/foo\"><input type=\"submit\" /></form>",
        None,
        Some("http://localhost/foo/"),
    );
    assert_eq!(form.get_uri().unwrap(), "http://localhost/foo");
}

#[test]
fn testGetUriWithOnlyQueryString() {
    let form = create_form(
        "<form action=\"?get=param\"><input type=\"submit\" /></form>",
        None,
        Some("http://localhost/foo/bar"),
    );
    assert_eq!(
        form.get_uri().unwrap(),
        "http://localhost/foo/bar?get=param"
    );
}

#[test]
fn testGetUriWithoutAction() {
    let form = create_form(
        "<form><input type=\"submit\" /></form>",
        None,
        Some("http://localhost/foo/bar"),
    );
    assert_eq!(form.get_uri().unwrap(), "http://localhost/foo/bar");
}

#[test]
fn testGetUriWithActionOverride() {
    let form = create_form(
        "<form action=\"/foo\"><button type=\"submit\" formaction=\"/bar\" /></form>",
        None,
        Some("http://localhost/foo/"),
    );
    assert_eq!(form.get_uri().unwrap(), "http://localhost/bar");
}

#[test]
fn testHas() {
    let form = create_form(
        "<form method=\"post\"><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert!(!form.has("foo"));
    assert!(form.has("bar"));
}

#[test]
fn testRemove() {
    let mut form = create_form(
        "<form method=\"post\"><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    form.remove("bar");
    assert!(!form.has("bar"));
}

#[test]
fn testGet() {
    let form = create_form(
        "<form method=\"post\"><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    assert!(matches!(field(&form, "bar"), FormField::Input(_)));
    assert!(matches!(form.get("foo"), Err(Error::InvalidArgument(_))));
}

#[test]
fn testGetReportsUnreachablePath() {
    for (name, path) in [
        ("root[0]", "0"),
        ("root[]", ""),
        ("root[child][missing]", "missing"),
        ("missing", "missing"),
    ] {
        let form = create_form(
            "<form><input name=\"root[child]\" value=\"value\" /><input type=\"submit\" /></form>",
            None,
            None,
        );
        assert_eq!(
            form.get(name).unwrap_err().message(),
            format!("Unreachable field \"{path}\"."),
            "{name}"
        );
    }
}

#[test]
fn testAll() {
    let form = create_form(
        "<form method=\"post\"><input type=\"text\" name=\"bar\" value=\"bar\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    let fields = form.all();
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].0, "bar");
    assert!(matches!(fields[0].1, FormField::Input(_)));
}

#[test]
fn testSubmitWithoutAFormButton() {
    let dom = load_html("\n<html>\n<form>\n<input type=\"foo\" />\n</form>\n</html>\n");
    let nodes = dom.get_elements_by_tag_name("form");
    let form = Form::new(nodes[0].clone(), Some("http://example.com"), None, None).unwrap();
    assert_eq!(&nodes[0], form.get_form_node());
}

#[test]
fn testTypeAttributeIsCaseInsensitive() {
    let form = create_form(
        "<form method=\"post\"><input type=\"IMAGE\" name=\"example\" /></form>",
        None,
        None,
    );
    assert!(form.has("example.x"));
    assert!(form.has("example.y"));
}

/// A field named `name` (upstream: a `FormField` mock).
fn field_named(name: &str) -> FormField {
    let dom = DomDocument::new();
    let node: DomNode = dom.create_element("input").unwrap();
    node.set_attribute("name", name).unwrap();
    InputFormField::new(node).unwrap().into()
}

#[test]
fn testFormFieldRegistryAcceptAnyNames() {
    let name = "[t:dbt%3adate;]data_daterange_enddate_value";
    let mut registry = FormFieldRegistry::default();
    registry.add(field_named(name));
    assert_eq!(
        registry.get(name).unwrap().as_field().unwrap().get_name(),
        name
    );
    registry.set(name, &Value::Null).unwrap();

    let mut form = create_form(
        &format!(
            "<form><input type=\"text\" name=\"{name}\" value=\"bar\" /><input type=\"submit\" /></form>"
        ),
        None,
        None,
    );
    form.offset_set(name, &s("bar")).unwrap();

    registry.remove(name);
}

#[test]
fn testFormFieldRegistryGetThrowAnExceptionWhenTheFieldDoesNotExist() {
    assert!(matches!(
        FormFieldRegistry::default().get("foo"),
        Err(Error::InvalidArgument(_))
    ));
}

#[test]
fn testFormFieldRegistrySetThrowAnExceptionWhenTheFieldDoesNotExist() {
    assert!(matches!(
        FormFieldRegistry::default().set("foo", &Value::Null),
        Err(Error::InvalidArgument(_))
    ));
}

#[test]
fn testFormFieldRegistryHasReturnsTrueWhenTheFQNExists() {
    let mut registry = FormFieldRegistry::default();
    registry.add(field_named("foo[bar]"));
    assert!(registry.has("foo"));
    assert!(registry.has("foo[bar]"));
    assert!(!registry.has("bar"));
    assert!(!registry.has("foo[foo]"));
}

#[test]
fn testFormRegistryFieldsCanBeRemoved() {
    let mut registry = FormFieldRegistry::default();
    registry.add(field_named("foo"));
    registry.remove("foo");
    assert!(!registry.has("foo"));
}

#[test]
fn testFormRegistrySupportsMultivaluedFields() {
    let mut registry = FormFieldRegistry::default();
    for name in ["foo[]", "foo[]", "bar[5]", "bar[]", "bar[baz]"] {
        registry.add(field_named(name));
    }
    let names: Vec<String> = registry.all().into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["foo[0]", "foo[1]", "bar[5]", "bar[6]", "bar[baz]"]);
}

#[test]
fn testFormRegistrySetValues() {
    let mut registry = FormFieldRegistry::default();
    registry.add(field_named("foo[2]"));
    registry.add(field_named("foo[3]"));
    registry.add(field_named("foo[bar][baz]"));

    let value = |registry: &FormFieldRegistry, name: &str| {
        registry
            .get(name)
            .unwrap()
            .as_field()
            .unwrap()
            .get_value()
            .clone()
    };

    registry.set("foo[2]", &Value::Int(2)).unwrap();
    registry.set("foo[3]", &Value::Int(3)).unwrap();
    registry.set("foo[bar][baz]", &s("fbb")).unwrap();
    assert_eq!(value(&registry, "foo[2]"), s("2"));
    assert_eq!(value(&registry, "foo[3]"), s("3"));
    assert_eq!(value(&registry, "foo[bar][baz]"), s("fbb"));

    for name in ["foo[2]", "foo[3]", "foo[bar][baz]"] {
        registry.set(name, &s("")).unwrap();
    }
    let mut values = PhpArray::new();
    values.insert(2, Value::Int(2));
    values.insert(3, Value::Int(3));
    values.insert("bar", Value::from(arr(vec![("baz", s("fbb"))])));
    registry.set("foo", &Value::from(values)).unwrap();
    assert_eq!(value(&registry, "foo[2]"), s("2"));
    assert_eq!(value(&registry, "foo[3]"), s("3"));
    assert_eq!(value(&registry, "foo[bar][baz]"), s("fbb"));
}

#[test]
fn testFormRegistrySetValueOnCompoundField() {
    let mut registry = FormFieldRegistry::default();
    registry.add(field_named("foo[bar][baz]"));
    assert_eq!(
        registry.set("foo[bar]", &s("fbb")).unwrap_err(),
        Error::InvalidArgument("Cannot set value on a compound field \"foo[bar]\".".into())
    );
}

#[test]
fn testFormRegistrySetArrayOnNotCompoundField() {
    let mut registry = FormFieldRegistry::default();
    registry.add(field_named("bar"));
    let error = registry.set("bar", &list(&["baz"])).unwrap_err();
    assert!(
        error.message().contains("Unreachable field \"0\""),
        "{error:?}"
    );
}

#[test]
fn testDifferentFieldTypesWithSameName() {
    let dom = load_html(
        r#"
            <html>
                <body>
                    <form action="/">
                        <input type="hidden" name="option" value="default">
                        <input type="radio" name="option" value="A">
                        <input type="radio" name="option" value="B">
                        <input type="hidden" name="settings[1]" value="0">
                        <input type="checkbox" name="settings[1]" value="1" id="setting-1">
                        <button>klickme</button>
                    </form>
                </body>
            </html>
        "#,
    );
    let form = Form::new(
        dom.get_elements_by_tag_name("form")[0].clone(),
        Some("http://example.com"),
        None,
        None,
    )
    .unwrap();
    assert!(matches!(field(&form, "option"), FormField::Choice(_)));
}

#[test]
fn testGetPhpValuesWithEmptyTextarea() {
    let dom =
        load_html("\n<html>\n<form>\n<textarea name=\"example\"></textarea>\n</form>\n</html>");
    let form = Form::new(
        dom.get_elements_by_tag_name("form")[0].clone(),
        Some("http://example.com"),
        None,
        None,
    )
    .unwrap();
    assert_php_eq!(form.get_php_values(), arr(vec![("example", s(""))]));
}

#[test]
fn testGetReturnTypes() {
    let dom = load_html(
        "\n<html>\n<form>\n<textarea name=\"foo[collection][0][bar]\">item 0</textarea>\n</form>\n</html>",
    );
    let form = Form::new(
        dom.get_elements_by_tag_name("form")[0].clone(),
        Some("http://example.com"),
        None,
        None,
    )
    .unwrap();

    // FormField
    let textarea = field(&form, "foo[collection][0][bar]");
    assert!(matches!(textarea, FormField::Textarea(_)));

    // Array of FormField
    let Entry::Group(group) = form.get("foo[collection][0]").unwrap() else {
        panic!("not an array");
    };
    let entries: Vec<_> = group.iter().collect();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].0, &Key::from_bytes(b"bar"));
    assert_eq!(entries[0].1.as_field().unwrap().node(), textarea.node());

    // Array of array of FormField
    let Entry::Group(group) = form.get("foo[collection]").unwrap() else {
        panic!("not an array");
    };
    let entries: Vec<_> = group.iter().collect();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].0, &Key::Int(0));
    assert!(
        entries[0]
            .1
            .as_group()
            .unwrap()
            .get(&Key::from_bytes(b"bar"))
            .is_some()
    );
}

#[test]
fn testConstructorLoadsFieldsOfADetachedForm() {
    let dom = load_html(
        "<html><body><div id=\"tree\"><input form=\"foo\" name=\"a\" value=\"1\"><form id=\"foo\"><input name=\"b\" value=\"2\"><input form=\"foo\" name=\"c\" value=\"3\"><input form=\"bar\" name=\"d\" value=\"4\"><template><input name=\"e\" value=\"5\"></template><textarea name=\"f\">6</textarea></form><input form=\"foo\" name=\"g\" value=\"7\"></div><input form=\"foo\" name=\"h\" value=\"8\"></body></html>",
    );
    let form_node = dom.get_element_by_id("foo").unwrap();
    let tree = dom.get_element_by_id("tree").unwrap();
    tree.parent_node().unwrap().remove_child(&tree).unwrap();

    // upstream also removes the id, which this DOM cannot do
    let form = Form::new(form_node, Some("http://example.com"), None, None).unwrap();
    assert_eq!(
        json(&form.get_values()),
        r#"{"b":"2","c":"3","d":"4","f":"6"}"#
    );
}

/// The new cases of `provideInitializeValues()`, `testGetValues()`,
/// `testGetPhpValues()` and `testGetPhpFiles()`.
#[test]
fn values_of_disabled_fieldsets_and_unusual_names() {
    let form = form_of(
        "<input type=\"reset\" name=\"foo\" value=\"foo\" /><input type=\"button\" name=\"bar\" value=\"bar\" />",
    );
    assert!(
        form.all().is_empty(),
        "does not take into account reset and button inputs"
    );

    for (html, values) in [
        (
            "<fieldset disabled><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"checkbox\" name=\"baz\" checked /><input type=\"radio\" name=\"qux\" value=\"qux\" checked /><select name=\"quux\"><option>quux</option></select><textarea name=\"corge\">corge</textarea></fieldset><input type=\"text\" name=\"bar\" value=\"bar\" />",
            r#"{"bar":"bar"}"#,
        ),
        (
            "<fieldset disabled><input type=\"radio\" name=\"foo\" /></fieldset><input type=\"radio\" name=\"foo\" checked />",
            r#"{"foo":"on"}"#,
        ),
        (
            "<fieldset disabled><legend><input type=\"text\" name=\"foo\" value=\"foo\" /></legend><legend><input type=\"text\" name=\"baz\" value=\"baz\" /></legend></fieldset><input type=\"text\" name=\"bar\" value=\"bar\" />",
            r#"{"foo":"foo","bar":"bar"}"#,
        ),
    ] {
        assert_eq!(json(&form_of(html).get_values()), values, "{html}");
    }

    let mut form = form_of(
        "<fieldset disabled><input type=\"radio\" name=\"choice\" value=\"foo\" /></fieldset><input type=\"radio\" name=\"choice\" value=\"foo\" />",
    );
    choose(&mut form, s("foo"));
    assert_eq!(
        json(&form.get_values()),
        r#"{"choice":"foo"}"#,
        "->select() checks the enabled radio when a disabled one has the same value"
    );

    let form = form_of(
        "<input type=\"text\" name=\" foo\" value=\"foo\" /><input type=\"text\" name=\"  ba.r[ba z]\" value=\"bar\" /><input type=\"text\" name=\"[baz]\" value=\"baz\" /><input type=\"text\" name=\" [qux]\" value=\"qux\" />",
    );
    assert_eq!(
        json(&form.get_php_values()),
        r#"{" foo":"foo","  ba.r":{"ba z":"bar"},"[baz]":"baz"," [qux]":"qux"}"#,
        "->getPhpValues() preserves leading spaces and brackets in names"
    );

    let form = create_form(
        "<form method=\"post\"><input type=\"file\" name=\" foo[bar]\" /><input type=\"file\" name=\"[baz]\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    let none = r#"{"name":"","type":"","tmp_name":"","error":4,"size":0}"#;
    assert_eq!(
        json(&form.get_php_files()),
        format!(r#"{{" foo":{{"bar":{none}}},"[baz]":{none}}}"#),
        "->getPhpFiles() preserves leading spaces and brackets in names"
    );
}

#[test]
fn testSelectDefaultSkipsDisabledOptions() {
    for html in [
        "<select name=\"choice\"><option disabled>foo</option><option>bar</option></select>",
        "<select name=\"choice\"><optgroup disabled><option>foo</option></optgroup><optgroup><option>bar</option></optgroup></select>",
    ] {
        assert_eq!(json(&form_of(html).get_values()), r#"{"choice":"bar"}"#);
    }
}

#[test]
fn testSelectDefaultPreservesExplicitSelection() {
    let form = form_of(
        "<select name=\"choice\"><option selected disabled>foo</option><option>bar</option></select>",
    );
    assert!(form.get_values().is_empty());

    let mut form = form_of(
        "<select name=\"choice\"><optgroup disabled><option selected>foo</option></optgroup><option>bar</option></select>",
    );
    assert!(form.get_values().is_empty());

    choose(&mut form, s("bar"));
    assert_eq!(json(&form.get_values()), r#"{"choice":"bar"}"#);
    choose(&mut form, s("foo"));
    assert!(form.get_values().is_empty());
}

#[test]
fn testSelectDefaultWithAllOptionsDisabled() {
    let form = form_of(
        "<select name=\"choice\"><option disabled>foo</option><optgroup disabled><option>bar</option></optgroup></select>",
    );
    assert!(form.get_values().is_empty());
}

#[test]
fn testSelectWithSizeDoesNotChooseEnabledDefault() {
    let form = form_of(
        "<select name=\"choice\" size=\"2\"><option disabled>foo</option><option>bar</option></select>",
    );
    assert!(form.get_values().is_empty());
}

#[test]
fn testSelectRadioPreservesNumericValueValidation() {
    for (option, value, expected) in [
        ("01", s("1"), "\"1\""),
        ("01", Value::Int(1), "\"1\""),
        ("01", Value::Bool(true), "\"1\""),
        ("00", Value::Int(0), "\"0\""),
        ("00", s("0"), "\"0\""),
    ] {
        let mut form = form_of(&format!(
            "<input type=\"radio\" name=\"choice\" value=\"{option}\" checked disabled />"
        ));
        choice_mut(&mut form).set_value(&value).unwrap();

        assert_eq!(choice_value(&mut form), expected);
        assert!(form.get_values().is_empty());
    }
}

#[test]
fn testListboxWithoutSelectedOptionHasNoValue() {
    let mut form = form_of(
        "<select name=\"choice\" size=\"2\"><option>foo</option><option>bar</option></select>",
    );
    assert_eq!(choice_value(&mut form), "null");
    assert!(!choice_mut(&mut form).has_value());
    assert!(form.get_values().is_empty());

    choose(&mut form, s("foo"));
    assert_eq!(json(&form.get_values()), r#"{"choice":"foo"}"#);

    let form = form_of(
        "<select name=\"choice\" size=\"2\"><option>foo</option><option selected>bar</option></select>",
    );
    assert_eq!(json(&form.get_values()), r#"{"choice":"bar"}"#);

    let form = form_of(
        "<select name=\"choice\" size=\"2\"><option selected value=\"\">foo</option><option>bar</option></select>",
    );
    assert_eq!(json(&form.get_values()), r#"{"choice":""}"#);
}

#[test]
fn testDisabledOptionsWithDuplicateValues() {
    let mut form = form_of(
        "<select name=\"choice\"><option disabled>foo</option><option selected>foo</option></select>",
    );
    assert_eq!(choice_value(&mut form), "\"foo\"");
    assert!(!choice_mut(&mut form).is_disabled());
    assert_eq!(json(&form.get_values()), r#"{"choice":"foo"}"#);

    choose(&mut form, s("foo"));
    assert_eq!(choice_value(&mut form), "\"foo\"");
    assert!(choice_mut(&mut form).is_disabled());
    assert!(form.get_values().is_empty());

    let mut form = form_of(
        "<select name=\"choice\"><option>foo</option><option disabled>foo</option></select>",
    );
    assert_eq!(json(&form.get_values()), r#"{"choice":"foo"}"#);
    choose(&mut form, s("foo"));
    assert_eq!(json(&form.get_values()), r#"{"choice":"foo"}"#);

    let mut form = form_of(
        "<select name=\"choice\"><option>foo</option><option selected disabled>foo</option></select>",
    );
    assert!(form.get_values().is_empty());
    choose(&mut form, s("foo"));
    assert_eq!(json(&form.get_values()), r#"{"choice":"foo"}"#);
}

#[test]
fn testMultipleSelectSkipsSelectedDisabledOptions() {
    let mut form = form_of(
        "<select name=\"choice[]\" multiple><option selected disabled>foo</option><optgroup disabled><option selected>bar</option></optgroup><option selected>baz</option><option>qux</option></select>",
    );
    assert_eq!(choice_value(&mut form), r#"["foo","bar","baz"]"#);
    assert!(!choice_mut(&mut form).is_disabled());
    assert_eq!(json(&form.get_values()), r#"{"choice":["baz"]}"#);
    assert_eq!(json(&form.get_php_values()), r#"{"choice":["baz"]}"#);
    assert_eq!(
        form.get_uri().unwrap(),
        "http://example.com/?choice%5B0%5D=baz"
    );

    choose(&mut form, list(&["foo", "qux"]));
    assert_eq!(choice_value(&mut form), r#"["foo","qux"]"#);
    assert_eq!(json(&form.get_php_values()), r#"{"choice":["qux"]}"#);

    choice_mut(&mut form).set_value(&s("bar")).unwrap();
    assert_eq!(choice_value(&mut form), r#"["bar"]"#);
    assert!(form.get_php_values().is_empty());

    form.set_values(&arr(vec![("choice", list(&["qux", "foo", "baz"]))]))
        .unwrap();
    assert_eq!(json(&form.get_php_values()), r#"{"choice":["qux","baz"]}"#);

    form.disable_validation();
    choose(&mut form, list(&["foo", "unknown", "baz"]));
    assert_eq!(choice_value(&mut form), r#"["foo","unknown","baz"]"#);
    assert_eq!(
        json(&form.get_php_values()),
        r#"{"choice":["unknown","baz"]}"#
    );
}

#[test]
fn testMultipleSelectDisabledOptionsWithDuplicateValues() {
    let mut form = form_of(
        "<select name=\"choice[]\" multiple><option selected disabled>foo</option><option selected>foo</option></select>",
    );
    assert_eq!(choice_value(&mut form), r#"["foo","foo"]"#);
    assert_eq!(json(&form.get_values()), r#"{"choice":["foo"]}"#);

    choose(&mut form, list(&["foo"]));
    assert!(form.get_php_values().is_empty());
    choose(&mut form, list(&["foo", "foo"]));
    assert_eq!(json(&form.get_php_values()), r#"{"choice":["foo"]}"#);

    let mut form = form_of(
        "<select name=\"choice[]\" multiple><option>foo</option><option selected disabled>foo</option></select>",
    );
    assert_eq!(choice_value(&mut form), r#"["foo"]"#);
    assert!(form.get_php_values().is_empty());

    choose(&mut form, list(&["foo"]));
    assert_eq!(json(&form.get_php_values()), r#"{"choice":["foo"]}"#);
}

#[test]
fn testMultipleSelectSkipsAddedDisabledOption() {
    let mut form =
        form_of("<select name=\"choice[]\" multiple><option selected>foo</option></select>");
    let document = form.get_form_node().owner_document();
    let option = document.create_element("option").unwrap();
    option
        .append_child(&document.create_text_node("bar"))
        .unwrap();
    option.set_attribute("selected", "selected").unwrap();
    option.set_attribute("disabled", "disabled").unwrap();
    choice_mut(&mut form).add_choice(&option).unwrap();

    assert_eq!(choice_value(&mut form), r#"["foo","bar"]"#);
    assert_eq!(json(&form.get_values()), r#"{"choice":["foo"]}"#);
}

#[test]
fn testZeroAsFieldName() {
    let mut form = form_of(
        "<input type=\"text\" name=\"0[a]\" value=\"foo\" /><input type=\"text\" name=\"1\" value=\"bar\" />",
    );
    assert_eq!(json(&form.get_values()), r#"{"0[a]":"foo","1":"bar"}"#);
    assert_eq!(json(&form.get_php_values()), r#"[{"a":"foo"},"bar"]"#);

    form.set_values(&arr(vec![("0", Value::from(arr(vec![("a", s("baz"))])))]))
        .unwrap();
    assert_eq!(*field(&form, "0[a]").get_value(), s("baz"));

    let form = form_of("<input type=\"text\" name=\"0\" value=\"foo\" />");
    assert_eq!(json(&form.get_values()), r#"["foo"]"#);

    let form = create_form(
        "<form><input type=\"text\" name=\"foo\" value=\"foo\" /><input type=\"submit\" name=\"0\" value=\"bar\" /></form>",
        None,
        None,
    );
    assert_eq!(json(&form.get_values()), r#"{"0":"bar","foo":"foo"}"#);
}

#[test]
fn testFormWithManyNamespacesInScopeInLinearTime() {
    let declarations = numbered(0..4000, |i| format!(" xmlns:n{i}=\"urn:n{i}\""));
    let fields = numbered(0..50, |i| {
        format!(
            "<label>Text {i}<input name=\"text{i}\"/></label><select name=\"choice{i}\"><option>a</option><option>b</option></select>"
        )
    });
    let xml = format!("<html{declarations}><form>{fields}</form></html>");

    let start = std::time::Instant::now();
    let dom = DomDocument::new();
    assert!(dom.load_xml(xml.as_bytes()));
    let parsing_time = start.elapsed();

    let start = std::time::Instant::now();
    let form_node = dom.get_elements_by_tag_name("form").remove(0);
    let form = Form::new(form_node, Some("http://example.com"), None, None).unwrap();
    let fields = form.all();
    for (_, field) in &fields {
        std::hint::black_box(field.get_label().map(|label| label.text_content()));
    }
    let options = field(&form, "choice49")
        .as_choice()
        .unwrap()
        .available_option_values();
    let filtering_time = start.elapsed();

    assert_eq!(fields.len(), 100);
    assert_eq!(
        field(&form, "text49").get_label().unwrap().text_content(),
        "Text 49"
    );
    assert!(field(&form, "choice49").get_label().is_none());
    assert_eq!(options, ["a", "b"]);
    assert!(filtering_time < 10 * parsing_time + std::time::Duration::from_secs(1));
}

/// `$form[$name]->select($value)`.
fn select(form: &mut Form, name: &str, value: &Value) {
    let field = form.get_mut(name).unwrap().as_field_mut().unwrap();
    field.as_choice_mut().unwrap().select(value).unwrap();
}

#[test]
fn testSubmitButtonFollowsFieldOrder() {
    let form = create_form(
        "<form><input type=\"hidden\" name=\"action\" value=\"save\"><button name=\"action\" value=\"publish\">Publish</button></form>",
        None,
        None,
    );
    assert_eq!(json(&form.get_php_values()), r#"{"action":"publish"}"#);
}

#[test]
fn testHiddenFieldAfterSubmitButtonWins() {
    let html = "<form><button name=\"action\" value=\"publish\">Publish</button><input type=\"hidden\" name=\"action\" value=\"save\"></form>";
    let crawler = Crawler::new(Some(html.into()), Some("http://example.com/"), None).unwrap();
    let form = crawler.select_button("Publish").form(None, None).unwrap();
    assert_eq!(json(&form.get_php_values()), r#"{"action":"save"}"#);
}

#[test]
fn testSubmitButtonWithListNameIsOnlyAddedOnce() {
    let form = create_form(
        "<form><button name=\"actions[]\" value=\"publish\">Publish</button></form>",
        None,
        None,
    );
    assert_eq!(json(&form.get_php_values()), r#"{"actions":["publish"]}"#);
}

#[test]
fn testImageButtonWithoutName() {
    let form = create_form("<form><input type=\"image\" /></form>", None, None);
    assert_eq!(json(&form.get_values()), r#"{"x":"0","y":"0"}"#);
}

#[test]
fn testImageButtonKeepsItsValue() {
    let html = "<form><input type=\"image\" name=\"map\" value=\"original\" /></form>";
    let form = create_form(html, None, None);
    let button = form.get_node().child_nodes().into_iter().next().unwrap();
    assert_eq!(button.get_attribute("value"), "original");
    // the field takes another name, the node does not
    assert_eq!(button.get_attribute("name"), "map");
    assert_eq!(json(&form.get_values()), r#"{"map.x":"0","map.y":"0"}"#);
}

#[test]
fn testControlsInsideDatalistAreNotSubmitted() {
    let form = create_form(
        "<form><input name=\"city\" list=\"cities\" value=\"Paris\"><datalist id=\"cities\"><select name=\"legacy\"><option>London</option></select></datalist><button>Save</button></form>",
        None,
        None,
    );
    assert_eq!(json(&form.get_php_values()), r#"{"city":"Paris"}"#);
}

#[test]
fn testRadioPrefersExactNumericStringValue() {
    let mut form = create_form(
        "<form><input type=\"radio\" name=\"code\" value=\"01\" /><input type=\"radio\" name=\"code\" value=\"1\" disabled /><input type=\"submit\" /></form>",
        None,
        None,
    );
    select(&mut form, "code", &s("1"));
    assert_eq!(json(&form.get_values()), "[]");
}

#[test]
fn testSelectPrefersExactNumericStringValue() {
    let mut form = create_form(
        "<form><select name=\"code\"><option disabled value=\"01\">A</option><option value=\"1\">B</option></select><input type=\"submit\" /></form>",
        None,
        None,
    );
    select(&mut form, "code", &s("1"));
    assert_eq!(json(&form.get_values()), r#"{"code":"1"}"#);
}

#[test]
fn testMultipleSelectPrefersExactNumericStringValue() {
    let mut form = create_form(
        "<form><select name=\"code\" multiple><option disabled value=\"01\">A</option><option value=\"1\">B</option></select><input type=\"submit\" /></form>",
        None,
        None,
    );
    select(&mut form, "code", &list(&["1"]));
    assert_eq!(json(&form.get_values()), r#"{"code":["1"]}"#);
}

#[test]
fn testMultipleSelectPreservesNestedListIndices() {
    let form = create_form(
        "<form>            <select name=\"teams[][roles][]\" multiple><option selected>admin</option></select>            <select name=\"teams[][roles][]\" multiple><option selected>user</option></select>            <input type=\"submit\" />        </form>",
        None,
        None,
    );
    assert_eq!(
        json(&form.get_php_values()),
        r#"{"teams":[{"roles":["admin"]},{"roles":["user"]}]}"#
    );
}

#[test]
fn testGetUriWithActionOverrideAndBaseHref() {
    for (html, expected) in [
        (
            "<form><button formaction=\"preview\">Preview</button></form>",
            "https://example.com/shop/preview",
        ),
        (
            "<form action=\"save\"><button formaction=\"\">Preview</button></form>",
            "https://example.com/account/edit",
        ),
        (
            "<form action=\"save\"><button formaction=\"0\">Preview</button></form>",
            "https://example.com/shop/0",
        ),
    ] {
        let html = format!("<base href=\"/shop/\">{html}");
        let uri = "https://example.com/account/edit";
        let crawler = Crawler::new(Some(html.as_str().into()), Some(uri), None).unwrap();
        let form = crawler.select_button("Preview").form(None, None).unwrap();
        assert_eq!(form.get_uri().unwrap(), expected, "{html}");
    }
}

#[test]
fn testRemoveMissingChildOfSimpleField() {
    let mut form = create_form(
        "<form><input name=\"user\" value=\"Alice\" /><input type=\"submit\" /></form>",
        None,
        None,
    );
    form.remove("user[email]");
    assert_eq!(json(&form.get_values()), r#"{"user":"Alice"}"#);
}

#[test]
fn testUncheckedCheckboxKeepsPrecedingHiddenValue() {
    let html = "<form><input type=\"hidden\" name=\"settings[active]\" value=\"0\"><input type=\"checkbox\" name=\"settings[active]\" value=\"1\"><button>Save</button></form>";
    let mut form = create_form(html, None, None);
    assert_eq!(
        json(&form.get_php_values()),
        r#"{"settings":{"active":"0"}}"#
    );

    let checkbox = form.get_mut("settings[active]").unwrap();
    let checkbox = checkbox.as_field_mut().and_then(FormField::as_choice_mut);
    checkbox.unwrap().tick().unwrap();
    assert_eq!(
        json(&form.get_php_values()),
        r#"{"settings":{"active":"1"}}"#
    );

    let checkbox = form.get_mut("settings[active]").unwrap();
    let checkbox = checkbox.as_field_mut().and_then(FormField::as_choice_mut);
    checkbox.unwrap().untick().unwrap();
    assert_eq!(
        json(&form.get_php_values()),
        r#"{"settings":{"active":"0"}}"#
    );
}

#[test]
fn testDisabledCheckboxKeepsPrecedingHiddenValue() {
    let form = create_form(
        "<form><input type=\"hidden\" name=\"active\" value=\"0\"><input type=\"checkbox\" name=\"active\" value=\"1\" checked disabled><button>Save</button></form>",
        None,
        None,
    );
    assert_eq!(json(&form.get_php_values()), r#"{"active":"0"}"#);
}

#[test]
fn testEmptyMultipleSelectKeepsPrecedingHiddenValue() {
    let form = create_form(
        "<form><input type=\"hidden\" name=\"tags\" value=\"\"><select name=\"tags[]\" multiple><option value=\"news\">News</option></select><button>Save</button></form>",
        None,
        None,
    );
    assert_eq!(json(&form.get_php_values()), r#"{"tags":""}"#);
}

#[test]
fn testMultipleSelectWithOnlyDisabledSelectionKeepsPrecedingValue() {
    let form = create_form(
        "<form><input type=\"hidden\" name=\"tags\" value=\"default\"><select name=\"tags[]\" multiple><option value=\"news\">News</option></select><select name=\"tags[]\" multiple><option value=\"sports\" selected disabled>Sports</option></select><button>Save</button></form>",
        None,
        None,
    );
    assert_eq!(json(&form.get_values()), r#"{"tags":"default"}"#);
}

#[test]
fn testClearedMultipleSelectKeepsPrecedingHiddenValue() {
    let html = "<form><input type=\"hidden\" name=\"tags\" value=\"\"><select name=\"tags[]\" multiple><option value=\"news\">News</option></select><button>Save</button></form>";
    let mut form = create_form(html, None, None);
    select(&mut form, "tags", &list(&["news"]));
    assert_eq!(json(&form.get_php_values()), r#"{"tags":["news"]}"#);
    select(&mut form, "tags", &list(&[]));
    assert_eq!(json(&form.get_php_values()), r#"{"tags":""}"#);
}

#[test]
fn testEmptyMultipleSelectWithoutPrecedingValueKeepsEmptyArray() {
    let form = create_form(
        "<form><input type=\"checkbox\" name=\"tags\" value=\"news\"><select name=\"tags[]\" multiple><option value=\"sports\">Sports</option></select><button>Save</button></form>",
        None,
        None,
    );
    assert_eq!(json(&form.get_values()), r#"{"tags":[]}"#);
}

#[test]
fn testDisabledFieldsKeepPrecedingValue() {
    let form = create_form(
        "<form><input type=\"hidden\" name=\"country\" value=\"fr\"><select name=\"country\" disabled><option value=\"fr\">France</option></select><input name=\"country\" value=\"be\" disabled><button>Save</button></form>",
        None,
        None,
    );
    assert_eq!(json(&form.get_php_values()), r#"{"country":"fr"}"#);
}
