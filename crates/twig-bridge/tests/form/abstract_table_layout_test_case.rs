//! Port of Tests/Extension/AbstractTableLayoutTestCase.php: the tests as functions over a
//! layout [`Case`], which the tests of each layout call.
//!
//! Generated from the PHP tests by a converter, with the tests it cannot
//! convert written by hand.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/AbstractTableLayoutTestCase.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_form::form_builder_interface::BuilderChild;
use symfony_form::form_error::FormError;
use symfony_form::form_interface::Child;
use symfony_security_csrf::CsrfToken;

use super::form_layout_test_case::{Case, FORM_TYPE, With, view_child};

pub fn testRow(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    form.add_error(FormError::message("[trans]Error![/trans]"))
        .unwrap();
    let view = form.create_view(None).unwrap();
    let html = c.render_row(&view, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "/tr\n    [\n        ./td\n            [./label[@for=\"name\"]]\n        /following-sibling::td\n            [\n                ./ul\n                    [./li[.=\"[trans]Error![/trans]\"]]\n                    [count(./li)=1]\n                /following-sibling::input[@id=\"name\"]\n            ]\n    ]\n", 1);
}

pub fn testRowWithRowAttr(c: &Case) {
    let view = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            php_array!["row_attr" => php_array!["data-foo" => "bar"]],
        )
        .unwrap()
        .create_view(None)
        .unwrap();
    let html = c.render_row(&view, PhpArray::new()).unwrap();
    c.assert_matches_xpath(
        &html,
        "/tr\n    [@data-foo=\"bar\"]\n    [./td/input[@id=\"name\"]]\n",
        1,
    );
}

pub fn testButtonRowWithRowAttr(c: &Case) {
    let view = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType",
            Value::Null,
            php_array!["row_attr" => php_array!["data-foo" => "bar"]],
        )
        .unwrap()
        .create_view(None)
        .unwrap();
    let html = c.render_row(&view, PhpArray::new()).unwrap();
    c.assert_matches_xpath(
        &html,
        "/tr\n    [@data-foo=\"bar\"]\n    [./td/button[@type=\"button\"][@name=\"name\"]]\n",
        1,
    );
}

pub fn testLabelIsNotRenderedWhenSetToFalse(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            php_array!["label" => false],
        )
        .unwrap();
    let html = c
        .render_row(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    c.assert_matches_xpath(&html, "/tr\n    [\n        ./td\n            [count(//label)=0]\n        /following-sibling::td\n            [./input[@id=\"name\"]]\n    ]\n", 1);
}

