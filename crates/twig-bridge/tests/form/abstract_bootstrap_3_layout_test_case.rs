//! Port of Tests/Extension/AbstractBootstrap3LayoutTestCase.php: the tests as functions over a
//! layout [`Case`], which the tests of each layout call.
//!
//! Generated from the PHP tests by a converter, with the tests it cannot
//! convert written by hand.
//!
//! Skipped upstream (n/a), so not here:
//! `testDateTimeWithWidgetSingleTextIgnoreDateAndTimeWidgets`.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/AbstractBootstrap3LayoutTestCase.php

use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_form::callable::Callable;
use symfony_form::form_error::FormError;

use super::form_layout_test_case::{Case, this_year};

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
        "/label\n    [@for=\"name\"]\n    [@class=\"control-label required\"]\n",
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
        "/label\n    [@for=\"name\"]\n    [@class=\"my&class control-label required\"]\n",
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
    c.assert_matches_xpath(&html, "/label\n    [@for=\"name\"]\n    [@class=\"my&class control-label required\"]\n    [.=\"[trans]Custom label[/trans]\"]\n", 1);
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
    c.assert_matches_xpath(&html, "/label\n    [@for=\"name\"]\n    [@class=\"my&class control-label required\"]\n    [.=\"[trans]Custom label[/trans]\"]\n", 1);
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
    c.assert_matches_xpath(&html, "/label[@for=\"name\"][@class=\"my&class control-label required\"][.=\"[trans]<b>Bolded label</b>[/trans]\"]", 1);
    c.assert_matches_xpath(
        &html,
        "/label[@for=\"name\"][@class=\"my&class control-label required\"]/b[.=\"Bolded label\"]",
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
    c.assert_matches_xpath(&html, "/label[@for=\"name\"][@class=\"my&class control-label required\"][.=\"[trans]<b>Bolded label</b>[/trans]\"]", 0);
    c.assert_matches_xpath(
        &html,
        "/label[@for=\"name\"][@class=\"my&class control-label required\"]/b[.=\"Bolded label\"]",
        1,
    );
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
    c.assert_matches_xpath(&html, "/span\n    [@id=\"name_help\"]\n    [@class=\"help-block\"]\n    [.=\"[trans]Help text test![/trans]\"]\n", 1);
}

pub fn testHelpAttr(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType", Value::Null, php_array!["help" => "Help text test!", "help_attr" => php_array!["class" => "class-test"]]).unwrap();
    let view = form.create_view(None).unwrap();
    let html = c.render_help(&view).unwrap();
    c.assert_matches_xpath(&html, "/span\n    [@id=\"name_help\"]\n    [@class=\"class-test help-block\"]\n    [.=\"[trans]Help text test![/trans]\"]\n", 1);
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
    c.assert_matches_xpath(&html, "/span\n    [@id=\"name_help\"]\n    [@class=\"help-block\"]\n    [.=\"[trans]Help <b>text</b> test![/trans]\"]\n", 1);
    c.assert_matches_xpath(
        &html,
        "/span\n    [@id=\"name_help\"]\n    [@class=\"help-block\"]\n    /b\n    [.=\"text\"]\n",
        0,
    );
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
    c.assert_matches_xpath(&html, "/span\n    [@id=\"name_help\"]\n    [@class=\"help-block\"]\n    [.=\"[trans]Help <b>text</b> test![/trans]\"]\n", 1);
    c.assert_matches_xpath(
        &html,
        "/span\n    [@id=\"name_help\"]\n    [@class=\"help-block\"]\n    /b\n    [.=\"text\"]\n",
        0,
    );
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
    c.assert_matches_xpath(&html, "/span\n    [@id=\"name_help\"]\n    [@class=\"help-block\"]\n    [.=\"[trans]Help <b>text</b> test![/trans]\"]\n", 0);
    c.assert_matches_xpath(
        &html,
        "/span\n    [@id=\"name_help\"]\n    [@class=\"help-block\"]\n    /b\n    [.=\"text\"]\n",
        1,
    );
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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"alert alert-danger\"]\n    [\n        ./ul\n            [@class=\"list-unstyled\"]\n            [\n                ./li\n                    [.=\" [trans]Error 1[/trans]\"]\n                    [\n                        ./span[@class=\"glyphicon glyphicon-exclamation-sign\"]\n                    ]\n                /following-sibling::li\n                    [.=\" [trans]Error 2[/trans]\"]\n                    [\n                        ./span[@class=\"glyphicon glyphicon-exclamation-sign\"]\n                    ]\n            ]\n            [count(./li)=2]\n    ]\n", 1);
}

pub fn testOverrideWidgetBlock(c: &Case) {
    // see custom_widgets.html.twig
    let form = c
        .factory
        .create_named(
            "text_id",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    c.assert_matches_xpath(&html, "/div\n    [\n        ./input\n        [@type=\"text\"]\n        [@id=\"text_id\"]\n        [@class=\"form-control\"]\n    ]\n    [@id=\"container\"]\n", 1);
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"checkbox\"]\n    [\n        ./label\n            [.=\" [trans]Name[/trans]\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name\"][@id=\"my&id\"][@class=\"my&class\"][@checked=\"checked\"][@value=\"1\"]\n            ]\n    ]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"checkbox\"]\n    [\n        ./label\n            [.=\" [trans]Name[/trans]\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name\"][@id=\"my&id\"][@class=\"my&class\"][not(@checked)]\n            ]\n    ]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"checkbox\"]\n    [\n        ./label\n            [.=\" [trans]Name[/trans]\"]\n            [\n                ./input[@type=\"checkbox\"][@name=\"name\"][@id=\"my&id\"][@class=\"my&class\"][@value=\"foo&bar\"]\n            ]\n    ]\n").unwrap();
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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"form-group\"]\n    [.//input[@aria-describedby=\"name_help\"]]\n    [\n        ./span[text() = \"[trans]really helpful text[/trans]\"]\n    ]\n", 1);
}

