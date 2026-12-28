//! Upstream: symfony/tui Tests/Style/StyleSheetTest.php

use std::rc::Rc;

use php2rs_rustfony_tui::style::{Color, Direction, Style, StyleSheet, StyleSheetHooks};
use php2rs_rustfony_tui::widget::{
    ContainerWidget, InputWidget, SelectItem, SelectListWidget, TextWidget, Widget,
};
use rstest::rstest;

/// `Color::named($name)->toForegroundCode()`.
fn fg(name: &str) -> String {
    Color::named(name).unwrap().to_foreground_code()
}

/// `$style->getColor()->toForegroundCode()`.
fn color(style: &Style) -> String {
    style.get_color().unwrap().to_foreground_code()
}

/// `$style->getBackground()->toForegroundCode()`.
fn background(style: &Style) -> String {
    style.get_background().unwrap().to_foreground_code()
}

/// `Style::padding($padding)`.
fn padding(padding: &[i64]) -> Style {
    Style::new().with_padding_array(padding).unwrap()
}

/// `Style::border($border)`.
fn border(border: &[i64]) -> Style {
    Style::border(border, None, None).unwrap()
}

/// `new Style()->withColor($name)`.
fn with_color(name: &str) -> Style {
    Style::new().with_color(name).unwrap()
}

fn text() -> Rc<TextWidget> {
    TextWidget::new("Hello")
}

#[test]
fn testResolveWithNoRules() {
    let stylesheet = StyleSheet::default();
    let widget = text();

    let resolved = stylesheet.resolve(&*widget, None);

    assert!(resolved.get_padding().is_none());
    assert!(resolved.get_border().is_none());
    assert!(resolved.get_background().is_none());
    assert!(resolved.get_color().is_none());
}

#[test]
fn testResolveWithUniversalSelector() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_rule("*", padding(&[1, 2]));
    let widget = text();

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(1, resolved.get_padding().unwrap().top);
    assert_eq!(2, resolved.get_padding().unwrap().right);
}

#[test]
fn testResolveWithFqcnSelector() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_rule(TextWidget::CLASS, with_color("red"));
    let widget = text();

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(fg("red"), color(&resolved));
}

#[test]
fn testResolveWithClassSelector() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_rule(".header", Style::new().with_bold(true));
    let widget = text();
    widget.base().add_style_class("header");

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(Some(true), resolved.get_bold());
}

#[test]
fn testMergePaddingInheritance() {
    // Base rule sets padding
    // Override rule doesn't set padding (null) -> should inherit
    let mut stylesheet = StyleSheet::default();
    stylesheet
        .add_rule("*", padding(&[2]))
        .add_rule(TextWidget::CLASS, with_color("red"));
    let widget = text();

    let resolved = stylesheet.resolve(&*widget, None);

    // Should inherit padding from universal selector
    assert_eq!(2, resolved.get_padding().unwrap().top);
    // And have color from FQCN selector
    assert_eq!(fg("red"), color(&resolved));
}

#[test]
fn testMergePaddingExplicitZero() {
    // Base rule sets padding
    // Override rule explicitly sets padding to zero -> should override, not inherit
    let mut stylesheet = StyleSheet::default();
    stylesheet
        .add_rule("*", padding(&[2]))
        .add_rule(TextWidget::CLASS, padding(&[0]));
    let widget = text();

    let resolved = stylesheet.resolve(&*widget, None);

    // Should use explicit zero padding, not inherit
    let padding = resolved.get_padding().unwrap();
    assert_eq!(0, padding.top);
    assert_eq!(0, padding.right);
    assert_eq!(0, padding.bottom);
    assert_eq!(0, padding.left);
}

#[test]
fn testMergeBorderInheritance() {
    // Base rule sets border
    // Override rule doesn't set border (null) -> should inherit
    let mut stylesheet = StyleSheet::default();
    stylesheet
        .add_rule("*", border(&[1]))
        .add_rule(TextWidget::CLASS, with_color("blue"));
    let widget = text();

    let resolved = stylesheet.resolve(&*widget, None);

    // Should inherit border from universal selector
    assert_eq!(1, resolved.get_border().unwrap().top);
}

