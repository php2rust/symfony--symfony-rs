//! Port of Tests/Extension/AbstractDivLayoutTestCase.php: the tests as functions over a
//! layout [`Case`], which the tests of each layout call.
//!
//! Generated from the PHP tests by a converter, with the tests it cannot
//! convert written by hand.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/AbstractDivLayoutTestCase.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_form::callable::Callable;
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
    c.assert_matches_xpath(&html, "/div\n    [\n        ./label[@for=\"name\"]\n        /following-sibling::ul\n            [./li[.=\"[trans]Error![/trans]\"]]\n            [count(./li)=1]\n        /following-sibling::input[@id=\"name\"]\n    ]\n", 1);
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
        "/div\n    [@data-foo=\"bar\"]\n    [.//input[@id=\"name\"]]\n",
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
        "/div\n    [@data-foo=\"bar\"]\n    [.//button[@type=\"button\"][@name=\"name\"]]\n",
        1,
    );
}

pub fn testRowOverrideVariables(c: &Case) {
    let view = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap()
        .create_view(None)
        .unwrap();
    let html = c.render_row(&view, php_array!["attr" => php_array!["class" => "my&class"], "label" => "foo&bar", "label_attr" => php_array!["class" => "my&label&class"]]).unwrap();
    c.assert_matches_xpath(&html, "/div\n    [\n        ./label[@for=\"name\"][@class=\"my&label&class required\"][.=\"[trans]foo&bar[/trans]\"]\n        /following-sibling::input[@id=\"name\"][@class=\"my&class\"]\n    ]\n", 1);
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
    form.add_error(FormError::message("[trans]Error![/trans]"))
        .unwrap();
    let view = form.create_view(None).unwrap();
    let html = c.render_row(&view, PhpArray::new()).unwrap();
    // The errors of the form are not rendered by intention!
    // In practice, repeated fields cannot have errors as all errors
    // on them are mapped to the first child.
    // (see RepeatedTypeValidatorExtension)
    c.assert_matches_xpath(&html, "/div\n    [\n        ./label[@for=\"name_first\"]\n        /following-sibling::input[@id=\"name_first\"]\n    ]\n/following-sibling::div\n    [\n        ./label[@for=\"name_second\"]\n        /following-sibling::input[@id=\"name_second\"]\n    ]\n", 1);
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
    c.assert_matches_xpath(&html, "/div\n    [\n        ./button[@type=\"button\"][@name=\"name\"]\n    ]\n    [count(//label)=0]\n", 1);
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
    c.assert_matches_xpath(&html, "/div\n    [\n        ./label[@for=\"name_field1\"]\n        /following-sibling::input[@type=\"text\"][@id=\"name_field1\"]\n    ]\n/following-sibling::div\n    [\n        ./label[@for=\"name_field4\"]\n        /following-sibling::input[@type=\"text\"][@id=\"name_field4\"]\n    ]\n    [count(../div)=2]\n    [count(..//label)=2]\n    [count(..//input)=3]\n/following-sibling::input\n    [@type=\"hidden\"]\n    [@id=\"name__token\"]\n", 1);
}

