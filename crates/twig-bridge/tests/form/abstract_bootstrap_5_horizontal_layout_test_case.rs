//! Port of Tests/Extension/AbstractBootstrap5HorizontalLayoutTestCase.php: the tests as functions over a
//! layout [`Case`], which the tests of each layout call.
//!
//! Generated from the PHP tests by a converter, with the tests it cannot
//! convert written by hand.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/AbstractBootstrap5HorizontalLayoutTestCase.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_form::form_error::FormError;
use symfony_form::form_interface::Child;

use super::form_layout_test_case::{Case, FORM_TYPE};

pub fn testRow(c: &Case) {
    let form = {
        let form = c
            .factory
            .create_named("", FORM_TYPE, Value::Null, PhpArray::new())
            .unwrap();
        form.add(
            Child::from("name"),
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            &PhpArray::new(),
        )
        .unwrap();
        form
    };
    form.get("name")
        .unwrap()
        .add_error(FormError::message("[trans]Error![/trans]"))
        .unwrap();
    let html = c
        .render_row(
            &form.get("name").unwrap().create_view(None).unwrap(),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"mb-3 row\"]\n    [\n        ./label\n            [@for=\"name\"]\n            [@class=\"col-form-label col-sm-2 required\"]\n        /following-sibling::div\n            [@class=\"col-sm-10\"]\n            [\n                ./input[@id=\"name\"]\n                /following-sibling::div\n                    [@class=\"invalid-feedback d-block\"]\n                    [.=\"[trans]Error![/trans]\"]\n            ]\n            [count(./div)=1]\n    ]\n", 1);
}

pub fn testRowWithCustomClass(c: &Case) {
    let form = {
        let form = c
            .factory
            .create_named("", FORM_TYPE, Value::Null, PhpArray::new())
            .unwrap();
        form.add(
            Child::from("name"),
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            &PhpArray::new(),
        )
        .unwrap();
        form
    };
    form.get("name")
        .unwrap()
        .add_error(FormError::message("[trans]Error![/trans]"))
        .unwrap();
    let html = c
        .render_row(
            &form.get("name").unwrap().create_view(None).unwrap(),
            php_array!["row_attr" => php_array!["class" => "mb-5"]],
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"mb-5 row\"]\n    [\n        ./label\n            [@for=\"name\"]\n            [@class=\"col-form-label col-sm-2 required\"]\n        /following-sibling::div\n            [@class=\"col-sm-10\"]\n            [\n                ./input[@id=\"name\"]\n                /following-sibling::div\n                    [@class=\"invalid-feedback d-block\"]\n                    [.=\"[trans]Error![/trans]\"]\n            ]\n            [count(./div)=1]\n    ]\n", 1);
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
    c.assert_matches_xpath(
        &html,
        "/label\n    [@for=\"name\"]\n    [@class=\"col-form-label col-sm-2 required\"]\n",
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
        "/label\n    [@for=\"name\"]\n    [@class=\"my&class col-form-label col-sm-2 required\"]\n",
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
    c.assert_matches_xpath(&html, "/label\n    [@for=\"name\"]\n    [@class=\"my&class col-form-label col-sm-2 required\"]\n    [.=\"[trans]Custom label[/trans]\"]\n", 1);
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
    c.assert_matches_xpath(&html, "/label\n    [@for=\"name\"]\n    [@class=\"my&class col-form-label col-sm-2 required\"]\n    [.=\"[trans]Custom label[/trans]\"]\n", 1);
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
    c.assert_matches_xpath(&html, "/label[@for=\"name\"][@class=\"my&class col-form-label col-sm-2 required\"][.=\"[trans]<b>Bolded label</b>[/trans]\"]", 1);
    c.assert_matches_xpath(&html, "/label[@for=\"name\"][@class=\"my&class col-form-label col-sm-2 required\"]/b[.=\"Bolded label\"]", 0);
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
    c.assert_matches_xpath(&html, "/label[@for=\"name\"][@class=\"my&class col-form-label col-sm-2 required\"][.=\"[trans]<b>Bolded label</b>[/trans]\"]", 0);
    c.assert_matches_xpath(&html, "/label[@for=\"name\"][@class=\"my&class col-form-label col-sm-2 required\"]/b[.=\"Bolded label\"]", 1);
}

pub fn testLegendOnExpandedType(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::Null, php_array!["label" => "Custom label", "expanded" => true, "choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"]]).unwrap();
    let view = form.create_view(None).unwrap();
    c.render_widget(&view, PhpArray::new()).unwrap();
    let html = c.render_label(&view, Value::Null, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "/legend\n    [@class=\"col-sm-2 col-form-label required\"]\n    [.=\"[trans]Custom label[/trans]\"]\n", 1);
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
        "/div[@class=\"mb-3 row\"]/div[@class=\"col-sm-2\" or @class=\"col-sm-10\"]",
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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"mb-3 row\"]\n    [.//input[@aria-describedby=\"name_help\"]]\n    [\n        ./div[@class=\"col-sm-2\" or @class=\"col-sm-10\"]\n        /following-sibling::div[@class=\"col-sm-2\" or @class=\"col-sm-10\"]\n        [\n            ./div\n                [@class=\"form-text mb-0 help-text\"]\n                [.=\"[trans]really helpful text[/trans]\"]\n        ]\n    ]\n", 1);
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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"mb-3 row\"]\n    [.//input[@aria-describedby=\"name_help\"]]\n    [\n        ./div[@class=\"col-sm-2\" or @class=\"col-sm-10\"]\n        /following-sibling::div[@class=\"col-sm-2\" or @class=\"col-sm-10\"]\n        [\n            ./div\n                [@class=\"form-text mb-0 help-text\"]\n                [.=\"[trans]really helpful text[/trans]\"]\n        ]\n    ]\n", 1);
}

pub fn testFileWithGroup(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FileType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    let html = c.render_row(&form.create_view(None).unwrap(), php_array!["id" => "n/a", "attr" => php_array!["class" => "my&class"], "row_attr" => php_array!["class" => "input-group mb-3"]]).unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"mb-3 row\"]\n    [\n        ./div\n            [@class=\"col-sm-2\"]\n        /following-sibling::div\n            [@class=\"col-sm-10\"]\n            [\n                ./div\n                    [@class=\"input-group\"]\n                    [\n                        ./label\n                            [@class=\"input-group-text required\"]\n                            [.=\"[trans]Name[/trans]\"]\n                        /following-sibling::input\n                            [@type=\"file\"]\n                            [@name=\"name\"]\n                            [@class=\"my&class form-control\"]\n                    ]\n            ]\n    ]\n", 1);
}

pub fn testFloatingLabel(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType", Value::Null, php_array!["attr" => php_array!["placeholder" => "name"], "row_attr" => php_array!["class" => "form-floating mb-3"]]).unwrap();
    let html = c
        .render_row(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"mb-3 row\"]\n    [\n        ./div\n            [@class=\"col-sm-2\"]\n        /following-sibling::div\n            [@class=\"col-sm-10\"]\n            [\n                ./div\n                    [@class=\"form-floating\"]\n                    [\n                        ./input\n                            [@id=\"name\"]\n                            [@placeholder=\"[trans]name[/trans]\"]\n                        /following-sibling::label\n                            [@for=\"name\"]\n                    ]\n            ]\n    ]\n", 1);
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
    c.assert_matches_xpath(&html, "/legend\n    [@class=\"col-form-label col-sm-2 required\"]\n    [.=\"[trans]Name[/trans]\"]\n", 1);
}
