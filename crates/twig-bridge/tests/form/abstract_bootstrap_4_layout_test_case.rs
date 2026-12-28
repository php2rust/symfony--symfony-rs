//! Port of Tests/Extension/AbstractBootstrap4LayoutTestCase.php: the tests as functions over a
//! layout [`Case`], which the tests of each layout call.
//!
//! Generated from the PHP tests by a converter, with the tests it cannot
//! convert written by hand.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/AbstractBootstrap4LayoutTestCase.php

use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_form::callable::Callable;
use symfony_form::form_error::FormError;

use super::form_layout_test_case::Case;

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
    c.assert_matches_xpath(&html, "/div\n    [\n        ./label[@for=\"name\"]\n        /following-sibling::span[@class=\"alert alert-danger d-block mb-1\"]\n        [./span[@class=\"d-block\"]\n            [./span[.=\"[trans]Error[/trans]\"]]\n            [./span[.=\"[trans]Error![/trans]\"]]\n        ]\n        [count(./span)=1]\n        /following-sibling::input[@id=\"name\"]\n    ]\n", 1);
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
        "/label\n    [@for=\"name\"]\n    [@class=\"required\"]\n",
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
        "/label\n    [@for=\"name\"]\n    [@class=\"my&class required\"]\n",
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
    c.assert_matches_xpath(&html, "/label\n    [@for=\"name\"]\n    [@class=\"my&class required\"]\n    [.=\"[trans]Custom label[/trans]\"]\n", 1);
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
    c.assert_matches_xpath(&html, "/label\n    [@for=\"name\"]\n    [@class=\"my&class required\"]\n    [.=\"[trans]Custom label[/trans]\"]\n", 1);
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
    c.assert_matches_xpath(&html, "/label[@for=\"name\"][@class=\"my&class required\"][.=\"[trans]<b>Bolded label</b>[/trans]\"]", 1);
    c.assert_matches_xpath(
        &html,
        "/label[@for=\"name\"][@class=\"my&class required\"]/b[.=\"Bolded label\"]",
        0,
    );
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
    c.assert_matches_xpath(&html, "/label[@for=\"name\"][@class=\"my&class required\"][.=\"[trans]<b>Bolded label</b>[/trans]\"]", 0);
    c.assert_matches_xpath(
        &html,
        "/label[@for=\"name\"][@class=\"my&class required\"]/b[.=\"Bolded label\"]",
        1,
    );
}

pub fn testLegendOnExpandedType(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::Null, php_array!["label" => "Custom label", "expanded" => true, "choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"]]).unwrap();
    let view = form.create_view(None).unwrap();
    c.render_widget(&view, PhpArray::new()).unwrap();
    let html = c.render_label(&view, Value::Null, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "/legend\n    [@class=\"col-form-label required\"]\n    [.=\"[trans]Custom label[/trans]\"]\n", 1);
}

pub fn testHelp(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            php_array!["help" => "Help text test!"],
        )
        .unwrap();
    let view = form.create_view(None).unwrap();
    let html = c.render_help(&view).unwrap();
    c.assert_matches_xpath(&html, "/small\n    [@id=\"name_help\"]\n    [@class=\"form-text text-muted\"]\n    [.=\"[trans]Help text test![/trans]\"]\n", 1);
}

pub fn testHelpAttr(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType", Value::Null, php_array!["help" => "Help text test!", "help_attr" => php_array!["class" => "class-test"]]).unwrap();
    let view = form.create_view(None).unwrap();
    let html = c.render_help(&view).unwrap();
    c.assert_matches_xpath(&html, "/small\n    [@id=\"name_help\"]\n    [@class=\"class-test form-text text-muted\"]\n    [.=\"[trans]Help text test![/trans]\"]\n", 1);
}

pub fn testHelpHtmlDefaultIsFalse(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            php_array!["help" => "Help <b>text</b> test!"],
        )
        .unwrap();
    let view = form.create_view(None).unwrap();
    let html = c.render_help(&view).unwrap();
    c.assert_matches_xpath(&html, "/small\n    [@id=\"name_help\"]\n    [@class=\"form-text text-muted\"]\n    [.=\"[trans]Help <b>text</b> test![/trans]\"]\n", 1);
    c.assert_matches_xpath(&html, "/small\n    [@id=\"name_help\"]\n    [@class=\"form-text text-muted\"]\n    /b\n    [.=\"text\"]\n", 0);
}

