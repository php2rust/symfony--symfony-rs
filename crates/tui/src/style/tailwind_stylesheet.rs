//! `Symfony\Component\Tui\Style\TailwindStylesheet`: a style sheet that
//! also reads Tailwind-like utility classes (`p-1`, `border-rounded`,
//! `bg-blue-500`, `text-center`, `bold`, ...) from the widgets' classes.
//!
//! The utility classes of a widget make one style, added to the cascade
//! after the breakpoint rules; its other classes are matched as CSS
//! classes.
//!
//! Upstream: symfony/tui Style/TailwindStylesheet.php
#![expect(
    clippy::disallowed_types,
    reason = "the style sheet shares its hooks and styles, as PHP objects"
)]

use std::rc::Rc;

use super::style_sheet::StyleSheetHooks;
use super::{
    Align, Border, Color, ColorValue, Direction, Padding, PatternValue, Style, StyleSheet,
    TextAlign, VerticalAlign,
};
use crate::php::php_int;
use crate::widget::Widget;

const TAILWIND_COLORS: [(&str, &str); 22] = [
    ("slate", "#64748b"),
    ("gray", "#6b7280"),
    ("zinc", "#71717a"),
    ("neutral", "#737373"),
    ("stone", "#78716c"),
    ("red", "#ef4444"),
    ("orange", "#f97316"),
    ("amber", "#f59e0b"),
    ("yellow", "#eab308"),
    ("lime", "#84cc16"),
    ("green", "#22c55e"),
    ("emerald", "#10b981"),
    ("teal", "#14b8a6"),
    ("cyan", "#06b6d4"),
    ("sky", "#0ea5e9"),
    ("blue", "#3b82f6"),
    ("indigo", "#6366f1"),
    ("violet", "#8b5cf6"),
    ("purple", "#a855f7"),
    ("fuchsia", "#d946ef"),
    ("pink", "#ec4899"),
    ("rose", "#f43f5e"),
];

const SHADE_SCALE: [(i64, i64); 11] = [
    (50, -95),
    (100, -80),
    (200, -60),
    (300, -40),
    (400, -20),
    (500, 0),
    (600, 20),
    (700, 40),
    (800, 60),
    (900, 80),
    (950, 90),
];

const FONT_UTILITY_KEYWORDS: [&str; 12] = [
    "thin",
    "extralight",
    "light",
    "normal",
    "medium",
    "semibold",
    "bold",
    "extrabold",
    "black",
    "sans",
    "serif",
    "mono",
];

const BORDER_PATTERNS: [&str; 9] = [
    "normal",
    "rounded",
    "double",
    "tall",
    "wide",
    "tall-medium",
    "wide-medium",
    "tall-large",
    "wide-large",
];

/// `TailwindStylesheet`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TailwindStylesheet;

impl TailwindStylesheet {
    /// `new TailwindStylesheet($rules)`: a style sheet with this class's
    /// overrides.
    #[must_use]
    #[expect(
        clippy::new_ret_no_self,
        reason = "a subclass of StyleSheet is a StyleSheet with hooks"
    )]
    pub fn new<S: Into<String>>(rules: impl IntoIterator<Item = (S, Style)>) -> StyleSheet {
        StyleSheet::new(rules).with_hooks(Rc::new(Self))
    }
}

impl StyleSheetHooks for TailwindStylesheet {
    fn get_css_classes(&self, widget: &dyn Widget) -> Vec<String> {
        partition_classes(widget).0
    }

    fn resolve_extra_styles(
        &self,
        widget: &dyn Widget,
        mut applicable_styles: Vec<Rc<Style>>,
    ) -> Vec<Rc<Style>> {
        let utility_classes = partition_classes(widget).1;
        if utility_classes.is_empty() {
            return applicable_styles;
        }

        if let Some(utility_style) = resolve_utility_classes(&utility_classes) {
            applicable_styles.push(Rc::new(utility_style));
        }

        applicable_styles
    }
}

/// The widget's classes: the CSS ones, then the utility ones.
fn partition_classes(widget: &dyn Widget) -> (Vec<String>, Vec<String>) {
    widget
        .base()
        .get_style_classes()
        .into_iter()
        .partition(|class| parse_single_utility(class).is_none())
}

