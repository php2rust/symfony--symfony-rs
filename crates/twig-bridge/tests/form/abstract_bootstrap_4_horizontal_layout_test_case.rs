//! Port of Tests/Extension/AbstractBootstrap4HorizontalLayoutTestCase.php: the tests as functions over a
//! layout [`Case`], which the tests of each layout call.
//!
//! Generated from the PHP tests by a converter, with the tests it cannot
//! convert written by hand.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/AbstractBootstrap4HorizontalLayoutTestCase.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_form::form_error::FormError;
use symfony_translation::translatable_message::TranslatableMessage;

use super::form_layout_test_case::{Case, FORM_TYPE, With, view_child};

pub fn testLabel(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    let view = form.create_view(None).unwrap();
    c.render_widget(&view, php_array!["label" => "foo"])
        .unwrap();
    let html = c.render_label(&view, Value::Null, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"col-sm-2\"]\n    [./label\n        [@for=\"name\"]\n        [.=\"[trans]Name[/trans]\"]\n    ]\n", 1);
}

pub fn testLabelWithoutTranslation(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            php_array!["translation_domain" => false],
        )
        .unwrap();
    c.assert_matches_xpath(&c.render_label(&form.create_view(None).unwrap(), Value::Null, PhpArray::new()).unwrap(), "/div\n    [@class=\"col-sm-2\"]\n    [./label\n        [@for=\"name\"]\n        [.=\"Name\"]\n    ]\n", 1);
}

pub fn testLabelWithCustomTextPassedAsOption(c: &Case) {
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
            PhpArray::new(),
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"col-sm-2\"]\n    [./label\n        [@for=\"name\"]\n        [.=\"[trans]Custom label[/trans]\"]\n    ]\n", 1);
}

pub fn testLabelWithCustomTextPassedDirectly(c: &Case) {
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
            PhpArray::new(),
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"col-sm-2\"]\n    [./label\n        [@for=\"name\"]\n        [.=\"[trans]Custom label[/trans]\"]\n    ]\n", 1);
}

pub fn testLabelWithCustomTextPassedAsOptionAndDirectly(c: &Case) {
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
            Value::from("Overridden label"),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"col-sm-2\"]\n    [./label\n        [@for=\"name\"]\n        [.=\"[trans]Overridden label[/trans]\"]\n    ]\n", 1);
}

pub fn testLabelFormatName(c: &Case) {
    let form = c
        .factory
        .create_named_builder("myform", FORM_TYPE, Value::Null, PhpArray::new())
        .unwrap()
        .with(
            "myfield",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap();
    let view = form.get("myfield").unwrap().create_view(None).unwrap();
    let html = c
        .render_label(
            &view,
            Value::Null,
            php_array!["label_format" => "form.%name%"],
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"col-sm-2\"]\n    [./label\n        [@for=\"myform_myfield\"]\n        [.=\"[trans]form.myfield[/trans]\"]\n    ]\n", 1);
}

pub fn testLabelFormatId(c: &Case) {
    let form = c
        .factory
        .create_named_builder("myform", FORM_TYPE, Value::Null, PhpArray::new())
        .unwrap()
        .with(
            "myfield",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap();
    let view = form.get("myfield").unwrap().create_view(None).unwrap();
    let html = c
        .render_label(
            &view,
            Value::Null,
            php_array!["label_format" => "form.%id%"],
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"col-sm-2\"]\n    [./label\n        [@for=\"myform_myfield\"]\n        [.=\"[trans]form.myform_myfield[/trans]\"]\n    ]\n", 1);
}

pub fn testLabelFormatAsFormOption(c: &Case) {
    let options = php_array!["label_format" => "form.%name%"];
    let form = c
        .factory
        .create_named_builder(
            "myform",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            options,
        )
        .unwrap()
        .with(
            "myfield",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap();
    let view = form.get("myfield").unwrap().create_view(None).unwrap();
    let html = c.render_label(&view, Value::Null, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"col-sm-2\"]\n    [./label\n        [@for=\"myform_myfield\"]\n        [.=\"[trans]form.myfield[/trans]\"]\n    ]\n", 1);
}

pub fn testLabelFormatOverriddenOption(c: &Case) {
    let options = php_array!["label_format" => "form.%name%"];
    let form = c
        .factory
        .create_named_builder(
            "myform",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            options,
        )
        .unwrap()
        .with(
            "myfield",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            php_array!["label_format" => "field.%name%"],
        )
        .unwrap()
        .get_form()
        .unwrap();
    let view = form.get("myfield").unwrap().create_view(None).unwrap();
    let html = c.render_label(&view, Value::Null, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"col-sm-2\"]\n    [./label\n        [@for=\"myform_myfield\"]\n        [.=\"[trans]field.myfield[/trans]\"]\n    ]\n", 1);
}

pub fn testLabelWithTranslationParameters(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    let html = c.render_label(&form.create_view(None).unwrap(), Value::from("Address is %address%"), php_array!["label_translation_parameters" => php_array!["%address%" => "Paris, rue de la Paix"]]).unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"col-sm-2\"]\n    [./label\n        [@for=\"name\"]\n        [.=\"[trans]Address is Paris, rue de la Paix[/trans]\"]\n    ]\n", 1);
}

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
    c.assert_matches_xpath(&html, "/div\n    [\n        ./div\n            [@class=\"col-sm-2\"]\n            [./label[@for=\"name\"]]\n            [./span[@class=\"alert alert-danger d-block mb-1\"]\n                [./span[@class=\"d-block\"]\n                    [./span[.=\"[trans]Error[/trans]\"]]\n                    [./span[.=\"[trans]Error![/trans]\"]]\n                ]\n                [count(./span)=1]\n            ]\n        /following-sibling::div[./input[@id=\"name\"]]\n    ]\n", 1);
}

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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"col-sm-2\"]\n    [./label\n        [@for=\"name\"]\n        [@class=\"col-form-label required\"]\n    ]\n", 1);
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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"col-sm-2\"]\n    [./label\n        [@for=\"name\"]\n        [@class=\"my&class col-form-label required\"]\n    ]\n", 1);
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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"col-sm-2\"]\n    [./label\n        [@for=\"name\"]\n        [@class=\"my&class col-form-label required\"]\n        [.=\"[trans]Custom label[/trans]\"]\n    ]\n", 1);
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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"col-sm-2\"]\n    [./label\n        [@for=\"name\"]\n        [@class=\"my&class col-form-label required\"]\n        [.=\"[trans]Custom label[/trans]\"]\n    ]\n", 1);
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
    c.assert_matches_xpath(&html, "/div[@class=\"col-sm-2\"]/label[@for=\"name\"][@class=\"my&class col-form-label required\"][.=\"[trans]<b>Bolded label</b>[/trans]\"]", 1);
    c.assert_matches_xpath(&html, "/div[@class=\"col-sm-2\"]/label[@for=\"name\"][@class=\"my&class col-form-label required\"]/b[.=\"Bolded label\"]", 0);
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
    c.assert_matches_xpath(&html, "/div[@class=\"col-sm-2\"]/label[@for=\"name\"][@class=\"my&class col-form-label required\"][.=\"[trans]<b>Bolded label</b>[/trans]\"]", 0);
    c.assert_matches_xpath(&html, "/div[@class=\"col-sm-2\"]/label[@for=\"name\"][@class=\"my&class col-form-label required\"]/b[.=\"Bolded label\"]", 1);
}