pub fn testHelpHtmlIsFalse(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            php_array!["help" => "Help <b>text</b> test!", "help_html" => false],
        )
        .unwrap();
    let view = form.create_view(None).unwrap();
    let html = c.render_help(&view).unwrap();
    c.assert_matches_xpath(&html, "/small\n    [@id=\"name_help\"]\n    [@class=\"form-text text-muted\"]\n    [.=\"[trans]Help <b>text</b> test![/trans]\"]\n", 1);
    c.assert_matches_xpath(&html, "/small\n    [@id=\"name_help\"]\n    [@class=\"form-text text-muted\"]\n    /b\n    [.=\"text\"]\n", 0);
}

pub fn testHelpHtmlIsTrue(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            php_array!["help" => "Help <b>text</b> test!", "help_html" => true],
        )
        .unwrap();
    let view = form.create_view(None).unwrap();
    let html = c.render_help(&view).unwrap();
    c.assert_matches_xpath(&html, "/small\n    [@id=\"name_help\"]\n    [@class=\"form-text text-muted\"]\n    [.=\"[trans]Help <b>text</b> test![/trans]\"]\n", 0);
    c.assert_matches_xpath(&html, "/small\n    [@id=\"name_help\"]\n    [@class=\"form-text text-muted\"]\n    /b\n    [.=\"text\"]\n", 1);
}

pub fn testErrors(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    form.add_error(FormError::message("[trans]Error 1[/trans]"))
        .unwrap();
    form.add_error(FormError::message("[trans]Error 2[/trans]"))
        .unwrap();
    let view = form.create_view(None).unwrap();
    let html = c.render_errors(&view).unwrap();
    c.assert_matches_xpath(&html, "/span\n    [@class=\"alert alert-danger d-block mb-1\"]\n    [\n        ./span[@class=\"d-block\"]\n            [./span[.=\"[trans]Error[/trans]\"]]\n            [./span[.=\"[trans]Error 1[/trans]\"]]\n\n        /following-sibling::span[@class=\"d-block\"]\n            [./span[.=\"[trans]Error[/trans]\"]]\n            [./span[.=\"[trans]Error 2[/trans]\"]]\n    ]\n    [count(./span)=2]\n", 1);
}

pub fn testErrorWithNoLabel(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::from(php_array!["label" => false]),
            PhpArray::new(),
        )
        .unwrap();
    form.add_error(FormError::message("[trans]Error 1[/trans]"))
        .unwrap();
    let view = form.create_view(None).unwrap();
    let html = c.render_label(&view, Value::Null, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "//span[.=\"[trans]Error[/trans]\"]", 1);
}

pub fn testCheckedCheckbox(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\CheckboxType",
            Value::Bool(true),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"form-check\"]\n    [\n        ./input[@type=\"checkbox\"][@name=\"name\"][@id=\"my&id\"][@class=\"my&class form-check-input\"][@checked=\"checked\"][@value=\"1\"]\n        /following-sibling::label\n            [.=\"[trans]Name[/trans]\"]\n            [@class=\"form-check-label required\"]\n    ]\n").unwrap();
}

pub fn testSingleChoiceAttributesWithMainAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false, "attr" => php_array!["class" => "bar&baz"]]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "bar&baz"]], "/select\n    [@name=\"name\"]\n    [@class=\"bar&baz form-control\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSingleExpandedChoiceAttributesWithMainAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true, "attr" => php_array!["class" => "bar&baz"]]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "bar&baz"]], "/div\n    [@class=\"bar&baz\"]\n    [\n        ./div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                /following-sibling::label\n                    [.=\"[trans]Choice&A[/trans]\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                /following-sibling::label\n                    [.=\"[trans]Choice&B[/trans]\"]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testUncheckedCheckbox(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\CheckboxType",
            Value::Bool(false),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"form-check\"]\n    [\n        ./input[@type=\"checkbox\"][@name=\"name\"][@id=\"my&id\"][@class=\"my&class form-check-input\"][not(@checked)]\n        /following-sibling::label\n            [.=\"[trans]Name[/trans]\"]\n    ]\n").unwrap();
}

pub fn testCheckboxWithValue(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\CheckboxType",
            Value::Bool(false),
            php_array!["value" => "foo&bar"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"form-check\"]\n    [\n        ./input[@type=\"checkbox\"][@name=\"name\"][@id=\"my&id\"][@class=\"my&class form-check-input\"][@value=\"foo&bar\"]\n        /following-sibling::label\n            [.=\"[trans]Name[/trans]\"]\n    ]\n").unwrap();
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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"form-group\"]\n    [\n        ./small[text() = \"[trans]really helpful text[/trans]\"]\n    ]\n", 1);
}

