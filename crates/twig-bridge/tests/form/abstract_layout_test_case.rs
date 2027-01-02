//! Port of Tests/Extension/AbstractLayoutTestCase.php: the tests as functions over a
//! layout [`Case`], which the tests of each layout call.
//!
//! Generated from the PHP tests by a converter, with the tests it cannot
//! convert written by hand.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/AbstractLayoutTestCase.php

use std::sync::Arc;

use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, php_array};
use symfony_form::callable::Callable;
use symfony_form::entry_type_provider_interface::{
    EntryTypeProviderInterface, entry_type_provider_value,
};
use symfony_form::exception::Error;
use symfony_form::form_error::FormError;
use symfony_form::form_interface::Child;
use symfony_options_resolver::php::is_numeric_value;
use symfony_translation::translatable_message::TranslatableMessage;
use symfony_translation_contracts::translatable_object::TranslatableObject;
use symfony_translation_contracts::{TranslatableInterface, TranslatorInterface};

use super::form_layout_test_case::{Case, FORM_TYPE, With, this_year, view_child};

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
    c.assert_matches_xpath(
        &html,
        "/label\n    [@for=\"name\"]\n    [.=\"[trans]Name[/trans]\"]\n",
        1,
    );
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
    c.assert_matches_xpath(
        &c.render_label(
            &form.create_view(None).unwrap(),
            Value::Null,
            PhpArray::new(),
        )
        .unwrap(),
        "/label\n    [@for=\"name\"]\n    [.=\"Name\"]\n",
        1,
    );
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
    c.assert_matches_xpath(
        &html,
        "/label\n    [@for=\"name\"]\n    [.=\"[trans]Custom label[/trans]\"]\n",
        1,
    );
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
    c.assert_matches_xpath(
        &html,
        "/label\n    [@for=\"name\"]\n    [.=\"[trans]Custom label[/trans]\"]\n",
        1,
    );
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
    c.assert_matches_xpath(
        &html,
        "/label\n    [@for=\"name\"]\n    [.=\"[trans]Overridden label[/trans]\"]\n",
        1,
    );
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
    c.assert_matches_xpath(
        &html,
        "/label\n    [@for=\"myform_myfield\"]\n    [.=\"[trans]form.myfield[/trans]\"]\n",
        1,
    );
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
    c.assert_matches_xpath(
        &html,
        "/label\n    [@for=\"myform_myfield\"]\n    [.=\"[trans]form.myform_myfield[/trans]\"]\n",
        1,
    );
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
    c.assert_matches_xpath(
        &html,
        "/label\n    [@for=\"myform_myfield\"]\n    [.=\"[trans]form.myfield[/trans]\"]\n",
        1,
    );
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
    c.assert_matches_xpath(
        &html,
        "/label\n    [@for=\"myform_myfield\"]\n    [.=\"[trans]field.myfield[/trans]\"]\n",
        1,
    );
}

