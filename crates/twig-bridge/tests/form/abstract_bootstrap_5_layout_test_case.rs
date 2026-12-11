//! Port of Tests/Extension/AbstractBootstrap5LayoutTestCase.php: the tests as functions over a
//! layout [`Case`], which the tests of each layout call.
//!
//! Generated from the PHP tests by a converter, with the tests it cannot
//! convert written by hand.
//!
//! Not here (pending): the tests of the form types that are not ported
//! yet (`DateType`, `DateIntervalType`, `DateTimeType`, `BirthdayType`,
//! `TimeType`, `WeekType`, `IntegerType`, `NumberType`, `PercentType`,
//! `MoneyType`).
//!
//! Skipped upstream (n/a), so not here: `testErrors`, `testErrorWithNoLabel`,
//! `testFileLabelIdNotDuplicated` and `testFileWithPlaceholder`.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/AbstractBootstrap5LayoutTestCase.php

use php_value::{PhpArray, Value, php_array};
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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"mb-3\"]\n    [\n        ./label[@for=\"name\"]\n        /following-sibling::input[@id=\"name\"]\n        /following-sibling::div\n            [@class=\"invalid-feedback d-block\"]\n            [.=\"[trans]Error![/trans]\"]\n    ]\n    [count(./div)=1]\n", 1);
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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"mb-5\"]\n    [\n        ./label[@for=\"name\"]\n        /following-sibling::input[@id=\"name\"]\n        /following-sibling::div\n            [@class=\"invalid-feedback d-block\"]\n            [.=\"[trans]Error![/trans]\"]\n    ]\n    [count(./div)=1]\n", 1);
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
        "/label\n    [@for=\"name\"]\n    [@class=\"form-label required\"]\n",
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
        "/label\n    [@for=\"name\"]\n    [@class=\"my&class form-label required\"]\n",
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
    c.assert_matches_xpath(&html, "/label\n    [@for=\"name\"]\n    [@class=\"my&class form-label required\"]\n    [.=\"[trans]Custom label[/trans]\"]\n", 1);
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
    c.assert_matches_xpath(&html, "/label\n    [@for=\"name\"]\n    [@class=\"my&class form-label required\"]\n    [.=\"[trans]Custom label[/trans]\"]\n", 1);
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
    c.assert_matches_xpath(&html, "/label[@for=\"name\"][@class=\"my&class form-label required\"][.=\"[trans]<b>Bolded label</b>[/trans]\"]", 1);
    c.assert_matches_xpath(
        &html,
        "/label[@for=\"name\"][@class=\"my&class form-label required\"]/b[.=\"Bolded label\"]",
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
    c.assert_matches_xpath(&html, "/label[@for=\"name\"][@class=\"my&class form-label required\"][.=\"[trans]<b>Bolded label</b>[/trans]\"]", 0);
    c.assert_matches_xpath(
        &html,
        "/label[@for=\"name\"][@class=\"my&class form-label required\"]/b[.=\"Bolded label\"]",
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
    c.assert_matches_xpath(&html, "/div\n    [@id=\"name_help\"]\n    [@class=\"form-text mb-0 help-text\"]\n    [.=\"[trans]Help text test![/trans]\"]\n", 1);
}

pub fn testHelpAttr(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType", Value::Null, php_array!["help" => "Help text test!", "help_attr" => php_array!["class" => "class-test"]]).unwrap();
    let view = form.create_view(None).unwrap();
    let html = c.render_help(&view).unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@id=\"name_help\"]\n    [@class=\"class-test form-text mb-0 help-text\"]\n    [.=\"[trans]Help text test![/trans]\"]\n", 1);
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
    c.assert_matches_xpath(&html, "/div\n    [@id=\"name_help\"]\n    [@class=\"form-text mb-0 help-text\"]\n    [.=\"[trans]Help <b>text</b> test![/trans]\"]\n", 1);
    c.assert_matches_xpath(&html, "/div\n    [@id=\"name_help\"]\n    [@class=\"form-text mb-0 help-text\"]\n    /b\n    [.=\"text\"]\n", 0);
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
    c.assert_matches_xpath(&html, "/div\n    [@id=\"name_help\"]\n    [@class=\"form-text mb-0 help-text\"]\n    [.=\"[trans]Help <b>text</b> test![/trans]\"]\n", 1);
    c.assert_matches_xpath(&html, "/div\n    [@id=\"name_help\"]\n    [@class=\"form-text mb-0 help-text\"]\n    /b\n    [.=\"text\"]\n", 0);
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
    let html = c.render_help(&form.create_view(None).unwrap()).unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@id=\"name_help\"]\n    [@class=\"form-text mb-0 help-text\"]\n    [.=\"[trans]Help <b>text</b> test![/trans]\"]\n", 0);
    c.assert_matches_xpath(&html, "/div\n    [@id=\"name_help\"]\n    [@class=\"form-text mb-0 help-text\"]\n    /b\n    [.=\"text\"]\n", 1);
}