pub fn testSingleChoiceExpanded(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                /following-sibling::label\n                    [.=\"[trans]Choice&A[/trans]\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                /following-sibling::label\n                    [.=\"[trans]Choice&B[/trans]\"]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithLabelsAsFalse(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_label" => false, "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                /following-sibling::label\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                /following-sibling::label\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                /following-sibling::label\n                    [.=\"[trans]label.&a[/trans]\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                /following-sibling::label\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_2\"][@value=\"&c\"][not(@checked)]\n                /following-sibling::label\n                    [.=\"[trans]label.&c[/trans]\"]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithLabelsSetFalseByCallable(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_label" => Callable::new(|_| Ok(Value::Bool(false))).to_value(), "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                /following-sibling::label\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                /following-sibling::label\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithoutTranslation(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true, "choice_translation_domain" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                /following-sibling::label\n                    [.=\"Choice&A\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                /following-sibling::label\n                    [.=\"Choice&B\"]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testSingleChoiceExpandedAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_attr" => php_array!["Choice&B" => php_array!["class" => "foo&bar"]], "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                /following-sibling::label\n                    [.=\"[trans]Choice&A[/trans]\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)][@class=\"foo&bar form-check-input\"]\n                /following-sibling::label\n                    [.=\"[trans]Choice&B[/trans]\"]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithPlaceholder(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true, "placeholder" => "Test&Me", "required" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_placeholder\"][not(@checked)]\n                /following-sibling::label\n                    [.=\"[trans]Test&Me[/trans]\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@checked]\n                /following-sibling::label\n                    [.=\"[trans]Choice&A[/trans]\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][not(@checked)]\n                /following-sibling::label\n                    [.=\"[trans]Choice&B[/trans]\"]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithPlaceholderWithoutTranslation(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true, "required" => false, "choice_translation_domain" => false, "placeholder" => "Placeholder&Not&Translated"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_placeholder\"][not(@checked)]\n                /following-sibling::label\n                    [.=\"Placeholder&Not&Translated\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@checked]\n                /following-sibling::label\n                    [.=\"Choice&A\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][not(@checked)]\n                /following-sibling::label\n                    [.=\"Choice&B\"]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithBooleanValue(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::Bool(true), php_array!["choices" => php_array!["Choice&A" => "1", "Choice&B" => "0"], "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@checked]\n                /following-sibling::label\n                    [.=\"[trans]Choice&A[/trans]\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][not(@checked)]\n                /following-sibling::label\n                    [.=\"[trans]Choice&B[/trans]\"]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testMultipleChoiceExpanded(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a", "&c"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c"], "multiple" => true, "expanded" => true, "required" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@checked][not(@required)]\n                /following-sibling::label\n                    [.=\"[trans]Choice&A[/trans]\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][not(@checked)][not(@required)]\n                /following-sibling::label\n                    [.=\"[trans]Choice&B[/trans]\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_2\"][@checked][not(@required)]\n                /following-sibling::label\n                    [.=\"[trans]Choice&C[/trans]\"]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testMultipleChoiceExpandedWithLabelsAsFalse(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_label" => false, "multiple" => true, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                /following-sibling::label\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                /following-sibling::label\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                /following-sibling::label\n                    [.=\"[trans]label.&a[/trans]\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                /following-sibling::label\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_2\"][@value=\"&c\"][not(@checked)]\n                /following-sibling::label\n                    [.=\"[trans]label.&c[/trans]\"]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testMultipleChoiceExpandedWithLabelsSetFalseByCallable(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_label" => Callable::new(|_| Ok(Value::Bool(false))).to_value(), "multiple" => true, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                /following-sibling::label\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                /following-sibling::label\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testMultipleChoiceExpandedWithoutTranslation(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a", "&c"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c"], "multiple" => true, "expanded" => true, "required" => true, "choice_translation_domain" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@checked][not(@required)]\n                /following-sibling::label\n                    [.=\"Choice&A\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][not(@checked)][not(@required)]\n                /following-sibling::label\n                    [.=\"Choice&B\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_2\"][@checked][not(@required)]\n                /following-sibling::label\n                    [.=\"Choice&C\"]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testMultipleChoiceExpandedAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a", "&c"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c"], "choice_attr" => php_array!["Choice&B" => php_array!["class" => "foo&bar"]], "multiple" => true, "expanded" => true, "required" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@checked][not(@required)]\n                /following-sibling::label\n                    [.=\"[trans]Choice&A[/trans]\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][not(@checked)][not(@required)][@class=\"foo&bar form-check-input\"]\n                /following-sibling::label\n                    [.=\"[trans]Choice&B[/trans]\"]\n            ]\n        /following-sibling::div\n            [@class=\"form-check\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_2\"][@checked][not(@required)]\n                /following-sibling::label\n                    [.=\"[trans]Choice&C[/trans]\"]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testCheckedRadio(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\RadioType",
            Value::Bool(true),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"form-check\"]\n    [\n        ./input\n            [@id=\"my&id\"]\n            [@type=\"radio\"]\n            [@name=\"name\"]\n            [@class=\"my&class form-check-input\"]\n            [@checked=\"checked\"]\n            [@value=\"1\"]\n        /following-sibling::label\n            [@class=\"form-check-label required\"]\n    ]\n").unwrap();
}

pub fn testUncheckedRadio(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\RadioType",
            Value::Bool(false),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"form-check\"]\n    [\n        ./input\n            [@id=\"my&id\"]\n            [@type=\"radio\"]\n            [@name=\"name\"]\n            [@class=\"my&class form-check-input\"]\n            [not(@checked)]\n        /following-sibling::label\n            [@class=\"form-check-label required\"]\n    ]\n").unwrap();
}