pub fn testSingleChoice(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSingleChoiceAttributesWithMainAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false, "attr" => php_array!["class" => "bar&baz"]]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "bar&baz"]], "/select\n    [@name=\"name\"]\n    [@class=\"bar&baz form-control\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSingleExpandedChoiceAttributesWithMainAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true, "attr" => php_array!["class" => "bar&baz"]]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "bar&baz"]], "/div\n    [@class=\"bar&baz\"]\n    [\n        ./div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" [trans]Choice&A[/trans]\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" [trans]Choice&B[/trans]\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testSelectWithSizeBiggerThanOneCanBeRequired(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::Null, php_array!["choices" => php_array!["a", "b"], "multiple" => false, "expanded" => false, "attr" => php_array!["size" => 2_i64]]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => ""]], "/select\n    [@name=\"name\"]\n    [@required=\"required\"]\n    [@size=\"2\"]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSingleChoiceWithoutTranslation(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false, "choice_translation_domain" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"Choice&A\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"Choice&B\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSingleChoiceWithPlaceholderWithoutTranslation(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false, "required" => false, "translation_domain" => false, "placeholder" => "Placeholder&Not&Translated"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [not(@required)]\n    [\n        ./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"Placeholder&Not&Translated\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"Choice&A\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"Choice&B\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_attr" => php_array!["Choice&B" => php_array!["class" => "foo&bar"]], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][@class=\"foo&bar\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSingleChoiceWithPreferred(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "preferred_choices" => php_array!["&b"], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["separator" => "-- sep --", "attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::option[@disabled=\"disabled\"][not(@selected)][.=\"-- sep --\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=4]\n").unwrap();
}

pub fn testSingleChoiceWithPreferredIsNotDuplicated(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "preferred_choices" => php_array!["&b"], "duplicate_preferred_choices" => false, "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["separator" => "-- sep --", "attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::option[@disabled=\"disabled\"][not(@selected)][.=\"-- sep --\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceWithSelectedPreferred(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "preferred_choices" => php_array!["&a"], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["separator" => "-- sep --", "attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&a\"][not(@selected)][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@disabled=\"disabled\"][not(@selected)][.=\"-- sep --\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=4]\n").unwrap();
}

pub fn testSingleChoiceWithPreferredAndNoSeparator(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "preferred_choices" => php_array!["&b"], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["separator" => Value::Null, "attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceWithPreferredAndBlankSeparator(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "preferred_choices" => php_array!["&b"], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["separator" => "", "attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::option[@disabled=\"disabled\"][not(@selected)][.=\"\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=4]\n").unwrap();
}

pub fn testChoiceWithOnlyPreferred(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "preferred_choices" => php_array!["&a", "&b"], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &php_array!["attr" => php_array!["class" => "my&class"]],
        "/select\n    [@class=\"my&class form-control\"]\n    [count(./option)=5]\n",
    )
    .unwrap();
}

pub fn testSingleChoiceNonRequired(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "required" => false, "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [not(@required)]\n    [\n        ./option[@value=\"\"][.=\"\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceNonRequiredNoneSelected(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::Null, php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "required" => false, "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [not(@required)]\n    [\n        ./option[@value=\"\"][.=\"\"]\n        /following-sibling::option[@value=\"&a\"][not(@selected)][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceNonRequiredWithPlaceholder(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false, "required" => false, "placeholder" => "Select&Anything&Not&Me"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [not(@required)]\n    [\n        ./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Select&Anything&Not&Me[/trans]\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceRequiredWithPlaceholderViaView(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "required" => true, "multiple" => false, "expanded" => false]).unwrap();
    // The hidden attribute is only defaulted for the "placeholder" option:
    // placeholders injected via view variables render without it.
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["placeholder" => "", "attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@required=\"required\"]\n    [\n        ./option[@value=\"\"][not(@selected)][not(@disabled)][not(@hidden)][.=\"\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceGrouped(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Group&1" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "Group&2" => php_array!["Choice&C" => "&c"]], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [./optgroup[@label=\"[trans]Group&1[/trans]\"]\n        [\n            ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n            /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n        ]\n        [count(./option)=2]\n    ]\n    [./optgroup[@label=\"[trans]Group&2[/trans]\"]\n        [./option[@value=\"&c\"][not(@selected)][.=\"[trans]Choice&C[/trans]\"]]\n        [count(./option)=1]\n    ]\n    [count(./optgroup)=2]\n").unwrap();
}

pub fn testMultipleChoice(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "required" => true, "multiple" => true, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name[]\"]\n    [@class=\"my&class form-control\"]\n    [@required=\"required\"]\n    [@multiple=\"multiple\"]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testMultipleChoiceAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_attr" => php_array!["Choice&B" => php_array!["class" => "foo&bar"]], "required" => true, "multiple" => true, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name[]\"]\n    [@class=\"my&class form-control\"]\n    [@required=\"required\"]\n    [@multiple=\"multiple\"]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][@class=\"foo&bar\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testMultipleChoiceSkipsPlaceholder(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => true, "expanded" => false, "placeholder" => "Test&Me"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name[]\"]\n    [@class=\"my&class form-control\"]\n    [@multiple=\"multiple\"]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testMultipleChoiceNonRequired(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "required" => false, "multiple" => true, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name[]\"]\n    [@class=\"my&class form-control\"]\n    [@multiple=\"multiple\"]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSingleChoiceExpanded(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" [trans]Choice&A[/trans]\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" [trans]Choice&B[/trans]\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithLabelsAsFalse(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_label" => false, "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" [trans]label.&a[/trans]\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" [trans]label.&c[/trans]\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_2\"][@value=\"&c\"][not(@checked)]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithLabelsSetFalseByCallable(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_label" => Callable::new(|_| Ok(Value::Bool(false))).to_value(), "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithoutTranslation(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true, "choice_translation_domain" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" Choice&A\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" Choice&B\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testSingleChoiceExpandedAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_attr" => php_array!["Choice&B" => php_array!["class" => "foo&bar"]], "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" [trans]Choice&A[/trans]\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" [trans]Choice&B[/trans]\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)][@class=\"foo&bar\"]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithPlaceholder(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true, "placeholder" => "Test&Me", "required" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" [trans]Test&Me[/trans]\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_placeholder\"][not(@checked)]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" [trans]Choice&A[/trans]\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@checked]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" [trans]Choice&B[/trans]\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][not(@checked)]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithPlaceholderWithoutTranslation(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true, "required" => false, "choice_translation_domain" => false, "placeholder" => "Placeholder&Not&Translated"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" Placeholder&Not&Translated\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_placeholder\"][not(@checked)]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" Choice&A\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@checked]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" Choice&B\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][not(@checked)]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithBooleanValue(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::Bool(true), php_array!["choices" => php_array!["Choice&A" => "1", "Choice&B" => "0"], "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" [trans]Choice&A[/trans]\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@checked]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"radio\"]\n            [\n                ./label\n                    [.=\" [trans]Choice&B[/trans]\"]\n                    [\n                        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][not(@checked)]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testMultipleChoiceExpanded(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a", "&c"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c"], "multiple" => true, "expanded" => true, "required" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"checkbox\"]\n            [\n                ./label\n                    [.=\" [trans]Choice&A[/trans]\"]\n                    [\n                        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@checked][not(@required)]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"checkbox\"]\n            [\n                ./label\n                    [.=\" [trans]Choice&B[/trans]\"]\n                    [\n                        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][not(@checked)][not(@required)]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"checkbox\"]\n            [\n                ./label\n                    [.=\" [trans]Choice&C[/trans]\"]\n                    [\n                        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_2\"][@checked][not(@required)]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testMultipleChoiceExpandedWithLabelsAsFalse(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_label" => false, "multiple" => true, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"checkbox\"]\n            [\n                ./label\n                    [\n                        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"checkbox\"]\n            [\n                ./label\n                    [\n                        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"checkbox\"]\n            [\n                ./label\n                    [.=\" [trans]label.&a[/trans]\"]\n                    [\n                        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"checkbox\"]\n            [\n                ./label\n                    [\n                        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"checkbox\"]\n            [\n                ./label\n                    [.=\" [trans]label.&c[/trans]\"]\n                    [\n                        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_2\"][@value=\"&c\"][not(@checked)]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testMultipleChoiceExpandedWithLabelsSetFalseByCallable(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_label" => Callable::new(|_| Ok(Value::Bool(false))).to_value(), "multiple" => true, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"checkbox\"]\n            [\n                ./label\n                    [\n                        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"checkbox\"]\n            [\n                ./label\n                    [\n                        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testMultipleChoiceExpandedWithoutTranslation(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a", "&c"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c"], "multiple" => true, "expanded" => true, "required" => true, "choice_translation_domain" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"checkbox\"]\n            [\n                ./label\n                    [.=\" Choice&A\"]\n                    [\n                        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@checked][not(@required)]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"checkbox\"]\n            [\n                ./label\n                    [.=\" Choice&B\"]\n                    [\n                        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][not(@checked)][not(@required)]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"checkbox\"]\n            [\n                ./label\n                    [.=\" Choice&C\"]\n                    [\n                        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_2\"][@checked][not(@required)]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testMultipleChoiceExpandedAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a", "&c"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c"], "choice_attr" => php_array!["Choice&B" => php_array!["class" => "foo&bar"]], "multiple" => true, "expanded" => true, "required" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@class=\"checkbox\"]\n            [\n                ./label\n                    [.=\" [trans]Choice&A[/trans]\"]\n                    [\n                        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@checked][not(@required)]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"checkbox\"]\n            [\n                ./label\n                    [.=\" [trans]Choice&B[/trans]\"]\n                    [\n                        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][not(@checked)][not(@required)][@class=\"foo&bar\"]\n                    ]\n            ]\n        /following-sibling::div\n            [@class=\"checkbox\"]\n            [\n                ./label\n                    [.=\" [trans]Choice&C[/trans]\"]\n                    [\n                        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_2\"][@checked][not(@required)]\n                    ]\n            ]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n").unwrap();
}

pub fn testCountry(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\CountryType",
            Value::from("AT"),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [./option[@value=\"AT\"][@selected=\"selected\"][.=\"Austria\"]]\n    [count(./option)>200]\n").unwrap();
}

pub fn testCountryWithPlaceholder(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\CountryType",
            Value::from("AT"),
            php_array!["placeholder" => "Select&Country", "required" => false],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Select&Country[/trans]\"]]\n    [./option[@value=\"AT\"][@selected=\"selected\"][.=\"Austria\"]]\n    [count(./option)>201]\n").unwrap();
}

pub fn testEmail(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\EmailType",
            Value::from("foo&bar"),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"email\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"foo&bar\"]\n    [not(@maxlength)]\n").unwrap();
}