pub fn testLabelWithoutTranslationOnButton(c: &Case) {
    let form = c
        .factory
        .create_named_builder(
            "myform",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            php_array!["translation_domain" => false],
        )
        .unwrap()
        .with(
            "mybutton",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap();
    let view = form.get("mybutton").unwrap().create_view(None).unwrap();
    let html = c.render_widget(&view, PhpArray::new()).unwrap();
    c.assert_matches_xpath(
        &html,
        "/button\n    [@type=\"button\"]\n    [@name=\"myform[mybutton]\"]\n    [.=\"Mybutton\"]\n",
        1,
    );
}

pub fn testLabelFormatOnButton(c: &Case) {
    let form = c
        .factory
        .create_named_builder("myform", FORM_TYPE, Value::Null, PhpArray::new())
        .unwrap()
        .with(
            "mybutton",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap();
    let view = form.get("mybutton").unwrap().create_view(None).unwrap();
    let html = c
        .render_widget(&view, php_array!["label_format" => "form.%name%"])
        .unwrap();
    c.assert_matches_xpath(&html, "/button\n    [@type=\"button\"]\n    [@name=\"myform[mybutton]\"]\n    [.=\"[trans]form.mybutton[/trans]\"]\n", 1);
}

pub fn testLabelFormatOnButtonId(c: &Case) {
    let form = c
        .factory
        .create_named_builder("myform", FORM_TYPE, Value::Null, PhpArray::new())
        .unwrap()
        .with(
            "mybutton",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap();
    let view = form.get("mybutton").unwrap().create_view(None).unwrap();
    let html = c
        .render_widget(&view, php_array!["label_format" => "form.%id%"])
        .unwrap();
    c.assert_matches_xpath(&html, "/button\n    [@type=\"button\"]\n    [@name=\"myform[mybutton]\"]\n    [.=\"[trans]form.myform_mybutton[/trans]\"]\n", 1);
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
    c.assert_matches_xpath(&html, "/*[self::div or self::p]\n    [@id=\"name_help\"]\n    [@class=\"help-text\"]\n    [.=\"[trans]Help text test![/trans]\"]\n", 1);
}

pub fn testHelpNotSet(c: &Case) {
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
    let html = c.render_help(&view).unwrap();
    c.assert_matches_xpath(&html, "/p", 0);
}

pub fn testHelpSetLinkFromWidget(c: &Case) {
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
    let html = c.render_row(&view, PhpArray::new()).unwrap();
    // Test if renderHelp method is implemented (throw SkippedTestError if not)
    c.render_help(&view).unwrap();
    c.assert_matches_xpath(&html, "//input\n    [@aria-describedby=\"name_help\"]\n", 1);
}

pub fn testHelpNotSetNotLinkedFromWidget(c: &Case) {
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
    let html = c.render_row(&view, PhpArray::new()).unwrap();
    // Test if renderHelp method is implemented (throw SkippedTestError if not)
    c.render_help(&view).unwrap();
    c.assert_matches_xpath(&html, "//input\n    [not(@aria-describedby)]\n", 1);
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
    c.assert_matches_xpath(&html, "/ul\n    [\n        ./li[.=\"[trans]Error 1[/trans]\"]\n        /following-sibling::li[.=\"[trans]Error 2[/trans]\"]\n    ]\n    [count(./li)=2]\n", 1);
}

pub fn testBoundsRow(c: &Case) {
    let form = c
        .factory
        .create_named("", FORM_TYPE, Value::Null, PhpArray::new())
        .unwrap();
    form.add(
        Child::from("name"),
        Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\BoundsType"),
        &php_array!["label" => "Dates", "help" => "Help text"],
    )
    .unwrap();
    let name = form.get("name").unwrap();
    name.add_error(FormError::message("[trans]Error![/trans]"))
        .unwrap();
    let html = c
        .render_row(&name.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    c.assert_matches_xpath(&html, "//*[self::label or self::legend][not(@for)][.=\"[trans]Dates[/trans]\"]\n    /following::*[@id=\"name\"]\n        [.//label[@for=\"name_from\"]/following::input[@id=\"name_from\"]]\n        [.//label[@for=\"name_to\"]/following::input[@id=\"name_to\"]]\n    /following::*[@id=\"name_help\"][.=\"[trans]Help text[/trans]\"]\n", 1);
    c.assert_matches_xpath(
        &html,
        "//*[text()[contains(., \"[trans]Error![/trans]\")]]",
        1,
    );
}

pub fn testBoundsRowWithoutLabel(c: &Case) {
    let form = c
        .factory
        .create_named("", FORM_TYPE, Value::Null, PhpArray::new())
        .unwrap();
    form.add(
        Child::from("name"),
        Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\BoundsType"),
        &php_array!["label" => false],
    )
    .unwrap();
    let name = form.get("name").unwrap();
    let html = c
        .render_row(&name.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    c.assert_matches_xpath(&html, "//*[@id=\"name\"]", 1);
    c.assert_matches_xpath(&html, "//label[@for=\"name_from\" or @for=\"name_to\"]", 2);
    c.assert_matches_xpath(&html, "//label[not(@for)]", 0);
    c.assert_matches_xpath(&html, "//legend", 0);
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
    c.assert_matches_xpath(&html, "/div\n    [\n        ./input\n        [@type=\"text\"]\n        [@id=\"text_id\"]\n    ]\n    [@id=\"container\"]\n", 1);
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"checkbox\"]\n    [@name=\"name\"]\n    [@checked=\"checked\"]\n    [@value=\"1\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"checkbox\"]\n    [@name=\"name\"]\n    [not(@checked)]\n",
    )
    .unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"checkbox\"]\n    [@name=\"name\"]\n    [@value=\"foo&bar\"]\n",
    )
    .unwrap();
}

pub fn testSingleChoice(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false]).unwrap();
    // If the field is collapsed, has no "multiple" attribute, is required but
    // has *no* empty value, the "required" must not be added, otherwise
    // the resulting HTML is invalid.
    // https://github.com/symfony/symfony/issues/8942
    // HTML 5 spec
    // http://www.w3.org/html/wg/drafts/html/master/forms.html#placeholder-label-option
    // "If a select element has a required attribute specified, does not
    // have a multiple attribute specified, and has a display size of 1,
    // then the select element must have a placeholder label option."
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSelectWithSizeBiggerThanOneCanBeRequired(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::Null, php_array!["choices" => php_array!["a", "b"], "multiple" => false, "expanded" => false, "attr" => php_array!["size" => 2_i64]]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name\"]\n    [@required=\"required\"]\n    [@size=\"2\"]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSingleChoiceWithoutTranslation(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false, "choice_translation_domain" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"Choice&A\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"Choice&B\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSingleChoiceWithPlaceholderWithoutTranslation(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false, "required" => false, "translation_domain" => false, "placeholder" => "Placeholder&Not&Translated"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name\"]\n    [not(@required)]\n    [\n        ./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"Placeholder&Not&Translated\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"Choice&A\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"Choice&B\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_attr" => php_array!["Choice&B" => php_array!["class" => "foo&bar"]], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][@class=\"foo&bar\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSingleChoiceAttributesWithMainAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false, "attr" => php_array!["class" => "bar&baz"]]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "bar&baz"]], "/select\n    [@name=\"name\"]\n    [@class=\"bar&baz\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"][not(@id)][not(@name)]\n        /following-sibling::option[@value=\"&b\"][not(@class)][not(@selected)][.=\"[trans]Choice&B[/trans]\"][not(@id)][not(@name)]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSingleExpandedChoiceAttributesWithMainAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true, "attr" => php_array!["class" => "bar&baz"]]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "bar&baz"]], "/div\n    [@class=\"bar&baz\"]\n    [\n        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n        /following-sibling::label[@for=\"name_0\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n        /following-sibling::label[@for=\"name_1\"][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(./input)=3]\n").unwrap();
}

pub fn testSingleChoiceWithPreferred(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "preferred_choices" => php_array!["&b"], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["separator" => "-- sep --"], "/select\n    [@name=\"name\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::option[@disabled=\"disabled\"][not(@selected)][.=\"-- sep --\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=4]\n").unwrap();
}

pub fn testSingleChoiceWithPreferredAndNoSeparator(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "preferred_choices" => php_array!["&b"], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["separator" => Value::Null], "/select\n    [@name=\"name\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceWithPreferredAndBlankSeparator(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "preferred_choices" => php_array!["&b"], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["separator" => ""], "/select\n    [@name=\"name\"]\n    [not(@required)]\n    [\n        ./option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::option[@disabled=\"disabled\"][not(@selected)][.=\"\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=4]\n").unwrap();
}

pub fn testChoiceWithOnlyPreferred(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "preferred_choices" => php_array!["&a", "&b"], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/select\n    [count(./option)=5]\n",
    )
    .unwrap();
}

pub fn testSingleChoiceNonRequired(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "required" => false, "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name\"]\n    [not(@required)]\n    [\n        ./option[@value=\"\"][.=\"\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceNonRequiredNoneSelected(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::Null, php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "required" => false, "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name\"]\n    [not(@required)]\n    [\n        ./option[@value=\"\"][.=\"\"]\n        /following-sibling::option[@value=\"&a\"][not(@selected)][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceNonRequiredWithPlaceholder(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false, "required" => false, "placeholder" => "Select&Anything&Not&Me"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name\"]\n    [not(@required)]\n    [\n        ./option[@value=\"\"][not(@selected)][not(@disabled)][not(@hidden)][.=\"[trans]Select&Anything&Not&Me[/trans]\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceRequiredWithPlaceholderViaView(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "required" => true, "multiple" => false, "expanded" => false]).unwrap();
    // The "disabled" attribute was removed again due to a bug in the
    // BlackBerry 10 browser.
    // See https://github.com/symfony/symfony/pull/7678
    // The hidden attribute is only defaulted for the "placeholder" option:
    // placeholders injected via view variables render without it.
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["placeholder" => ""], "/select\n    [@name=\"name\"]\n    [@required=\"required\"]\n    [\n        ./option[@value=\"\"][not(@selected)][not(@disabled)][not(@hidden)][.=\"\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n").unwrap();
}

pub fn testSingleChoiceGrouped(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Group&1" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "Group&2" => php_array!["Choice&C" => "&c"]], "multiple" => false, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name\"]\n    [./optgroup[@label=\"[trans]Group&1[/trans]\"]\n        [\n            ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n            /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n        ]\n        [count(./option)=2]\n    ]\n    [./optgroup[@label=\"[trans]Group&2[/trans]\"]\n        [./option[@value=\"&c\"][not(@selected)][.=\"[trans]Choice&C[/trans]\"]]\n        [count(./option)=1]\n    ]\n    [count(./optgroup)=2]\n").unwrap();
}