/// The slots of the utility classes: later classes override earlier ones.
#[derive(Debug, Default)]
struct Slots {
    pt: Option<i64>,
    pr: Option<i64>,
    pb: Option<i64>,
    pl: Option<i64>,
    bt: Option<i64>,
    br: Option<i64>,
    bb: Option<i64>,
    bl: Option<i64>,
    border_pattern: Option<String>,
    border_color: Option<ColorValue>,
    bg: Option<ColorValue>,
    fg: Option<ColorValue>,
    bold: Option<bool>,
    dim: Option<bool>,
    italic: Option<bool>,
    strikethrough: Option<bool>,
    underline: Option<bool>,
    reverse: Option<bool>,
    direction: Option<Direction>,
    gap: Option<i64>,
    hidden: Option<bool>,
    text_align: Option<TextAlign>,
    font: Option<String>,
    align: Option<Align>,
    vertical_align: Option<VerticalAlign>,
    flex: Option<i64>,
}

impl Slots {
    /// `array_merge($slots, $parsed)`.
    fn merge(&mut self, other: Self) {
        macro_rules! take {
            ($($field:ident),*) => {
                $(if other.$field.is_some() {
                    self.$field = other.$field;
                })*
            };
        }
        take!(
            pt,
            pr,
            pb,
            pl,
            bt,
            br,
            bb,
            bl,
            border_pattern,
            border_color,
            bg,
            fg,
            bold,
            dim,
            italic,
            strikethrough,
            underline,
            reverse,
            direction,
            gap,
            hidden,
            text_align,
            font,
            align,
            vertical_align,
            flex
        );
    }
}

fn resolve_utility_classes(classes: &[String]) -> Option<Style> {
    let mut slots = Slots::default();
    let mut any = false;
    for class in classes {
        if let Some(parsed) = parse_single_utility(class) {
            slots.merge(parsed);
            any = true;
        }
    }

    if !any {
        return None;
    }

    build_style_from_slots(slots)
}

/// `$` in a pattern without the `D` modifier also matches before a final
/// newline: the subject the anchored patterns see.
fn anchored(class: &str) -> &str {
    class.strip_suffix('\n').unwrap_or(class)
}

/// `(\d+)` matched whole: the digits, as `(int)` reads them.
fn digits(s: &str) -> Option<i64> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| php_int(s.as_bytes()))
}