pub fn testRepeatedRow(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\RepeatedType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    let html = c
        .render_row(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    c.assert_matches_xpath(&html, "/tr\n    [\n        ./td\n            [./label[@for=\"name_first\"]]\n        /following-sibling::td\n            [./input[@id=\"name_first\"]]\n    ]\n/following-sibling::tr\n    [\n        ./td\n            [./label[@for=\"name_second\"]]\n        /following-sibling::td\n            [./input[@id=\"name_second\"]]\n    ]\n/following-sibling::tr[@style=\"display: none\"]\n    [./td[@colspan=\"2\"]/input\n        [@type=\"hidden\"]\n        [@id=\"name__token\"]\n    ]\n    [count(../tr)=3]\n", 1);
}

pub fn testRepeatedRowWithErrors(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\RepeatedType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    form.add_error(FormError::message("[trans]Error![/trans]"))
        .unwrap();
    let view = form.create_view(None).unwrap();
    let html = c.render_row(&view, PhpArray::new()).unwrap();
    // The errors of the form are not rendered by intention!
    // In practice, repeated fields cannot have errors as all errors
    // on them are mapped to the first child.
    // (see RepeatedTypeValidatorExtension)
    c.assert_matches_xpath(&html, "/tr\n    [\n        ./td\n            [./label[@for=\"name_first\"]]\n        /following-sibling::td\n            [./input[@id=\"name_first\"]]\n    ]\n/following-sibling::tr\n    [\n        ./td\n            [./label[@for=\"name_second\"]]\n        /following-sibling::td\n            [./input[@id=\"name_second\"]]\n    ]\n/following-sibling::tr[@style=\"display: none\"]\n    [./td[@colspan=\"2\"]/input\n        [@type=\"hidden\"]\n        [@id=\"name__token\"]\n    ]\n    [count(../tr)=3]\n", 1);
}

pub fn testButtonRow(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    let view = form.create_view(None).unwrap();
    let html = c.render_row(&view, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "/tr\n    [\n        ./td\n            [.=\"\"]\n        /following-sibling::td\n            [./button[@type=\"button\"][@name=\"name\"]]\n    ]\n    [count(//label)=0]\n", 1);
}

pub fn testRest(c: &Case) {
    let view = c
        .factory
        .create_named_builder(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "field1",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "field2",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\RepeatedType"),
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "field3",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "field4",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    // Render field2 row -> does not implicitly call renderWidget because
    // it is a repeated field!
    c.render_row(&view_child(&view, "field2"), PhpArray::new())
        .unwrap();
    // Render field3 widget
    c.render_widget(&view_child(&view, "field3"), PhpArray::new())
        .unwrap();
    // Rest should only contain field1 and field4
    let html = c.render_rest(&view, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "/tr\n    [\n        ./td\n            [./label[@for=\"name_field1\"]]\n        /following-sibling::td\n            [./input[@id=\"name_field1\"]]\n    ]\n/following-sibling::tr\n    [\n        ./td\n            [./label[@for=\"name_field4\"]]\n        /following-sibling::td\n            [./input[@id=\"name_field4\"]]\n    ]\n    [count(../tr)=3]\n    [count(..//label)=2]\n    [count(..//input)=3]\n/following-sibling::tr[@style=\"display: none\"]\n    [./td[@colspan=\"2\"]/input\n        [@type=\"hidden\"]\n        [@id=\"name__token\"]\n    ]\n", 1);
}

pub fn testCollection(c: &Case) {
    let form = c
        .factory
        .create_named(
            "names",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\CollectionType",
            Value::from(php_array!["a", "b"]),
            php_array!["entry_type" => "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/table\n    [\n        ./tr[./td/input[@type=\"text\"][@value=\"a\"]]\n        /following-sibling::tr[./td/input[@type=\"text\"][@value=\"b\"]]\n        /following-sibling::tr[@style=\"display: none\"][./td[@colspan=\"2\"]/input[@type=\"hidden\"][@id=\"names__token\"]]\n    ]\n    [count(./tr[./td/input])=3]\n").unwrap();
}

pub fn testEmptyCollection(c: &Case) {
    let form = c
        .factory
        .create_named(
            "names",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\CollectionType",
            Value::from(PhpArray::new()),
            php_array!["entry_type" => "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/table\n    [./tr[@style=\"display: none\"][./td[@colspan=\"2\"]/input[@type=\"hidden\"][@id=\"names__token\"]]]\n    [count(./tr[./td/input])=1]\n").unwrap();
}

pub fn testForm(c: &Case) {
    let view = c
        .factory
        .create_named_builder(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap()
        .config(|b| b.set_method("PUT"))
        .unwrap()
        .config(|b| b.set_action("http://example.com"))
        .unwrap()
        .with(
            "firstName",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "lastName",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    let html = c
        .render_form(
            &view,
            php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]],
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/form\n    [\n        ./input[@type=\"hidden\"][@name=\"_method\"][@value=\"PUT\"]\n        /following-sibling::table\n            [\n                ./tr\n                    [\n                        ./td\n                            [./label[@for=\"name_firstName\"]]\n                        /following-sibling::td\n                            [./input[@id=\"name_firstName\"]]\n                    ]\n                /following-sibling::tr\n                    [\n                        ./td\n                            [./label[@for=\"name_lastName\"]]\n                        /following-sibling::td\n                            [./input[@id=\"name_lastName\"]]\n                    ]\n                /following-sibling::tr[@style=\"display: none\"]\n                    [./td[@colspan=\"2\"]/input\n                        [@type=\"hidden\"]\n                        [@id=\"name__token\"]\n                    ]\n            ]\n            [count(.//input)=3]\n            [@id=\"my&id\"]\n            [@class=\"my&class\"]\n    ]\n    [@method=\"post\"]\n    [@action=\"http://example.com\"]\n    [@class=\"my&class\"]\n", 1);
}

pub fn testFormWidget(c: &Case) {
    let view = c
        .factory
        .create_named_builder(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "firstName",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "lastName",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    c.assert_widget_matches_xpath(&view, &PhpArray::new(), "/table\n    [\n        ./tr\n            [\n                ./td\n                    [./label[@for=\"name_firstName\"]]\n                /following-sibling::td\n                    [./input[@id=\"name_firstName\"]]\n            ]\n        /following-sibling::tr\n            [\n                ./td\n                    [./label[@for=\"name_lastName\"]]\n                /following-sibling::td\n                    [./input[@id=\"name_lastName\"]]\n            ]\n        /following-sibling::tr[@style=\"display: none\"]\n            [./td[@colspan=\"2\"]/input\n                [@type=\"hidden\"]\n                [@id=\"name__token\"]\n            ]\n    ]\n    [count(.//input)=3]\n").unwrap();
}

pub fn testNestedFormError(c: &Case) {
    let form = c
        .factory
        .create_named_builder(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap()
        .with(
            BuilderChild::Builder(
                c.factory
                    .create_named_builder(
                        "child",
                        "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
                        Value::Null,
                        php_array!["error_bubbling" => false],
                    )
                    .unwrap()
                    .with(
                        "grandChild",
                        Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType"),
                        PhpArray::new(),
                    )
                    .unwrap(),
            ),
            None,
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap();
    form.get("child")
        .unwrap()
        .add_error(FormError::message("[trans]Error![/trans]"))
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/table\n    [\n        ./tr/td/ul[./li[.=\"[trans]Error![/trans]\"]]\n        /following-sibling::table[@id=\"name_child\"]\n    ]\n    [count(.//li[.=\"[trans]Error![/trans]\"])=1]\n").unwrap();
}

pub fn testRepeated(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\RepeatedType",
            Value::from("foobar"),
            php_array!["type" => "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/table\n    [\n        ./tr\n            [\n                ./td\n                    [./label[@for=\"name_first\"]]\n                /following-sibling::td\n                    [./input[@type=\"text\"][@id=\"name_first\"]]\n            ]\n        /following-sibling::tr\n            [\n                ./td\n                    [./label[@for=\"name_second\"]]\n                /following-sibling::td\n                    [./input[@type=\"text\"][@id=\"name_second\"]]\n            ]\n        /following-sibling::tr[@style=\"display: none\"]\n            [./td[@colspan=\"2\"]/input\n                [@type=\"hidden\"]\n                [@id=\"name__token\"]\n            ]\n    ]\n    [count(.//input)=3]\n").unwrap();
}

pub fn testRepeatedWithCustomOptions(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\RepeatedType", Value::from("foobar"), php_array!["type" => "Symfony\\Component\\Form\\Extension\\Core\\Type\\PasswordType", "first_options" => php_array!["label" => "Test", "required" => false], "second_options" => php_array!["label" => "Test2"]]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/table\n    [\n        ./tr\n            [\n                ./td\n                    [./label[@for=\"name_first\"][.=\"[trans]Test[/trans]\"]]\n                /following-sibling::td\n                    [./input[@type=\"password\"][@id=\"name_first\"][@required=\"required\"]]\n            ]\n        /following-sibling::tr\n            [\n                ./td\n                    [./label[@for=\"name_second\"][.=\"[trans]Test2[/trans]\"]]\n                /following-sibling::td\n                    [./input[@type=\"password\"][@id=\"name_second\"][@required=\"required\"]]\n            ]\n        /following-sibling::tr[@style=\"display: none\"]\n            [./td[@colspan=\"2\"]/input\n                [@type=\"hidden\"]\n                [@id=\"name__token\"]\n            ]\n    ]\n    [count(.//input)=3]\n").unwrap();
}

pub fn testCollectionRowWithCustomBlock(c: &Case) {
    let collection = php_array!["one", "two", "three"];
    let form = c
        .factory
        .create_named_builder(
            "names",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\CollectionType",
            Value::from(collection),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/table\n    [\n        ./tr[./td/label[.=\"Custom label: [trans]0[/trans]\"]]\n        /following-sibling::tr[./td/label[.=\"Custom label: [trans]1[/trans]\"]]\n        /following-sibling::tr[./td/label[.=\"Custom label: [trans]2[/trans]\"]]\n    ]\n").unwrap();
}

pub fn testFormEndWithRest(c: &Case) {
    let view = c
        .factory
        .create_named_builder(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "field1",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "field2",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    c.render_widget(&view_child(&view, "field1"), PhpArray::new())
        .unwrap();
    // Rest should only contain field2
    let html = c.render_end(&view, PhpArray::new()).unwrap();
    // Insert the start tag, the end tag should be rendered by the helper
    // Unfortunately this is not valid HTML, because the surrounding table
    // tag is missing. If someone renders a form with table layout
    // manually, they should call form_rest() explicitly within the <table>
    // tag.
    c.assert_matches_xpath(&format!("{}{}", "<form>", html), "/form\n    [\n        ./tr\n            [\n                ./td\n                    [./label[@for=\"name_field2\"]]\n                /following-sibling::td\n                    [./input[@id=\"name_field2\"]]\n            ]\n        /following-sibling::tr[@style=\"display: none\"]\n            [./td[@colspan=\"2\"]/input\n                [@type=\"hidden\"]\n                [@id=\"name__token\"]\n            ]\n    ]\n", 1);
}

pub fn testFormEndWithoutRest(c: &Case) {
    let view = c
        .factory
        .create_named_builder(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "field1",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "field2",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    c.render_widget(&view_child(&view, "field1"), PhpArray::new())
        .unwrap();
    // Rest should only contain field2, but isn't rendered
    let html = c
        .render_end(&view, php_array!["render_rest" => false])
        .unwrap();
    assert_eq!("</form>", html);
}

pub fn testWidgetContainerAttributes(c: &Case) {
    let form = c
        .factory
        .create_named(
            "form",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            php_array!["attr" => php_array!["class" => "foobar", "data-foo" => "bar"]],
        )
        .unwrap();
    form.add(
        Child::from("text"),
        Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
        &PhpArray::new(),
    )
    .unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    // compare plain HTML to check the whitespace
    assert!(html.contains("<table id=\"form\" class=\"foobar\" data-foo=\"bar\">"));
}

pub fn testWidgetContainerAttributeNameRepeatedIfTrue(c: &Case) {
    let form = c
        .factory
        .create_named(
            "form",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            php_array!["attr" => php_array!["foo" => true]],
        )
        .unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    // foo="foo"
    assert!(html.contains("<table id=\"form\" foo=\"foo\">"));
}

pub fn testCsrf(c: &Case) {
    c.csrf_stub
        .will_return(CsrfToken::new("token_id", Some("foo&bar")));

    let grandchild = c
        .factory
        .create_named_builder(
            "grandchild",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    let child = c
        .factory
        // No CSRF protection on nested forms
        .create_named_builder("child", FORM_TYPE, Value::Null, PhpArray::new())
        .unwrap()
        .with(BuilderChild::Builder(grandchild), None, PhpArray::new())
        .unwrap();
    let form = c
        .factory
        .create_named_builder("name", FORM_TYPE, Value::Null, PhpArray::new())
        .unwrap()
        .with(BuilderChild::Builder(child), None, PhpArray::new())
        .unwrap()
        .get_form()
        .unwrap();

    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/table\n    [\n        ./tr[@style=\"display: none\"]\n            [./td[@colspan=\"2\"]/input\n                [@type=\"hidden\"]\n                [@id=\"name__token\"]\n            ]\n    ]\n    [count(.//input[@type=\"hidden\"])=1]\n",
    )
    .unwrap();
}