pub fn testLegendOnExpandedType(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::Null, php_array!["label" => "Custom label", "expanded" => true, "choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"]]).unwrap();
    let view = form.create_view(None).unwrap();
    c.render_widget(&view, PhpArray::new()).unwrap();
    let html = c.render_label(&view, Value::Null, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"col-sm-2\"]\n    [./legend\n        [@class=\"col-form-label required\"]\n        [.=\"[trans]Custom label[/trans]\"]\n    ]\n", 1);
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
        "<form name=\"form\" method=\"get\" action=\"http://example.com/directory\">",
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
        "<form name=\"form\" method=\"post\" action=\"http://foo.com/directory\">",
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
        "<form name=\"form\" method=\"get\" action=\"http://example.com/directory\" enctype=\"multipart/form-data\">",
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
        "<form name=\"form\" method=\"get\" action=\"http://example.com/directory\" class=\"foobar\">",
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
        "/div[@class=\"form-group row\"]/div[@class=\"col-sm-2\" or @class=\"col-sm-10\"]",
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
    let view = form.create_view(None).unwrap();
    let html = c
        .render_row(
            &view,
            php_array!["label" => "foo", "help" => "really helpful text"],
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"form-group row\"]\n    [.//input[@aria-describedby=\"name_help\"]]\n    [\n        ./div[@class=\"col-sm-2\" or @class=\"col-sm-10\"]\n        /following-sibling::div[@class=\"col-sm-2\" or @class=\"col-sm-10\"]\n        [\n            ./small[text() = \"[trans]really helpful text[/trans]\"]\n        ]\n    ]\n", 1);
}

pub fn testRadioRowWithHelp(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\RadioType",
            Value::Bool(false),
            PhpArray::new(),
        )
        .unwrap();
    let html = c
        .render_row(
            &form.create_view(None).unwrap(),
            php_array!["label" => "foo", "help" => "really helpful text"],
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"form-group row\"]\n    [.//input[@aria-describedby=\"name_help\"]]\n    [\n        ./div[@class=\"col-sm-2\" or @class=\"col-sm-10\"]\n        /following-sibling::div[@class=\"col-sm-2\" or @class=\"col-sm-10\"]\n        [\n            ./small[text() = \"[trans]really helpful text[/trans]\"]\n        ]\n    ]\n", 1);
}

pub fn testLabelWithTranslatableMessage(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            php_array!["label" => TranslatableMessage::new("foo", PhpArray::new(), None).value()],
        )
        .unwrap();
    let html = c
        .render_label(
            &form.create_view(None).unwrap(),
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();

    c.assert_matches_xpath(
        &html,
        "/div\n    [@class=\"col-sm-2\"]\n    [./label\n        [@for=\"name\"]\n        [.=\"[trans]foo[/trans]\"]\n    ]\n",
        1,
    );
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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"col-sm-2\"]\n    [./legend\n        [@class=\"col-form-label col-form-label required\"]\n        [.=\"[trans]Name[/trans]\"]\n    ]\n", 1);
}

pub fn testExpandedChoiceRowRendersErrorsOnce(c: &Case, label: Value) {
    let form = c
        .factory
        .create_named_builder("form", FORM_TYPE, Value::Null, PhpArray::new())
        .unwrap()
        .with(
            "name",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType"),
            php_array![
                "label" => label,
                "expanded" => true,
                "choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"],
            ],
        )
        .unwrap()
        .get_form()
        .unwrap();
    form.get("name")
        .unwrap()
        .add_error(FormError::message("[trans]Error![/trans]"))
        .unwrap();
    let view = form.create_view(None).unwrap();
    let html = c
        .render_row(&view_child(&view, "name"), PhpArray::new())
        .unwrap();

    c.assert_matches_xpath(
        &html,
        "//div[@class=\"col-sm-2\"]//span[.=\"[trans]Error![/trans]\"]",
        1,
    );
    c.assert_matches_xpath(&html, "//span[@class=\"form-error-message\"]", 1);
}