#[test]
fn testMergeBorderExplicitZero() {
    // Base rule sets border
    // Override rule explicitly sets border to zero -> should override, not inherit
    let mut stylesheet = StyleSheet::default();
    stylesheet
        .add_rule("*", border(&[1]))
        .add_rule(TextWidget::CLASS, border(&[0]));
    let widget = text();

    let resolved = stylesheet.resolve(&*widget, None);

    // Should use explicit zero border, not inherit
    let border = resolved.get_border().unwrap();
    assert_eq!(0, border.top);
    assert_eq!(0, border.right);
    assert_eq!(0, border.bottom);
    assert_eq!(0, border.left);
}

#[test]
fn testMergeColorInheritance() {
    // Base rule sets color
    // Override rule doesn't set color (null) -> should inherit
    let mut stylesheet = StyleSheet::default();
    stylesheet
        .add_rule("*", with_color("red"))
        .add_rule(TextWidget::CLASS, Style::new().with_bold(true));
    let widget = text();

    let resolved = stylesheet.resolve(&*widget, None);

    // Should inherit color and have bold
    assert_eq!(fg("red"), color(&resolved));
    assert_eq!(Some(true), resolved.get_bold());
}

#[test]
fn testMergeMultipleClasses() {
    let mut stylesheet = StyleSheet::default();
    stylesheet
        .add_rule(".card", padding(&[1]).with_background("blue").unwrap())
        .add_rule(".highlight", with_color("yellow").with_bold(true));
    let widget = text();
    widget
        .base()
        .add_style_class("card")
        .add_style_class("highlight");

    let resolved = stylesheet.resolve(&*widget, None);

    // Should have padding and background from .card
    assert_eq!(1, resolved.get_padding().unwrap().top);
    assert_eq!(fg("blue"), background(&resolved));
    // And color and bold from .highlight
    assert_eq!(fg("yellow"), color(&resolved));
    assert_eq!(Some(true), resolved.get_bold());
}

#[test]
fn testInstanceStyleOverridesStylesheet() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_rule("*", padding(&[2]).with_color("red").unwrap());
    let widget = text();

    widget
        .base()
        .set_style(Some(Rc::new(padding(&[5]).with_color("blue").unwrap())));
    let resolved = stylesheet.resolve(&*widget, None);

    // Instance style should override stylesheet
    assert_eq!(5, resolved.get_padding().unwrap().top);
    assert_eq!(fg("blue"), color(&resolved));
}

#[test]
fn testInstanceStyleExplicitZeroOverridesStylesheet() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_rule("*", padding(&[2]));
    let widget = text();

    // Instance style explicitly sets padding to zero
    widget.base().set_style(Some(Rc::new(padding(&[0]))));
    let resolved = stylesheet.resolve(&*widget, None);

    // Instance style's explicit zero should override stylesheet's padding
    assert_eq!(0, resolved.get_padding().unwrap().top);
}

/// A `Style::with*()` of a flag, and its getter.
type Flag = (fn(&Style, bool) -> Style, fn(&Style) -> Option<bool>);

/// The provider's method name, and the getter of its flag.
fn flag(method: &str) -> Flag {
    match method {
        "withBold" => (Style::with_bold, Style::get_bold),
        "withItalic" => (Style::with_italic, Style::get_italic),
        _ => (Style::with_dim, Style::get_dim),
    }
}

#[rstest]
#[case::bold("withBold")]
#[case::italic("withItalic")]
#[case::dim("withDim")]
fn testBoolPropertyInheritance(#[case] method: &str) {
    let (method, getter) = flag(method);
    // Base rule sets property, override doesn't -> should inherit
    let mut stylesheet = StyleSheet::default();
    stylesheet
        .add_rule("*", method(&Style::new(), true))
        .add_rule(TextWidget::CLASS, with_color("red"));

    let resolved = stylesheet.resolve(&*text(), None);

    assert_eq!(Some(true), getter(&resolved));
    assert_eq!(fg("red"), color(&resolved));
}