#[expect(
    clippy::too_many_lines,
    reason = "one branch per utility, in upstream's order"
)]
fn parse_single_utility(class: &str) -> Option<Slots> {
    let subject = anchored(class);
    let slots = |f: &dyn Fn(&mut Slots)| {
        let mut slots = Slots::default();
        f(&mut slots);
        Some(slots)
    };

    // === PADDING ===
    if let Some(v) = subject.strip_prefix("p-").and_then(digits) {
        return slots(&|s| {
            s.pt = Some(v);
            s.pr = Some(v);
            s.pb = Some(v);
            s.pl = Some(v);
        });
    }
    if let Some(v) = subject.strip_prefix("px-").and_then(digits) {
        return slots(&|s| {
            s.pr = Some(v);
            s.pl = Some(v);
        });
    }
    if let Some(v) = subject.strip_prefix("py-").and_then(digits) {
        return slots(&|s| {
            s.pt = Some(v);
            s.pb = Some(v);
        });
    }
    if let Some(v) = subject.strip_prefix("pt-").and_then(digits) {
        return slots(&|s| s.pt = Some(v));
    }
    if let Some(v) = subject.strip_prefix("pr-").and_then(digits) {
        return slots(&|s| s.pr = Some(v));
    }
    if let Some(v) = subject.strip_prefix("pb-").and_then(digits) {
        return slots(&|s| s.pb = Some(v));
    }
    if let Some(v) = subject.strip_prefix("pl-").and_then(digits) {
        return slots(&|s| s.pl = Some(v));
    }

    // === BORDER ===
    if class == "border" {
        return slots(&|s| {
            s.bt = Some(1);
            s.br = Some(1);
            s.bb = Some(1);
            s.bl = Some(1);
        });
    }
    if class == "border-none" {
        return slots(&|s| {
            s.bt = Some(0);
            s.br = Some(0);
            s.bb = Some(0);
            s.bl = Some(0);
            s.border_pattern = Some("none".to_owned());
        });
    }
    if let Some(rest) = subject.strip_prefix("border-") {
        if let Some(v) = digits(rest) {
            return slots(&|s| {
                s.bt = Some(v);
                s.br = Some(v);
                s.bb = Some(v);
                s.bl = Some(v);
            });
        }
        let side = |s: &mut Slots, side: &str, v: i64| match side {
            "t" => s.bt = Some(v),
            "r" => s.br = Some(v),
            "b" => s.bb = Some(v),
            _ => s.bl = Some(v),
        };
        if matches!(rest, "t" | "r" | "b" | "l") {
            return slots(&|s| side(s, rest, 1));
        }
        if let Some((which, width)) = rest.split_once('-')
            && matches!(which, "t" | "r" | "b" | "l")
            && let Some(v) = digits(width)
        {
            return slots(&|s| side(s, which, v));
        }
        if BORDER_PATTERNS.contains(&rest) {
            return slots(&|s| s.border_pattern = Some(rest.to_owned()));
        }
        if !rest.is_empty()
            && !rest.contains('\n')
            && let Some(color) = parse_color_value(rest)
        {
            return slots(&|s| s.border_color = Some(color.clone()));
        }
    }

    // === BACKGROUND ===
    if let Some(rest) = subject.strip_prefix("bg-")
        && !rest.is_empty()
        && !rest.contains('\n')
        && let Some(color) = parse_color_value(rest)
    {
        return slots(&|s| s.bg = Some(color.clone()));
    }

    // === TEXT ALIGNMENT ===
    let text_align = match class {
        "text-left" => Some(TextAlign::Left),
        "text-center" => Some(TextAlign::Center),
        "text-right" => Some(TextAlign::Right),
        _ => None,
    };
    if text_align.is_some() {
        return slots(&|s| s.text_align = text_align);
    }

    // === TEXT COLOR ===
    if let Some(rest) = subject.strip_prefix("text-")
        && !rest.is_empty()
        && !rest.contains('\n')
        && let Some(color) = parse_color_value(rest)
    {
        return slots(&|s| s.fg = Some(color.clone()));
    }

    // === GAP ===
    if let Some(v) = subject.strip_prefix("gap-").and_then(digits) {
        return slots(&|s| s.gap = Some(v));
    }

    // === FLEX WEIGHT ===
    if let Some(v) = subject.strip_prefix("flex-").and_then(digits) {
        return slots(&|s| s.flex = Some(v));
    }

    // === FONT ===
    if let Some(font) = subject.strip_prefix("font-")
        && !font.is_empty()
        && !font.contains('\n')
        && !FONT_UTILITY_KEYWORDS.contains(&font)
    {
        return slots(&|s| s.font = Some(font.to_owned()));
    }

    // === ALIGN ===
    let align = match class {
        "align-left" => Some(Align::Left),
        "align-center" => Some(Align::Center),
        "align-right" => Some(Align::Right),
        _ => None,
    };
    if align.is_some() {
        return slots(&|s| s.align = align);
    }

    // === VERTICAL ALIGN ===
    let vertical_align = match class {
        "valign-top" => Some(VerticalAlign::Top),
        "valign-center" => Some(VerticalAlign::Center),
        "valign-bottom" => Some(VerticalAlign::Bottom),
        _ => None,
    };
    if vertical_align.is_some() {
        return slots(&|s| s.vertical_align = vertical_align);
    }

    // === SIMPLE KEYWORDS ===
    match class {
        "bold" => slots(&|s| s.bold = Some(true)),
        "not-bold" => slots(&|s| s.bold = Some(false)),
        "dim" => slots(&|s| s.dim = Some(true)),
        "not-dim" => slots(&|s| s.dim = Some(false)),
        "italic" => slots(&|s| s.italic = Some(true)),
        "not-italic" => slots(&|s| s.italic = Some(false)),
        "underline" => slots(&|s| s.underline = Some(true)),
        "no-underline" => slots(&|s| s.underline = Some(false)),
        "line-through" => slots(&|s| s.strikethrough = Some(true)),
        "no-line-through" => slots(&|s| s.strikethrough = Some(false)),
        "reverse" => slots(&|s| s.reverse = Some(true)),
        "no-reverse" => slots(&|s| s.reverse = Some(false)),
        "flex-col" => slots(&|s| s.direction = Some(Direction::Vertical)),
        "flex-row" => slots(&|s| s.direction = Some(Direction::Horizontal)),
        "hidden" => slots(&|s| s.hidden = Some(true)),
        "visible" => slots(&|s| s.hidden = Some(false)),
        _ => None,
    }
}