pub fn testEmailWithMaxLength(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\EmailType",
            Value::from("foo&bar"),
            php_array!["attr" => php_array!["maxlength" => 123_i64]],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"email\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"foo&bar\"]\n    [@maxlength=\"123\"]\n").unwrap();
}

pub fn testHidden(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\HiddenType",
            Value::from("foo&bar"),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"hidden\"]\n    [@name=\"name\"]\n    [@class=\"my&class\"]\n    [@value=\"foo&bar\"]\n").unwrap();
}

pub fn testDisabled(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            php_array!["disabled" => true],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@disabled=\"disabled\"]\n").unwrap();
}

pub fn testLanguage(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\LanguageType",
            Value::from("de"),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [./option[@value=\"de\"][@selected=\"selected\"][.=\"German\"]]\n    [count(./option)>200]\n").unwrap();
}

pub fn testLocale(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\LocaleType",
            Value::from("de_AT"),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [./option[@value=\"de_AT\"][@selected=\"selected\"][.=\"German (Austria)\"]]\n    [count(./option)>200]\n").unwrap();
}

pub fn testPassword(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\PasswordType",
            Value::from("foo&bar"),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"password\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n").unwrap();
}

pub fn testPasswordSubmittedWithNotAlwaysEmpty(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\PasswordType",
            Value::Null,
            php_array!["always_empty" => false],
        )
        .unwrap();
    form.submit(Value::from("foo&bar"), true).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"password\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"foo&bar\"]\n").unwrap();
}