#[rstest]
#[case::bold("withBold")]
#[case::italic("withItalic")]
#[case::dim("withDim")]
fn testBoolPropertyExplicitFalse(#[case] method: &str) {
    let (method, getter) = flag(method);
    // Base rule sets true, override explicitly sets false -> should override
    let mut stylesheet = StyleSheet::default();
    stylesheet
        .add_rule("*", method(&Style::new(), true))
        .add_rule(TextWidget::CLASS, method(&Style::new(), false));

    let resolved = stylesheet.resolve(&*text(), None);

    assert_eq!(Some(false), getter(&resolved));
}

// --- Standalone pseudo-class selector tests ---

#[test]
fn testRootPseudoClassMatchesRootWidget() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_rule(":root", Style::new().with_bold(true));

    // A widget without parent is the root
    let widget = text();

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(Some(true), resolved.get_bold());
}

#[test]
fn testRootPseudoClassDoesNotMatchChildWidget() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_rule(":root", Style::new().with_bold(true));

    let parent = ContainerWidget::new();
    let child = text();
    parent.add(child.clone());

    let resolved = stylesheet.resolve(&*child, None);

    assert_eq!(None, resolved.get_bold());
}

// --- Cascading Stylesheet Tests (via merge) ---

#[test]
fn testMergeSheetsRulesOverride() {
    // Default sheet
    let mut default_sheet = StyleSheet::default();
    default_sheet.add_rule("*", padding(&[2]).with_color("red").unwrap());

    // User sheet overrides
    let mut user_sheet = StyleSheet::default();
    user_sheet.add_rule("*", padding(&[5]).with_color("blue").unwrap());

    // Merge: user rules override default rules for the same selector
    let merged = default_sheet.merge(&user_sheet);

    let widget = text();
    let resolved = merged.resolve(&*widget, None);

    // Should have padding from user sheet (overriding default)
    assert_eq!(5, resolved.get_padding().unwrap().top);
    // Should have color from user sheet (overriding default)
    assert_eq!(fg("blue"), color(&resolved));
}

#[test]
fn testMergeSheetsNewRulesAdded() {
    // Default sheet
    let mut default_sheet = StyleSheet::default();
    default_sheet
        .add_rule("*", padding(&[2]))
        .add_rule(TextWidget::CLASS, with_color("red"));

    // User sheet adds new rules
    let mut user_sheet = StyleSheet::default();
    user_sheet.add_rule(".header", Style::new().with_bold(true));

    let merged = default_sheet.merge(&user_sheet);

    let widget = text();
    widget.base().add_style_class("header");

    let resolved = merged.resolve(&*widget, None);

    // Should have padding from default sheet
    assert_eq!(2, resolved.get_padding().unwrap().top);
    // Should have color from default sheet
    assert_eq!(fg("red"), color(&resolved));
    // Should have bold from user sheet
    assert_eq!(Some(true), resolved.get_bold());
}

#[test]
fn testMergeMultipleSheets() {
    // Three sheets merged in order
    let mut base = StyleSheet::default();
    base.add_rule("*", Style::new().with_bold(true));

    let mut theme = StyleSheet::default();
    theme.add_rule("*", with_color("red"));

    let mut user = StyleSheet::default();
    user.add_rule("*", padding(&[1]));

    let merged = base.merge(&theme).merge(&user);

    let widget = text();
    let resolved = merged.resolve(&*widget, None);

    // Last sheet's universal rule wins
    assert_eq!(1, resolved.get_padding().unwrap().top);
    // Previous universal rules are replaced, not property-merged
    assert!(resolved.get_color().is_none());
    assert_eq!(None, resolved.get_bold());
}

