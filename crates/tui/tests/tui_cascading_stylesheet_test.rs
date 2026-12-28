//! Upstream: symfony/tui Tests/TuiCascadingStylesheetTest.php

use php2rs_rustfony_tui::render::Renderer;
use php2rs_rustfony_tui::style::{Color, Style, StyleSheet};
use php2rs_rustfony_tui::widget::{TextWidget, Widget};

/// `Color::named($name)->toForegroundCode()`.
fn fg(name: &str) -> String {
    Color::named(name).unwrap().to_foreground_code()
}

/// `new Style()->withColor($name)`.
fn with_color(name: &str) -> Style {
    Style::new().with_color(name).unwrap()
}

#[test]
fn testWithoutUserStylesheet() {
    // When no stylesheets are provided, defaults are used
    let renderer = Renderer::new();

    let stylesheet = renderer.get_style_sheet();

    // Default stylesheet should resolve a basic widget
    let widget = TextWidget::new("test");
    let style = stylesheet.resolve(&*widget, None);
    // Style should have some defaults from the stylesheet
    let _: &Style = &style;
}

#[test]
fn testWithUserStylesheet() {
    // When user stylesheets are provided, they are merged on top of defaults
    let mut user_sheet = StyleSheet::default();
    user_sheet.add_rule("*", with_color("blue"));

    let renderer = Renderer::with(Some(&user_sheet), None);

    let widget = TextWidget::new("test");
    let style = renderer.get_style_sheet().resolve(&*widget, None);

    // The user's universal color rule is applied
    assert_eq!(fg("blue"), style.get_color().unwrap().to_foreground_code());
}

#[test]
fn testUserStylesheetCanOverrideDefaults() {
    // User can override default styles for the same selector
    let mut user_sheet = StyleSheet::default();
    user_sheet.add_rule(TextWidget::CLASS, with_color("red"));

    let renderer = Renderer::with(Some(&user_sheet), None);

    let widget = TextWidget::new("test");
    let style = renderer.get_style_sheet().resolve(&*widget, None);

    assert_eq!(fg("red"), style.get_color().unwrap().to_foreground_code());
}

#[test]
fn testUserStylesheetAddsNewRules() {
    // User can add rules for selectors not in defaults
    let mut user_sheet = StyleSheet::default();
    user_sheet.add_rule(".custom-widget", with_color("yellow"));

    let renderer = Renderer::with(Some(&user_sheet), None);

    // Custom rule is available
    let widget = TextWidget::new("test");
    widget.base().add_style_class("custom-widget");
    let custom_style = renderer.get_style_sheet().resolve(&*widget, None);
    assert_eq!(
        fg("yellow"),
        custom_style.get_color().unwrap().to_foreground_code()
    );
}

#[test]
fn testAddStyleSheetAfterConstruction() {
    // addStyleSheet merges user rules on top of defaults
    let renderer = Renderer::new();

    let mut new_sheet = StyleSheet::default();
    new_sheet.add_rule("*", with_color("green"));

    renderer.add_style_sheet(&new_sheet);

    let widget = TextWidget::new("test");
    let style = renderer.get_style_sheet().resolve(&*widget, None);

    // Universal color rule applies
    assert_eq!(fg("green"), style.get_color().unwrap().to_foreground_code());
}

#[test]
fn testMultipleUserStylesheets() {
    // Multiple user stylesheets are merged in order (last wins)

    // Sheet 1: application theme
    let mut theme_sheet = StyleSheet::default();
    theme_sheet
        .add_rule("*", with_color("red"))
        .add_rule(".header", Style::new().with_bold(true));

    // Sheet 2: user preferences (overrides theme's universal)
    let mut user_sheet = StyleSheet::default();
    user_sheet.add_rule("*", with_color("blue"));

    let renderer = Renderer::with(Some(&theme_sheet), None);
    renderer.add_style_sheet(&user_sheet);

    let widget = TextWidget::new("test");
    let style = renderer.get_style_sheet().resolve(&*widget, None);

    // Universal rule from last sheet wins
    assert_eq!(fg("blue"), style.get_color().unwrap().to_foreground_code());

    // .header from theme sheet is still available (different selector)
    let header_widget = TextWidget::new("test");
    header_widget.base().add_style_class("header");
    let header_style = renderer.get_style_sheet().resolve(&*header_widget, None);
    assert_eq!(Some(true), header_style.get_bold());
}