pub fn testSingleChoiceGroupedWithTranslatableGroupLabels(c: &Case) {
    let group_by = Callable::new(|arguments| {
        let group = if arguments[0].identical(&Value::from("&c")) {
            "Group&2"
        } else {
            "Group&1"
        };
        Ok(TranslatableMessage::new(group, PhpArray::new(), None).value())
    });
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType",
            Value::from("&a"),
            php_array![
                "choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c"],
                "group_by" => group_by.to_value(),
                "multiple" => false,
                "expanded" => false,
            ],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/select\n    [@name=\"name\"]\n    [./optgroup[@label=\"[trans]Group&1[/trans]\"]\n        [\n            ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n            /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n        ]\n        [count(./option)=2]\n    ]\n    [./optgroup[@label=\"[trans]Group&2[/trans]\"]\n        [./option[@value=\"&c\"][not(@selected)][.=\"[trans]Choice&C[/trans]\"]]\n        [count(./option)=1]\n    ]\n    [count(./optgroup)=2]\n").unwrap();
}

pub fn testMultipleChoice(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "required" => true, "multiple" => true, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name[]\"]\n    [@required=\"required\"]\n    [@multiple=\"multiple\"]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testMultipleChoiceAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_attr" => php_array!["Choice&B" => php_array!["class" => "foo&bar"]], "required" => true, "multiple" => true, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name[]\"]\n    [@required=\"required\"]\n    [@multiple=\"multiple\"]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][@class=\"foo&bar\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testMultipleChoiceSkipsPlaceholder(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => true, "expanded" => false, "placeholder" => "Test&Me"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name[]\"]\n    [@multiple=\"multiple\"]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testMultipleChoiceNonRequired(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "required" => false, "multiple" => true, "expanded" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name[]\"]\n    [@multiple=\"multiple\"]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=2]\n").unwrap();
}

pub fn testSingleChoiceExpanded(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n        /following-sibling::label[@for=\"name_0\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n        /following-sibling::label[@for=\"name_1\"][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(./input)=3]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithoutTranslation(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true, "choice_translation_domain" => false, "placeholder" => "Placeholder&Not&Translated"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n        /following-sibling::label[@for=\"name_0\"][.=\"Choice&A\"]\n        /following-sibling::input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]\n        /following-sibling::label[@for=\"name_1\"][.=\"Choice&B\"]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(./input)=3]\n").unwrap();
}

pub fn testSingleChoiceExpandedAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_attr" => php_array!["Choice&B" => php_array!["class" => "foo&bar"]], "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]\n        /following-sibling::label[@for=\"name_0\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][@class=\"foo&bar\"][not(@checked)]\n        /following-sibling::label[@for=\"name_1\"][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(./input)=3]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithPlaceholder(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true, "placeholder" => "Test&Me", "required" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_placeholder\"][not(@checked)]\n        /following-sibling::label[@for=\"name_placeholder\"][.=\"[trans]Test&Me[/trans]\"]\n        /following-sibling::input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@checked]\n        /following-sibling::label[@for=\"name_0\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][not(@checked)]\n        /following-sibling::label[@for=\"name_1\"][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(./input)=4]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithPlaceholderWithoutTranslation(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true, "required" => false, "choice_translation_domain" => false, "placeholder" => "Placeholder&Not&Translated"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_placeholder\"][not(@checked)]\n        /following-sibling::label[@for=\"name_placeholder\"][.=\"Placeholder&Not&Translated\"]\n        /following-sibling::input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@checked]\n        /following-sibling::label[@for=\"name_0\"][.=\"Choice&A\"]\n        /following-sibling::input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][not(@checked)]\n        /following-sibling::label[@for=\"name_1\"][.=\"Choice&B\"]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(./input)=4]\n").unwrap();
}

pub fn testSingleChoiceExpandedWithBooleanValue(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::Bool(true), php_array!["choices" => php_array!["Choice&A" => "1", "Choice&B" => "0"], "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@checked]\n        /following-sibling::label[@for=\"name_0\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][not(@checked)]\n        /following-sibling::label[@for=\"name_1\"][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(./input)=3]\n").unwrap();
}

pub fn testMultipleChoiceExpanded(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a", "&c"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c"], "multiple" => true, "expanded" => true, "required" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@checked][not(@required)]\n        /following-sibling::label[@for=\"name_0\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][not(@checked)][not(@required)]\n        /following-sibling::label[@for=\"name_1\"][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_2\"][@checked][not(@required)]\n        /following-sibling::label[@for=\"name_2\"][.=\"[trans]Choice&C[/trans]\"]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(./input)=4]\n").unwrap();
}

pub fn testMultipleChoiceExpandedWithoutTranslation(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a", "&c"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c"], "multiple" => true, "expanded" => true, "required" => true, "choice_translation_domain" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@checked][not(@required)]\n        /following-sibling::label[@for=\"name_0\"][.=\"Choice&A\"]\n        /following-sibling::input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][not(@checked)][not(@required)]\n        /following-sibling::label[@for=\"name_1\"][.=\"Choice&B\"]\n        /following-sibling::input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_2\"][@checked][not(@required)]\n        /following-sibling::label[@for=\"name_2\"][.=\"Choice&C\"]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(./input)=4]\n").unwrap();
}

pub fn testMultipleChoiceExpandedAttributes(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a", "&c"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c"], "choice_attr" => php_array!["Choice&B" => php_array!["class" => "foo&bar"]], "multiple" => true, "expanded" => true, "required" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@checked][not(@required)]\n        /following-sibling::label[@for=\"name_0\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][@class=\"foo&bar\"][not(@checked)][not(@required)]\n        /following-sibling::label[@for=\"name_1\"][.=\"[trans]Choice&B[/trans]\"]\n        /following-sibling::input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_2\"][@checked][not(@required)]\n        /following-sibling::label[@for=\"name_2\"][.=\"[trans]Choice&C[/trans]\"]\n        /following-sibling::input[@type=\"hidden\"][@id=\"name__token\"]\n    ]\n    [count(./input)=4]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name\"]\n    [./option[@value=\"AT\"][@selected=\"selected\"][.=\"Austria\"]]\n    [count(./option)>200]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name\"]\n    [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Select&Country[/trans]\"]]\n    [./option[@value=\"AT\"][@selected=\"selected\"][.=\"Austria\"]]\n    [count(./option)>201]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"email\"]\n    [@name=\"name\"]\n    [@value=\"foo&bar\"]\n    [not(@maxlength)]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"email\"]\n    [@name=\"name\"]\n    [@value=\"foo&bar\"]\n    [@maxlength=\"123\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"file\"]\n",
    )
    .unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"hidden\"]\n    [@name=\"name\"]\n    [@value=\"foo&bar\"]\n",
    )
    .unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@disabled=\"disabled\"]\n",
    )
    .unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name\"]\n    [./option[@value=\"de\"][@selected=\"selected\"][.=\"German\"]]\n    [count(./option)>200]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name\"]\n    [./option[@value=\"de_AT\"][@selected=\"selected\"][.=\"German (Austria)\"]]\n    [count(./option)>200]\n").unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"password\"]\n    [@name=\"name\"]\n",
    )
    .unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"password\"]\n    [@name=\"name\"]\n    [@value=\"foo&bar\"]\n",
    )
    .unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"password\"]\n    [@name=\"name\"]\n    [@maxlength=\"123\"]\n",
    )
    .unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"radio\"]\n    [@name=\"name\"]\n    [@checked=\"checked\"]\n    [@value=\"1\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"radio\"]\n    [@name=\"name\"]\n    [not(@checked)]\n",
    )
    .unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"radio\"]\n    [@name=\"name\"]\n    [@value=\"foo&bar\"]\n",
    )
    .unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"range\"]\n    [@name=\"name\"]\n    [@value=\"42\"]\n    [@min=\"5\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"range\"]\n    [@name=\"name\"]\n    [@value=\"42\"]\n    [@min=\"5\"]\n    [@max=\"57\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/textarea\n    [@name=\"name\"]\n    [not(@pattern)]\n    [.=\"foo&bar\"]\n",
    )
    .unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@value=\"foo&bar\"]\n    [not(@maxlength)]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@value=\"foo&bar\"]\n    [@maxlength=\"123\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"search\"]\n    [@name=\"name\"]\n    [@value=\"foo&bar\"]\n    [not(@maxlength)]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [@name=\"name\"]\n    [not(@required)]\n    [./option[@value=\"Europe/Vienna\"][@selected=\"selected\"][.=\"Europe / Vienna\"]]\n    [count(./option)>200]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/select\n    [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Select&Timezone[/trans]\"]]\n    [count(./option)>201]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@value=\"http://www.example.com?foo1=bar1&foo2=bar2\"]\n    [@inputmode=\"url\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"url\"]\n    [@name=\"name\"]\n    [@value=\"http://www.example.com?foo1=bar1&foo2=bar2\"]\n").unwrap();
}

