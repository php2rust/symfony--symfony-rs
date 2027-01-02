//! Port of Tests/Extension/AbstractBootstrap3HorizontalLayoutTestCase.php: the tests as functions over a
//! layout [`Case`], which the tests of each layout call.
//!
//! Generated from the PHP tests by a converter, with the tests it cannot
//! convert written by hand.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/AbstractBootstrap3HorizontalLayoutTestCase.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};

use super::form_layout_test_case::{Case, With};

pub fn testLabelDoesNotRenderFieldAttributes(c: &Case) {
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
        .render_label(
            &form.create_view(None).unwrap(),
            Value::Null,
            php_array!["attr" => php_array!["class" => "my&class"]],
        )
        .unwrap();
    c.assert_matches_xpath(
        &html,
        "/label\n    [@for=\"name\"]\n    [@class=\"col-sm-2 control-label required\"]\n",
        1,
    );
}

pub fn testLabelWithCustomAttributesPassedDirectly(c: &Case) {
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
        .render_label(
            &form.create_view(None).unwrap(),
            Value::Null,
            php_array!["label_attr" => php_array!["class" => "my&class"]],
        )
        .unwrap();
    c.assert_matches_xpath(
        &html,
        "/label\n    [@for=\"name\"]\n    [@class=\"my&class col-sm-2 control-label required\"]\n",
        1,
    );
}

pub fn testLabelWithCustomTextAndCustomAttributesPassedDirectly(c: &Case) {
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
        .render_label(
            &form.create_view(None).unwrap(),
            Value::from("Custom label"),
            php_array!["label_attr" => php_array!["class" => "my&class"]],
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/label\n    [@for=\"name\"]\n    [@class=\"my&class col-sm-2 control-label required\"]\n    [.=\"[trans]Custom label[/trans]\"]\n", 1);
}

pub fn testLabelWithCustomTextAsOptionAndCustomAttributesPassedDirectly(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            php_array!["label" => "Custom label"],
        )
        .unwrap();
    let html = c
        .render_label(
            &form.create_view(None).unwrap(),
            Value::Null,
            php_array!["label_attr" => php_array!["class" => "my&class"]],
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/label\n    [@for=\"name\"]\n    [@class=\"my&class col-sm-2 control-label required\"]\n    [.=\"[trans]Custom label[/trans]\"]\n", 1);
}

pub fn testLabelHtmlDefaultIsFalse(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            php_array!["label" => "<b>Bolded label</b>"],
        )
        .unwrap();
    let html = c
        .render_label(
            &form.create_view(None).unwrap(),
            Value::Null,
            php_array!["label_attr" => php_array!["class" => "my&class"]],
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/label[@for=\"name\"][@class=\"my&class col-sm-2 control-label required\"][.=\"[trans]<b>Bolded label</b>[/trans]\"]", 1);
    c.assert_matches_xpath(&html, "/label[@for=\"name\"][@class=\"my&class col-sm-2 control-label required\"]/b[.=\"Bolded label\"]", 0);
}

pub fn testLabelHtmlIsTrue(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            php_array!["label" => "<b>Bolded label</b>", "label_html" => true],
        )
        .unwrap();
    let html = c
        .render_label(
            &form.create_view(None).unwrap(),
            Value::Null,
            php_array!["label_attr" => php_array!["class" => "my&class"]],
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/label[@for=\"name\"][@class=\"my&class col-sm-2 control-label required\"][.=\"[trans]<b>Bolded label</b>[/trans]\"]", 0);
    c.assert_matches_xpath(&html, "/label[@for=\"name\"][@class=\"my&class col-sm-2 control-label required\"]/b[.=\"Bolded label\"]", 1);
}

pub fn testStartTag(c: &Case) {
    let form = c
        .factory
        .create(
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            php_array!["method" => "get", "action" => "http://example.com/directory"],
        )
        .unwrap();
    let html = c
        .render_start(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    assert_eq!(
        "<form name=\"form\" method=\"get\" action=\"http://example.com/directory\" class=\"form-horizontal\">",
        html
    );
}

pub fn testStartTagWithOverriddenVars(c: &Case) {
    let form = c
        .factory
        .create(
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            php_array!["method" => "put", "action" => "http://example.com/directory"],
        )
        .unwrap();
    let html = c
        .render_start(
            &form.create_view(None).unwrap(),
            php_array!["method" => "post", "action" => "http://foo.com/directory"],
        )
        .unwrap();
    assert_eq!(
        "<form name=\"form\" method=\"post\" action=\"http://foo.com/directory\" class=\"form-horizontal\">",
        html
    );
}

pub fn testStartTagForMultipartForm(c: &Case) {
    let form = c
        .factory
        .create_builder(
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            php_array!["method" => "get", "action" => "http://example.com/directory"],
        )
        .unwrap()
        .with(
            "file",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\FileType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap();
    let html = c
        .render_start(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    assert_eq!(
        "<form name=\"form\" method=\"get\" action=\"http://example.com/directory\" class=\"form-horizontal\" enctype=\"multipart/form-data\">",
        html
    );
}

pub fn testStartTagWithExtraAttributes(c: &Case) {
    let form = c
        .factory
        .create(
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            php_array!["method" => "get", "action" => "http://example.com/directory"],
        )
        .unwrap();
    let html = c
        .render_start(
            &form.create_view(None).unwrap(),
            php_array!["attr" => php_array!["class" => "foobar"]],
        )
        .unwrap();
    assert_eq!(
        "<form name=\"form\" method=\"get\" action=\"http://example.com/directory\" class=\"foobar form-horizontal\">",
        html
    );
}

pub fn testCheckboxRow(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\CheckboxType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    let view = form.create_view(None).unwrap();
    let html = c.render_row(&view, php_array!["label" => "foo"]).unwrap();
    c.assert_matches_xpath(
        &html,
        "/div[@class=\"form-group\"]/div[@class=\"col-sm-2\" or @class=\"col-sm-10\"]",
        2,
    );
}

pub fn testCheckboxRowWithHelp(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\CheckboxType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    let html = c
        .render_row(
            &form.create_view(None).unwrap(),
            php_array!["label" => "foo", "help" => "really helpful text"],
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"form-group\"]\n    [.//input[@aria-describedby=\"name_help\"]]\n    [\n        ./div[@class=\"col-sm-2\" or @class=\"col-sm-10\"]\n        /following-sibling::div[@class=\"col-sm-2\" or @class=\"col-sm-10\"]\n        [\n            ./span[text() = \"[trans]really helpful text[/trans]\"]\n        ]\n    ]\n", 1);
}

pub fn testLabelOnForm(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateType",
            Value::Null,
            php_array!["widget" => "choice"],
        )
        .unwrap();
    let view = form.create_view(None).unwrap();
    c.render_widget(&view, php_array!["label" => "foo"])
        .unwrap();
    let html = c.render_label(&view, Value::Null, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "/label\n    [@class=\"col-sm-2 control-label required\"]\n    [.=\"[trans]Name[/trans]\"]\n", 1);
}
