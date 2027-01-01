//! Port of Tests/Extension/FormExtensionChoiceLabelTest.php: only the
//! label of an expanded choice field is `required`, not the labels of its
//! choices.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/FormExtensionChoiceLabelTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's environment, loaders and extensions are shared (Rc)"
)]

use std::rc::Rc;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use symfony_form::forms;
use symfony_twig_bridge::extension::{FormExtension, TranslationExtension};
use twig::extension::Extension;
use twig::loader::CompiledArrayLoader;
use twig::{Environment, EnvironmentOptions};

use super::form_layout_test_case::{Case, StubCsrfTokenManager};
use super::layout_templates;
use crate::engine;

const THEMES: [&str; 11] = [
    "form_div_layout.html.twig",
    "form_table_layout.html.twig",
    "bootstrap_3_layout.html.twig",
    "bootstrap_3_horizontal_layout.html.twig",
    "bootstrap_4_layout.html.twig",
    "bootstrap_4_horizontal_layout.html.twig",
    "bootstrap_5_layout.html.twig",
    "bootstrap_5_horizontal_layout.html.twig",
    "foundation_5_layout.html.twig",
    "foundation_6_layout.html.twig",
    "tailwind_2_layout.html.twig",
];

/// `setUp()`, with `getTwigExtensions()` (no translator) and
/// `getThemes()`.
#[fixture]
fn case() -> Case {
    let extensions: Vec<Rc<dyn Extension>> = vec![
        Rc::new(FormExtension::new(None)),
        Rc::new(TranslationExtension::new(None)),
    ];
    let environment = Environment::with_options(
        extensions,
        EnvironmentOptions {
            strict_variables: true,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();
    engine::set_loader(
        &environment,
        Rc::new(CompiledArrayLoader {
            templates: layout_templates(),
        }),
    );
    Case::with_environment(
        forms::create_form_factory_builder().get_form_factory(),
        Rc::new(environment),
        &["form_div_layout.html.twig"],
        Arc::new(StubCsrfTokenManager::default()),
    )
}

#[rstest]
fn testExpandedChoiceLabels(case: Case) {
    for theme in THEMES.into_iter().chain(["daisyui_5_layout.html.twig"]) {
        assert_expanded_choice_labels(&case, theme, "radio", true, "");
        assert_expanded_choice_labels(&case, theme, "radio", true, "radio-inline");
        assert_expanded_choice_labels(&case, theme, "radio", false, "");
        assert_expanded_choice_labels(&case, theme, "checkbox", true, "");
        assert_expanded_choice_labels(&case, theme, "checkbox", true, "checkbox-inline");

        if theme.starts_with("bootstrap_4_") {
            assert_expanded_choice_labels(&case, theme, "radio", true, "radio-custom");
            assert_expanded_choice_labels(&case, theme, "radio", true, "radio-custom radio-inline");
        }
    }
}

#[rstest]
fn testRequiredRadioAndCheckboxLabels(case: Case) {
    for theme in THEMES {
        for r#type in ["RadioType", "CheckboxType"] {
            let html = render(&case, theme, "name", r#type, PhpArray::new());

            case.assert_matches_xpath(&html, "//input[@required]", 1);
            case.assert_matches_xpath(
                &html,
                r#"//label[contains(concat(" ", normalize-space(@class), " "), " required ")]"#,
                1,
            );
        }
    }
}

/// The row of a new field with the theme.
fn render(case: &Case, theme: &str, name: &str, r#type: &str, options: PhpArray) -> String {
    let view = case
        .factory
        .create_named(
            name,
            &format!("Symfony\\Component\\Form\\Extension\\Core\\Type\\{type}"),
            Value::Null,
            options,
        )
        .unwrap()
        .create_view(None)
        .unwrap();
    case.set_theme(&view, php_array![theme], false).unwrap();
    case.render_row(&view, PhpArray::new())
        .unwrap_or_else(|e| panic!("{theme}: {e:?}"))
}

fn assert_expanded_choice_labels(
    case: &Case,
    theme: &str,
    input: &str,
    required: bool,
    label_class: &str,
) {
    const REQUIRED: &str = r#"[contains(concat(" ", normalize-space(@class), " "), " required ")]"#;
    const CHOICES: &str =
        r#"//label[not(label)][normalize-space(.)="Yes" or normalize-space(.)="No"]"#;
    const LABEL: &str = r#"//*[self::label or self::legend][normalize-space(.)="Visibility"]"#;

    // The renderer caches the blocks of child views by name, so each theme renders a form with a different name
    let name = theme.split('.').next().unwrap_or(theme);
    let multiple = input == "checkbox";
    let options = php_array![
        "choices" => php_array!["Yes" => true, "No" => false],
        "expanded" => true,
        "multiple" => multiple,
        "required" => required,
        "placeholder" => false,
        "label" => "Visibility",
        "label_attr" => php_array!["class" => label_class],
    ];
    let html = render(case, theme, name, "ChoiceType", options);

    let matches = |expression: &str, count| case.assert_matches_xpath(&html, expression, count);
    matches(&format!(r#"//input[@type="{input}"]"#), 2);
    matches(
        "//input[@required]",
        if required && !multiple { 2 } else { 0 },
    );
    matches(CHOICES, 2);
    matches(&format!("{CHOICES}{REQUIRED}"), 0);
    matches(LABEL, 1);
    matches(&format!("{LABEL}{REQUIRED}"), usize::from(required));

    if label_class.contains("radio-custom") {
        matches(
            r#"//div[contains(concat(" ", normalize-space(@class), " "), " custom-radio ")]/label[contains(concat(" ", normalize-space(@class), " "), " custom-control-label ")]"#,
            2,
        );
    }
}