#[test]
fn testMergePreservesNonOverlappingSelectors() {
    let mut default_sheet = StyleSheet::default();
    default_sheet.add_rule(
        TextWidget::CLASS,
        padding(&[1, 2]).with_color("red").unwrap().with_bold(true),
    );

    // User sheet adds a different selector
    let mut user_sheet = StyleSheet::default();
    user_sheet.add_rule(".highlight", with_color("yellow"));

    let merged = default_sheet.merge(&user_sheet);

    let widget = text();
    widget.base().add_style_class("highlight");

    let resolved = merged.resolve(&*widget, None);

    // Should have padding and bold from FQCN selector
    assert_eq!(1, resolved.get_padding().unwrap().top);
    assert_eq!(Some(true), resolved.get_bold());
    // Color from .highlight overrides FQCN color (class selectors > FQCN)
    assert_eq!(fg("yellow"), color(&resolved));
}

#[test]
fn testMergeStateSelectors() {
    // Default sheet
    let mut default_sheet = StyleSheet::default();
    default_sheet.add_rule(
        format!("{}:focus", InputWidget::CLASS),
        Style::new().with_bold(true),
    );

    // User sheet
    let mut user_sheet = StyleSheet::default();
    user_sheet.add_rule(
        format!("{}:focus", InputWidget::CLASS),
        with_color("yellow"),
    );

    // Merge replaces the state selector rule
    let merged = default_sheet.merge(&user_sheet);

    // Create a focused widget
    let widget = InputWidget::new();
    widget.set_focused(true);

    let resolved = merged.resolve(&*widget, None);

    // User sheet replaced the rule, so bold is gone
    assert_eq!(None, resolved.get_bold());
    assert_eq!(fg("yellow"), color(&resolved));
}

#[test]
fn testMergeWithInstanceStyle() {
    let mut default_sheet = StyleSheet::default();
    default_sheet.add_rule("*", padding(&[2]).with_color("red").unwrap());

    let mut user_sheet = StyleSheet::default();
    user_sheet.add_rule("*", Style::new().with_bold(true));

    // After merge, universal rule is from user sheet (bold only)
    let merged = default_sheet.merge(&user_sheet);

    // Widget with instance style
    let widget = text();
    widget.base().set_style(Some(Rc::new(with_color("blue"))));

    let resolved = merged.resolve(&*widget, None);

    // Universal rule is now bold only (user sheet replaced it)
    assert_eq!(Some(true), resolved.get_bold());
    // Color from widget's instance style
    assert_eq!(fg("blue"), color(&resolved));
    // Padding is gone (user sheet's universal rule doesn't have it)
    assert!(resolved.get_padding().is_none());
}

#[test]
fn testMergeDoesNotAffectSourceSheet() {
    let mut base = StyleSheet::default();
    base.add_rule("*", padding(&[2]));

    let mut extra = StyleSheet::default();
    extra.add_rule(".header", Style::new().with_bold(true));

    base.merge(&extra);

    // The source sheet should be unchanged
    assert_eq!(1, extra.get_rules().len());
    assert!(extra.get_rules().contains_key(".header"));
}

#[test]
fn testGetRulesReturnsAllRulesAfterMerge() {
    let mut sheet1 = StyleSheet::default();
    sheet1
        .add_rule("*", padding(&[1]))
        .add_rule(".a", Style::new().with_bold(true));

    let mut sheet2 = StyleSheet::default();
    sheet2
        .add_rule(".b", Style::new().with_italic(true))
        .add_rule(".a", with_color("red")); // overrides

    sheet1.merge(&sheet2);

    let rules = sheet1.get_rules();
    assert_eq!(3, rules.len());
    assert!(rules.contains_key("*"));
    assert!(rules.contains_key(".a"));
    assert!(rules.contains_key(".b"));

    // .a was overridden by sheet2's rule
    assert_eq!(fg("red"), color(&rules[".a"]));
    assert_eq!(None, rules[".a"].get_bold());
}

// --- Sub-element (pseudo-element) resolution tests ---

#[test]
fn testResolveElementByFqcn() {
    let stylesheet = StyleSheet::new([(
        format!("{}::heading", TextWidget::CLASS),
        Style::new().with_bold(true).with_color("cyan").unwrap(),
    )]);

    let widget = text();
    let style = stylesheet.resolve_element(&*widget, "heading");

    assert_eq!(Some(true), style.get_bold());
    assert_eq!(fg("cyan"), color(&style));
}

