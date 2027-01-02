//! Port of Tests/Extension/FormExtensionDaisyUi5LayoutTest.php: the `daisyui_5_layout.html.twig` layout (with the
//! `custom_widgets.html.twig` fixture theme), its own tests, and the
//! inherited tests over it.
//!
//! Generated from the PHP tests by a converter.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/FormExtensionDaisyUi5LayoutTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_form::callable::Callable;
use symfony_form::form_error::FormError;

use super::form_layout_test_case::{CLASS_CONTAINS, Case, Layout, With};
use super::{abstract_div_layout_test_case, abstract_layout_test_case};

/// `getTemplatePaths()`, `getThemes()` and `getTwigGlobals()`.
const LAYOUT: Layout = Layout {
    templates: super::layout_templates,
    themes: &["daisyui_5_layout.html.twig", "custom_widgets.html.twig"],
    globals: || {
        vec![
            ("global", Value::from("")),
            ("dynamic_template_name", Value::from("child_label")),
        ]
    },
    widget_class: CLASS_CONTAINS,
};

/// `setUp()`.
fn case() -> Case {
    Case::new(&LAYOUT)
}

#[test]
fn testLabelDoesNotRenderFieldAttributes() {
    let c = &case();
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
        "/label\n    [@for=\"name\"]\n    [@class=\"label required\"]\n",
        1,
    );
}

#[test]
fn testHelp() {
    let c = &case();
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
    c.assert_matches_xpath(&html, "/*[self::div or self::p]\n    [@id=\"name_help\"]\n    [contains(@class, \"mt-1\")]\n    [contains(@class, \"label\")]\n    [.=\"[trans]Help text test![/trans]\"]\n", 1);
}

#[test]
fn testSingleChoiceAttributesWithMainAttributes() {
    let c = &case();
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => false, "attr" => php_array!["class" => "bar&baz"]]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "bar&baz"]], "/select\n    [@name=\"name\"]\n    [contains(@class, \"bar&baz\")]\n    [not(@required)]\n    [\n        ./option[@value=\"&a\"][@selected=\"selected\"][.=\"[trans]Choice&A[/trans]\"][not(@id)][not(@name)]\n        /following-sibling::option[@value=\"&b\"][not(@class)][not(@selected)][.=\"[trans]Choice&B[/trans]\"][not(@id)][not(@name)]\n    ]\n    [count(./option)=2]\n").unwrap();
}

#[test]
fn testSingleExpandedChoiceAttributesWithMainAttributes() {
    let c = &case();
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true, "attr" => php_array!["class" => "bar&baz"]]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "bar&baz"]], "/div\n    [@class=\"bar&baz\"]\n    [\n        ./div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]]\n        /following-sibling::div\n            [./input[@type=\"hidden\"][@id=\"name__token\"]]\n    ]\n    [count(.//input)=3]\n").unwrap();
}

#[test]
fn testSingleChoiceExpanded() {
    let c = &case();
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]]\n            [contains(., \"[trans]Choice&A[/trans]\")]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]]\n            [contains(., \"[trans]Choice&B[/trans]\")]\n        /following-sibling::div\n            [./input[@type=\"hidden\"][@id=\"name__token\"]]\n    ]\n    [count(.//input)=3]\n").unwrap();
}

#[test]
fn testSingleChoiceExpandedWithoutTranslation() {
    let c = &case();
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true, "choice_translation_domain" => false, "placeholder" => "Placeholder&Not&Translated"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]]\n            [contains(., \"Choice&A\")]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]]\n            [contains(., \"Choice&B\")]\n        /following-sibling::div\n            [./input[@type=\"hidden\"][@id=\"name__token\"]]\n    ]\n    [count(.//input)=3]\n").unwrap();
}

#[test]
fn testSingleChoiceExpandedAttributes() {
    let c = &case();
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_attr" => php_array!["Choice&B" => php_array!["class" => "foo&bar"]], "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]]\n            [contains(., \"[trans]Choice&A[/trans]\")]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]]\n            [contains(., \"[trans]Choice&B[/trans]\")]\n        /following-sibling::div\n            [./input[@type=\"hidden\"][@id=\"name__token\"]]\n    ]\n    [count(.//input)=3]\n").unwrap();
}

#[test]
fn testSingleChoiceExpandedWithPlaceholder() {
    let c = &case();
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true, "placeholder" => "Test&Me", "required" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_placeholder\"][not(@checked)]]\n            [contains(., \"[trans]Test&Me[/trans]\")]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@checked]]\n            [contains(., \"[trans]Choice&A[/trans]\")]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][not(@checked)]]\n            [contains(., \"[trans]Choice&B[/trans]\")]\n        /following-sibling::div\n            [./input[@type=\"hidden\"][@id=\"name__token\"]]\n    ]\n    [count(.//input)=4]\n").unwrap();
}

#[test]
fn testSingleChoiceExpandedWithPlaceholderWithoutTranslation() {
    let c = &case();
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "multiple" => false, "expanded" => true, "required" => false, "choice_translation_domain" => false, "placeholder" => "Placeholder&Not&Translated"]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_placeholder\"][not(@checked)]]\n            [contains(., \"Placeholder&Not&Translated\")]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@checked]]\n            [contains(., \"Choice&A\")]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][not(@checked)]]\n            [contains(., \"Choice&B\")]\n        /following-sibling::div\n            [./input[@type=\"hidden\"][@id=\"name__token\"]]\n    ]\n    [count(.//input)=4]\n").unwrap();
}