pub fn testRootErrors(c: &Case) {
    let form = c
        .factory
        .create_named("", FORM_TYPE, Value::Null, PhpArray::new())
        .unwrap();
    form.add_error(FormError::message("[trans]Error 1[/trans]"))
        .unwrap();
    form.add_error(FormError::message("[trans]Error 2[/trans]"))
        .unwrap();
    let html = c.render_errors(&form.create_view(None).unwrap()).unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"alert alert-danger d-block\"]\n    [.=\"[trans]Error 1[/trans]\"]\n    /following-sibling::div\n    [@class=\"alert alert-danger d-block\"]\n    [.=\"[trans]Error 2[/trans]\"]\n", 1);
}

pub fn testRowErrors(c: &Case) {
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
        .add_error(FormError::message("[trans]Error 1[/trans]"))
        .unwrap();
    form.get("name")
        .unwrap()
        .add_error(FormError::message("[trans]Error 2[/trans]"))
        .unwrap();
    let html = c
        .render_errors(&form.get("name").unwrap().create_view(None).unwrap())
        .unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"invalid-feedback d-block\"]\n    [.=\"[trans]Error 1[/trans]\"]\n    /following-sibling::div\n    [@class=\"invalid-feedback d-block\"]\n    [.=\"[trans]Error 2[/trans]\"]\n", 1);
}

pub fn testSingleChoiceAttributesWithMainAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false, "attr" => php_array!["class" => "bar&baz"]]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "bar&baz"]], "/select\n    [@name=\"name\"]\n    [@class=\"bar&baz form-select\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"mb-3\"]\n    [\n        ./div[@class=\"form-check\"]\n        [\n            ./input\n                [@type=\"checkbox\"]\n                [@id=\"name\"]\n                [@name=\"name\"]\n                [@required=\"required\"]\n                [@aria-describedby=\"name_help\"]\n                [@class=\"form-check-input\"]\n                [@value=\"1\"]\n            /following-sibling::label\n                [@class=\"form-check-label required\"]\n                [@for=\"name\"]\n                [.=\"[trans]foo[/trans]\"]\n        ]\n        /following-sibling::div\n            [@class=\"form-text mb-0 help-text\"]\n            [.=\"[trans]really helpful text[/trans]\"]\n    ]\n", 1);
}

pub fn testCheckboxSwitchWithValue(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\CheckboxType",
            Value::Bool(false),
            php_array!["value" => "foo&bar"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"], "label_attr" => php_array!["class" => "checkbox-switch"]], "/div\n    [@class=\"form-check form-switch\"]\n    [\n        ./input[@type=\"checkbox\"][@name=\"name\"][@id=\"my&id\"][@class=\"my&class form-check-input\"][@value=\"foo&bar\"]\n        /following-sibling::label\n            [@class=\"checkbox-switch form-check-label required\"]\n            [.=\"[trans]Name[/trans]\"]\n    ]\n").unwrap();
}

pub fn testCheckboxToggleWithValue(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\CheckboxType",
            Value::Bool(false),
            php_array!["value" => "foo&bar"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "my&id", "attr" => php_array!["class" => "btn-check my&class"], "label_attr" => php_array!["class" => "btn btn-primary"]], "/input[@type=\"checkbox\"][@name=\"name\"][@id=\"my&id\"][@class=\"btn-check my&class\"][@value=\"foo&bar\"]\n        /following-sibling::label\n            [@class=\"btn btn-primary required\"]\n            [.=\"[trans]Name[/trans]\"]\n").unwrap();
}