pub fn testRadioWithValue(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\RadioType",
            Value::Bool(false),
            php_array!["value" => "foo&bar"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"form-check\"]\n    [\n        ./input\n            [@id=\"my&id\"]\n            [@type=\"radio\"]\n            [@name=\"name\"]\n            [@class=\"my&class form-check-input\"]\n            [@value=\"foo&bar\"]\n        /following-sibling::label\n            [@class=\"form-check-label required\"]\n            [@for=\"my&id\"]\n    ]\n").unwrap();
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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"form-group\"]\n    [\n        ./small[text() = \"[trans]really helpful text[/trans]\"]\n    ]\n", 1);
}

pub fn testButtonAttributeNameRepeatedIfTrue(c: &Case) {
    let form = c
        .factory
        .create_named(
            "button",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType",
            Value::Null,
            php_array!["attr" => php_array!["foo" => true]],
        )
        .unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    // foo="foo"
    assert_eq!(
        "<button type=\"button\" id=\"button\" name=\"button\" foo=\"foo\" class=\"btn-secondary btn\">[trans]Button[/trans]</button>",
        html
    );
}

pub fn testFile(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FileType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "n/a", "attr" => php_array!["class" => "my&class form-control-file"]], "/div\n    [@class=\"custom-file\"]\n    [\n        ./input\n            [@type=\"file\"]\n            [@name=\"name\"]\n        /following-sibling::label\n            [@for=\"name\"]\n    ]\n").unwrap();
}

pub fn testFileLabelIdNotDuplicated(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FileType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "n/a", "attr" => php_array!["class" => "my&class form-control-file"], "label_attr" => php_array!["id" => "label-id"]], "/div\n    [@class=\"custom-file\"]\n    [\n        ./input\n            [@type=\"file\"]\n            [@name=\"name\"]\n        /following-sibling::label\n            [@for=\"name\"][not(@id)]\n    ]\n").unwrap();
}

pub fn testFileWithPlaceholder(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FileType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "n/a", "attr" => php_array!["class" => "my&class form-control-file", "placeholder" => "Custom Placeholder"]], "/div\n    [@class=\"custom-file\"]\n    [\n        ./input\n            [@type=\"file\"]\n            [@name=\"name\"]\n        /following-sibling::label\n            [@for=\"name\" and text() = \"[trans]Custom Placeholder[/trans]\"]\n    ]\n").unwrap();
}

pub fn testRange(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\RangeType",
            Value::from(42_i64),
            php_array!["attr" => php_array!["min" => 5_i64]],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"range\"]\n    [@name=\"name\"]\n    [@value=\"42\"]\n    [@min=\"5\"]\n    [@class=\"my&class form-control-range\"]\n").unwrap();
}

pub fn testRangeWithMinMaxValues(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\RangeType",
            Value::from(42_i64),
            php_array!["attr" => php_array!["min" => 5_i64, "max" => 57_i64]],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"range\"]\n    [@name=\"name\"]\n    [@value=\"42\"]\n    [@min=\"5\"]\n    [@max=\"57\"]\n    [@class=\"my&class form-control-range\"]\n").unwrap();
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
    c.assert_matches_xpath(
        &html,
        "/legend\n    [@class=\"col-form-label required\"]\n    [.=\"[trans]Name[/trans]\"]\n",
        1,
    );
}