#[test]
fn testResolveElementReturnsEmptyForNoRules() {
    let stylesheet = StyleSheet::default();
    let widget = text();

    let style = stylesheet.resolve_element(&*widget, "heading");

    assert_eq!(None, style.get_bold());
    assert!(style.get_color().is_none());
}

#[test]
fn testResolveElementByCssClass() {
    let stylesheet = StyleSheet::new([(".my-list::selected", with_color("green"))]);

    let items = vec![SelectItem::new("a", "A")];
    let widget = SelectListWidget::new(items);
    widget.base().add_style_class("my-list");

    let style = stylesheet.resolve_element(&*widget, "selected");

    assert_eq!(fg("green"), color(&style));
}

#[test]
fn testResolveElementFqcnAndClassMerge() {
    // FQCN rule sets bold, CSS class rule sets color
    let stylesheet = StyleSheet::new([
        (
            format!("{}::selected", SelectListWidget::CLASS),
            Style::new().with_bold(true),
        ),
        (".custom-list::selected".to_owned(), with_color("red")),
    ]);

    let items = vec![SelectItem::new("a", "A")];
    let widget = SelectListWidget::new(items);
    widget.base().add_style_class("custom-list");

    let style = stylesheet.resolve_element(&*widget, "selected");

    // Both should be merged: bold from FQCN, color from class
    assert_eq!(Some(true), style.get_bold());
    assert_eq!(fg("red"), color(&style));
}

#[test]
fn testResolveElementWithStateFlag() {
    let stylesheet = StyleSheet::new([
        (
            format!("{}::cursor", InputWidget::CLASS),
            Style::new().with_reverse(true),
        ),
        (
            format!("{}::cursor:focus", InputWidget::CLASS),
            with_color("cyan"),
        ),
    ]);

    // Unfocused: only reverse
    let widget = InputWidget::new();
    let style = stylesheet.resolve_element(&*widget, "cursor");
    assert_eq!(Some(true), style.get_reverse());
    assert!(style.get_color().is_none());

    // Focused: reverse + color
    widget.set_focused(true);
    let style = stylesheet.resolve_element(&*widget, "cursor");
    assert_eq!(Some(true), style.get_reverse());
    assert_eq!(fg("cyan"), color(&style));
}

#[test]
fn testResolveElementClassWithStateFlag() {
    let stylesheet = StyleSheet::new([
        (".my-input::cursor", Style::new().with_reverse(true)),
        (".my-input::cursor:focus", with_color("yellow")),
    ]);

    let widget = InputWidget::new();
    widget.base().add_style_class("my-input");

    // Unfocused
    let style = stylesheet.resolve_element(&*widget, "cursor");
    assert_eq!(Some(true), style.get_reverse());
    assert!(style.get_color().is_none());

    // Focused
    widget.set_focused(true);
    let style = stylesheet.resolve_element(&*widget, "cursor");
    assert_eq!(Some(true), style.get_reverse());
    assert_eq!(fg("yellow"), color(&style));
}

#[test]
fn testResolveElementCascadeOrder() {
    // Class rule overrides FQCN rule, state overrides both
    let stylesheet = StyleSheet::new([
        (
            format!("{}::selected", SelectListWidget::CLASS),
            with_color("red"),
        ),
        (".themed::selected".to_owned(), with_color("blue")),
        (".themed::selected:focus".to_owned(), with_color("green")),
    ]);

    let items = vec![SelectItem::new("a", "A")];
    let widget = SelectListWidget::new(items);
    widget.base().add_style_class("themed");

    // Unfocused: .themed::selected overrides FQCN::selected
    let style = stylesheet.resolve_element(&*widget, "selected");
    // Blue from .themed overrides red from FQCN
    assert_eq!(fg("blue"), color(&style));

    // Focused: .themed::selected:focus on top
    widget.set_focused(true);
    let style = stylesheet.resolve_element(&*widget, "selected");
    assert_eq!(fg("green"), color(&style));
}