pub fn testMultipleChoiceSkipsPlaceholder(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => true, "expanded" => false, "placeholder" => "Test&Me"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name[]\"]\n    [@class=\"my&class form-select\"]\n    [@multiple=\"multiple\"]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSingleChoice(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSingleChoiceWithoutTranslation(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false, "choice_translation_domain" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"Choice&A\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"Choice&B\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSingleChoiceWithPlaceholderWithoutTranslation(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false, "required" => false, "translation_domain" => false, "placeholder" => "Placeholder&Not&Translated"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [not(@required)]\n    [\n        ./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"Placeholder&Not&Translated\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"Choice&A\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"Choice&B\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_attr" => php_array!["Choice&B" => php_array!["class" => "foo&bar"]], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][@class=\"foo&bar\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSingleChoiceWithPreferred(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "preferred_choices" => php_array!["&b"], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["separator" => "-- sep --", "attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::option[@disabled=\"disabled\"][not(@selected)][.=\"-- sep --\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=4]\n").unwrap();
}

pub fn testSingleChoiceWithPreferredIsNotDuplicated(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "preferred_choices" => php_array!["&b"], "duplicate_preferred_choices" => false, "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["separator" => "-- sep --", "attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::option[@disabled=\"disabled\"][not(@selected)][.=\"-- sep --\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceWithSelectedPreferred(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "preferred_choices" => php_array!["&a"], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["separator" => "-- sep --", "attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&a\"][not(@selected)][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@disabled=\"disabled\"][not(@selected)][.=\"-- sep --\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=4]\n").unwrap();
}

pub fn testSingleChoiceWithPreferredAndNoSeparator(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "preferred_choices" => php_array!["&b"], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["separator" => Value::Null, "attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceWithPreferredAndBlankSeparator(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "preferred_choices" => php_array!["&b"], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["separator" => "", "attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::option[@disabled=\"disabled\"][not(@selected)][.=\"\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=4]\n").unwrap();
}

pub fn testChoiceWithOnlyPreferred(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "preferred_choices" => php_array!["&a", "&b"], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &php_array!["attr" => php_array!["class" => "my&class"]],
        "/select\n    [@class=\"my&class form-select\"]\n    [count(./option)=5]\n",
    )
    .unwrap();
}