pub fn testPasswordWithMaxLength(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\PasswordType",
            Value::from("foo&bar"),
            php_array!["attr" => php_array!["maxlength" => 123_i64]],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"password\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@maxlength=\"123\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"radio\"]\n    [\n        ./label\n            [@class=\"required\"]\n            [\n                ./input\n                    [@id=\"my&id\"]\n                    [@type=\"radio\"]\n                    [@name=\"name\"]\n                    [@class=\"my&class\"]\n                    [@checked=\"checked\"]\n                    [@value=\"1\"]\n            ]\n    ]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"radio\"]\n    [\n        ./label\n            [@class=\"required\"]\n            [\n                ./input\n                    [@id=\"my&id\"]\n                    [@type=\"radio\"]\n                    [@name=\"name\"]\n                    [@class=\"my&class\"]\n                    [not(@checked)]\n            ]\n    ]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"radio\"]\n    [\n        ./label\n            [@class=\"required\"]\n            [\n                ./input\n                    [@id=\"my&id\"]\n                    [@type=\"radio\"]\n                    [@name=\"name\"]\n                    [@class=\"my&class\"]\n                    [@value=\"foo&bar\"]\n            ]\n    ]\n").unwrap();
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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"form-group\"]\n    [.//input[@aria-describedby=\"name_help\"]]\n    [\n        ./span[text() = \"[trans]really helpful text[/trans]\"]\n    ]\n", 1);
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"range\"]\n    [@name=\"name\"]\n    [@value=\"42\"]\n    [@min=\"5\"]\n    [@class=\"my&class form-control\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"range\"]\n    [@name=\"name\"]\n    [@value=\"42\"]\n    [@min=\"5\"]\n    [@max=\"57\"]\n    [@class=\"my&class form-control\"]\n").unwrap();
}

pub fn testTextarea(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextareaType",
            Value::from("foo&bar"),
            php_array!["attr" => php_array!["pattern" => "foo"]],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/textarea\n    [@name=\"name\"]\n    [not(@pattern)]\n    [@class=\"my&class form-control\"]\n    [.=\"foo&bar\"]\n").unwrap();
}

pub fn testText(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::from("foo&bar"),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"foo&bar\"]\n    [not(@maxlength)]\n").unwrap();
}

pub fn testTextWithMaxLength(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::from("foo&bar"),
            php_array!["attr" => php_array!["maxlength" => 123_i64]],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"foo&bar\"]\n    [@maxlength=\"123\"]\n").unwrap();
}

pub fn testSearch(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\SearchType",
            Value::from("foo&bar"),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"search\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"foo&bar\"]\n    [not(@maxlength)]\n").unwrap();
}

pub fn testTimezone(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TimezoneType",
            Value::from("Europe/Vienna"),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [not(@required)]\n    [./option[@value=\"Europe/Vienna\"][@selected=\"selected\"][.=\"Europe / Vienna\"]]\n    [count(.//option)>200]\n").unwrap();
}

pub fn testTimezoneWithPlaceholder(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TimezoneType",
            Value::Null,
            php_array!["placeholder" => "Select&Timezone", "required" => false],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@class=\"my&class form-control\"]\n    [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Select&Timezone[/trans]\"]]\n    [count(.//option)>201]\n").unwrap();
}

pub fn testUrlWithDefaultProtocol(c: &Case) {
    let url = Value::from("http://www.example.com?foo1=bar1&foo2=bar2");
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\UrlType",
            url,
            php_array!["default_protocol" => "http"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"http://www.example.com?foo1=bar1&foo2=bar2\"]\n    [@inputmode=\"url\"]\n").unwrap();
}

pub fn testUrlWithoutDefaultProtocol(c: &Case) {
    let url = Value::from("http://www.example.com?foo1=bar1&foo2=bar2");
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\UrlType",
            url,
            php_array!["default_protocol" => Value::Null],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"url\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"http://www.example.com?foo1=bar1&foo2=bar2\"]\n").unwrap();
}

pub fn testButton(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/button[@type=\"button\"][@name=\"name\"][.=\"[trans]Name[/trans]\"][@class=\"my&class btn\"]").unwrap();
}