/// A color value: `[#rgb]` or `[#rrggbb]`, a palette index 0 to 255, or
/// `{family}-{shade}` of the Tailwind palette.
fn parse_color_value(value: &str) -> Option<ColorValue> {
    let subject = anchored(value);

    // Bracket syntax for arbitrary hex; only the two lengths Color::hex()
    // accepts, so a typo is ignored rather than an exception.
    if let Some(hex) = subject
        .strip_prefix("[#")
        .and_then(|rest| rest.strip_suffix(']'))
        && matches!(hex.len(), 3 | 6)
        && hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Some(ColorValue::Str(format!("#{hex}")));
    }

    // Numeric palette: 0-255.
    if let Some(index) = digits(subject)
        && (0..=255).contains(&index)
    {
        return Some(ColorValue::Int(index));
    }

    // Tailwind shade syntax: {family}-{shade}.
    if let Some((family, shade)) = subject.split_once('-')
        && !family.is_empty()
        && family.bytes().all(|b| b.is_ascii_lowercase())
        && let Some(shade) = digits(shade)
        && let Some(&(_, hex)) = TAILWIND_COLORS.iter().find(|(name, _)| *name == family)
        && let Some(&(_, percentage)) = SHADE_SCALE.iter().find(|(s, _)| *s == shade)
    {
        return Color::hex(hex)
            .and_then(|color| color.scale(percentage))
            .ok()
            .map(ColorValue::Color);
    }

    None
}

/// A `Style::with_*()` of a flag.
type FlagSetter = fn(&Style, bool) -> Style;

/// The style of the slots. The slots hold only valid values, so the
/// style's constructors do not fail.
fn build_style_from_slots(slots: Slots) -> Option<Style> {
    let mut style = Style::new();

    if slots.pt.is_some() || slots.pr.is_some() || slots.pb.is_some() || slots.pl.is_some() {
        style = style.with_padding(Padding::new(
            slots.pt.unwrap_or(0),
            slots.pr.unwrap_or(0),
            slots.pb.unwrap_or(0),
            slots.pl.unwrap_or(0),
        ));
    }

    if slots.bt.is_some()
        || slots.br.is_some()
        || slots.bb.is_some()
        || slots.bl.is_some()
        || slots.border_pattern.is_some()
        || slots.border_color.is_some()
    {
        let border = Border::new(
            slots.bt.unwrap_or(0),
            slots.br.unwrap_or(0),
            slots.bb.unwrap_or(0),
            slots.bl.unwrap_or(0),
            slots.border_pattern.map(PatternValue::Name),
            slots.border_color,
        )
        .ok()?;
        style = style.with_border(border);
    }

    if let Some(bg) = slots.bg {
        style = style.with_background(bg).ok()?;
    }
    if let Some(fg) = slots.fg {
        style = style.with_color(fg).ok()?;
    }

    let flags: [(Option<bool>, FlagSetter); 7] = [
        (slots.bold, Style::with_bold),
        (slots.dim, Style::with_dim),
        (slots.italic, Style::with_italic),
        (slots.strikethrough, Style::with_strikethrough),
        (slots.underline, Style::with_underline),
        (slots.reverse, Style::with_reverse),
        (slots.hidden, Style::with_hidden),
    ];
    for (value, with) in flags {
        if let Some(value) = value {
            style = with(&style, value);
        }
    }

    if let Some(direction) = slots.direction {
        style = style.with_direction(direction);
    }
    if let Some(gap) = slots.gap {
        style = style.with_gap(gap);
    }
    if let Some(text_align) = slots.text_align {
        style = style.with_text_align(text_align);
    }
    if let Some(font) = &slots.font {
        style = style.with_font(Some(font.as_str()));
    }
    if let Some(align) = slots.align {
        style = style.with_align(align);
    }
    if let Some(vertical_align) = slots.vertical_align {
        style = style.with_vertical_align(vertical_align);
    }
    if let Some(flex) = slots.flex {
        style = style.with_flex(Some(flex));
    }

    Some(style)
}