#[test]
fn testResolveElementDoesNotAffectWidgetResolve() {
    // Sub-element rules should NOT bleed into widget-level resolve()
    let stylesheet = StyleSheet::new([
        (TextWidget::CLASS.to_owned(), with_color("red")),
        (
            format!("{}::heading", TextWidget::CLASS),
            Style::new().with_bold(true).with_color("cyan").unwrap(),
        ),
    ]);

    let widget = text();

    // Widget-level resolve should only get red color, not bold
    let widget_style = stylesheet.resolve(&*widget, None);
    assert_eq!(fg("red"), color(&widget_style));
    assert_eq!(None, widget_style.get_bold());

    // Element-level should get bold + cyan
    let element_style = stylesheet.resolve_element(&*widget, "heading");
    assert_eq!(Some(true), element_style.get_bold());
    assert_eq!(fg("cyan"), color(&element_style));
}

// --- Responsive Breakpoint Tests ---

fn container_with_class(class: &str) -> Rc<ContainerWidget> {
    let widget = ContainerWidget::new();
    widget.base().add_style_class(class);
    widget
}

#[test]
fn testBreakpointAppliesAtOrAboveThreshold() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_rule(".panes", Style::new().with_direction(Direction::Vertical));
    stylesheet.add_breakpoint(
        120,
        ".panes",
        Style::new().with_direction(Direction::Horizontal),
    );

    let widget = container_with_class("panes");

    // Below threshold: vertical
    let resolved = stylesheet.resolve(&*widget, Some(80));
    assert_eq!(Some(Direction::Vertical), resolved.get_direction());

    // At threshold: horizontal
    let resolved = stylesheet.resolve(&*widget, Some(120));
    assert_eq!(Some(Direction::Horizontal), resolved.get_direction());

    // Above threshold: horizontal
    let resolved = stylesheet.resolve(&*widget, Some(200));
    assert_eq!(Some(Direction::Horizontal), resolved.get_direction());
}

#[test]
fn testBreakpointDoesNotApplyWithoutColumns() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_rule(".panes", Style::new().with_direction(Direction::Vertical));
    stylesheet.add_breakpoint(
        120,
        ".panes",
        Style::new().with_direction(Direction::Horizontal),
    );

    let widget = container_with_class("panes");

    // Without columns, breakpoints are ignored
    let resolved = stylesheet.resolve(&*widget, None);
    assert_eq!(Some(Direction::Vertical), resolved.get_direction());
}

#[test]
fn testMultipleBreakpointsAscendingOrder() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_rule(".card", Style::new().with_gap(0));
    stylesheet.add_breakpoint(80, ".card", Style::new().with_gap(1));
    stylesheet.add_breakpoint(120, ".card", Style::new().with_gap(2));
    stylesheet.add_breakpoint(160, ".card", Style::new().with_gap(3));

    let widget = container_with_class("card");

    // Below all breakpoints
    assert_eq!(Some(0), stylesheet.resolve(&*widget, Some(60)).get_gap());

    // First breakpoint
    assert_eq!(Some(1), stylesheet.resolve(&*widget, Some(80)).get_gap());

    // Second breakpoint overrides first
    assert_eq!(Some(2), stylesheet.resolve(&*widget, Some(120)).get_gap());

    // Third breakpoint overrides all
    assert_eq!(Some(3), stylesheet.resolve(&*widget, Some(200)).get_gap());
}