pub fn testButtonlabelWithoutTranslation(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType",
            Value::Null,
            php_array!["translation_domain" => false],
        )
        .unwrap();
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &php_array!["attr" => php_array!["class" => "my&class"]],
        "/button[@type=\"button\"][@name=\"name\"][.=\"Name\"][@class=\"my&class btn\"]",
    )
    .unwrap();
}

pub fn testButtonLabelHtmlDefaultIsFalse(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType",
            Value::Null,
            php_array!["label" => "<b>Click here!</b>"],
        )
        .unwrap();
    let html = c
        .render_widget(
            &form.create_view(None).unwrap(),
            php_array!["attr" => php_array!["class" => "my&class"]],
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/button[@type=\"button\"][@name=\"name\"][.=\"[trans]<b>Click here!</b>[/trans]\"][@class=\"my&class btn\"]", 1);
    c.assert_matches_xpath(
        &html,
        "/button[@type=\"button\"][@name=\"name\"][@class=\"my&class btn\"]/b[.=\"Click here!\"]",
        0,
    );
}

pub fn testButtonLabelHtmlIsTrue(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType",
            Value::Null,
            php_array!["label" => "<b>Click here!</b>", "label_html" => true],
        )
        .unwrap();
    let html = c
        .render_widget(
            &form.create_view(None).unwrap(),
            php_array!["attr" => php_array!["class" => "my&class"]],
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/button[@type=\"button\"][@name=\"name\"][.=\"[trans]<b>Click here!</b>[/trans]\"][@class=\"my&class btn\"]", 0);
    c.assert_matches_xpath(
        &html,
        "/button[@type=\"button\"][@name=\"name\"][@class=\"my&class btn\"]/b[.=\"Click here!\"]",
        1,
    );
}

pub fn testSubmit(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\SubmitType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &php_array!["attr" => php_array!["class" => "my&class"]],
        "/button[@type=\"submit\"][@name=\"name\"][@class=\"my&class btn\"]",
    )
    .unwrap();
}

pub fn testReset(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ResetType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &php_array!["attr" => php_array!["class" => "my&class"]],
        "/button[@type=\"reset\"][@name=\"name\"][@class=\"my&class btn\"]",
    )
    .unwrap();
}

pub fn testWidgetAttributes(c: &Case) {
    let form = c.factory.create_named("text", "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType", Value::from("value"), php_array!["required" => true, "disabled" => true, "attr" => php_array!["readonly" => true, "maxlength" => 10_i64, "pattern" => "\\d+", "class" => "foobar", "data-foo" => "bar"]]).unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    // compare plain HTML to check the whitespace
    assert_eq!(
        "<input type=\"text\" id=\"text\" name=\"text\" disabled=\"disabled\" required=\"required\" readonly=\"readonly\" maxlength=\"10\" pattern=\"\\d+\" class=\"foobar form-control\" data-foo=\"bar\" value=\"value\" />",
        html
    );
}

pub fn testWidgetAttributeNameRepeatedIfTrue(c: &Case) {
    let form = c
        .factory
        .create_named(
            "text",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::from("value"),
            php_array!["attr" => php_array!["foo" => true]],
        )
        .unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    // foo="foo"
    assert_eq!(
        "<input type=\"text\" id=\"text\" name=\"text\" required=\"required\" foo=\"foo\" class=\"form-control\" value=\"value\" />",
        html
    );
}

pub fn testButtonAttributes(c: &Case) {
    let form = c.factory.create_named("button", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType", Value::Null, php_array!["disabled" => true, "attr" => php_array!["class" => "foobar", "data-foo" => "bar"]]).unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    // compare plain HTML to check the whitespace
    assert_eq!(
        "<button type=\"button\" id=\"button\" name=\"button\" disabled=\"disabled\" class=\"foobar btn\" data-foo=\"bar\">[trans]Button[/trans]</button>",
        html
    );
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
        "<button type=\"button\" id=\"button\" name=\"button\" foo=\"foo\" class=\"btn-default btn\">[trans]Button[/trans]</button>",
        html
    );
}

pub fn testTel(c: &Case) {
    let tel = Value::from("0102030405");
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TelType",
            tel,
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"tel\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"0102030405\"]\n").unwrap();
}

pub fn testColor(c: &Case) {
    let color = Value::from("#0000ff");
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ColorType",
            color,
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"color\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"#0000ff\"]\n").unwrap();
}

pub fn testSingleChoiceRequiredWithPlaceholder(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType",
            Value::from("&a"),
            php_array![
                "choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"],
                "required" => true,
                "multiple" => false,
                "expanded" => false,
                "placeholder" => "Test&Me",
            ],
        )
        .unwrap();

    // The "disabled" attribute was removed again due to a bug in the
    // BlackBerry 10 browser.
    // See https://github.com/symfony/symfony/pull/7678
    let placeholder_hidden = if c.is_required_placeholder_hidden_by_default() {
        "[@hidden=\"hidden\"]"
    } else {
        "[not(@hidden)]"
    };
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &php_array!["attr" => php_array!["class" => "my&class"]],
        &format!(
            "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@required=\"required\"]\n    [\n        ./option[@value=\"\"][not(@selected)][not(@disabled)]{placeholder_hidden}[.=\"[trans]Test&Me[/trans]\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n"
        ),
    )
    .unwrap();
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
        "/label\n    [@class=\"control-label required\"]\n    [.=\"[trans]Name[/trans]\"]\n",
        1,
    );
}

pub fn testDateTime(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateTimeType",
            Value::from(format!("{}-02-03 04:05:06", this_year())),
            php_array!["input" => "string", "with_seconds" => false, "widget" => "choice"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], &format!("/div\n    [\n        ./select\n            [@id=\"name_date_month\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"2\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_date_day\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"3\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_date_year\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"{}\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_time_hour\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"4\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_time_minute\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"5\"][@selected=\"selected\"]]\n    ]\n    [count(.//select)=5]\n", this_year())).unwrap();
}