pub fn testCollectionPrototype(c: &Case) {
    let form = c
        .factory
        .create_named_builder(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::from(php_array!["items" => php_array!["one", "two", "three"]]),
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "items",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\CollectionType"),
            php_array!["allow_add" => true],
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    let html = c.render_widget(&form, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "//div[@id=\"name_items\"][@data-prototype]\n            |\n            //table[@id=\"name_items\"][@data-prototype]", 1);
}

/// `new class implements EntryTypeProviderInterface`.
struct NumericProvider;

impl EntryTypeProviderInterface for NumericProvider {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\EntryTypeProviderInterface@anonymous"
    }

    fn for_model_data(&self, data: &Value) -> Result<Key, Error> {
        Ok(Key::from(if is_numeric_value(data) {
            "number"
        } else {
            "text"
        }))
    }

    fn for_submitted_data(&self, data: &Value) -> Result<Key, Error> {
        self.for_model_data(data)
    }
}

pub fn testPolymorphicCollectionPrototypes(c: &Case) {
    let form = c
        .factory
        .create_named_builder(
            "name",
            FORM_TYPE,
            Value::from(php_array!["items" => php_array!["one", "two", "three"]]),
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "items",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\PolymorphicCollectionType"),
            php_array![
                "entry_types" => php_array![
                    "text" => "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
                    "number" => "Symfony\\Component\\Form\\Extension\\Core\\Type\\NumberType",
                ],
                "entry_type_provider" => entry_type_provider_value(Arc::new(NumericProvider)),
                "allow_add" => true,
            ],
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    let html = c.render_widget(&form, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "//div[@id=\"name_items\"][@data-prototype-text]\n            |\n            //table[@id=\"name_items\"][@data-prototype-text]", 1);
    c.assert_matches_xpath(&html, "//div[@id=\"name_items\"][@data-prototype-number]\n            |\n            //table[@id=\"name_items\"][@data-prototype-number]", 1);
}

pub fn testEmptyRootFormName(c: &Case) {
    let form = c
        .factory
        .create_named_builder(
            "",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "child",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap();
    c.assert_matches_xpath(&c.render_widget(&form.create_view(None).unwrap(), PhpArray::new()).unwrap(), "//input[@type=\"hidden\"][@id=\"_token\"][@name=\"_token\"]\n            |\n             //input[@type=\"text\"][@id=\"child\"][@name=\"child\"]", 2);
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/button[@type=\"button\"][@name=\"name\"][.=\"[trans]Name[/trans]\"]",
    )
    .unwrap();
}

pub fn testButtonLabelIsEmpty(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    assert_eq!(
        "",
        c.render_label(
            &form.create_view(None).unwrap(),
            Value::Null,
            PhpArray::new()
        )
        .unwrap()
    );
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
        &PhpArray::new(),
        "/button[@type=\"button\"][@name=\"name\"][.=\"Name\"]",
    )
    .unwrap();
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
        &PhpArray::new(),
        "/button[@type=\"submit\"][@name=\"name\"]",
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
        &PhpArray::new(),
        "/button[@type=\"reset\"][@name=\"name\"]",
    )
    .unwrap();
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

pub fn testStartTagRendersNoIdWhenNothingReferencesIt(c: &Case) {
    let view = c
        .factory
        .create_named_builder(
            "form",
            FORM_TYPE,
            Value::Null,
            php_array!["method" => "get", "action" => "http://example.com/directory"],
        )
        .unwrap()
        .with(
            "username",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    let html = c.render_start(&view, PhpArray::new()).unwrap();
    assert!(!html.contains("id="), "{html}");
}

pub fn testStartTagIdIsWhatFormAttrChildrenReference(c: &Case) {
    let view = c
        .factory
        .create_named_builder(
            "registration",
            FORM_TYPE,
            Value::Null,
            php_array!["method" => "get", "form_attr" => true],
        )
        .unwrap()
        .with(
            "username",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    let html = c.render_start(&view, PhpArray::new()).unwrap();
    assert!(html.contains("id=\"form_registration\""), "{html}");
    let username = view_child(&view, "username");
    assert_eq!(
        Some(Value::from("form_registration")),
        username
            .var("attr")
            .as_array()
            .and_then(|attr| attr.get(&Key::from("form")).cloned())
    );
}

pub fn testStartTagIdIsTheFormAttrStringIdentifier(c: &Case) {
    let view = c
        .factory
        .create_named_builder(
            "registration",
            FORM_TYPE,
            Value::Null,
            php_array!["method" => "get"],
        )
        .unwrap()
        .with(
            "username",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            php_array!["form_attr" => "custom-identifier"],
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    let html = c.render_start(&view, PhpArray::new()).unwrap();
    assert!(html.contains("id=\"custom-identifier\""), "{html}");
    let username = view_child(&view, "username");
    assert_eq!(
        Some(Value::from("custom-identifier")),
        username
            .var("attr")
            .as_array()
            .and_then(|attr| attr.get(&Key::from("form")).cloned())
    );
}

pub fn testStartTagKeepsAnExplicitIdFromAttr(c: &Case) {
    let view = c
        .factory
        .create_named_builder(
            "form",
            FORM_TYPE,
            Value::Null,
            php_array!["method" => "get", "attr" => php_array!["id" => "chosen-by-the-app"]],
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    let html = c.render_start(&view, PhpArray::new()).unwrap();
    assert!(html.contains("id=\"chosen-by-the-app\""), "{html}");
    assert!(!html.contains("id=\"form_form\""), "{html}");
}

pub fn testStartTagForPutRequest(c: &Case) {
    let form = c
        .factory
        .create(
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            php_array!["method" => "put", "action" => "http://example.com/directory"],
        )
        .unwrap();
    let html = c
        .render_start(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    c.assert_matches_xpath(&format!("{}{}", html, "</form>"), "/form\n    [./input[@type=\"hidden\"][@name=\"_method\"][@value=\"PUT\"]]\n    [@method=\"post\"]\n    [@action=\"http://example.com/directory\"]", 1);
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

pub fn testStartTagRendersTheFormNameByDefault(c: &Case) {
    let view = c
        .factory
        .create_named_builder("my_form", FORM_TYPE, Value::Null, PhpArray::new())
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    let html = c.render_start(&view, PhpArray::new()).unwrap();
    assert!(html.contains(" name=\"my_form\""), "{html}");
}

pub fn testStartTagWithNameDisabledFromAttr(c: &Case) {
    let view = c
        .factory
        .create_named_builder(
            "my_form",
            FORM_TYPE,
            Value::Null,
            php_array!["attr" => php_array!["name" => false]],
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    let html = c.render_start(&view, PhpArray::new()).unwrap();
    assert!(!html.contains(" name=\""), "{html}");
}

pub fn testStartTagWithNameOverriddenFromAttr(c: &Case) {
    let view = c
        .factory
        .create_named_builder(
            "my_form",
            FORM_TYPE,
            Value::Null,
            php_array!["attr" => php_array!["name" => "custom"]],
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    let html = c.render_start(&view, PhpArray::new()).unwrap();
    assert!(html.contains(" name=\"custom\""), "{html}");
    assert!(!html.contains("my_form"), "{html}");
}

pub fn testWidgetAttributes(c: &Case) {
    let form = c.factory.create_named("text", "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType", Value::from("value"), php_array!["required" => true, "disabled" => true, "attr" => php_array!["readonly" => true, "maxlength" => 10_i64, "pattern" => "\\d+", "class" => "foobar", "data-foo" => "bar"]]).unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    // compare plain HTML to check the whitespace
    assert_eq!(
        "<input type=\"text\" id=\"text\" name=\"text\" disabled=\"disabled\" required=\"required\" readonly=\"readonly\" maxlength=\"10\" pattern=\"\\d+\" class=\"foobar\" data-foo=\"bar\" value=\"value\" />",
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
        "<input type=\"text\" id=\"text\" name=\"text\" required=\"required\" foo=\"foo\" value=\"value\" />",
        html
    );
}

pub fn testWidgetAttributeHiddenIfFalse(c: &Case) {
    let form = c
        .factory
        .create_named(
            "text",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::from("value"),
            php_array!["attr" => php_array!["foo" => false]],
        )
        .unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    assert!(!html.contains("foo=\""));
}

pub fn testButtonAttributes(c: &Case) {
    let form = c.factory.create_named("button", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType", Value::Null, php_array!["disabled" => true, "attr" => php_array!["class" => "foobar", "data-foo" => "bar"]]).unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    // compare plain HTML to check the whitespace
    assert_eq!(
        "<button type=\"button\" id=\"button\" name=\"button\" disabled=\"disabled\" class=\"foobar\" data-foo=\"bar\">[trans]Button[/trans]</button>",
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
        "<button type=\"button\" id=\"button\" name=\"button\" foo=\"foo\">[trans]Button[/trans]</button>",
        html
    );
}

pub fn testButtonAttributeHiddenIfFalse(c: &Case) {
    let form = c
        .factory
        .create_named(
            "button",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType",
            Value::Null,
            php_array!["attr" => php_array!["foo" => false]],
        )
        .unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    assert!(!html.contains("foo=\""));
}

pub fn testTextareaWithWhitespaceOnlyContentRetainsValue(c: &Case) {
    let form = c
        .factory
        .create_named(
            "textarea",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextareaType",
            Value::from("  "),
            PhpArray::new(),
        )
        .unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    assert!(html.contains(">  </textarea>"));
}

pub fn testTextareaWithWhitespaceOnlyContentRetainsValueWhenRenderingForm(c: &Case) {
    let form = c
        .factory
        .create_builder(
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::from(php_array!["textarea" => "  "]),
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "textarea",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextareaType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap();
    let html = c
        .render_form(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    assert!(html.contains(">  </textarea>"));
}

pub fn testWidgetContainerAttributeHiddenIfFalse(c: &Case) {
    let form = c
        .factory
        .create_named(
            "form",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            php_array!["attr" => php_array!["foo" => false]],
        )
        .unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    // no foo
    assert!(!html.contains("foo=\""));
}

pub fn testTranslatedAttributes(c: &Case) {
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
            php_array!["attr" => php_array!["title" => "Foo"]],
        )
        .unwrap()
        .with(
            "lastName",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            php_array!["attr" => php_array!["placeholder" => "Bar"]],
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    let html = c.render_form(&view, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "/form//input[@title=\"[trans]Foo[/trans]\"]", 1);
    c.assert_matches_xpath(
        &html,
        "/form//input[@placeholder=\"[trans]Bar[/trans]\"]",
        1,
    );
}

pub fn testAttributesNotTranslatedWhenTranslationDomainIsFalse(c: &Case) {
    let view = c
        .factory
        .create_named_builder(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            php_array!["translation_domain" => false],
        )
        .unwrap()
        .with(
            "firstName",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            php_array!["attr" => php_array!["title" => "Foo"]],
        )
        .unwrap()
        .with(
            "lastName",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            php_array!["attr" => php_array!["placeholder" => "Bar"]],
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();
    let html = c.render_form(&view, PhpArray::new()).unwrap();
    c.assert_matches_xpath(&html, "/form//input[@title=\"Foo\"]", 1);
    c.assert_matches_xpath(&html, "/form//input[@placeholder=\"Bar\"]", 1);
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"tel\"]\n    [@name=\"name\"]\n    [@value=\"0102030405\"]\n",
    )
    .unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"color\"]\n    [@name=\"name\"]\n    [@value=\"#0000ff\"]\n",
    )
    .unwrap();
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
    c.assert_matches_xpath(&html, "/label\n    [@for=\"name\"]\n    [.=\"[trans]Address is Paris, rue de la Paix[/trans]\"]\n", 1);
}

pub fn testHelpWithTranslationParameters(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType", Value::Null, php_array!["help" => "for company %company%", "help_translation_parameters" => php_array!["%company%" => "ACME Ltd."]]).unwrap();
    let html = c.render_help(&form.create_view(None).unwrap()).unwrap();
    c.assert_matches_xpath(
        &html,
        "/*\n    [@id=\"name_help\"]\n    [.=\"[trans]for company ACME Ltd.[/trans]\"]\n",
        1,
    );
}

pub fn testAttributesWithTranslationParameters(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType", Value::Null, php_array!["attr" => php_array!["title" => "Message to %company%", "placeholder" => "Enter a message to %company%"], "attr_translation_parameters" => php_array!["%company%" => "ACME Ltd."]]).unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    c.assert_matches_xpath(&html, "/input\n    [@title=\"[trans]Message to ACME Ltd.[/trans]\"]\n    [@placeholder=\"[trans]Enter a message to ACME Ltd.[/trans]\"]\n", 1);
}

/// `new TranslatableMessage($message, [$name => $value])`.
fn translatable(message: &str, name: &str, value: &str) -> Value {
    TranslatableMessage::new(message, php_array![name => value], None).value()
}

pub fn testLabelWithTranslatableMessageAndTranslationParameters(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            php_array![
                "label" => translatable("Address is %address%", "%address%", "Paris, rue de la Paix"),
                "label_translation_parameters" => php_array!["%address%" => "London"],
            ],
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
        "//label[@for=\"name\"][.=\"[trans]Address is Paris, rue de la Paix[/trans]\"]",
        1,
    );
}

pub fn testHelpWithTranslatableMessageAndTranslationParameters(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            php_array![
                "help" => translatable("for company %company%", "%company%", "ACME Ltd."),
                "help_translation_parameters" => php_array!["%company%" => "Other Ltd."],
            ],
        )
        .unwrap();
    let html = c.render_help(&form.create_view(None).unwrap()).unwrap();

    c.assert_matches_xpath(
        &html,
        "/*[@id=\"name_help\"][.=\"[trans]for company ACME Ltd.[/trans]\"]",
        1,
    );
}

pub fn testTranslatableAttributesWithInheritedTranslationParameters(c: &Case) {
    let placeholder = translatable("Enter a message to %company%", "%company%", "Other Ltd.");
    let view = c
        .factory
        .create_named_builder(
            "name",
            FORM_TYPE,
            Value::Null,
            php_array!["attr_translation_parameters" => php_array!["%company%" => "ACME Ltd."]],
        )
        .unwrap()
        .with(
            "message",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType"),
            php_array!["attr" => php_array![
                "title" => "Message to %company%",
                "placeholder" => placeholder,
            ]],
        )
        .unwrap()
        .get_form()
        .unwrap()
        .create_view(None)
        .unwrap();

    let html = c
        .render_widget(&view_child(&view, "message"), PhpArray::new())
        .unwrap();

    c.assert_matches_xpath(
        &html,
        "/input\n    [@title=\"[trans]Message to ACME Ltd.[/trans]\"]\n    [@placeholder=\"[trans]Enter a message to Other Ltd.[/trans]\"]\n",
        1,
    );
}

/// The options of the two tests of a translatable choice label.
fn translatable_choice() -> PhpArray {
    let label = Callable::new(|_| Ok(translatable("Choice %letter%", "%letter%", "A")));
    let parameters = Callable::new(|_| Ok(Value::from(php_array!["%letter%" => "B"])));
    php_array![
        "choices" => php_array!["A" => "a"],
        "choice_label" => label.to_value(),
        "choice_translation_parameters" => parameters.to_value(),
    ]
}

pub fn testChoiceWithTranslatableLabelAndTranslationParameters(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType",
            Value::from("a"),
            translatable_choice(),
        )
        .unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();

    c.assert_matches_xpath(
        &html,
        "//option[@value=\"a\"][.=\"[trans]Choice A[/trans]\"]",
        1,
    );
}

pub fn testExpandedChoiceWithTranslatableLabelAndTranslationParameters(c: &Case) {
    let mut options = translatable_choice();
    options.insert("expanded", Value::Bool(true));
    options.insert("label_html", Value::Bool(true));
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType",
            Value::from("a"),
            options,
        )
        .unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();

    c.assert_matches_xpath(
        &html,
        "//label[@for=\"name_0\"][normalize-space(.)=\"[trans]Choice A[/trans]\"]",
        1,
    );
}

pub fn testButtonWithTranslationParameters(c: &Case) {
    let form = c.factory.create_named_builder("myform", FORM_TYPE, Value::Null, PhpArray::new()).unwrap().with("mybutton", Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType"), php_array!["label" => "Submit to %company%", "label_translation_parameters" => php_array!["%company%" => "ACME Ltd."]]).unwrap().get_form().unwrap();
    let view = form.get("mybutton").unwrap().create_view(None).unwrap();
    let html = c
        .render_widget(&view, php_array!["label_format" => "form.%name%"])
        .unwrap();
    c.assert_matches_xpath(
        &html,
        "/button\n    [.=\"[trans]Submit to ACME Ltd.[/trans]\"]\n",
        1,
    );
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
        &PhpArray::new(),
        &format!(
            "/select\n    [@name=\"name\"]\n    [@required=\"required\"]\n    [\n        ./option[@value=\"\"][not(@selected)][not(@disabled)]{placeholder_hidden}[.=\"[trans]Test&Me[/trans]\"]\n        /following-sibling::option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"]\n        /following-sibling::option[@value=\"&b\"][not(@selected)][.=\"[trans]Choice&B[/trans]\"]\n    ]\n    [count(./option)=3]\n"
        ),
    )
    .unwrap();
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
        "/label\n    [@for=\"name\"]\n    [.=\"[trans]foo[/trans]\"]\n",
        1,
    );
}

pub fn testHelpWithTranslatableMessage(c: &Case) {
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            php_array!["help" => TranslatableMessage::new("foo", PhpArray::new(), None).value()],
        )
        .unwrap();
    let html = c.render_help(&form.create_view(None).unwrap()).unwrap();

    c.assert_matches_xpath(
        &html,
        "/*\n    [@id=\"name_help\"]\n    [.=\"[trans]foo[/trans]\"]\n",
        1,
    );
}

/// `submitFormNoValidateProvider()`.
const SUBMIT_FORM_NO_VALIDATE: [bool; 2] = [false, true];

pub fn testSubmitFormNoValidate(c: &Case) {
    for validate in SUBMIT_FORM_NO_VALIDATE {
        let form = c
            .factory
            .create(
                "Symfony\\Component\\Form\\Extension\\Core\\Type\\SubmitType",
                Value::Null,
                php_array!["validate" => validate],
            )
            .unwrap();

        let html = c
            .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
            .unwrap();

        let mut xpath = "/button\n    [@type=\"submit\"]\n    ".to_owned();

        if validate {
            xpath.push_str("[not(@formnovalidate=\"formnovalidate\")]");
        } else {
            xpath.push_str("[@formnovalidate=\"formnovalidate\"]");
        }

        c.assert_matches_xpath(&html, &xpath, 1);
    }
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
        "/label\n    [@class=\"required\"]\n    [.=\"[trans]Name[/trans]\"]\n",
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), &format!("/div\n    [\n        ./div\n            [@id=\"name_date\"]\n            [\n                ./select\n                    [@id=\"name_date_month\"]\n                    [./option[@value=\"2\"][@selected=\"selected\"]]\n                /following-sibling::select\n                    [@id=\"name_date_day\"]\n                    [./option[@value=\"3\"][@selected=\"selected\"]]\n                /following-sibling::select\n                    [@id=\"name_date_year\"]\n                    [./option[@value=\"{}\"][@selected=\"selected\"]]\n            ]\n        /following-sibling::div\n            [@id=\"name_time\"]\n            [\n                ./select\n                    [@id=\"name_time_hour\"]\n                    [./option[@value=\"4\"][@selected=\"selected\"]]\n                /following-sibling::select\n                    [@id=\"name_time_minute\"]\n                    [./option[@value=\"5\"][@selected=\"selected\"]]\n            ]\n    ]\n    [count(.//select)=5]\n", this_year())).unwrap();
}

pub fn testDateTimeWithPlaceholderGlobal(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateTimeType", Value::Null, php_array!["input" => "string", "placeholder" => "Change&Me", "required" => false, "widget" => "choice"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div\n            [@id=\"name_date\"]\n            [\n                ./select\n                    [@id=\"name_date_month\"]\n                    [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n                /following-sibling::select\n                    [@id=\"name_date_day\"]\n                    [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n                /following-sibling::select\n                    [@id=\"name_date_year\"]\n                    [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n            ]\n        /following-sibling::div\n            [@id=\"name_time\"]\n            [\n                ./select\n                    [@id=\"name_time_hour\"]\n                    [./option[@value=\"\"][.=\"[trans]Change&Me[/trans]\"]]\n                /following-sibling::select\n                    [@id=\"name_time_minute\"]\n                    [./option[@value=\"\"][.=\"[trans]Change&Me[/trans]\"]]\n            ]\n    ]\n    [count(.//select)=5]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), &format!("/div\n    [\n        ./div\n            [@id=\"name_date\"]\n            [\n                ./select\n                    [@id=\"name_date_month\"]\n                    [./option[@value=\"2\"][@selected=\"selected\"]]\n                /following-sibling::select\n                    [@id=\"name_date_day\"]\n                    [./option[@value=\"3\"][@selected=\"selected\"]]\n                /following-sibling::select\n                    [@id=\"name_date_year\"]\n                    [./option[@value=\"{}\"][@selected=\"selected\"]]\n            ]\n        /following-sibling::div\n            [@id=\"name_time\"]\n            [\n                ./select\n                    [@id=\"name_time_hour\"]\n                    [./option[@value=\"4\"][@selected=\"selected\"]]\n                /following-sibling::select\n                    [@id=\"name_time_minute\"]\n                    [./option[@value=\"5\"][@selected=\"selected\"]]\n            ]\n    ]\n    [count(.//select)=5]\n", this_year())).unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), &format!("/div\n    [\n        ./div\n            [@id=\"name_date\"]\n            [\n                ./select\n                    [@id=\"name_date_month\"]\n                    [./option[@value=\"2\"][@selected=\"selected\"]]\n                /following-sibling::select\n                    [@id=\"name_date_day\"]\n                    [./option[@value=\"3\"][@selected=\"selected\"]]\n                /following-sibling::select\n                    [@id=\"name_date_year\"]\n                    [./option[@value=\"{}\"][@selected=\"selected\"]]\n            ]\n        /following-sibling::div\n            [@id=\"name_time\"]\n            [\n                ./select\n                    [@id=\"name_time_hour\"]\n                    [./option[@value=\"4\"][@selected=\"selected\"]]\n                /following-sibling::select\n                    [@id=\"name_time_minute\"]\n                    [./option[@value=\"5\"][@selected=\"selected\"]]\n                /following-sibling::select\n                    [@id=\"name_time_second\"]\n                    [./option[@value=\"6\"][@selected=\"selected\"]]\n            ]\n    ]\n    [count(.//select)=6]\n", this_year())).unwrap();
}

pub fn testDateTimeSingleText(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateTimeType", Value::from("2011-02-03 04:05:06"), php_array!["input" => "string", "date_widget" => "single_text", "time_widget" => "single_text"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input\n            [@type=\"date\"]\n            [@id=\"name_date\"]\n            [@name=\"name[date]\"]\n            [@value=\"2011-02-03\"]\n        /following-sibling::input\n            [@type=\"time\"]\n            [@id=\"name_time\"]\n            [@name=\"name[time]\"]\n            [@value=\"04:05\"]\n    ]\n").unwrap();
}