#[test]
fn testSingleChoiceExpandedWithBooleanValue() {
    let c = &case();
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::Bool(true), php_array!["choices" => php_array!["Choice&A" => "1", "Choice&B" => "0"], "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@checked]]\n            [contains(., \"[trans]Choice&A[/trans]\")]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][not(@checked)]]\n            [contains(., \"[trans]Choice&B[/trans]\")]\n        /following-sibling::div\n            [./input[@type=\"hidden\"][@id=\"name__token\"]]\n    ]\n    [count(.//input)=3]\n").unwrap();
}

#[test]
fn testMultipleChoiceExpanded() {
    let c = &case();
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a", "&c"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c"], "multiple" => true, "expanded" => true, "required" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[contains(@class, \"flex\")]\n            [./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@checked][not(@required)]]\n            [contains(., \"[trans]Choice&A[/trans]\")]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][not(@checked)][not(@required)]]\n            [contains(., \"[trans]Choice&B[/trans]\")]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_2\"][@checked][not(@required)]]\n            [contains(., \"[trans]Choice&C[/trans]\")]\n        /following-sibling::div\n            [./input[@type=\"hidden\"][@id=\"name__token\"]]\n    ]\n    [count(.//input)=4]\n").unwrap();
}

#[test]
fn testMultipleChoiceExpandedWithoutTranslation() {
    let c = &case();
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a", "&c"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c"], "multiple" => true, "expanded" => true, "required" => true, "choice_translation_domain" => false]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[contains(@class, \"flex\")]\n            [./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@checked][not(@required)]]\n            [contains(., \"Choice&A\")]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][not(@checked)][not(@required)]]\n            [contains(., \"Choice&B\")]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_2\"][@checked][not(@required)]]\n            [contains(., \"Choice&C\")]\n        /following-sibling::div\n            [./input[@type=\"hidden\"][@id=\"name__token\"]]\n    ]\n    [count(.//input)=4]\n").unwrap();
}

#[test]
fn testMultipleChoiceExpandedAttributes() {
    let c = &case();
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a", "&c"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b", "Choice&C" => "&c"], "choice_attr" => php_array!["Choice&B" => php_array!["class" => "foo&bar"]], "multiple" => true, "expanded" => true, "required" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[contains(@class, \"flex\")]\n            [./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@checked][not(@required)]]\n            [contains(., \"[trans]Choice&A[/trans]\")]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][not(@checked)][not(@required)]]\n            [contains(., \"[trans]Choice&B[/trans]\")]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_2\"][@checked][not(@required)]]\n            [contains(., \"[trans]Choice&C[/trans]\")]\n        /following-sibling::div\n            [./input[@type=\"hidden\"][@id=\"name__token\"]]\n    ]\n    [count(.//input)=4]\n").unwrap();
}

#[test]
fn testWidgetAttributeNameRepeatedIfTrue() {
    let c = &case();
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
    assert_eq!(
        "<input type=\"text\" id=\"text\" name=\"text\" required=\"required\" foo=\"foo\" class=\"input mt-2\" value=\"value\" />",
        html
    );
}

#[test]
fn testButtonAttributes() {
    let c = &case();
    let form = c.factory.create_named("button", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ButtonType", Value::Null, php_array!["disabled" => true, "attr" => php_array!["class" => "foobar", "data-foo" => "bar"]]).unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    assert_eq!(
        "<button type=\"button\" id=\"button\" name=\"button\" disabled=\"disabled\" class=\"foobar btn\" data-foo=\"bar\">[trans]Button[/trans]</button>",
        html
    );
}

#[test]
fn testButtonAttributeNameRepeatedIfTrue() {
    let c = &case();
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
    assert_eq!(
        "<button type=\"button\" id=\"button\" name=\"button\" foo=\"foo\" class=\"btn-neutral btn\">[trans]Button[/trans]</button>",
        html
    );
}

#[test]
fn testRowOverrideVariables() {
    let c = &case();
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
    c.assert_matches_xpath(&html, "/div\n    [\n        ./label[@for=\"name\"][@class=\"my&label&class required\"][.=\"[trans]foo&bar[/trans]\"]\n        /following-sibling::input[@id=\"name\"][contains(@class, \"my&class\")]\n    ]\n", 1);
}

#[test]
fn testChoiceRowWithCustomBlock() {
    let c = &case();
    let form = c.factory.create_named_builder("name_c", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("a"), php_array!["choices" => php_array!["ChoiceA" => "a", "ChoiceB" => "b"], "expanded" => true]).unwrap().get_form().unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[contains(., \"[trans]ChoiceA[/trans]\")]\n        /following-sibling::div[contains(., \"[trans]ChoiceB[/trans]\")]\n    ]\n").unwrap();
}

#[test]
fn testSingleChoiceExpandedWithLabelsAsFalse() {
    let c = &case();
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_label" => false, "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]]\n        /following-sibling::div[./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]]\n        /following-sibling::div[./input[@type=\"hidden\"][@id=\"name__token\"]]\n    ]\n    [count(.//input)=3]\n").unwrap();
}

#[test]
fn testSingleChoiceExpandedWithLabelsSetByCallable() {
    let c = &case();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]]\n            [contains(., \"[trans]label.&a[/trans]\")]\n        /following-sibling::div\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"radio\"][@name=\"name\"][@id=\"name_2\"][@value=\"&c\"][not(@checked)]]\n            [contains(., \"[trans]label.&c[/trans]\")]\n        /following-sibling::div\n            [./input[@type=\"hidden\"][@id=\"name__token\"]]\n    ]\n    [count(.//input)=4]\n").unwrap();
}