pub fn testDateTimeWithPlaceholderGlobal(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateTimeType", Value::Null, php_array!["input" => "string", "placeholder" => "Change&Me", "required" => false, "widget" => "choice"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"my&class form-inline\"]\n    [\n        ./select\n            [@id=\"name_date_month\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n        /following-sibling::select\n            [@id=\"name_date_day\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n        /following-sibling::select\n            [@id=\"name_date_year\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n        /following-sibling::select\n            [@id=\"name_time_hour\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"\"][.=\"[trans]Change&Me[/trans]\"]]\n        /following-sibling::select\n            [@id=\"name_time_minute\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"\"][.=\"[trans]Change&Me[/trans]\"]]\n    ]\n    [count(.//select)=5]\n").unwrap();
}

pub fn testDateTimeWithHourAndMinute(c: &Case) {
    let data = php_array!["year" => this_year(), "month" => "2", "day" => "3", "hour" => "4", "minute" => "5"];
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateTimeType",
            Value::from(data),
            php_array!["input" => "array", "required" => false, "widget" => "choice"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], &format!("/div\n    [@class=\"my&class form-inline\"]\n    [\n        ./select\n            [@id=\"name_date_month\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"2\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_date_day\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"3\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_date_year\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"{}\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_time_hour\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"4\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_time_minute\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"5\"][@selected=\"selected\"]]\n    ]\n    [count(.//select)=5]\n", this_year())).unwrap();
}

pub fn testDateTimeWithSeconds(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateTimeType",
            Value::from(format!("{}-02-03 04:05:06", this_year())),
            php_array!["input" => "string", "with_seconds" => true, "widget" => "choice"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], &format!("/div\n    [@class=\"my&class form-inline\"]\n    [\n        ./select\n            [@id=\"name_date_month\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"2\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_date_day\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"3\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_date_year\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"{}\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_time_hour\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"4\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_time_minute\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"5\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_time_second\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"6\"][@selected=\"selected\"]]\n    ]\n    [count(.//select)=6]\n", this_year())).unwrap();
}

pub fn testDateTimeSingleText(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateTimeType", Value::from("2011-02-03 04:05:06"), php_array!["input" => "string", "date_widget" => "single_text", "time_widget" => "single_text"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"my&class form-inline\"]\n    [\n        ./input\n            [@type=\"date\"]\n            [@id=\"name_date\"]\n            [@name=\"name[date]\"]\n            [@class=\"form-control\"]\n            [@value=\"2011-02-03\"]\n        /following-sibling::input\n            [@type=\"time\"]\n            [@id=\"name_time\"]\n            [@name=\"name[time]\"]\n            [@class=\"form-control\"]\n            [@value=\"04:05\"]\n    ]\n").unwrap();
}

pub fn testDateTimeWithWidgetSingleText(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateTimeType", Value::from("2011-02-03 04:05:06"), php_array!["input" => "string", "widget" => "single_text", "model_timezone" => "UTC", "view_timezone" => "UTC"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"datetime-local\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"2011-02-03T04:05\"]\n").unwrap();
}

pub fn testDateChoice(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateType",
            Value::from(format!("{}-02-03", this_year())),
            php_array!["input" => "string", "widget" => "choice"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], &format!("/div\n    [@class=\"my&class form-inline\"]\n    [\n        ./select\n            [@id=\"name_month\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"2\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_day\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"3\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_year\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"{}\"][@selected=\"selected\"]]\n    ]\n    [count(./select)=3]\n", this_year())).unwrap();
}

pub fn testDateChoiceWithPlaceholderGlobal(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateType", Value::Null, php_array!["input" => "string", "widget" => "choice", "placeholder" => "Change&Me", "required" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"my&class form-inline\"]\n    [\n        ./select\n            [@id=\"name_month\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n        /following-sibling::select\n            [@id=\"name_day\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n        /following-sibling::select\n            [@id=\"name_year\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n    ]\n    [count(./select)=3]\n").unwrap();
}

pub fn testDateChoiceWithPlaceholderOnYear(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateType", Value::Null, php_array!["input" => "string", "widget" => "choice", "required" => false, "placeholder" => php_array!["year" => "Change&Me"]]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"my&class form-inline\"]\n    [\n        ./select\n            [@id=\"name_month\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"1\"]]\n        /following-sibling::select\n            [@id=\"name_day\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"1\"]]\n        /following-sibling::select\n            [@id=\"name_year\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n    ]\n    [count(./select)=3]\n").unwrap();
}

pub fn testDateText(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateType",
            Value::from("2011-02-03"),
            php_array!["input" => "string", "widget" => "text"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"my&class form-inline\"]\n    [\n        ./input\n            [@id=\"name_month\"]\n            [@type=\"text\"]\n            [@class=\"form-control\"]\n            [@value=\"2\"]\n        /following-sibling::input\n            [@id=\"name_day\"]\n            [@type=\"text\"]\n            [@class=\"form-control\"]\n            [@value=\"3\"]\n        /following-sibling::input\n            [@id=\"name_year\"]\n            [@type=\"text\"]\n            [@class=\"form-control\"]\n            [@value=\"2011\"]\n    ]\n    [count(./input)=3]\n").unwrap();
}

pub fn testDateSingleText(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateType",
            Value::from("2011-02-03"),
            php_array!["input" => "string", "widget" => "single_text"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"date\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"2011-02-03\"]\n").unwrap();
}