pub fn testDateTimeWithWidgetSingleText(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateTimeType", Value::from("2011-02-03 04:05:06"), php_array!["input" => "string", "widget" => "single_text", "model_timezone" => "UTC", "view_timezone" => "UTC"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"datetime-local\"]\n    [@name=\"name\"]\n    [@value=\"2011-02-03T04:05\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), &format!("/div\n    [\n        ./select\n            [@id=\"name_month\"]\n            [./option[@value=\"2\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_day\"]\n            [./option[@value=\"3\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_year\"]\n            [./option[@value=\"{}\"][@selected=\"selected\"]]\n    ]\n    [count(./select)=3]\n", this_year())).unwrap();
}

pub fn testDateChoiceWithPlaceholderGlobal(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateType", Value::Null, php_array!["input" => "string", "widget" => "choice", "placeholder" => "Change&Me", "required" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./select\n            [@id=\"name_month\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n        /following-sibling::select\n            [@id=\"name_day\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n        /following-sibling::select\n            [@id=\"name_year\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n    ]\n    [count(./select)=3]\n").unwrap();
}

pub fn testDateChoiceWithPlaceholderOnYear(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateType", Value::Null, php_array!["input" => "string", "widget" => "choice", "required" => false, "placeholder" => php_array!["year" => "Change&Me"]]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./select\n            [@id=\"name_month\"]\n            [./option[@value=\"1\"]]\n        /following-sibling::select\n            [@id=\"name_day\"]\n            [./option[@value=\"1\"]]\n        /following-sibling::select\n            [@id=\"name_year\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n    ]\n    [count(./select)=3]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input\n            [@id=\"name_month\"]\n            [@type=\"text\"]\n            [@value=\"2\"]\n        /following-sibling::input\n            [@id=\"name_day\"]\n            [@type=\"text\"]\n            [@value=\"3\"]\n        /following-sibling::input\n            [@id=\"name_year\"]\n            [@type=\"text\"]\n            [@value=\"2011\"]\n    ]\n    [count(./input)=3]\n").unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"date\"]\n    [@name=\"name\"]\n    [@value=\"2011-02-03\"]\n",
    )
    .unwrap();
}