pub fn testMoney(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\MoneyType",
            Value::from(1234.56_f64),
            php_array!["currency" => "EUR"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"input-group \"]\n    [\n        ./div\n            [@class=\"input-group-prepend\"]\n            [\n                ./span\n                    [@class=\"input-group-text\"]\n                    [contains(.., \"€\")]\n            ]\n        /following-sibling::input\n            [@id=\"my&id\"]\n            [@type=\"text\"]\n            [@name=\"name\"]\n            [@class=\"my&class form-control\"]\n            [@value=\"1234.56\"]\n    ]\n").unwrap();
}

pub fn testPercent(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\PercentType",
            Value::from(0.1_f64),
            php_array!["rounding_mode" => i64::from(NumberFormatter::ROUND_CEILING)],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"input-group\"]\n    [\n        ./input\n            [@id=\"my&id\"]\n            [@type=\"text\"]\n            [@name=\"name\"]\n            [@class=\"my&class form-control\"]\n            [@value=\"10\"]\n            /following-sibling::div\n                [@class=\"input-group-append\"]\n                [\n                    ./span\n                    [@class=\"input-group-text\"]\n                    [contains(.., \"%\")]\n                ]\n    ]\n").unwrap();
}

pub fn testPercentNoSymbol(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\PercentType", Value::from(0.1_f64), php_array!["symbol" => false, "rounding_mode" => i64::from(NumberFormatter::ROUND_CEILING)]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/input\n    [@id=\"my&id\"]\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"10\"]\n").unwrap();
}

pub fn testPercentCustomSymbol(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\PercentType", Value::from(0.1_f64), php_array!["symbol" => "‱", "rounding_mode" => i64::from(NumberFormatter::ROUND_CEILING)]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"input-group\"]\n    [\n        ./input\n            [@id=\"my&id\"]\n            [@type=\"text\"]\n            [@name=\"name\"]\n            [@class=\"my&class form-control\"]\n            [@value=\"10\"]\n            /following-sibling::div\n                [@class=\"input-group-append\"]\n                [\n                    ./span\n                    [@class=\"input-group-text\"]\n                    [contains(.., \"‱\")]\n                ]\n    ]\n").unwrap();
}

pub fn testDateTimeWithError(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateTimeType",
            Value::Null,
            php_array!["input" => "string", "with_seconds" => false, "widget" => "choice"],
        )
        .unwrap();
    form.submit(Value::from(php_array!["date" => php_array!["year" => "2018", "month" => "2", "day" => "3"], "time" => php_array!["hour" => "4", "minute" => "5"]]), true).unwrap();
    form.add_error(FormError::message("[trans]Error![/trans]"))
        .unwrap();
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &php_array!["attr" => php_array!["class" => "my&class"]],
        "/div\n    [@class=\"my&class is-invalid form-inline\"]\n    [count(.//select)=5]\n",
    )
    .unwrap();
}

pub fn testDateWithError(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateType",
            Value::Null,
            php_array!["widget" => "choice"],
        )
        .unwrap();
    form.submit(
        Value::from(php_array!["year" => "2018", "month" => "2", "day" => "3"]),
        true,
    )
    .unwrap();
    form.add_error(FormError::message("[trans]Error![/trans]"))
        .unwrap();
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &php_array!["attr" => php_array!["class" => "my&class"]],
        "/div\n    [@class=\"my&class is-invalid form-inline\"]\n    [count(.//select)=3]\n",
    )
    .unwrap();
}

pub fn testTimeWithError(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TimeType",
            Value::Null,
            php_array!["widget" => "choice"],
        )
        .unwrap();
    form.submit(
        Value::from(php_array!["hour" => "4", "minute" => "5"]),
        true,
    )
    .unwrap();
    form.add_error(FormError::message("[trans]Error![/trans]"))
        .unwrap();
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &php_array!["attr" => php_array!["class" => "my&class"]],
        "/div\n    [@class=\"my&class is-invalid form-inline\"]\n    [count(.//select)=2]\n",
    )
    .unwrap();
}

pub fn testDateIntervalWithError(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateIntervalType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    form.submit(
        Value::from(php_array!["years" => "1", "months" => "2", "days" => "3"]),
        true,
    )
    .unwrap();
    form.add_error(FormError::message("[trans]Error![/trans]"))
        .unwrap();
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &php_array!["attr" => php_array!["class" => "my&class"]],
        "/div\n    [@class=\"my&class is-invalid form-inline\"]\n    [count(.//select)=3]\n",
    )
    .unwrap();
}