#[test]
fn testSingleChoiceExpandedWithLabelsSetFalseByCallable() {
    let c = &case();
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from("&a"), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_label" => Callable::new(|_| Ok(Value::Bool(false))).to_value(), "multiple" => false, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[./input[@type=\"radio\"][@name=\"name\"][@id=\"name_0\"][@value=\"&a\"][@checked]]\n        /following-sibling::div[./input[@type=\"radio\"][@name=\"name\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]]\n        /following-sibling::div[./input[@type=\"hidden\"][@id=\"name__token\"]]\n    ]\n    [count(.//input)=3]\n").unwrap();
}

#[test]
fn testMultipleChoiceExpandedWithLabelsAsFalse() {
    let c = &case();
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_label" => false, "multiple" => true, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@value=\"&a\"][@checked]]\n        /following-sibling::div[./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]]\n        /following-sibling::div[./input[@type=\"hidden\"][@id=\"name__token\"]]\n    ]\n    [count(.//input)=3]\n").unwrap();
}

#[test]
fn testMultipleChoiceExpandedWithLabelsSetByCallable() {
    let c = &case();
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
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[contains(@class, \"flex\")]\n            [./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@value=\"&a\"][@checked]]\n            [contains(., \"[trans]label.&a[/trans]\")]\n        /following-sibling::div\n            [./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]]\n        /following-sibling::div[contains(@class, \"flex\")]\n            [./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_2\"][@value=\"&c\"][not(@checked)]]\n            [contains(., \"[trans]label.&c[/trans]\")]\n        /following-sibling::div\n            [./input[@type=\"hidden\"][@id=\"name__token\"]]\n    ]\n    [count(.//input)=4]\n").unwrap();
}

#[test]
fn testMultipleChoiceExpandedWithLabelsSetFalseByCallable() {
    let c = &case();
    let form = c.factory.create_named("name", "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType", Value::from(php_array!["&a"]), php_array!["choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"], "choice_label" => Callable::new(|_| Ok(Value::Bool(false))).to_value(), "multiple" => true, "expanded" => true]).unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &PhpArray::new(), "/div\n    [\n        ./div[./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_0\"][@value=\"&a\"][@checked]]\n        /following-sibling::div[./input[@type=\"checkbox\"][@name=\"name[]\"][@id=\"name_1\"][@value=\"&b\"][not(@checked)]]\n        /following-sibling::div[./input[@type=\"hidden\"][@id=\"name__token\"]]\n    ]\n    [count(.//input)=3]\n").unwrap();
}

#[test]
fn testFormErrorsRenderIdPerError() {
    let c = &case();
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
    let html = c.render_errors(&form.create_view(None).unwrap()).unwrap();
    c.assert_matches_xpath(&html, "/ul\n    [\n        ./li[@id=\"name_error1\"][@class=\"text-error\"][.=\"[trans]Error 1[/trans]\"]\n        /following-sibling::li[@id=\"name_error2\"][@class=\"text-error\"][.=\"[trans]Error 2[/trans]\"]\n    ]\n", 1);
}