pub fn testDateErrorBubbling(c: &Case) {
    let form = c
        .factory
        .create_named_builder(
            "form",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "date",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\DateType"),
            php_array!["widget" => "choice"],
        )
        .unwrap()
        .get_form()
        .unwrap();
    form.get("date")
        .unwrap()
        .add_error(FormError::message("[trans]Error![/trans]"))
        .unwrap();
    let view = form.create_view(None).unwrap();
    assert_eq!("", c.render_errors(&view).unwrap());
    assert_ne!("", c.render_errors(&view_child(&view, "date")).unwrap());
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./select\n            [@id=\"name_month\"]\n            [./option[@value=\"2\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_day\"]\n            [./option[@value=\"3\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_year\"]\n            [./option[@value=\"2000\"][@selected=\"selected\"]]\n    ]\n    [count(./select)=3]\n").unwrap();
}

pub fn testBirthDayWithPlaceholder(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\BirthdayType", Value::from("1950-01-01"), php_array!["input" => "string", "placeholder" => "", "required" => false, "widget" => "choice"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./select\n            [@id=\"name_month\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"\"]]\n            [./option[@value=\"1\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_day\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"\"]]\n            [./option[@value=\"1\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_year\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"\"]]\n            [./option[@value=\"1950\"][@selected=\"selected\"]]\n    ]\n    [count(./select)=3]\n").unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"number\"]\n    [@name=\"name\"]\n    [@value=\"123\"]\n",
    )
    .unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@value=\"123\"]\n",
    )
    .unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@value=\"1234.56\"]\n    [contains(.., \"€\")]\n").unwrap();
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
    c.assert_widget_matches_xpath(
        &form.create_view(None).unwrap(),
        &PhpArray::new(),
        "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@value=\"1234.56\"]\n",
    )
    .unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"number\"]\n    [@step=\"any\"]\n    [@name=\"name\"]\n    [@value=\"1234.56\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"number\"]\n    [@step=\"0.1\"]\n    [@name=\"name\"]\n    [@value=\"1234.56\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@value=\"10\"]\n    [contains(.., \"%\")]\n").unwrap();
}