pub fn testBirthDay(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\BirthdayType",
            Value::from("2000-02-03"),
            php_array!["input" => "string", "widget" => "choice"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"my&class form-inline\"]\n    [\n        ./select\n            [@id=\"name_month\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"2\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_day\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"3\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_year\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"2000\"][@selected=\"selected\"]]\n    ]\n    [count(./select)=3]\n").unwrap();
}

pub fn testBirthDayWithPlaceholder(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\BirthdayType", Value::from("1950-01-01"), php_array!["input" => "string", "placeholder" => "", "required" => false, "widget" => "choice"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"my&class form-inline\"]\n    [\n        ./select\n            [@id=\"name_month\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"\"]]\n            [./option[@value=\"1\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_day\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"\"]]\n            [./option[@value=\"1\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_year\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"\"]]\n            [./option[@value=\"1950\"][@selected=\"selected\"]]\n    ]\n    [count(./select)=3]\n").unwrap();
}

pub fn testInteger(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\IntegerType",
            Value::from(123_i64),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"number\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"123\"]\n").unwrap();
}

pub fn testIntegerTypeWithGroupingRendersAsTextInput(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\IntegerType",
            Value::from(123_i64),
            php_array!["grouping" => true],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"123\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"input-group\"]\n    [\n        ./span\n            [@class=\"input-group-addon\"]\n            [contains(.., \"€\")]\n        /following-sibling::input\n            [@id=\"my&id\"]\n            [@type=\"text\"]\n            [@name=\"name\"]\n            [@class=\"my&class form-control\"]\n            [@value=\"1234.56\"]\n    ]\n").unwrap();
}

pub fn testMoneyWithoutCurrency(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\MoneyType",
            Value::from(1234.56_f64),
            php_array!["currency" => false],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/input\n    [@id=\"my&id\"]\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"1234.56\"]\n    [not(preceding-sibling::*)]\n    [not(following-sibling::*)]\n").unwrap();
}

pub fn testNumber(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\NumberType",
            Value::from(1234.56_f64),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"1234.56\"]\n").unwrap();
}

pub fn testRenderNumberWithHtml5NumberType(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\NumberType",
            Value::from(1234.56_f64),
            php_array!["html5" => true],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"number\"]\n    [@step=\"any\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"1234.56\"]\n").unwrap();
}

pub fn testRenderNumberWithHtml5NumberTypeAndStepAttribute(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\NumberType",
            Value::from(1234.56_f64),
            php_array!["html5" => true, "attr" => php_array!["step" => "0.1"]],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"number\"]\n    [@step=\"0.1\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"1234.56\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"input-group\"]\n    [\n        ./input\n            [@id=\"my&id\"]\n            [@type=\"text\"]\n            [@name=\"name\"]\n            [@class=\"my&class form-control\"]\n            [@value=\"10\"]\n        /following-sibling::span\n            [@class=\"input-group-addon\"]\n            [contains(.., \"%\")]\n    ]\n").unwrap();
}

pub fn testPercentNoSymbol(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\PercentType", Value::from(0.1_f64), php_array!["symbol" => false, "rounding_mode" => i64::from(NumberFormatter::ROUND_CEILING)]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/input\n    [@id=\"my&id\"]\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"10\"]\n").unwrap();
}

pub fn testPercentCustomSymbol(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\PercentType", Value::from(0.1_f64), php_array!["symbol" => "‱", "rounding_mode" => i64::from(NumberFormatter::ROUND_CEILING)]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"input-group\"]\n    [\n        ./input\n            [@id=\"my&id\"]\n            [@type=\"text\"]\n            [@name=\"name\"]\n            [@class=\"my&class form-control\"]\n            [@value=\"10\"]\n        /following-sibling::span\n            [@class=\"input-group-addon\"]\n            [contains(.., \"‱\")]\n    ]\n").unwrap();
}

pub fn testTime(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TimeType",
            Value::from("04:05:06"),
            php_array!["input" => "string", "with_seconds" => false, "widget" => "choice"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"my&class form-inline\"]\n    [\n        ./select\n            [@id=\"name_hour\"]\n            [@class=\"form-control\"]\n            [not(@size)]\n            [./option[@value=\"4\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_minute\"]\n            [@class=\"form-control\"]\n            [not(@size)]\n            [./option[@value=\"5\"][@selected=\"selected\"]]\n    ]\n    [count(./select)=2]\n").unwrap();
}

pub fn testTimeWithSeconds(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TimeType",
            Value::from("04:05:06"),
            php_array!["input" => "string", "with_seconds" => true, "widget" => "choice"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"my&class form-inline\"]\n    [\n        ./select\n            [@id=\"name_hour\"]\n            [@class=\"form-control\"]\n            [not(@size)]\n            [./option[@value=\"4\"][@selected=\"selected\"]]\n            [count(./option)>23]\n        /following-sibling::select\n            [@id=\"name_minute\"]\n            [@class=\"form-control\"]\n            [not(@size)]\n            [./option[@value=\"5\"][@selected=\"selected\"]]\n            [count(./option)>59]\n        /following-sibling::select\n            [@id=\"name_second\"]\n            [@class=\"form-control\"]\n            [not(@size)]\n            [./option[@value=\"6\"][@selected=\"selected\"]]\n            [count(./option)>59]\n    ]\n    [count(./select)=3]\n").unwrap();
}

