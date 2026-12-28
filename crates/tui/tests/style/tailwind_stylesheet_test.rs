//! Upstream: symfony/tui Tests/Style/TailwindStylesheetTest.php

use std::rc::Rc;

use php2rs_rustfony_tui::render::Renderer;
use php2rs_rustfony_tui::style::{
    Align, Color, CursorShape, Direction, Style, StyleSheet, TailwindStylesheet, TextAlign,
    VerticalAlign,
};
use php2rs_rustfony_tui::widget::{ContainerWidget, InputWidget, TextWidget, Widget};
use rstest::rstest;

/// `Color::named($name)->toForegroundCode()`.
fn fg(name: &str) -> String {
    Color::named(name).unwrap().to_foreground_code()
}

/// `Color::hex($hex)`.
fn hex(hex: &str) -> Color {
    Color::hex(hex).unwrap()
}

/// `Style::padding($padding)`.
fn padding(padding: &[i64]) -> Style {
    Style::new().with_padding_array(padding).unwrap()
}

/// `new Style()->withColor($name)`.
fn with_color(name: &str) -> Style {
    Style::new().with_color(name).unwrap()
}

/// `new Style()->withBackground($name)`.
fn with_background(name: &str) -> Style {
    Style::new().with_background(name).unwrap()
}

/// `new TailwindStylesheet()`.
fn tailwind() -> StyleSheet {
    TailwindStylesheet::new(Vec::<(String, Style)>::new())
}

/// `new TextWidget('Hello')` with the given style classes.
fn text(classes: &[&str]) -> Rc<TextWidget> {
    let widget = TextWidget::new("Hello");
    for class in classes {
        widget.base().add_style_class(*class);
    }
    widget
}

// --- Padding ---