pub fn testPercentNoSymbol(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\PercentType", Value::from(0.1_f64), php_array!["symbol" => false, "rounding_mode" => i64::from(NumberFormatter::ROUND_CEILING)]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@value=\"10\"]\n    [not(contains(.., \"%\"))]\n").unwrap();
}

pub fn testPercentCustomSymbol(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\PercentType", Value::from(0.1_f64), php_array!["symbol" => "‱", "rounding_mode" => i64::from(NumberFormatter::ROUND_CEILING)]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [@value=\"10\"]\n    [contains(.., \"‱\")]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./select\n            [@id=\"name_hour\"]\n            [not(@size)]\n            [./option[@value=\"4\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_minute\"]\n            [not(@size)]\n            [./option[@value=\"5\"][@selected=\"selected\"]]\n    ]\n    [count(./select)=2]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./select\n            [@id=\"name_hour\"]\n            [not(@size)]\n            [./option[@value=\"4\"][@selected=\"selected\"]]\n            [count(./option)>23]\n        /following-sibling::select\n            [@id=\"name_minute\"]\n            [not(@size)]\n            [./option[@value=\"5\"][@selected=\"selected\"]]\n            [count(./option)>59]\n        /following-sibling::select\n            [@id=\"name_second\"]\n            [not(@size)]\n            [./option[@value=\"6\"][@selected=\"selected\"]]\n            [count(./option)>59]\n    ]\n    [count(./select)=3]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./input\n            [@type=\"text\"]\n            [@id=\"name_hour\"]\n            [@name=\"name[hour]\"]\n            [@value=\"04\"]\n            [@size=\"1\"]\n            [@required=\"required\"]\n        /following-sibling::input\n            [@type=\"text\"]\n            [@id=\"name_minute\"]\n            [@name=\"name[minute]\"]\n            [@value=\"05\"]\n            [@size=\"1\"]\n            [@required=\"required\"]\n    ]\n    [count(./input)=2]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/input\n    [@type=\"time\"]\n    [@name=\"name\"]\n    [@value=\"04:05\"]\n    [not(@size)]\n").unwrap();
}