pub fn testRestWithChildrenForms(c: &Case) {
    let child1 = c
        .factory
        .create_named_builder(
            "child1",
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
        .unwrap();
    let child2 = c
        .factory
        .create_named_builder(
            "child2",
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
        .unwrap();
    let view = c
        .factory
        .create_named_builder(
            "parent",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap()
        .with(BuilderChild::Builder(child1), None, PhpArray::new())
        .unwrap()
        .with(BuilderChild::Builder(child2), None, PhpArray::new())
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    // Render child1.field1 row
    c.render_row(
        &view_child(&view_child(&view, "child1"), "field1"),
        PhpArray::new(),
    )
    .unwrap();
    // Render child2.field2 widget (remember that widget don't render label)
    c.render_widget(
        &view_child(&view_child(&view, "child2"), "field2"),
        PhpArray::new(),
    )
    .unwrap();
    // Rest should only contain child1.field2 and child2.field1
    let html = c.render_rest(&view, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "/div\n    [\n        ./label[not(@for)]\n        /following-sibling::div[@id=\"parent_child1\"]\n            [\n                ./div\n                    [\n                        ./label[@for=\"parent_child1_field2\"]\n                        /following-sibling::input[@id=\"parent_child1_field2\"]\n                    ]\n            ]\n    ]\n\n/following-sibling::div\n    [\n        ./label[not(@for)]\n        /following-sibling::div[@id=\"parent_child2\"]\n            [\n                ./div\n                    [\n                        ./label[@for=\"parent_child2_field1\"]\n                        /following-sibling::input[@id=\"parent_child2_field1\"]\n                    ]\n            ]\n    ]\n    [count(//label)=4]\n    [count(//input[@type=\"text\"])=2]\n/following-sibling::input[@type=\"hidden\"][@id=\"parent__token\"]\n", 1);
}

pub fn testRestAndRepeatedWithRow(c: &Case) {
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
            "first",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "password",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\RepeatedType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    c.render_row(&view_child(&view, "password"), PhpArray::new())
        .unwrap();
    let html = c.render_rest(&view, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "/div\n    [\n        ./label[@for=\"name_first\"]\n        /following-sibling::input[@type=\"text\"][@id=\"name_first\"]\n    ]\n    [count(.//input)=1]\n/following-sibling::input\n    [@type=\"hidden\"]\n    [@id=\"name__token\"]\n", 1);
}

pub fn testRestAndRepeatedWithRowPerChild(c: &Case) {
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
            "first",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "password",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\RepeatedType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    c.render_row(
        &view_child(&view_child(&view, "password"), "first"),
        PhpArray::new(),
    )
    .unwrap();
    c.render_row(
        &view_child(&view_child(&view, "password"), "second"),
        PhpArray::new(),
    )
    .unwrap();
    let html = c.render_rest(&view, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "/div\n    [\n        ./label[@for=\"name_first\"]\n        /following-sibling::input[@type=\"text\"][@id=\"name_first\"]\n    ]\n    [count(.//input)=1]\n    [count(.//label)=1]\n/following-sibling::input\n    [@type=\"hidden\"]\n    [@id=\"name__token\"]\n", 1);
}

pub fn testRestAndRepeatedWithWidgetPerChild(c: &Case) {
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
            "first",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "password",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\RepeatedType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    // The password form is considered as rendered as all its children
    // are rendered
    c.render_widget(
        &view_child(&view_child(&view, "password"), "first"),
        PhpArray::new(),
    )
    .unwrap();
    c.render_widget(
        &view_child(&view_child(&view, "password"), "second"),
        PhpArray::new(),
    )
    .unwrap();
    let html = c.render_rest(&view, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "/div\n    [\n        ./label[@for=\"name_first\"]\n        /following-sibling::input[@type=\"text\"][@id=\"name_first\"]\n    ]\n    [count(//input)=2]\n    [count(//label)=1]\n/following-sibling::input\n    [@type=\"hidden\"]\n    [@id=\"name__token\"]\n", 1);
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[./input[@type=\"text\"][@value=\"a\"]]\n        /following-sibling::div[./input[@type=\"text\"][@value=\"b\"]]\n    ]\n    [count(./div[./input])=2]\n").unwrap();
}

pub fn testCollectionWithAlternatingRowTypes(c: &Case) {
    let data = php_array![php_array!["title" => "a"], php_array!["title" => "b"]];
    let form = c.factory.create_named("names", "Symfony\\Component\\Form\\Extension\\Core\\Type\\CollectionType", Value::from(data), php_array!["entry_type" => "Symfony\\Component\\Form\\Tests\\Fixtures\\AlternatingRowType"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[./div/div/input[@type=\"text\"][@value=\"a\"]]\n        /following-sibling::div[./div/div/textarea[.=\"b\"]]\n    ]\n    [count(./div[./div/div/input])=1]\n    [count(./div[./div/div/textarea])=1]\n").unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/div\n    [./input[@type=\"hidden\"][@id=\"names__token\"]]\n    [count(./div)=0]\n",
    )
    .unwrap();
}

pub fn testCollectionRow(c: &Case) {
    let collection = c
        .factory
        .create_named_builder(
            "collection",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\CollectionType",
            Value::from(php_array!["a", "b"]),
            php_array!["entry_type" => "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"],
        )
        .unwrap();
    let form = c
        .factory
        .create_named_builder(
            "form",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap()
        .with(BuilderChild::Builder(collection), None, PhpArray::new())
        .unwrap()
        .get_form()
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [\n                ./label[not(@for)]\n                /following-sibling::div\n                    [\n                        ./div\n                            [\n                                ./label[@for=\"form_collection_0\"]\n                                /following-sibling::input[@type=\"text\"][@value=\"a\"]\n                            ]\n                        /following-sibling::div\n                            [\n                                ./label[@for=\"form_collection_1\"]\n                                /following-sibling::input[@type=\"text\"][@value=\"b\"]\n                            ]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"form__token\"]\n    ]\n    [count(.//input)=3]\n").unwrap();
}

pub fn testForm(c: &Case) {
    let form = c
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
        .unwrap();
    // include ampersands everywhere to validate escaping
    let html = c
        .render_form(
            &form.create_view(None).unwrap(),
            php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]],
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/form\n    [\n        ./input[@type=\"hidden\"][@name=\"_method\"][@value=\"PUT\"]\n        /following-sibling::div\n            [\n                ./div\n                    [\n                        ./label[@for=\"name_firstName\"]\n                        /following-sibling::input[@type=\"text\"][@id=\"name_firstName\"]\n                    ]\n                /following-sibling::div\n                    [\n                        ./label[@for=\"name_lastName\"]\n                        /following-sibling::input[@type=\"text\"][@id=\"name_lastName\"]\n                    ]\n                /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n            ]\n            [count(.//input)=3]\n            [@id=\"my&id\"]\n            [@class=\"my&class\"]\n    ]\n    [@method=\"post\"]\n    [@action=\"http://example.com\"]\n    [@class=\"my&class\"]\n", 1);
}

pub fn testFormWidget(c: &Case) {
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
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [\n                ./label[@for=\"name_firstName\"]\n                /following-sibling::input[@type=\"text\"][@id=\"name_firstName\"]\n            ]\n        /following-sibling::div\n            [\n                ./label[@for=\"name_lastName\"]\n                /following-sibling::input[@type=\"text\"][@id=\"name_lastName\"]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(.//input)=3]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div/label\n        /following-sibling::ul[./li[.=\"[trans]Error![/trans]\"]]\n    ]\n    [count(.//li[.=\"[trans]Error![/trans]\"])=1]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [\n                ./label[@for=\"name_first\"]\n                /following-sibling::input[@type=\"text\"][@id=\"name_first\"]\n            ]\n        /following-sibling::div\n            [\n                ./label[@for=\"name_second\"]\n                /following-sibling::input[@type=\"text\"][@id=\"name_second\"]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(.//input)=3]\n").unwrap();
}

pub fn testRepeatedWithCustomOptions(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\RepeatedType", Value::Null, php_array!["first_options" => php_array!["label" => "Test", "required" => false], "second_options" => php_array!["label" => "Test2"]]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [\n                ./label[@for=\"name_first\"][.=\"[trans]Test[/trans]\"]\n                /following-sibling::input[@type=\"text\"][@id=\"name_first\"][@required=\"required\"]\n            ]\n        /following-sibling::div\n            [\n                ./label[@for=\"name_second\"][.=\"[trans]Test2[/trans]\"]\n                /following-sibling::input[@type=\"text\"][@id=\"name_second\"][@required=\"required\"]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(.//input)=3]\n").unwrap();
}

pub fn testSearchInputName(c: &Case) {
    let form = c
        .factory
        .create_named_builder(
            "full",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "name",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\SearchType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [\n                ./label[@for=\"full_name\"]\n                /following-sibling::input[@type=\"search\"][@id=\"full_name\"][@name=\"full[name]\"]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"full__token\"]\n    ]\n    [count(//input)=2]\n").unwrap();
}

pub fn testLabelHasNoId(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    let html = c
        .render_row(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    c.assert_matches_xpath(&html, "/div\n    [\n        ./label[@for=\"name\"][not(@id)]\n        /following-sibling::input[@id=\"name\"]\n    ]\n", 1);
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
    c.assert_matches_xpath(
        &html,
        "/div\n    [\n        ./input[@id=\"name\"]\n    ]\n    [count(//label)=0]\n",
        1,
    );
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[./label[.=\"Custom label: [trans]0[/trans]\"]]\n        /following-sibling::div[./label[.=\"Custom label: [trans]1[/trans]\"]]\n        /following-sibling::div[./label[.=\"Custom label: [trans]2[/trans]\"]]\n    ]\n").unwrap();
}

pub fn testChoiceRowWithCustomBlock(c: &Case) {
    let form = c.factory.create_named_builder("name_c", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("a"), php_array!["choices" => php_array!["ChoiceA" => "a", "ChoiceB" => "b"], "expanded" => true]).unwrap().get_form().unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./label[.=\"Custom name label: [trans]ChoiceA[/trans]\"]\n        /following-sibling::label[.=\"Custom name label: [trans]ChoiceB[/trans]\"]\n    ]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithLabelsAsFalse(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_label" => false, "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n        /following-sibling::input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(./input)=3]\n    [count(./label)=1]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithLabelsSetByCallable(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c"], "choice_label" => Callable::new(|arguments| {
                let choice = arguments.first().cloned().unwrap_or_default();
                let value = arguments.get(2).cloned().unwrap_or_default();
                if choice.identical(&Value::from("&b")) {
                    return Ok(Value::Bool(false));
                }

                Ok(Value::from(format!(
                    "label.{}",
                    value.to_php_string().unwrap_or_default().to_string_lossy()
                )))
            })
            .to_value(), "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n        /following-sibling::label[@for=\"name_0\"][.=\"[trans]label.&a[/trans]\"]\n        /following-sibling::input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n        /following-sibling::input[@type=\"radio\"][@name=\"name\"][@id=\"name_2\"][@value=\"&c\"][not(@checked)]\n        /following-sibling::label[@for=\"name_2\"][.=\"[trans]label.&c[/trans]\"]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(./input)=4]\n    [count(./label)=3]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithLabelsSetFalseByCallable(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_label" => Callable::new(|_| Ok(Value::Bool(false))).to_value(), "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n        /following-sibling::input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(./input)=3]\n    [count(./label)=1]\n").unwrap();
}

pub fn testMultipleChoiceExpandedWithLabelsAsFalse(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_label" => false, "multiple" => true, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n        /following-sibling::input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(./input)=3]\n    [count(./label)=1]\n").unwrap();
}

pub fn testMultipleChoiceExpandedWithLabelsSetByCallable(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c"], "choice_label" => Callable::new(|arguments| {
                let choice = arguments.first().cloned().unwrap_or_default();
                let value = arguments.get(2).cloned().unwrap_or_default();
                if choice.identical(&Value::from("&b")) {
                    return Ok(Value::Bool(false));
                }

                Ok(Value::from(format!(
                    "label.{}",
                    value.to_php_string().unwrap_or_default().to_string_lossy()
                )))
            })
            .to_value(), "multiple" => true, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n        /following-sibling::label[@for=\"name_0\"][.=\"[trans]label.&a[/trans]\"]\n        /following-sibling::input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n        /following-sibling::input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_2\"][@value=\"&c\"][not(@checked)]\n        /following-sibling::label[@for=\"name_2\"][.=\"[trans]label.&c[/trans]\"]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(./input)=4]\n    [count(./label)=3]\n").unwrap();
}

pub fn testMultipleChoiceExpandedWithLabelsSetFalseByCallable(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_label" => Callable::new(|_| Ok(Value::Bool(false))).to_value(), "multiple" => true, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n        /following-sibling::input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(./input)=3]\n    [count(./label)=1]\n").unwrap();
}

pub fn testSingleChoiceWithoutDuplicatePreferredIsSelected(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&d"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c", "Choice&D" => "&d"], "preferred_choices" => php_array!["&b", "&d"], "duplicate_preferred_choices" => false, "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["separator" => "-- sep --"], "/select\n    [@name=\"name\"]\n    [\n        ./option[@value=\"&d\"][@selected=\"selected\"]\n        /following-sibling::option[@disabled=\"disabled\"][.=\"-- sep --\"]\n        /following-sibling::option[@value=\"&a\"][not(@selected)]\n        /following-sibling::option[@value=\"&c\"][not(@selected)]\n    ]\n    [count(./option)=5]\n").unwrap();
}

pub fn testSingleChoiceWithoutDuplicateNotPreferredIsSelected(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&d"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c", "Choice&D" => "&d"], "preferred_choices" => php_array!["&b", "&d"], "duplicate_preferred_choices" => true, "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["separator" => "-- sep --"], "/select\n    [@name=\"name\"]\n    [\n        ./option[@value=\"&d\"][not(@selected)]\n        /following-sibling::option[@disabled=\"disabled\"][.=\"-- sep --\"]\n        /following-sibling::option[@value=\"&a\"][not(@selected)]\n        /following-sibling::option[@value=\"&b\"][not(@selected)]\n        /following-sibling::option[@value=\"&c\"][not(@selected)]\n        /following-sibling::option[@value=\"&d\"][@selected=\"selected\"]\n    ]\n    [count(./option)=7]\n").unwrap();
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
    c.assert_matches_xpath(&format!("{}{}", "<form>", html), "/form\n    [\n        ./div\n            [\n                ./label[@for=\"name_field2\"]\n                /following-sibling::input[@type=\"text\"][@id=\"name_field2\"]\n            ]\n        /following-sibling::input\n            [@type=\"hidden\"]\n            [@id=\"name__token\"]\n    ]\n", 1);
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
    assert!(html.contains("<div id=\"form\" class=\"foobar\" data-foo=\"bar\">"));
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
    assert!(html.contains("<div id=\"form\" foo=\"foo\">"));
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
        "/div\n    [\n        ./div\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"][@value=\"foo&bar\"]\n    ]\n    [count(.//input[@type=\"hidden\"])=1]\n",
    )
    .unwrap();
}

/// `themeBlockInheritanceProvider()`.
fn theme_block_inheritance_provider() -> Vec<PhpArray> {
    vec![php_array!["theme.html.twig"]]
}

pub fn testThemeBlockInheritance(c: &Case) {
    for theme in theme_block_inheritance_provider() {
        let view = c
            .factory
            .create_named(
                "name",
                "Symfony\\Component\\Form\\Extension\\Core\\Type\\EmailType",
                Value::Null,
                PhpArray::new(),
            )
            .unwrap()
            .create_view(None)
            .unwrap();

        c.set_theme(&view, theme, true).unwrap();

        c.assert_matches_xpath(
            &c.render_widget(&view, PhpArray::new()).unwrap(),
            "/input[@type=\"email\"][@rel=\"theme\"]",
            1,
        );
    }
}

/// `themeInheritanceProvider()`.
fn theme_inheritance_provider() -> Vec<(PhpArray, PhpArray)> {
    vec![(
        php_array!["parent_label.html.twig"],
        php_array!["child_label.html.twig"],
    )]
}

pub fn testThemeInheritance(c: &Case) {
    for (parent_theme, child_theme) in theme_inheritance_provider() {
        let child = c
            .factory
            .create_named_builder("child", FORM_TYPE, Value::Null, PhpArray::new())
            .unwrap()
            .with(
                "field",
                Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
                PhpArray::new(),
            )
            .unwrap();

        let view = c
            .factory
            .create_named_builder("parent", FORM_TYPE, Value::Null, PhpArray::new())
            .unwrap()
            .with(
                "field",
                Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
                PhpArray::new(),
            )
            .unwrap()
            .with(BuilderChild::Builder(child), None, PhpArray::new())
            .unwrap()
            .get_form()
            .unwrap()
            .create_view(None)
            .unwrap();

        c.set_theme(&view, parent_theme, true).unwrap();
        c.set_theme(&view_child(&view, "child"), child_theme, true)
            .unwrap();

        c.assert_widget_matches_xpath(
            &view,
            &PhpArray::new(),
            "/div\n    [\n        ./div\n            [\n                ./label[.=\"parent\"]\n                /following-sibling::input[@type=\"text\"]\n            ]\n        /following-sibling::div\n            [\n                ./label[.=\"child\"]\n                /following-sibling::div\n                    [\n                        ./div\n                            [\n                                ./label[.=\"child\"]\n                                /following-sibling::input[@type=\"text\"]\n                            ]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"]\n    ]\n",
        )
        .unwrap();
    }
}