#[rstest]
#[case::all("p-2", 2, 2, 2, 2)]
#[case::zero("p-0", 0, 0, 0, 0)]
#[case::horizontal("px-3", 0, 3, 0, 3)]
#[case::vertical("py-1", 1, 0, 1, 0)]
fn testPadding(
    #[case] class: &str,
    #[case] top: i64,
    #[case] right: i64,
    #[case] bottom: i64,
    #[case] left: i64,
) {
    let stylesheet = tailwind();
    let widget = text(&[class]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(top, resolved.get_padding().unwrap().top);
    assert_eq!(right, resolved.get_padding().unwrap().right);
    assert_eq!(bottom, resolved.get_padding().unwrap().bottom);
    assert_eq!(left, resolved.get_padding().unwrap().left);
}

#[test]
fn testPaddingIndividualSides() {
    let stylesheet = tailwind();
    let widget = text(&["pt-1", "pr-2", "pb-3", "pl-4"]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(1, resolved.get_padding().unwrap().top);
    assert_eq!(2, resolved.get_padding().unwrap().right);
    assert_eq!(3, resolved.get_padding().unwrap().bottom);
    assert_eq!(4, resolved.get_padding().unwrap().left);
}

#[test]
fn testPaddingLastWins() {
    let stylesheet = tailwind();
    let widget = text(&["p-2", "p-4"]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(4, resolved.get_padding().unwrap().top);
    assert_eq!(4, resolved.get_padding().unwrap().right);
}

#[test]
fn testPaddingPartialOverride() {
    let stylesheet = tailwind();
    let widget = text(&["p-2", "pl-5"]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(2, resolved.get_padding().unwrap().top);
    assert_eq!(2, resolved.get_padding().unwrap().right);
    assert_eq!(2, resolved.get_padding().unwrap().bottom);
    assert_eq!(5, resolved.get_padding().unwrap().left);
}

// --- Border ---

#[rstest]
#[case::default("border", 1, 1, 1, 1)]
#[case::width_2("border-2", 2, 2, 2, 2)]
#[case::individual_side("border-t", 1, 0, 0, 0)]
#[case::individual_side_with_width("border-l-3", 0, 0, 0, 3)]
fn testBorderWidth(
    #[case] class: &str,
    #[case] top: i64,
    #[case] right: i64,
    #[case] bottom: i64,
    #[case] left: i64,
) {
    let stylesheet = tailwind();
    let widget = text(&[class]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(top, resolved.get_border().unwrap().top);
    assert_eq!(right, resolved.get_border().unwrap().right);
    assert_eq!(bottom, resolved.get_border().unwrap().bottom);
    assert_eq!(left, resolved.get_border().unwrap().left);
}

#[test]
fn testBorderNone() {
    let stylesheet = tailwind();
    let widget = text(&["border-none"]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(0, resolved.get_border().unwrap().top);
    assert_eq!(0, resolved.get_border().unwrap().right);
    assert_eq!(0, resolved.get_border().unwrap().bottom);
    assert_eq!(0, resolved.get_border().unwrap().left);
    assert!(resolved.get_border().unwrap().pattern.is_none());
}

#[test]
fn testBorderPattern() {
    let stylesheet = tailwind();
    let widget = text(&["border", "border-rounded"]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(1, resolved.get_border().unwrap().top);
    assert!(!resolved.get_border().unwrap().pattern.is_none());
}

#[test]
fn testBorderColor() {
    let stylesheet = tailwind();
    let widget = text(&["border", "border-red-500"]);

    let resolved = stylesheet.resolve(&*widget, None);

    let border = resolved.get_border().unwrap();
    assert_eq!(1, border.top);
    assert_eq!(
        hex("#ef4444").to_rgb(),
        border.color.as_ref().unwrap().to_rgb()
    );
}

#[test]
fn testBorderComposition() {
    let stylesheet = tailwind();
    let widget = text(&["border-2", "border-rounded", "border-cyan-400"]);

    let resolved = stylesheet.resolve(&*widget, None);

    let border = resolved.get_border().unwrap();
    assert_eq!(2, border.top);
    assert_eq!(2, border.right);
    assert_eq!(2, border.bottom);
    assert_eq!(2, border.left);
    assert_eq!(
        hex("#06b6d4").tint(20).unwrap().to_rgb(),
        border.color.as_ref().unwrap().to_rgb()
    );
    assert!(!border.pattern.is_none());
}

#[test]
fn testBorderHexColor() {
    let stylesheet = tailwind();
    let widget = text(&["border", "border-[#ff5500]"]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(
        hex("#ff5500").to_rgb(),
        resolved
            .get_border()
            .unwrap()
            .color
            .as_ref()
            .unwrap()
            .to_rgb()
    );
}

#[test]
fn testBorderPaletteColor() {
    let stylesheet = tailwind();
    let widget = text(&["border", "border-42"]);

    // border-42 should be parsed as palette color, not border width
    // (border-{n} matches first for plain digits, so this is width 42)
    let resolved = stylesheet.resolve(&*widget, None);

    // border-42 matches border-{n} → width 42
    assert_eq!(42, resolved.get_border().unwrap().top);
}

// --- Background color ---

#[rstest]
#[case::tailwind_color("bg-red-500", hex("#ef4444").to_foreground_code())]
#[case::hex_color("bg-[#1e1e2e]", hex("#1e1e2e").to_foreground_code())]
#[case::short_hex_color("bg-[#f50]", hex("#f50").to_foreground_code())]
#[case::palette_color("bg-236", Color::palette(236).unwrap().to_foreground_code())]
fn testBackgroundColor(#[case] class: &str, #[case] expected_fg_code: String) {
    let stylesheet = tailwind();
    let widget = text(&[class]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(
        expected_fg_code,
        resolved.get_background().unwrap().to_foreground_code()
    );
}

// --- Text color ---

#[rstest]
#[case::tailwind_color("text-cyan-500", hex("#06b6d4").to_foreground_code())]
#[case::hex_color("text-[#e0e0e0]", hex("#e0e0e0").to_foreground_code())]
#[case::palette_color("text-245", Color::palette(245).unwrap().to_foreground_code())]
fn testTextColor(#[case] class: &str, #[case] expected_fg_code: String) {
    let stylesheet = tailwind();
    let widget = text(&[class]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(
        expected_fg_code,
        resolved.get_color().unwrap().to_foreground_code()
    );
}

// --- Text decorations ---

#[rstest]
#[case::bold("bold", Style::get_bold, true)]
#[case::not_bold("not-bold", Style::get_bold, false)]
#[case::dim("dim", Style::get_dim, true)]
#[case::not_dim("not-dim", Style::get_dim, false)]
#[case::italic("italic", Style::get_italic, true)]
#[case::not_italic("not-italic", Style::get_italic, false)]
#[case::underline("underline", Style::get_underline, true)]
#[case::no_underline("no-underline", Style::get_underline, false)]
#[case::line_through("line-through", Style::get_strikethrough, true)]
#[case::no_line_through("no-line-through", Style::get_strikethrough, false)]
#[case::reverse("reverse", Style::get_reverse, true)]
#[case::no_reverse("no-reverse", Style::get_reverse, false)]
fn testTextDecoration(
    #[case] utility_class: &str,
    #[case] getter: fn(&Style) -> Option<bool>,
    #[case] expected: bool,
) {
    let stylesheet = tailwind();
    let widget = text(&[utility_class]);

    assert_eq!(Some(expected), getter(&stylesheet.resolve(&*widget, None)));
}

// --- Layout ---

/// The `mixed` values of the layout getters.
#[derive(Debug, PartialEq)]
enum Mixed {
    Direction(Direction),
    Int(i64),
    Bool(bool),
}

#[rstest]
#[case::flex_row("flex-row", |s: &Style| s.get_direction().map(Mixed::Direction), Mixed::Direction(Direction::Horizontal))]
#[case::flex_col("flex-col", |s: &Style| s.get_direction().map(Mixed::Direction), Mixed::Direction(Direction::Vertical))]
#[case::flex_0("flex-0", |s: &Style| s.get_flex().map(Mixed::Int), Mixed::Int(0))]
#[case::flex_1("flex-1", |s: &Style| s.get_flex().map(Mixed::Int), Mixed::Int(1))]
#[case::flex_2("flex-2", |s: &Style| s.get_flex().map(Mixed::Int), Mixed::Int(2))]
#[case::gap("gap-2", |s: &Style| s.get_gap().map(Mixed::Int), Mixed::Int(2))]
#[case::hidden("hidden", |s: &Style| s.get_hidden().map(Mixed::Bool), Mixed::Bool(true))]
#[case::visible("visible", |s: &Style| s.get_hidden().map(Mixed::Bool), Mixed::Bool(false))]
fn testLayoutUtility(
    #[case] class: &str,
    #[case] getter: fn(&Style) -> Option<Mixed>,
    #[case] expected: Mixed,
) {
    let stylesheet = tailwind();
    let widget = ContainerWidget::new();
    widget.base().add_style_class(class);

    assert_eq!(Some(expected), getter(&stylesheet.resolve(&*widget, None)));
}

// --- Text alignment ---

#[rstest]
#[case::left("text-left", TextAlign::Left)]
#[case::center("text-center", TextAlign::Center)]
#[case::right("text-right", TextAlign::Right)]
fn testTextAlign(#[case] utility_class: &str, #[case] expected: TextAlign) {
    let stylesheet = tailwind();
    let widget = text(&[utility_class]);

    assert_eq!(
        Some(expected),
        stylesheet.resolve(&*widget, None).get_text_align()
    );
}

#[test]
fn testTextCenterDoesNotConflictWithTextColor() {
    let stylesheet = tailwind();
    let widget = text(&["text-center", "text-red-500"]);

    let resolved = stylesheet.resolve(&*widget, None);
    assert_eq!(Some(TextAlign::Center), resolved.get_text_align());
    assert_eq!(
        hex("#ef4444").to_rgb(),
        resolved.get_color().unwrap().to_rgb()
    );
}

// --- Font ---

#[rstest]
#[case::big("font-big", "big")]
#[case::small("font-small", "small")]
#[case::slant("font-slant", "slant")]
#[case::path("font-/path/to/custom.flf", "/path/to/custom.flf")]
fn testFont(#[case] utility_class: &str, #[case] expected_font: &str) {
    let stylesheet = tailwind();
    let widget = text(&[utility_class]);

    assert_eq!(
        Some(expected_font),
        stylesheet.resolve(&*widget, None).get_font()
    );
}

#[test]
fn testFontOverridesStylesheetRule() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(TextWidget::CLASS, Style::new().with_font(Some("big")));

    let widget = text(&["font-small"]);

    assert_eq!(Some("small"), stylesheet.resolve(&*widget, None).get_font());
}

#[test]
fn testInstanceStyleFontOverridesUtility() {
    let stylesheet = tailwind();
    let widget = text(&["font-big"]);
    widget
        .base()
        .set_style(Some(Rc::new(Style::new().with_font(Some("mini")))));

    assert_eq!(Some("mini"), stylesheet.resolve(&*widget, None).get_font());
}

#[rstest]
#[case::thin("font-thin")]
#[case::extralight("font-extralight")]
#[case::light("font-light")]
#[case::normal("font-normal")]
#[case::medium("font-medium")]
#[case::semibold("font-semibold")]
#[case::bold("font-bold")]
#[case::extrabold("font-extrabold")]
#[case::black("font-black")]
#[case::sans("font-sans")]
#[case::serif("font-serif")]
#[case::mono("font-mono")]
fn testTailwindFontUtilityIsACssClassNotAFigletFont(#[case] class: &str) {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(format!(".{class}"), Style::new().with_italic(true));

    let widget = text(&[class]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert!(resolved.get_font().is_none());
    assert_eq!(Some(true), resolved.get_italic());
}

// --- Align ---

/// The `Align|VerticalAlign` values of the alignment getters.
#[derive(Debug, PartialEq)]
enum Alignment {
    Align(Align),
    VerticalAlign(VerticalAlign),
}

#[rstest]
#[case::align_left("align-left", |s: &Style| s.get_align().map(Alignment::Align), Alignment::Align(Align::Left))]
#[case::align_center("align-center", |s: &Style| s.get_align().map(Alignment::Align), Alignment::Align(Align::Center))]
#[case::align_right("align-right", |s: &Style| s.get_align().map(Alignment::Align), Alignment::Align(Align::Right))]
#[case::valign_top("valign-top", |s: &Style| s.get_vertical_align().map(Alignment::VerticalAlign), Alignment::VerticalAlign(VerticalAlign::Top))]
#[case::valign_center("valign-center", |s: &Style| s.get_vertical_align().map(Alignment::VerticalAlign), Alignment::VerticalAlign(VerticalAlign::Center))]
#[case::valign_bottom("valign-bottom", |s: &Style| s.get_vertical_align().map(Alignment::VerticalAlign), Alignment::VerticalAlign(VerticalAlign::Bottom))]
fn testAlignment(
    #[case] utility_class: &str,
    #[case] getter: fn(&Style) -> Option<Alignment>,
    #[case] expected: Alignment,
) {
    let stylesheet = tailwind();
    let widget = text(&[utility_class]);

    assert_eq!(Some(expected), getter(&stylesheet.resolve(&*widget, None)));
}

// --- Combination of multiple utilities ---

#[test]
fn testMultipleUtilities() {
    let stylesheet = tailwind();
    let widget = text(&["p-1", "bg-blue-500", "text-neutral-50", "bold", "italic"]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(1, resolved.get_padding().unwrap().top);
    assert_eq!(
        hex("#3b82f6").to_rgb(),
        resolved.get_background().unwrap().to_rgb()
    );
    assert_eq!(
        hex("#737373").tint(95).unwrap().to_rgb(),
        resolved.get_color().unwrap().to_rgb()
    );
    assert_eq!(Some(true), resolved.get_bold());
    assert_eq!(Some(true), resolved.get_italic());
}

// --- Coexistence with regular CSS class rules ---

#[test]
fn testUtilityCoexistsWithRegularClasses() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(".card", with_background("blue"));

    let widget = text(&["card", "p-2", "bold"]);

    let resolved = stylesheet.resolve(&*widget, None);

    // Background from .card rule
    assert_eq!(
        fg("blue"),
        resolved.get_background().unwrap().to_foreground_code()
    );
    // Padding from utility class
    assert_eq!(2, resolved.get_padding().unwrap().top);
    // Bold from utility class
    assert_eq!(Some(true), resolved.get_bold());
}

#[test]
fn testUtilityOverridesRegularClassRules() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(".card", padding(&[5]).with_bold(true));

    let widget = text(&["card", "p-1", "not-bold"]);

    let resolved = stylesheet.resolve(&*widget, None);

    // Utility p-1 overrides .card's padding 5 (utilities are immutable)
    assert_eq!(1, resolved.get_padding().unwrap().top);
    // Utility not-bold overrides .card's bold
    assert_eq!(Some(false), resolved.get_bold());
}

#[test]
fn testUtilityOverridesFqcnRules() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(TextWidget::CLASS, with_color("red"));

    let widget = text(&["text-blue-500"]);

    let resolved = stylesheet.resolve(&*widget, None);

    // Utility text-blue-500 overrides FQCN's red color
    assert_eq!(
        hex("#3b82f6").to_rgb(),
        resolved.get_color().unwrap().to_rgb()
    );
}

#[test]
fn testUtilityOverridesUniversalRule() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule("*", padding(&[5]).with_bold(true));

    let widget = text(&["p-0", "not-bold"]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(0, resolved.get_padding().unwrap().top);
    assert_eq!(Some(false), resolved.get_bold());
}

#[test]
fn testUtilityOverridesStateSelectors() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(
        format!("{}:focus", InputWidget::CLASS),
        with_background("blue"),
    );

    let widget = InputWidget::new();
    widget.set_focused(true);
    widget.base().add_style_class("bg-red-500");

    let resolved = stylesheet.resolve(&*widget, None);

    // Utility bg-red-500 overrides :focus background
    assert_eq!(
        hex("#ef4444").to_rgb(),
        resolved.get_background().unwrap().to_rgb()
    );
}

#[test]
fn testInstanceStyleOverridesUtility() {
    let stylesheet = tailwind();
    let widget = text(&["p-2", "bold"]);
    widget
        .base()
        .set_style(Some(Rc::new(padding(&[5]).with_bold(false))));

    let resolved = stylesheet.resolve(&*widget, None);

    // Instance style overrides utility classes
    assert_eq!(5, resolved.get_padding().unwrap().top);
    assert_eq!(Some(false), resolved.get_bold());
}

// --- Regular classes still work normally ---

#[test]
fn testRegularClassRulesStillWork() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(".header", with_color("cyan").with_bold(true));
    stylesheet.add_rule(".muted", with_color("gray"));

    let widget = text(&["header"]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(
        fg("cyan"),
        resolved.get_color().unwrap().to_foreground_code()
    );
    assert_eq!(Some(true), resolved.get_bold());
}

#[test]
fn testRegularStateSelectorsStillWork() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(".input-field", with_background("black"));
    stylesheet.add_rule(".input-field:focus", with_background("blue"));

    let widget = InputWidget::new();
    widget.base().add_style_class("input-field");

    // Unfocused: black background
    let resolved = stylesheet.resolve(&*widget, None);
    assert_eq!(
        fg("black"),
        resolved.get_background().unwrap().to_foreground_code()
    );

    // Focused: blue background
    widget.set_focused(true);
    let resolved = stylesheet.resolve(&*widget, None);
    assert_eq!(
        fg("blue"),
        resolved.get_background().unwrap().to_foreground_code()
    );
}

#[test]
fn testUnrecognizedClassTreatedAsRegular() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(".my-custom-class", Style::new().with_italic(true));

    let widget = text(&["my-custom-class"]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(Some(true), resolved.get_italic());
}

// --- No utility classes = empty style ---

#[test]
fn testNoUtilityClassesNoEffect() {
    let stylesheet = tailwind();
    let widget = text(&[]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert!(resolved.get_padding().is_none());
    assert!(resolved.get_border().is_none());
    assert!(resolved.get_background().is_none());
    assert!(resolved.get_color().is_none());
    assert!(resolved.get_bold().is_none());
}

// --- Border patterns ---

#[rstest]
#[case::normal("border-normal")]
#[case::rounded("border-rounded")]
#[case::double("border-double")]
#[case::tall("border-tall")]
#[case::wide("border-wide")]
#[case::tall_medium("border-tall-medium")]
#[case::wide_medium("border-wide-medium")]
#[case::tall_large("border-tall-large")]
#[case::wide_large("border-wide-large")]
fn testBorderPatterns(#[case] utility_class: &str) {
    let stylesheet = tailwind();
    let widget = text(&["border", utility_class]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(1, resolved.get_border().unwrap().top);
}

// --- Tailwind color families ---

#[rstest]
#[case::slate("slate", "#64748b")]
#[case::gray("gray", "#6b7280")]
#[case::zinc("zinc", "#71717a")]
#[case::neutral("neutral", "#737373")]
#[case::stone("stone", "#78716c")]
#[case::red("red", "#ef4444")]
#[case::orange("orange", "#f97316")]
#[case::amber("amber", "#f59e0b")]
#[case::yellow("yellow", "#eab308")]
#[case::lime("lime", "#84cc16")]
#[case::green("green", "#22c55e")]
#[case::emerald("emerald", "#10b981")]
#[case::teal("teal", "#14b8a6")]
#[case::cyan("cyan", "#06b6d4")]
#[case::sky("sky", "#0ea5e9")]
#[case::blue("blue", "#3b82f6")]
#[case::indigo("indigo", "#6366f1")]
#[case::violet("violet", "#8b5cf6")]
#[case::purple("purple", "#a855f7")]
#[case::fuchsia("fuchsia", "#d946ef")]
#[case::pink("pink", "#ec4899")]
#[case::rose("rose", "#f43f5e")]
fn testTailwindFamilies(#[case] family: &str, #[case] hex_value: &str) {
    let stylesheet = tailwind();
    let widget = text(&[&format!("text-{family}-500")]);

    let resolved = stylesheet.resolve(&*widget, None);

    // shade 500 = base color (scale 0), so exact hex match
    assert_eq!(
        hex(hex_value).to_rgb(),
        resolved.get_color().unwrap().to_rgb()
    );
}

// --- Breakpoints still work ---

#[test]
fn testResolveElementDoesNotMatchUtilityClassNames() {
    let mut stylesheet = tailwind();
    // A rule targeting ".bold::cursor": "bold" is a utility class name
    stylesheet.add_rule(".bold::cursor", with_background("red"));

    let widget = InputWidget::new();
    widget.base().add_style_class("bold");

    let style = stylesheet.resolve_element(&*widget, "cursor");

    // "bold" is a utility class, not a CSS class; ".bold::cursor" must not match
    assert!(style.get_background().is_none());
}

#[test]
fn testResolveElementMatchesCssClassesNotUtilityClasses() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(".my-input::cursor", Style::new().with_reverse(true));

    let widget = InputWidget::new();
    widget.base().add_style_class("my-input");
    widget.base().add_style_class("bold");

    let style = stylesheet.resolve_element(&*widget, "cursor");

    // .my-input is a real CSS class; should match
    assert_eq!(Some(true), style.get_reverse());
}

#[test]
fn testResolveElementWithUtilityAndCssClassCombination() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(".my-input::cursor", Style::new().with_reverse(true));
    stylesheet.add_rule(".p-2::cursor", with_background("blue"));

    let widget = InputWidget::new();
    widget.base().add_style_class("my-input");
    widget.base().add_style_class("p-2");

    let style = stylesheet.resolve_element(&*widget, "cursor");

    // .my-input::cursor should match (real CSS class)
    assert_eq!(Some(true), style.get_reverse());
    // .p-2::cursor should NOT match (p-2 is a utility class)
    assert!(style.get_background().is_none());
}

#[test]
fn testResolveElementWithStateDoesNotMatchUtilityClassNames() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(".bold::cursor:focus", with_color("cyan"));

    let widget = InputWidget::new();
    widget.base().add_style_class("bold");
    widget.set_focused(true);

    let style = stylesheet.resolve_element(&*widget, "cursor");

    // "bold" is a utility class; ".bold::cursor:focus" must not match
    assert!(style.get_color().is_none());
}

#[test]
fn testBreakpointsStillWork() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(".panes", Style::new().with_direction(Direction::Vertical));
    stylesheet.add_breakpoint(
        120,
        ".panes",
        Style::new().with_direction(Direction::Horizontal),
    );

    let widget = ContainerWidget::new();
    widget.base().add_style_class("panes");

    // Below threshold: vertical
    assert_eq!(
        Some(Direction::Vertical),
        stylesheet.resolve(&*widget, Some(80)).get_direction()
    );
    // Above threshold: horizontal
    assert_eq!(
        Some(Direction::Horizontal),
        stylesheet.resolve(&*widget, Some(120)).get_direction()
    );
}

#[test]
fn testUtilityOverridesBreakpoints() {
    let mut stylesheet = tailwind();
    stylesheet.add_breakpoint(120, "*", Style::new().with_gap(5));

    let widget = ContainerWidget::new();
    widget.base().add_style_class("gap-1");

    // Utility gap-1 overrides breakpoint gap 5
    let resolved = stylesheet.resolve(&*widget, Some(200));

    assert_eq!(Some(1), resolved.get_gap());
}

#[test]
fn testBreakpointsDoNotMatchUtilityClassNames() {
    let mut stylesheet = tailwind();
    // A breakpoint rule targeting ".bold" as a CSS class selector
    stylesheet.add_breakpoint(80, ".bold", with_background("red"));

    // "bold" is a utility class, not a CSS class; it should NOT match ".bold" breakpoint selector
    let widget = text(&["bold"]);

    let resolved = stylesheet.resolve(&*widget, Some(200));

    assert_eq!(Some(true), resolved.get_bold());
    // Background should NOT be set; ".bold" breakpoint must not match utility class names
    assert!(resolved.get_background().is_none());
}

#[test]
fn testBreakpointsMatchCssClassesNotUtilityClasses() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(".card", padding(&[3]));
    stylesheet.add_breakpoint(80, ".card", with_background("blue"));

    let widget = text(&["card", "bold"]);

    let resolved = stylesheet.resolve(&*widget, Some(200));

    // .card breakpoint should match (it's a real CSS class)
    assert_eq!(
        fg("blue"),
        resolved.get_background().unwrap().to_foreground_code()
    );
    // bold utility should still work
    assert_eq!(Some(true), resolved.get_bold());
    // padding from .card base rule
    assert_eq!(3, resolved.get_padding().unwrap().top);
}

// --- Merge with other stylesheets ---

#[test]
fn testMergeWithRegularStylesheet() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(".card", padding(&[3]).with_background("blue").unwrap());

    let widget = text(&["card", "bold", "text-cyan-500"]);

    let resolved = stylesheet.resolve(&*widget, None);

    // .card provides padding and background
    assert_eq!(3, resolved.get_padding().unwrap().top);
    assert_eq!(
        fg("blue"),
        resolved.get_background().unwrap().to_foreground_code()
    );
    // Utility provides bold and text color
    assert_eq!(Some(true), resolved.get_bold());
    assert_eq!(
        hex("#06b6d4").to_rgb(),
        resolved.get_color().unwrap().to_rgb()
    );
}

// --- Edge cases ---

#[test]
fn testGapZero() {
    let stylesheet = tailwind();
    let widget = ContainerWidget::new();
    widget.base().add_style_class("gap-0");

    assert_eq!(Some(0), stylesheet.resolve(&*widget, None).get_gap());
}

#[test]
fn testBorderAllPatterns() {
    let stylesheet = tailwind();
    let widget = text(&["border", "border-double", "border-green-500"]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(1, resolved.get_border().unwrap().top);
    assert_eq!(
        hex("#22c55e").to_rgb(),
        resolved
            .get_border()
            .unwrap()
            .color
            .as_ref()
            .unwrap()
            .to_rgb()
    );
}

#[test]
fn testOnlyBorderColorWithoutWidth() {
    let stylesheet = tailwind();
    let widget = text(&["border-red-500"]);

    let resolved = stylesheet.resolve(&*widget, None);

    // Border is created but with zero width (not visible, like Tailwind)
    assert_eq!(0, resolved.get_border().unwrap().top);
    assert_eq!(
        hex("#ef4444").to_rgb(),
        resolved
            .get_border()
            .unwrap()
            .color
            .as_ref()
            .unwrap()
            .to_rgb()
    );
}

#[test]
fn testInvalidColorIsNotUtility() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(".bg-foobar", Style::new().with_italic(true));

    let widget = text(&["bg-foobar"]);

    let resolved = stylesheet.resolve(&*widget, None);

    // bg-foobar is not a valid color, so treated as regular class
    assert_eq!(Some(true), resolved.get_italic());
    assert!(resolved.get_background().is_none());
}

#[test]
fn testFullCascadeExample() {
    let mut stylesheet = tailwind();
    stylesheet
        .add_rule("*", with_color("gray"))
        .add_rule(TextWidget::CLASS, Style::new().with_dim(true))
        .add_rule(".card", padding(&[3]));

    let widget = text(&["card", "p-1", "text-cyan-500", "bold"]);

    let resolved = stylesheet.resolve(&*widget, None);

    // p-1 overrides .card's padding 3
    assert_eq!(1, resolved.get_padding().unwrap().top);
    // text-cyan-500 overrides * color gray
    assert_eq!(
        hex("#06b6d4").to_rgb(),
        resolved.get_color().unwrap().to_rgb()
    );
    // bold from utility
    assert_eq!(Some(true), resolved.get_bold());
    // dim inherited from TextWidget FQCN rule (not overridden by utilities)
    assert_eq!(Some(true), resolved.get_dim());
}

#[test]
fn testBorderSidesComposition() {
    let stylesheet = tailwind();
    let widget = text(&["border-t", "border-b-2"]);

    let resolved = stylesheet.resolve(&*widget, None);

    assert_eq!(1, resolved.get_border().unwrap().top);
    assert_eq!(0, resolved.get_border().unwrap().right);
    assert_eq!(2, resolved.get_border().unwrap().bottom);
    assert_eq!(0, resolved.get_border().unwrap().left);
}

// --- Color shades ---

#[test]
fn testBackgroundColorShadeUsesTailwindPalette() {
    let stylesheet = tailwind();
    let widget = text(&["bg-red-300"]);

    let resolved = stylesheet.resolve(&*widget, None);

    // Tailwind red-500 = #ef4444 → red-300 tinted 40% toward white
    let rgb = resolved.get_background().unwrap().to_rgb();
    let expected = hex("#ef4444").tint(40).unwrap().to_rgb();
    assert_eq!(expected, rgb);
}

#[test]
fn testTextColorShadeUsesTailwindPalette() {
    let stylesheet = tailwind();
    let widget = text(&["text-blue-700"]);

    let resolved = stylesheet.resolve(&*widget, None);

    // Tailwind blue-500 = #3b82f6 → blue-700 shaded 40% toward black
    let rgb = resolved.get_color().unwrap().to_rgb();
    let expected = hex("#3b82f6").shade(40).unwrap().to_rgb();
    assert_eq!(expected, rgb);
}

#[test]
fn testBorderColorShade() {
    let stylesheet = tailwind();
    let widget = text(&["border", "border-green-600"]);

    let resolved = stylesheet.resolve(&*widget, None);

    let rgb = resolved
        .get_border()
        .unwrap()
        .color
        .as_ref()
        .unwrap()
        .to_rgb();
    let expected = hex("#22c55e").shade(20).unwrap().to_rgb();
    assert_eq!(expected, rgb);
}

#[test]
fn testShade500IsTailwindBaseColor() {
    let stylesheet = tailwind();
    let widget = text(&["text-cyan-500"]);

    let resolved = stylesheet.resolve(&*widget, None);

    // 500 = base Tailwind color, scale(0) = unchanged
    let expected = hex("#06b6d4").to_rgb();
    let rgb = resolved.get_color().unwrap().to_rgb();
    assert_eq!(expected, rgb);
}

#[test]
fn testTailwindOnlyFamilyWorks() {
    let stylesheet = tailwind();
    let widget = text(&["bg-emerald-400"]);

    let resolved = stylesheet.resolve(&*widget, None);

    let rgb = resolved.get_background().unwrap().to_rgb();
    let expected = hex("#10b981").tint(20).unwrap().to_rgb();
    assert_eq!(expected, rgb);
}

#[test]
fn testShade50IsVeryLight() {
    let stylesheet = tailwind();
    let widget = text(&["bg-red-50"]);

    let resolved = stylesheet.resolve(&*widget, None);

    let rgb = resolved.get_background().unwrap().to_rgb();
    // 50 = tint 95% → very close to white
    assert!(rgb.r > 240);
    assert!(rgb.g > 240);
    assert!(rgb.b > 240);
}

#[test]
fn testShade950IsVeryDark() {
    let stylesheet = tailwind();
    let widget = text(&["bg-red-950"]);

    let resolved = stylesheet.resolve(&*widget, None);

    let rgb = resolved.get_background().unwrap().to_rgb();
    // 950 = shade 90% → very close to black
    assert!(rgb.r < 30);
    assert!(rgb.g < 10);
    assert!(rgb.b < 10);
}

#[test]
fn testNonTailwindFamilyIsNotUtility() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(".text-bright-red-300", Style::new().with_italic(true));

    let widget = text(&["text-bright-red-300"]);

    let resolved = stylesheet.resolve(&*widget, None);

    // bright-red is not a Tailwind family → treated as regular class
    assert_eq!(Some(true), resolved.get_italic());
    assert!(resolved.get_color().is_none());
}

#[test]
fn testInvalidShadeNumberIsNotUtility() {
    let mut stylesheet = tailwind();
    stylesheet.add_rule(".text-red-999", Style::new().with_italic(true));

    let widget = text(&["text-red-999"]);

    let resolved = stylesheet.resolve(&*widget, None);

    // 999 is not a valid shade → treated as regular class
    assert_eq!(Some(true), resolved.get_italic());
    assert!(resolved.get_color().is_none());
}

// --- Renderer integration ---

#[test]
fn testRendererMergesDefaultsUnderneathUtilities() {
    let stylesheet = tailwind();
    let renderer = Renderer::with(Some(&stylesheet), None);

    // DefaultStyleSheet defines InputWidget::cursor with CursorShape::Block
    // Verify the default style is available through the merged stylesheet
    let input = InputWidget::new();
    let resolved = renderer
        .get_style_sheet()
        .resolve_element(&*input, "cursor");

    assert_eq!(Some(CursorShape::Block), resolved.get_cursor_shape());
}

#[test]
fn testRendererResolvesUtilityClassesThroughStylesheet() {
    let stylesheet = tailwind();
    let renderer = Renderer::with(Some(&stylesheet), None);

    let widget = text(&["bold", "text-cyan-500", "p-1"]);

    let resolved = renderer.get_style_sheet().resolve(&*widget, None);

    assert_eq!(Some(true), resolved.get_bold());
    assert_eq!(
        hex("#06b6d4").to_rgb(),
        resolved.get_color().unwrap().to_rgb()
    );
    assert_eq!(1, resolved.get_padding().unwrap().top);
}

#[test]
fn testArbitraryHexLengthsColorCannotUseAreIgnoredNotFatal() {
    // The bracket syntax only has meaning for the lengths Color::hex()
    // accepts. Every other unparsable value is ignored, so a 4 or 5 digit
    // typo must be ignored too rather than escaping as an exception.
    let stylesheet = tailwind();

    for prefix in ["bg", "text", "border"] {
        for value in ["[#abcd]", "[#abcde]"] {
            let widget = text(&[&format!("{prefix}-{value}")]);

            let resolved = stylesheet.resolve(&*widget, None);

            assert!(resolved.get_background().is_none());
            assert!(resolved.get_color().is_none());
        }
    }
}

#[test]
fn testArbitraryHexStillAcceptsTheSupportedLengths() {
    let stylesheet = tailwind();

    for (value, hex_value) in [("[#f50]", "#f50"), ("[#ff5500]", "#ff5500")] {
        let widget = text(&[&format!("bg-{value}")]);

        let resolved = stylesheet.resolve(&*widget, None);

        assert_eq!(
            hex(hex_value).to_rgb(),
            resolved.get_background().unwrap().to_rgb()
        );
    }
}