pub fn testTimeWithPlaceholderGlobal(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\TimeType", Value::Null, php_array!["input" => "string", "placeholder" => "Change&Me", "required" => false, "widget" => "choice"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./select\n            [@id=\"name_hour\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n            [count(./option)>24]\n        /following-sibling::select\n            [@id=\"name_minute\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n            [count(./option)>60]\n    ]\n    [count(./select)=2]\n").unwrap();
}

pub fn testTimeWithPlaceholderOnYear(c: &Case) {
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\TimeType", Value::Null, php_array!["input" => "string", "required" => false, "placeholder" => php_array!["hour" => "Change&Me"], "widget" => "choice"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./select\n            [@id=\"name_hour\"]\n            [./option[@value=\"\"][not(@selected)][not(@disabled)][.=\"[trans]Change&Me[/trans]\"]]\n            [count(./option)>24]\n        /following-sibling::select\n            [@id=\"name_minute\"]\n            [./option[@value=\"1\"]]\n            [count(./option)>59]\n    ]\n    [count(./select)=2]\n").unwrap();
}

pub fn testTimeErrorBubbling(c: &Case) {
    let form = c
        .factory
        .create_named_builder(
            "form",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "time",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TimeType"),
            php_array!["widget" => "choice"],
        )
        .unwrap()
        .get_form()
        .unwrap();
    form.get("time")
        .unwrap()
        .add_error(FormError::message("[trans]Error![/trans]"))
        .unwrap();
    let view = form.create_view(None).unwrap();
    assert_eq!("", c.render_errors(&view).unwrap());
    assert_ne!("", c.render_errors(&view_child(&view, "time")).unwrap());
}

/// The anonymous `TranslatableInterface` class of
/// `testHelpWithTranslatableInterface()`.
struct TranslatesFoo;

impl TranslatableInterface for TranslatesFoo {
    fn trans(
        &self,
        translator: &dyn TranslatorInterface,
        _locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        translator.trans(Some(b"foo"), &PhpArray::new(), None, None)
    }
}

pub fn testHelpWithTranslatableInterface(c: &Case) {
    let message = TranslatableObject::new(
        "Symfony\\Contracts\\Translation\\TranslatableInterface@anonymous",
        Arc::new(TranslatesFoo),
    )
    .value();

    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            php_array!["help" => message],
        )
        .unwrap();
    let html = c.render_help(&form.create_view(None).unwrap()).unwrap();
    c.assert_matches_xpath(
        &html,
        "/*\n    [@id=\"name_help\"]\n    [.=\"[trans]foo[/trans]\"]\n",
        1,
    );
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"week\"]\n    [@name=\"holidays\"]\n    [@class=\"my&class\"]\n    [@value=\"1970-W01\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"text\"]\n    [@name=\"holidays\"]\n    [@class=\"my&class\"]\n    [@value=\"1970-W01\"]\n").unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], &format!("/div\n    [@class=\"my&class\"]\n    [\n        ./select\n            [@id=\"name_year\"]\n            [./option[@value=\"{}\"][@selected=\"selected\"]]\n        /following-sibling::select\n            [@id=\"name_week\"]\n            [./option[@value=\"{}\"][@selected=\"selected\"]]\n    ]\n    [count(.//select)=2]", data.get(&"year".into()).unwrap().to_php_string().unwrap(), data.get(&"week".into()).unwrap().to_php_string().unwrap())).unwrap();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/div\n    [@class=\"my&class\"]\n    [\n        ./input\n            [@id=\"name_year\"]\n            [@type=\"number\"]\n            [@value=\"2000\"]\n        /following-sibling::input\n            [@id=\"name_week\"]\n            [@type=\"number\"]\n            [@value=\"1\"]\n    ]\n    [count(./input)=2]").unwrap();
}