#[test]
fn testBreakpointMergesWithBaseRules() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_rule(
        ".card",
        Style::new().with_gap(1).with_background("blue").unwrap(),
    );
    stylesheet.add_breakpoint(
        120,
        ".card",
        Style::new().with_direction(Direction::Horizontal),
    );

    let widget = container_with_class("card");

    // Below breakpoint: base rules only
    let resolved = stylesheet.resolve(&*widget, Some(80));
    assert_eq!(Some(1), resolved.get_gap());
    assert_eq!(fg("blue"), background(&resolved));
    assert_eq!(None, resolved.get_direction());

    // Above breakpoint: breakpoint merges on top (adds direction, keeps gap and background)
    let resolved = stylesheet.resolve(&*widget, Some(120));
    assert_eq!(Some(1), resolved.get_gap());
    assert_eq!(fg("blue"), background(&resolved));
    assert_eq!(Some(Direction::Horizontal), resolved.get_direction());
}

#[test]
fn testBreakpointDoesNotOverrideInstanceStyle() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_breakpoint(120, ".card", Style::new().with_gap(2));

    let widget = container_with_class("card");
    widget
        .base()
        .set_style(Some(Rc::new(Style::new().with_gap(5))));

    // Instance style overrides breakpoint
    let resolved = stylesheet.resolve(&*widget, Some(200));
    assert_eq!(Some(5), resolved.get_gap());
}

#[test]
fn testBreakpointWithUniversalSelector() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_breakpoint(100, "*", with_color("red"));

    let widget = text();

    // Below: no color
    assert!(stylesheet.resolve(&*widget, Some(80)).get_color().is_none());

    // Above: red
    assert_eq!(fg("red"), color(&stylesheet.resolve(&*widget, Some(100))));
}

#[test]
fn testBreakpointWithFqcnSelector() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_breakpoint(
        100,
        ContainerWidget::CLASS,
        Style::new().with_direction(Direction::Horizontal),
    );

    let widget = ContainerWidget::new();

    // Below: default
    assert_eq!(None, stylesheet.resolve(&*widget, Some(80)).get_direction());

    // Above: horizontal
    assert_eq!(
        Some(Direction::Horizontal),
        stylesheet.resolve(&*widget, Some(100)).get_direction()
    );
}

#[test]
fn testBreakpointWithStateSelector() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_breakpoint(
        100,
        format!("{}:focus", InputWidget::CLASS),
        Style::new().with_bold(true),
    );

    let widget = InputWidget::new();

    // Unfocused at any width: no bold
    assert_eq!(None, stylesheet.resolve(&*widget, Some(200)).get_bold());

    // Focused below threshold: no bold
    widget.set_focused(true);
    assert_eq!(None, stylesheet.resolve(&*widget, Some(80)).get_bold());

    // Focused above threshold: bold
    assert_eq!(
        Some(true),
        stylesheet.resolve(&*widget, Some(100)).get_bold()
    );
}

#[test]
fn testBreakpointMergeWithOtherStylesheet() {
    let mut base = StyleSheet::default();
    base.add_breakpoint(100, ".card", Style::new().with_gap(1));

    let mut over = StyleSheet::default();
    over.add_breakpoint(100, ".card", Style::new().with_gap(2));
    over.add_breakpoint(150, ".card", Style::new().with_gap(3));

    let merged = base.merge(&over);

    let widget = container_with_class("card");

    // The override's rule for minColumns=100 replaces base's
    assert_eq!(Some(2), merged.resolve(&*widget, Some(100)).get_gap());

    // The override's rule for minColumns=150 is added
    assert_eq!(Some(3), merged.resolve(&*widget, Some(150)).get_gap());
}

#[test]
fn testHiddenMergesCorrectly() {
    let stylesheet = StyleSheet::new([(".base", Style::new().with_hidden(true))]);

    let widget = container_with_class("base");
    assert_eq!(Some(true), stylesheet.resolve(&*widget, None).get_hidden());

    // Instance style with hidden=false overrides stylesheet
    widget
        .base()
        .set_style(Some(Rc::new(Style::new().with_hidden(false))));
    assert_eq!(Some(false), stylesheet.resolve(&*widget, None).get_hidden());
}

#[test]
fn testHiddenNullDoesNotOverride() {
    let stylesheet = StyleSheet::new([
        (".base", Style::new().with_hidden(true)),
        (".extra", Style::new().with_bold(true)),
    ]);

    // Widget with both classes; .extra has hidden=null, should not override .base's hidden=true
    let widget = container_with_class("base");
    widget.base().add_style_class("extra");
    assert_eq!(Some(true), stylesheet.resolve(&*widget, None).get_hidden());
    assert_eq!(Some(true), stylesheet.resolve(&*widget, None).get_bold());
}