pub fn testSingleChoiceNonRequired(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "required" => false, "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [not(@required)]\n    [\n        ./option[@value=\"\"][.=\"\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceNonRequiredNoneSelected(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::Null, php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "required" => false, "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [not(@required)]\n    [\n        ./option[@value=\"\"][.=\"\"]\n        /following-sibling::option[@value=\"&a\"][not(@selected)][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceNonRequiredWithPlaceholder(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false, "required" => false, "placeholder" => "Select&Anything&Not&Me"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [not(@required)]\n    [\n        ./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Select&Anything&Not&Me[/trans]\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceRequiredWithPlaceholderViaView(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "required" => true, "multiple" => false, "expanded" => false]).unwrap();
    // The hidden attribute is only defaulted for the "placeholder" option:
    // placeholders injected via view variables render without it.
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["placeholder" => "", "attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [@required=\"required\"]\n    [\n        ./option[@value=\"\"][not(@selected)][not(@disabled)][not(@hidden)][.=\"\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceGrouped(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Group&1" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "Group&2" => php_array!["Choice&C" => "&c"]], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [./optgroup[@label=\"[trans]Group&1[/trans]\"]\n        [\n            ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n            /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n        ]\n        [count(./option)=2]\n    ]\n    [./optgroup[@label=\"[trans]Group&2[/trans]\"]\n        [./option[@value=\"&c\"][not(@selected)][.=\"[trans]Choice&C[/trans]\"]]\n        [count(./option)=1]\n    ]\n    [count(./optgroup)=2]\n").unwrap();
}

pub fn testMultipleChoice(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "required" => true, "multiple" => true, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name[]\"]\n    [@class=\"my&class form-select\"]\n    [@required=\"required\"]\n    [@multiple=\"multiple\"]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testMultipleChoiceAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_attr" => php_array!["Choice&B" => php_array!["class" => "foo&bar"]], "required" => true, "multiple" => true, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name[]\"]\n    [@class=\"my&class form-select\"]\n    [@required=\"required\"]\n    [@multiple=\"multiple\"]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][@class=\"foo&bar\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testMultipleChoiceNonRequired(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "required" => false, "multiple" => true, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name[]\"]\n    [@class=\"my&class form-select\"]\n    [@multiple=\"multiple\"]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"mb-3\"]\n    [\n        ./div\n            [@class=\"form-text mb-0 help-text\"]\n            [.=\"[trans]really helpful text[/trans]\"]\n    ]\n", 1);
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["id" => "n/a", "attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"file\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control\"]\n").unwrap();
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
    c.assert_matches_xpath(&html, "/div\n    [@class=\"input-group mb-3\"]\n    [\n        ./label\n            [@class=\"input-group-text required\"]\n            [.=\"[trans]Name[/trans]\"]\n        /following-sibling::input\n            [@type=\"file\"]\n            [@name=\"name\"]\n            [@class=\"my&class form-control\"]\n    ]\n", 1);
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [./option[@value=\"AT\"][@selected=\"selected\"][.=\"Austria\"]]\n    [count(./option)>200]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Select&Country[/trans]\"]]\n    [./option[@value=\"AT\"][@selected=\"selected\"][.=\"Austria\"]]\n    [count(./option)>201]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [./option[@value=\"de\"][@selected=\"selected\"][.=\"German\"]]\n    [count(./option)>200]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [./option[@value=\"de_AT\"][@selected=\"selected\"][.=\"German (Austria)\"]]\n    [count(./option)>200]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"range\"]\n    [@name=\"name\"]\n    [@value=\"42\"]\n    [@min=\"5\"]\n    [@class=\"my&class form-range\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"range\"]\n    [@name=\"name\"]\n    [@value=\"42\"]\n    [@min=\"5\"]\n    [@max=\"57\"]\n    [@class=\"my&class form-range\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"color\"]\n    [@name=\"name\"]\n    [@class=\"my&class form-control form-control-color\"]\n    [@value=\"#0000ff\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [not(@required)]\n    [./option[@value=\"Europe/Vienna\"][@selected=\"selected\"][.=\"Europe / Vienna\"]]\n    [count(.//option)>200]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@class=\"my&class form-select\"]\n    [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Select&Timezone[/trans]\"]]\n    [count(.//option)>201]\n").unwrap();
}

pub fn testFloatingLabel(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType", Value::Null, php_array!["attr" => php_array!["placeholder" => "name"], "row_attr" => php_array!["class" => "form-floating mb-3"]]).unwrap();
    let html = c
        .render_row(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    c.assert_matches_xpath(&html, "/div\n    [@class=\"form-floating mb-3\"]\n    [\n        ./input\n            [@id=\"name\"]\n            [@placeholder=\"[trans]name[/trans]\"]\n        /following-sibling::label\n            [@for=\"name\"]\n    ]\n", 1);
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
            "/select\n    [@name=\"name\"]\n    [@class=\"my&class form-select\"]\n    [@required=\"required\"]\n    [\n        ./option[@value=\"\"][not(@selected)][not(@disabled)]{placeholder_hidden}[.=\"[trans]Test&Me[/trans]\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n"
        ),
    )
    .unwrap();
}