pub fn testTimeText(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TimeType",
            Value::from("04:05:06"),
            php_array!["input" => "string", "widget" => "text"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"my&class form-inline\"]\n    [\n        ./input\n            [@type=\"text\"]\n            [@id=\"name_hour\"]\n            [@name=\"name[hour]\"]\n            [@class=\"form-control\"]\n            [@value=\"04\"]\n            [@required=\"required\"]\n            [not(@size)]\n        /following-sibling::input\n            [@type=\"text\"]\n            [@id=\"name_minute\"]\n            [@name=\"name[minute]\"]\n            [@class=\"form-control\"]\n            [@value=\"05\"]\n            [@required=\"required\"]\n            [not(@size)]\n    ]\n    [count(./input)=2]\n").unwrap();
}

pub fn testTimeSingleText(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TimeType",
            Value::from("04:05:06"),
            php_array!["input" => "string", "widget" => "single_text"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"time\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"04:05\"]\n    [not(@size)]\n").unwrap();
}

pub fn testTimeWithPlaceholderGlobal(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\TimeType", Value::Null, php_array!["input" => "string", "placeholder" => "Change&Me", "required" => false, "widget" => "choice"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"my&class form-inline\"]\n    [\n        ./select\n            [@id=\"name_hour\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n            [count(./option)>24]\n        /following-sibling::select\n            [@id=\"name_minute\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n            [count(./option)>60]\n    ]\n    [count(./select)=2]\n").unwrap();
}

pub fn testTimeWithPlaceholderOnYear(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\TimeType", Value::Null, php_array!["input" => "string", "required" => false, "placeholder" => php_array!["hour" => "Change&Me"], "widget" => "choice"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"my&class form-inline\"]\n    [\n        ./select\n            [@id=\"name_hour\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n            [count(./option)>24]\n        /following-sibling::select\n            [@id=\"name_minute\"]\n            [./option[@value=\"1\"]]\n            [count(./option)>59]\n    ]\n    [count(./select)=2]\n").unwrap();
}

pub fn testWeekSingleText(c: &Case) {
    let form = c
        .factory
        .create_named(
            "holidays",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\WeekType",
            Value::from("1970-W01"),
            php_array!["input" => "string", "widget" => "single_text"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"week\"]\n    [@name=\"holidays\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"1970-W01\"]\n    [not(@maxlength)]\n").unwrap();
}

pub fn testWeekSingleTextNoHtml5(c: &Case) {
    let form = c
        .factory
        .create_named(
            "holidays",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\WeekType",
            Value::from("1970-W01"),
            php_array!["input" => "string", "widget" => "single_text", "html5" => false],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"text\"]\n    [@name=\"holidays\"]\n    [@class=\"my&class form-control\"]\n    [@value=\"1970-W01\"]\n    [not(@maxlength)]\n").unwrap();
}

pub fn testWeekChoices(c: &Case) {
    let data = php_array!["year" => this_year().parse::<i64>().unwrap(), "week" => 1_i64];
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\WeekType",
            Value::from(data.clone()),
            php_array!["input" => "array", "widget" => "choice"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], &format!("/div\n    [@class=\"my&class\"]\n    [\n        ./select\n            [@id=\"name_year\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"{}\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_week\"]\n            [@class=\"form-control\"]\n            [./option[@value=\"{}\"][@selected=\"selected\"]]\n    ]\n    [count(.//select)=2]", data.get(&"year".into()).unwrap().to_php_string().unwrap(), data.get(&"week".into()).unwrap().to_php_string().unwrap())).unwrap();
}

pub fn testWeekText(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\WeekType",
            Value::from("2000-W01"),
            php_array!["input" => "string", "widget" => "text"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"my&class\"]\n    [\n        ./input\n            [@id=\"name_year\"]\n            [@type=\"number\"]\n            [@class=\"form-control\"]\n            [@value=\"2000\"]\n        /following-sibling::input\n            [@id=\"name_week\"]\n            [@type=\"number\"]\n            [@class=\"form-control\"]\n            [@value=\"1\"]\n    ]\n    [count(./input)=2]\n").unwrap();
}

/// Renders the row of a field with two errors and a help text, whose
/// element `element` must name the help and each error.
fn assert_row_names_its_errors(c: &Case, type_: &str, options: PhpArray, element: &str) {
    let form = c
        .factory
        .create_named("name", type_, Value::Null, options)
        .unwrap();
    form.add_error(FormError::message("[trans]Error 1[/trans]"))
        .unwrap();
    form.add_error(FormError::message("[trans]Error 2[/trans]"))
        .unwrap();
    let html = c
        .render_row(
            &form.create_view(None).unwrap(),
            php_array!["help" => "really helpful text"],
        )
        .unwrap();

    c.assert_matches_xpath(
        &html,
        &format!("//{element}[@id=\"name\"][@aria-invalid=\"true\"][starts-with(@aria-describedby, \"name_help\")]"),
        1,
    );
    c.assert_matches_xpath(
        &html,
        &format!("//*[starts-with(@id, \"name_error\")][not(contains(//{element}[@id=\"name\"]/@aria-describedby, @id))]"),
        0,
    );
}

pub fn testCheckboxRowWithErrors(c: &Case) {
    assert_row_names_its_errors(
        c,
        "Symfony\\Component\\Form\\Extension\\Core\\Type\\CheckboxType",
        PhpArray::new(),
        "input",
    );
}

pub fn testRadioRowWithErrors(c: &Case) {
    assert_row_names_its_errors(
        c,
        "Symfony\\Component\\Form\\Extension\\Core\\Type\\RadioType",
        PhpArray::new(),
        "input",
    );
}

pub fn testExpandedChoiceRowWithErrors(c: &Case) {
    let options = php_array!["choices" => php_array!["foo" => "bar"], "expanded" => true];
    assert_row_names_its_errors(
        c,
        "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType",
        options,
        "div",
    );
}