#[test]
fn testMergeFontInheritance() {
    // Base rule sets font, override rule doesn't -> should inherit
    let mut stylesheet = StyleSheet::default();
    stylesheet
        .add_rule("*", Style::new().with_font(Some("big")))
        .add_rule(TextWidget::CLASS, with_color("red"));
    let widget = text();

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(Some("big"), resolved.get_font());
    assert_eq!(fg("red"), color(&resolved));
}

#[test]
fn testMergeFontOverride() {
    // Base rule sets font, override rule sets different font -> should override
    let mut stylesheet = StyleSheet::default();
    stylesheet
        .add_rule("*", Style::new().with_font(Some("big")))
        .add_rule(TextWidget::CLASS, Style::new().with_font(Some("small")));
    let widget = text();

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(Some("small"), resolved.get_font());
}

#[test]
fn testFontFromClassSelector() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_rule(".title", Style::new().with_font(Some("slant")));

    let widget = text();
    widget.base().add_style_class("title");

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(Some("slant"), resolved.get_font());
}

#[test]
fn testInstanceStyleFontOverridesStylesheet() {
    let mut stylesheet = StyleSheet::default();
    stylesheet.add_rule("*", Style::new().with_font(Some("big")));

    let widget = text();
    widget
        .base()
        .set_style(Some(Rc::new(Style::new().with_font(Some("mini")))));

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(Some("mini"), resolved.get_font());
}

/// `AlwaysDimStyleSheet`: its `mergeStyles()` forces dim.
struct AlwaysDimStyleSheet;

impl AlwaysDimStyleSheet {
    fn create<S: Into<String>>(rules: impl IntoIterator<Item = (S, Style)>) -> StyleSheet {
        StyleSheet::new(rules).with_hooks(Rc::new(Self))
    }
}

impl StyleSheetHooks for AlwaysDimStyleSheet {
    fn merge_styles(&self, styles: Vec<Rc<Style>>) -> Rc<Style> {
        let result = StyleSheet::default_merge_styles(styles);

        let mut style = Style::new().with_dim(true);
        if let Some(padding) = result.get_padding() {
            style = style.with_padding(*padding);
        }
        if let Some(border) = result.get_border() {
            style = style.with_border(border.clone());
        }
        if let Some(background) = result.get_background() {
            style = style.with_background(background).unwrap();
        }
        if let Some(color) = result.get_color() {
            style = style.with_color(color).unwrap();
        }
        if let Some(bold) = result.get_bold() {
            style = style.with_bold(bold);
        }
        if let Some(italic) = result.get_italic() {
            style = style.with_italic(italic);
        }

        Rc::new(style)
    }
}

#[test]
fn testSubclassOverriddenMergeStylesIsCalledByResolve() {
    let stylesheet =
        AlwaysDimStyleSheet::create([(TextWidget::CLASS, Style::new().with_bold(true))]);

    let widget = text();
    let resolved = stylesheet.resolve(&*widget, None);

    // AlwaysDimStyleSheet::mergeStyles() forces dim=true
    assert_eq!(
        Some(true),
        resolved.get_dim(),
        "resolve() should call overridden mergeStyles() via static::"
    );
}

#[test]
fn testSubclassOverriddenMergeStylesIsCalledByResolveElement() {
    let stylesheet = AlwaysDimStyleSheet::create([(
        format!("{}::label", TextWidget::CLASS),
        Style::new().with_bold(true),
    )]);

    let widget = text();
    let resolved = stylesheet.resolve_element(&*widget, "label");

    // AlwaysDimStyleSheet::mergeStyles() forces dim=true
    assert_eq!(
        Some(true),
        resolved.get_dim(),
        "resolveElement() should call overridden mergeStyles() via static::"
    );
}