#[test]
fn testSubmitWidgetIncludesBtnClass() {
    let c = &case();
    let form = c
        .factory
        .create_named_builder(
            "post",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap()
        .with(
            "go",
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\SubmitType"),
            PhpArray::new(),
        )
        .unwrap()
        .get_form()
        .unwrap();
    let html = c
        .render_widget(
            &form.get("go").unwrap().create_view(None).unwrap(),
            PhpArray::new(),
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/button\n    [@type=\"submit\"]\n    [contains(concat(\" \", normalize-space(@class), \" \"), \" btn \")]\n    [contains(concat(\" \", normalize-space(@class), \" \"), \" btn-primary \")]\n    [not(contains(concat(\" \", normalize-space(@class), \" \"), \" btn btn \"))]\n", 1);
}

#[test]
fn testFormWidgetSimpleHonorsCallerWidgetClass() {
    let c = &case();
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
        .render_widget(
            &form.create_view(None).unwrap(),
            php_array!["widget_class" => "custom-widget"],
        )
        .unwrap();
    c.assert_matches_xpath(&html, "/input\n    [@type=\"text\"]\n    [@name=\"name\"]\n    [contains(concat(\" \", normalize-space(@class), \" \"), \" custom-widget \")]\n    [not(contains(concat(\" \", normalize-space(@class), \" \"), \" input \"))]\n", 1);
}

#[test]
fn testFileWidgetErrorClassNotDuplicated() {
    let c = &case();
    let form = c
        .factory
        .create_named(
            "upload",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FileType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    form.add_error(FormError::message("[trans]Error![/trans]"))
        .unwrap();
    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    c.assert_matches_xpath(&html, "/input\n    [@type=\"file\"]\n    [contains(concat(\" \", normalize-space(@class), \" \"), \" file-input \")]\n    [contains(concat(\" \", normalize-space(@class), \" \"), \" file-input-error \")]\n    [not(contains(concat(\" \", normalize-space(@class), \" \"), \" input-error \"))]\n", 1);
}

// The inherited tests.

#[test]
fn testRow() {
    abstract_div_layout_test_case::testRow(&case());
}

#[test]
fn testRepeatedRow() {
    abstract_div_layout_test_case::testRepeatedRow(&case());
}

#[test]
fn testButtonRow() {
    abstract_div_layout_test_case::testButtonRow(&case());
}

#[test]
fn testRest() {
    abstract_div_layout_test_case::testRest(&case());
}

#[test]
fn testRestWithChildrenForms() {
    abstract_div_layout_test_case::testRestWithChildrenForms(&case());
}

#[test]
fn testRestAndRepeatedWithRow() {
    abstract_div_layout_test_case::testRestAndRepeatedWithRow(&case());
}

#[test]
fn testRestAndRepeatedWithRowPerChild() {
    abstract_div_layout_test_case::testRestAndRepeatedWithRowPerChild(&case());
}

#[test]
fn testRestAndRepeatedWithWidgetPerChild() {
    abstract_div_layout_test_case::testRestAndRepeatedWithWidgetPerChild(&case());
}

#[test]
fn testCollection() {
    abstract_div_layout_test_case::testCollection(&case());
}

#[test]
fn testCollectionWithAlternatingRowTypes() {
    abstract_div_layout_test_case::testCollectionWithAlternatingRowTypes(&case());
}

#[test]
fn testEmptyCollection() {
    abstract_div_layout_test_case::testEmptyCollection(&case());
}

#[test]
fn testCollectionRow() {
    abstract_div_layout_test_case::testCollectionRow(&case());
}

#[test]
fn testForm() {
    abstract_div_layout_test_case::testForm(&case());
}

#[test]
fn testFormWidget() {
    abstract_div_layout_test_case::testFormWidget(&case());
}

#[test]
fn testNestedFormError() {
    abstract_div_layout_test_case::testNestedFormError(&case());
}

#[test]
fn testRepeated() {
    abstract_div_layout_test_case::testRepeated(&case());
}

#[test]
fn testRepeatedWithCustomOptions() {
    abstract_div_layout_test_case::testRepeatedWithCustomOptions(&case());
}

#[test]
fn testSearchInputName() {
    abstract_div_layout_test_case::testSearchInputName(&case());
}

#[test]
fn testLabelHasNoId() {
    abstract_div_layout_test_case::testLabelHasNoId(&case());
}

#[test]
fn testLabelIsNotRenderedWhenSetToFalse() {
    abstract_div_layout_test_case::testLabelIsNotRenderedWhenSetToFalse(&case());
}

#[test]
fn testCollectionRowWithCustomBlock() {
    abstract_div_layout_test_case::testCollectionRowWithCustomBlock(&case());
}

#[test]
fn testSingleChoiceWithoutDuplicatePreferredIsSelected() {
    abstract_div_layout_test_case::testSingleChoiceWithoutDuplicatePreferredIsSelected(&case());
}

#[test]
fn testSingleChoiceWithoutDuplicateNotPreferredIsSelected() {
    abstract_div_layout_test_case::testSingleChoiceWithoutDuplicateNotPreferredIsSelected(&case());
}

#[test]
fn testFormEndWithRest() {
    abstract_div_layout_test_case::testFormEndWithRest(&case());
}

#[test]
fn testFormEndWithoutRest() {
    abstract_div_layout_test_case::testFormEndWithoutRest(&case());
}

#[test]
fn testWidgetContainerAttributes() {
    abstract_div_layout_test_case::testWidgetContainerAttributes(&case());
}

#[test]
fn testWidgetContainerAttributeNameRepeatedIfTrue() {
    abstract_div_layout_test_case::testWidgetContainerAttributeNameRepeatedIfTrue(&case());
}

#[test]
fn testCsrf() {
    abstract_div_layout_test_case::testCsrf(&case());
}

#[test]
fn testThemeBlockInheritance() {
    abstract_div_layout_test_case::testThemeBlockInheritance(&case());
}

#[test]
fn testThemeInheritance() {
    abstract_div_layout_test_case::testThemeInheritance(&case());
}

#[test]
fn testLabel() {
    abstract_layout_test_case::testLabel(&case());
}

#[test]
fn testLabelWithoutTranslation() {
    abstract_layout_test_case::testLabelWithoutTranslation(&case());
}

#[test]
fn testLabelWithCustomTextPassedAsOption() {
    abstract_layout_test_case::testLabelWithCustomTextPassedAsOption(&case());
}

#[test]
fn testLabelWithCustomTextPassedDirectly() {
    abstract_layout_test_case::testLabelWithCustomTextPassedDirectly(&case());
}

#[test]
fn testLabelWithCustomTextPassedAsOptionAndDirectly() {
    abstract_layout_test_case::testLabelWithCustomTextPassedAsOptionAndDirectly(&case());
}

#[test]
fn testLabelWithCustomAttributesPassedDirectly() {
    abstract_layout_test_case::testLabelWithCustomAttributesPassedDirectly(&case());
}

#[test]
fn testLabelWithCustomTextAndCustomAttributesPassedDirectly() {
    abstract_layout_test_case::testLabelWithCustomTextAndCustomAttributesPassedDirectly(&case());
}

#[test]
fn testLabelWithCustomTextAsOptionAndCustomAttributesPassedDirectly() {
    abstract_layout_test_case::testLabelWithCustomTextAsOptionAndCustomAttributesPassedDirectly(
        &case(),
    );
}

#[test]
fn testLabelFormatName() {
    abstract_layout_test_case::testLabelFormatName(&case());
}

#[test]
fn testLabelFormatId() {
    abstract_layout_test_case::testLabelFormatId(&case());
}

#[test]
fn testLabelFormatAsFormOption() {
    abstract_layout_test_case::testLabelFormatAsFormOption(&case());
}

#[test]
fn testLabelFormatOverriddenOption() {
    abstract_layout_test_case::testLabelFormatOverriddenOption(&case());
}

#[test]
fn testLabelWithoutTranslationOnButton() {
    abstract_layout_test_case::testLabelWithoutTranslationOnButton(&case());
}

#[test]
fn testLabelFormatOnButton() {
    abstract_layout_test_case::testLabelFormatOnButton(&case());
}

#[test]
fn testLabelFormatOnButtonId() {
    abstract_layout_test_case::testLabelFormatOnButtonId(&case());
}

#[test]
fn testHelpNotSet() {
    abstract_layout_test_case::testHelpNotSet(&case());
}

#[test]
fn testHelpSetLinkFromWidget() {
    abstract_layout_test_case::testHelpSetLinkFromWidget(&case());
}

#[test]
fn testHelpNotSetNotLinkedFromWidget() {
    abstract_layout_test_case::testHelpNotSetNotLinkedFromWidget(&case());
}

#[test]
fn testErrors() {
    abstract_layout_test_case::testErrors(&case());
}

#[test]
fn testOverrideWidgetBlock() {
    abstract_layout_test_case::testOverrideWidgetBlock(&case());
}

#[test]
fn testCheckedCheckbox() {
    abstract_layout_test_case::testCheckedCheckbox(&case());
}

#[test]
fn testUncheckedCheckbox() {
    abstract_layout_test_case::testUncheckedCheckbox(&case());
}

#[test]
fn testCheckboxWithValue() {
    abstract_layout_test_case::testCheckboxWithValue(&case());
}

#[test]
fn testSingleChoice() {
    abstract_layout_test_case::testSingleChoice(&case());
}

#[test]
fn testSelectWithSizeBiggerThanOneCanBeRequired() {
    abstract_layout_test_case::testSelectWithSizeBiggerThanOneCanBeRequired(&case());
}

#[test]
fn testSingleChoiceWithoutTranslation() {
    abstract_layout_test_case::testSingleChoiceWithoutTranslation(&case());
}

#[test]
fn testSingleChoiceWithPlaceholderWithoutTranslation() {
    abstract_layout_test_case::testSingleChoiceWithPlaceholderWithoutTranslation(&case());
}

#[test]
fn testSingleChoiceAttributes() {
    abstract_layout_test_case::testSingleChoiceAttributes(&case());
}

#[test]
fn testSingleChoiceWithPreferred() {
    abstract_layout_test_case::testSingleChoiceWithPreferred(&case());
}

#[test]
fn testSingleChoiceWithPreferredAndNoSeparator() {
    abstract_layout_test_case::testSingleChoiceWithPreferredAndNoSeparator(&case());
}

#[test]
fn testSingleChoiceWithPreferredAndBlankSeparator() {
    abstract_layout_test_case::testSingleChoiceWithPreferredAndBlankSeparator(&case());
}

#[test]
fn testChoiceWithOnlyPreferred() {
    abstract_layout_test_case::testChoiceWithOnlyPreferred(&case());
}

#[test]
fn testSingleChoiceNonRequired() {
    abstract_layout_test_case::testSingleChoiceNonRequired(&case());
}

#[test]
fn testSingleChoiceNonRequiredNoneSelected() {
    abstract_layout_test_case::testSingleChoiceNonRequiredNoneSelected(&case());
}

#[test]
fn testSingleChoiceNonRequiredWithPlaceholder() {
    abstract_layout_test_case::testSingleChoiceNonRequiredWithPlaceholder(&case());
}

#[test]
fn testSingleChoiceRequiredWithPlaceholderViaView() {
    abstract_layout_test_case::testSingleChoiceRequiredWithPlaceholderViaView(&case());
}

#[test]
fn testSingleChoiceGrouped() {
    abstract_layout_test_case::testSingleChoiceGrouped(&case());
}

#[test]
fn testMultipleChoice() {
    abstract_layout_test_case::testMultipleChoice(&case());
}

#[test]
fn testMultipleChoiceAttributes() {
    abstract_layout_test_case::testMultipleChoiceAttributes(&case());
}

#[test]
fn testMultipleChoiceSkipsPlaceholder() {
    abstract_layout_test_case::testMultipleChoiceSkipsPlaceholder(&case());
}

#[test]
fn testMultipleChoiceNonRequired() {
    abstract_layout_test_case::testMultipleChoiceNonRequired(&case());
}

#[test]
fn testCountry() {
    abstract_layout_test_case::testCountry(&case());
}

#[test]
fn testCountryWithPlaceholder() {
    abstract_layout_test_case::testCountryWithPlaceholder(&case());
}

#[test]
fn testEmail() {
    abstract_layout_test_case::testEmail(&case());
}

#[test]
fn testEmailWithMaxLength() {
    abstract_layout_test_case::testEmailWithMaxLength(&case());
}

#[test]
fn testFile() {
    abstract_layout_test_case::testFile(&case());
}

#[test]
fn testHidden() {
    abstract_layout_test_case::testHidden(&case());
}

#[test]
fn testDisabled() {
    abstract_layout_test_case::testDisabled(&case());
}

#[test]
fn testLanguage() {
    abstract_layout_test_case::testLanguage(&case());
}

#[test]
fn testLocale() {
    abstract_layout_test_case::testLocale(&case());
}

#[test]
fn testPassword() {
    abstract_layout_test_case::testPassword(&case());
}

#[test]
fn testPasswordSubmittedWithNotAlwaysEmpty() {
    abstract_layout_test_case::testPasswordSubmittedWithNotAlwaysEmpty(&case());
}

#[test]
fn testPasswordWithMaxLength() {
    abstract_layout_test_case::testPasswordWithMaxLength(&case());
}

#[test]
fn testCheckedRadio() {
    abstract_layout_test_case::testCheckedRadio(&case());
}

#[test]
fn testUncheckedRadio() {
    abstract_layout_test_case::testUncheckedRadio(&case());
}

#[test]
fn testRadioWithValue() {
    abstract_layout_test_case::testRadioWithValue(&case());
}

#[test]
fn testRange() {
    abstract_layout_test_case::testRange(&case());
}

#[test]
fn testRangeWithMinMaxValues() {
    abstract_layout_test_case::testRangeWithMinMaxValues(&case());
}

#[test]
fn testTextarea() {
    abstract_layout_test_case::testTextarea(&case());
}

#[test]
fn testText() {
    abstract_layout_test_case::testText(&case());
}

#[test]
fn testTextWithMaxLength() {
    abstract_layout_test_case::testTextWithMaxLength(&case());
}

#[test]
fn testSearch() {
    abstract_layout_test_case::testSearch(&case());
}

#[test]
fn testTimezone() {
    abstract_layout_test_case::testTimezone(&case());
}

#[test]
fn testTimezoneWithPlaceholder() {
    abstract_layout_test_case::testTimezoneWithPlaceholder(&case());
}

#[test]
fn testUrlWithDefaultProtocol() {
    abstract_layout_test_case::testUrlWithDefaultProtocol(&case());
}

#[test]
fn testUrlWithoutDefaultProtocol() {
    abstract_layout_test_case::testUrlWithoutDefaultProtocol(&case());
}

#[test]
fn testCollectionPrototype() {
    abstract_layout_test_case::testCollectionPrototype(&case());
}

#[test]
fn testEmptyRootFormName() {
    abstract_layout_test_case::testEmptyRootFormName(&case());
}

#[test]
fn testButton() {
    abstract_layout_test_case::testButton(&case());
}

#[test]
fn testButtonLabelIsEmpty() {
    abstract_layout_test_case::testButtonLabelIsEmpty(&case());
}

#[test]
fn testButtonlabelWithoutTranslation() {
    abstract_layout_test_case::testButtonlabelWithoutTranslation(&case());
}

#[test]
fn testSubmit() {
    abstract_layout_test_case::testSubmit(&case());
}

#[test]
fn testReset() {
    abstract_layout_test_case::testReset(&case());
}

#[test]
fn testStartTag() {
    abstract_layout_test_case::testStartTag(&case());
}

#[test]
fn testStartTagForPutRequest() {
    abstract_layout_test_case::testStartTagForPutRequest(&case());
}

#[test]
fn testStartTagWithOverriddenVars() {
    abstract_layout_test_case::testStartTagWithOverriddenVars(&case());
}

#[test]
fn testStartTagForMultipartForm() {
    abstract_layout_test_case::testStartTagForMultipartForm(&case());
}

#[test]
fn testStartTagWithExtraAttributes() {
    abstract_layout_test_case::testStartTagWithExtraAttributes(&case());
}

#[test]
fn testWidgetAttributes() {
    abstract_layout_test_case::testWidgetAttributes(&case());
}

#[test]
fn testWidgetAttributeHiddenIfFalse() {
    abstract_layout_test_case::testWidgetAttributeHiddenIfFalse(&case());
}

#[test]
fn testButtonAttributeHiddenIfFalse() {
    abstract_layout_test_case::testButtonAttributeHiddenIfFalse(&case());
}

#[test]
fn testTextareaWithWhitespaceOnlyContentRetainsValue() {
    abstract_layout_test_case::testTextareaWithWhitespaceOnlyContentRetainsValue(&case());
}

#[test]
fn testTextareaWithWhitespaceOnlyContentRetainsValueWhenRenderingForm() {
    abstract_layout_test_case::testTextareaWithWhitespaceOnlyContentRetainsValueWhenRenderingForm(
        &case(),
    );
}

#[test]
fn testWidgetContainerAttributeHiddenIfFalse() {
    abstract_layout_test_case::testWidgetContainerAttributeHiddenIfFalse(&case());
}

#[test]
fn testTranslatedAttributes() {
    abstract_layout_test_case::testTranslatedAttributes(&case());
}

#[test]
fn testAttributesNotTranslatedWhenTranslationDomainIsFalse() {
    abstract_layout_test_case::testAttributesNotTranslatedWhenTranslationDomainIsFalse(&case());
}

#[test]
fn testTel() {
    abstract_layout_test_case::testTel(&case());
}

#[test]
fn testColor() {
    abstract_layout_test_case::testColor(&case());
}

#[test]
fn testLabelWithTranslationParameters() {
    abstract_layout_test_case::testLabelWithTranslationParameters(&case());
}

#[test]
fn testHelpWithTranslationParameters() {
    abstract_layout_test_case::testHelpWithTranslationParameters(&case());
}

#[test]
fn testAttributesWithTranslationParameters() {
    abstract_layout_test_case::testAttributesWithTranslationParameters(&case());
}

#[test]
fn testButtonWithTranslationParameters() {
    abstract_layout_test_case::testButtonWithTranslationParameters(&case());
}

#[test]
fn testSingleChoiceRequiredWithPlaceholder() {
    abstract_layout_test_case::testSingleChoiceRequiredWithPlaceholder(&case());
}

#[test]
fn testLabelWithTranslatableMessage() {
    abstract_layout_test_case::testLabelWithTranslatableMessage(&case());
}

#[test]
fn testHelpWithTranslatableMessage() {
    abstract_layout_test_case::testHelpWithTranslatableMessage(&case());
}

#[test]
fn testSubmitFormNoValidate() {
    abstract_layout_test_case::testSubmitFormNoValidate(&case());
}

#[test]
fn testBirthDay() {
    abstract_layout_test_case::testBirthDay(&case());
}

#[test]
fn testBirthDayWithPlaceholder() {
    abstract_layout_test_case::testBirthDayWithPlaceholder(&case());
}

#[test]
fn testDateChoice() {
    abstract_layout_test_case::testDateChoice(&case());
}

#[test]
fn testDateChoiceWithPlaceholderGlobal() {
    abstract_layout_test_case::testDateChoiceWithPlaceholderGlobal(&case());
}

#[test]
fn testDateChoiceWithPlaceholderOnYear() {
    abstract_layout_test_case::testDateChoiceWithPlaceholderOnYear(&case());
}

#[test]
fn testDateErrorBubbling() {
    abstract_layout_test_case::testDateErrorBubbling(&case());
}

#[test]
fn testDateSingleText() {
    abstract_layout_test_case::testDateSingleText(&case());
}

#[test]
fn testDateText() {
    abstract_layout_test_case::testDateText(&case());
}

#[test]
fn testDateTime() {
    abstract_layout_test_case::testDateTime(&case());
}

#[test]
fn testDateTimeSingleText() {
    abstract_layout_test_case::testDateTimeSingleText(&case());
}

#[test]
fn testDateTimeWithHourAndMinute() {
    abstract_layout_test_case::testDateTimeWithHourAndMinute(&case());
}

#[test]
fn testDateTimeWithPlaceholderGlobal() {
    abstract_layout_test_case::testDateTimeWithPlaceholderGlobal(&case());
}

#[test]
fn testDateTimeWithSeconds() {
    abstract_layout_test_case::testDateTimeWithSeconds(&case());
}

#[test]
fn testDateTimeWithWidgetSingleText() {
    abstract_layout_test_case::testDateTimeWithWidgetSingleText(&case());
}

#[test]
fn testHelpWithTranslatableInterface() {
    abstract_layout_test_case::testHelpWithTranslatableInterface(&case());
}

#[test]
fn testInteger() {
    abstract_layout_test_case::testInteger(&case());
}

#[test]
fn testIntegerTypeWithGroupingRendersAsTextInput() {
    abstract_layout_test_case::testIntegerTypeWithGroupingRendersAsTextInput(&case());
}

#[test]
fn testLabelOnForm() {
    let c = &case();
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
        "/label\n    [@class=\"label required\"]\n    [.=\"[trans]Name[/trans]\"]\n",
        1,
    );
}

#[test]
fn testMoney() {
    abstract_layout_test_case::testMoney(&case());
}

#[test]
fn testNumber() {
    abstract_layout_test_case::testNumber(&case());
}

#[test]
fn testPercent() {
    abstract_layout_test_case::testPercent(&case());
}

#[test]
fn testPercentCustomSymbol() {
    abstract_layout_test_case::testPercentCustomSymbol(&case());
}

#[test]
fn testPercentNoSymbol() {
    abstract_layout_test_case::testPercentNoSymbol(&case());
}

#[test]
fn testRenderNumberWithHtml5NumberType() {
    abstract_layout_test_case::testRenderNumberWithHtml5NumberType(&case());
}

#[test]
fn testRenderNumberWithHtml5NumberTypeAndStepAttribute() {
    abstract_layout_test_case::testRenderNumberWithHtml5NumberTypeAndStepAttribute(&case());
}

#[test]
fn testTime() {
    abstract_layout_test_case::testTime(&case());
}

#[test]
fn testTimeErrorBubbling() {
    abstract_layout_test_case::testTimeErrorBubbling(&case());
}

#[test]
fn testTimeSingleText() {
    abstract_layout_test_case::testTimeSingleText(&case());
}

#[test]
fn testTimeText() {
    abstract_layout_test_case::testTimeText(&case());
}

#[test]
fn testTimeWithPlaceholderGlobal() {
    abstract_layout_test_case::testTimeWithPlaceholderGlobal(&case());
}

#[test]
fn testTimeWithPlaceholderOnYear() {
    abstract_layout_test_case::testTimeWithPlaceholderOnYear(&case());
}

#[test]
fn testTimeWithSeconds() {
    abstract_layout_test_case::testTimeWithSeconds(&case());
}

#[test]
fn testWeekChoices() {
    abstract_layout_test_case::testWeekChoices(&case());
}

#[test]
fn testWeekSingleText() {
    let c = &case();
    let form = c
        .factory
        .create_named(
            "holidays",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\WeekType",
            Value::from("1970-W01"),
            php_array!["input" => "string", "widget" => "single_text"],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"week\"]\n    [@name=\"holidays\"]\n    [contains(@class, \"my&class\")]\n    [@value=\"1970-W01\"]\n").unwrap();
}

#[test]
fn testWeekSingleTextNoHtml5() {
    let c = &case();
    let form = c
        .factory
        .create_named(
            "holidays",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\WeekType",
            Value::from("1970-W01"),
            php_array!["input" => "string", "widget" => "single_text", "html5" => false],
        )
        .unwrap();
    c.assert_widget_matches_xpath(&form.create_view(None).unwrap(), &php_array!["attr" => php_array!["class" => "my&class"]], "/input\n    [@type=\"text\"]\n    [@name=\"holidays\"]\n    [contains(@class, \"my&class\")]\n    [@value=\"1970-W01\"]\n").unwrap();
}

#[test]
fn testWeekText() {
    abstract_layout_test_case::testWeekText(&case());
}

#[test]
fn testBoundsRow() {
    abstract_layout_test_case::testBoundsRow(&case());
}

#[test]
fn testBoundsRowWithoutLabel() {
    abstract_layout_test_case::testBoundsRowWithoutLabel(&case());
}

#[test]
fn testSingleChoiceGroupedWithTranslatableGroupLabels() {
    abstract_layout_test_case::testSingleChoiceGroupedWithTranslatableGroupLabels(&case());
}

#[test]
fn testPolymorphicCollectionPrototypes() {
    abstract_layout_test_case::testPolymorphicCollectionPrototypes(&case());
}

#[test]
fn testStartTagRendersNoIdWhenNothingReferencesIt() {
    abstract_layout_test_case::testStartTagRendersNoIdWhenNothingReferencesIt(&case());
}

#[test]
fn testStartTagIdIsWhatFormAttrChildrenReference() {
    abstract_layout_test_case::testStartTagIdIsWhatFormAttrChildrenReference(&case());
}

#[test]
fn testStartTagIdIsTheFormAttrStringIdentifier() {
    abstract_layout_test_case::testStartTagIdIsTheFormAttrStringIdentifier(&case());
}

#[test]
fn testStartTagKeepsAnExplicitIdFromAttr() {
    abstract_layout_test_case::testStartTagKeepsAnExplicitIdFromAttr(&case());
}

#[test]
fn testStartTagRendersTheFormNameByDefault() {
    abstract_layout_test_case::testStartTagRendersTheFormNameByDefault(&case());
}

#[test]
fn testStartTagWithNameDisabledFromAttr() {
    abstract_layout_test_case::testStartTagWithNameDisabledFromAttr(&case());
}

#[test]
fn testStartTagWithNameOverriddenFromAttr() {
    abstract_layout_test_case::testStartTagWithNameOverriddenFromAttr(&case());
}

#[test]
fn testRowWithRowAttr() {
    abstract_div_layout_test_case::testRowWithRowAttr(&case());
}

#[test]
fn testButtonRowWithRowAttr() {
    abstract_div_layout_test_case::testButtonRowWithRowAttr(&case());
}

#[test]
fn testChoiceWithTranslatableLabelAndTranslationParameters() {
    abstract_layout_test_case::testChoiceWithTranslatableLabelAndTranslationParameters(&case());
}

#[test]
fn testExpandedChoiceWithTranslatableLabelAndTranslationParameters() {
    abstract_layout_test_case::testExpandedChoiceWithTranslatableLabelAndTranslationParameters(
        &case(),
    );
}

#[test]
fn testHelpWithTranslatableMessageAndTranslationParameters() {
    abstract_layout_test_case::testHelpWithTranslatableMessageAndTranslationParameters(&case());
}

#[test]
fn testLabelWithTranslatableMessageAndTranslationParameters() {
    abstract_layout_test_case::testLabelWithTranslatableMessageAndTranslationParameters(&case());
}

#[test]
fn testTranslatableAttributesWithInheritedTranslationParameters() {
    abstract_layout_test_case::testTranslatableAttributesWithInheritedTranslationParameters(&case());
}

#[rstest::rstest]
fn testExpandedChoicesDoNotNestLabels(#[values(false, true)] multiple: bool) {
    let c = case();
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType",
            Value::Null,
            php_array![
                "choices" => php_array!["Choice&A" => "&a", "Choice&B" => "&b"],
                "multiple" => multiple,
                "expanded" => true,
            ],
        )
        .unwrap();

    let html = c
        .render_widget(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();

    c.assert_matches_xpath(
        &html,
        "//label[@for=\"name_0\"][@class=\"label\"][.=\"[trans]Choice&A[/trans]\"]",
        1,
    );
    c.assert_matches_xpath(&html, "//label//label", 0);
    c.assert_matches_xpath(
        &html,
        "//*[contains(concat(\" \", @class, \" \"), \" label \")]//*[contains(concat(\" \", @class, \" \"), \" label \")]",
        0,
    );
}

#[test]
fn testCheckboxRowWithErrors() {
    let c = case();
    let form = c
        .factory
        .create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\CheckboxType",
            Value::Null,
            PhpArray::new(),
        )
        .unwrap();
    form.add_error(FormError::message("[trans]Error 1[/trans]"))
        .unwrap();
    form.add_error(FormError::message("[trans]Error 2[/trans]"))
        .unwrap();

    let html = c
        .render_row(&form.create_view(None).unwrap(), PhpArray::new())
        .unwrap();
    c.assert_matches_xpath(
        &html,
        "//input[@id=\"name\"][@aria-invalid=\"true\"][@aria-describedby=\"name_error1 name_error2\"]",
        1,
    );

    let html = c
        .render_row(
            &form.create_view(None).unwrap(),
            php_array!["help" => "really helpful text"],
        )
        .unwrap();
    c.assert_matches_xpath(
        &html,
        "//input[@id=\"name\"][@aria-invalid=\"true\"][@aria-describedby=\"name_help name_error1 name_error2\"]",
        1,
    );
}
