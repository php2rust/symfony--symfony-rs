//! `Symfony\Component\Tui\Style\StyleSheet`: style rules with CSS-like
//! selectors.
//!
//! Selectors can be:
//! - a widget's FQCN, `TextWidget::CLASS`, maybe with a state:
//!   `"...\\InputWidget:focus"`;
//! - a CSS class, `.sidebar`, maybe with a state: `.sidebar:focus`;
//! - a standalone pseudo-class, `:root` (the root widget);
//! - the universal `*`;
//! - a sub-element: `"...\\SelectListWidget::selected"`, `.my-list::selected`,
//!   each maybe with a state (`::selected:focus`).
//!
//! When resolving, later rules override earlier ones: the universal
//! selector, the FQCN selectors (parent classes first), the CSS classes,
//! the state selectors, the breakpoint rules, the extra styles of a
//! subclass, then the widget's own style. A style property left `null`
//! inherits from the earlier rules.
//!
//! Style sheets cascade: `merge()` puts another sheet's rules over this
//! one's, `mergeDefaults()` under. Breakpoint rules apply when the
//! terminal has at least their number of columns, as CSS's
//! `@media (min-width: ...)`, narrower ones first.
//!
//! A subclass of `StyleSheet` (as `TailwindStylesheet`) overrides
//! `getCssClasses()` and `resolveExtraStyles()`: here it is a
//! [`StyleSheetHooks`] the sheet carries, which a clone keeps.
//!
//! Upstream: symfony/tui Style/StyleSheet.php
#![expect(
    clippy::disallowed_types,
    reason = "a rule's style is shared by the sheets it was merged into and the styles resolved from it, as a PHP object"
)]

use std::rc::Rc;

use indexmap::IndexMap;

use super::Style;
use crate::widget::Widget;

/// The overridable methods of a `StyleSheet` subclass.
pub trait StyleSheetHooks {
    /// `getCssClasses()`: the widget's classes that CSS selectors match.
    fn get_css_classes(&self, widget: &dyn Widget) -> Vec<String> {
        widget.base().get_style_classes()
    }

    /// `resolveExtraStyles()`: styles to add to the cascade after the
    /// breakpoint rules and before the widget's own style.
    fn resolve_extra_styles(
        &self,
        _widget: &dyn Widget,
        applicable_styles: Vec<Rc<Style>>,
    ) -> Vec<Rc<Style>> {
        applicable_styles
    }

    /// `mergeStyles()`: the styles merged, later ones overriding earlier
    /// ones. [`StyleSheet::default_merge_styles()`] is `parent::mergeStyles()`.
    fn merge_styles(&self, styles: Vec<Rc<Style>>) -> Rc<Style> {
        StyleSheet::default_merge_styles(styles)
    }

    /// `resolveElement()`; [`StyleSheet::default_resolve_element()`] is
    /// `parent::resolveElement()`.
    fn resolve_element(&self, sheet: &StyleSheet, widget: &dyn Widget, element: &str) -> Rc<Style> {
        sheet.default_resolve_element(widget, element)
    }
}

/// The rules of one breakpoint, or the base rules: selector to style.
type Rules = IndexMap<String, Rc<Style>>;

/// `StyleSheet`.
#[derive(Clone, Default)]
pub struct StyleSheet {
    rules: Rules,
    /// The breakpoint rules by min-columns threshold.
    breakpoints: IndexMap<i64, Rules>,
    hooks: Option<Rc<dyn StyleSheetHooks>>,
}

impl StyleSheet {
    /// `new StyleSheet($rules)`: a map of selectors to styles.
    #[must_use]
    pub fn new<S: Into<String>>(rules: impl IntoIterator<Item = (S, Style)>) -> Self {
        Self {
            rules: rules
                .into_iter()
                .map(|(selector, style)| (selector.into(), Rc::new(style)))
                .collect(),
            breakpoints: IndexMap::new(),
            hooks: None,
        }
    }

    /// The sheet of a subclass: its rules and its overrides.
    #[must_use]
    pub fn with_hooks(mut self, hooks: Rc<dyn StyleSheetHooks>) -> Self {
        self.hooks = Some(hooks);
        self
    }

    /// Add a rule.
    pub fn add_rule(
        &mut self,
        selector: impl Into<String>,
        style: impl Into<Rc<Style>>,
    ) -> &mut Self {
        self.rules.insert(selector.into(), style.into());
        self
    }

    /// Add a responsive breakpoint rule: it applies only when the terminal
    /// has at least `min_columns` columns.
    pub fn add_breakpoint(
        &mut self,
        min_columns: i64,
        selector: impl Into<String>,
        style: impl Into<Rc<Style>>,
    ) -> &mut Self {
        self.breakpoints
            .entry(min_columns)
            .or_default()
            .insert(selector.into(), style.into());
        self
    }

    /// Merge another sheet's rules into this one: they override this
    /// sheet's rules for the same selectors, as later CSS sheets win.
    pub fn merge(&mut self, other: &Self) -> &mut Self {
        for (selector, style) in &other.rules {
            self.rules.insert(selector.clone(), Rc::clone(style));
        }

        for (&min_columns, rules) in &other.breakpoints {
            let breakpoint = self.breakpoints.entry(min_columns).or_default();
            for (selector, style) in rules {
                breakpoint.insert(selector.clone(), Rc::clone(style));
            }
        }

        self
    }

    /// Merge another sheet's rules as defaults: they are added only for
    /// selectors this sheet does not define.
    pub fn merge_defaults(&mut self, defaults: &Self) -> &mut Self {
        for (selector, style) in &defaults.rules {
            if !self.rules.contains_key(selector) {
                self.rules.insert(selector.clone(), Rc::clone(style));
            }
        }

        for (&min_columns, rules) in &defaults.breakpoints {
            for (selector, style) in rules {
                let breakpoint = self.breakpoints.entry(min_columns).or_default();
                if !breakpoint.contains_key(selector) {
                    breakpoint.insert(selector.clone(), Rc::clone(style));
                }
            }
        }

        self
    }

    /// `getRules()`.
    #[must_use]
    pub const fn get_rules(&self) -> &IndexMap<String, Rc<Style>> {
        &self.rules
    }

    /// Resolve the style of a widget by merging the rules that apply, at
    /// a terminal of `columns` columns (for the breakpoints).
    #[must_use]
    pub fn resolve(&self, widget: &dyn Widget, columns: Option<i64>) -> Rc<Style> {
        let css_classes = self.get_css_classes(widget);
        let class_hierarchy = widget.base().get_class_hierarchy();
        let state_flags = widget.get_state_flags();

        let mut applicable_styles =
            match_rules(&self.rules, class_hierarchy, &css_classes, &state_flags);

        if let Some(columns) = columns
            && !self.breakpoints.is_empty()
        {
            self.resolve_breakpoints(
                columns,
                &mut applicable_styles,
                class_hierarchy,
                &css_classes,
                &state_flags,
            );
        }

        let mut applicable_styles = self.resolve_extra_styles(widget, applicable_styles);

        if let Some(style) = widget.base().get_style() {
            applicable_styles.push(style);
        }

        self.merge_styles(applicable_styles)
    }

    /// Resolve the style of a widget's sub-element: `FQCN::element`
    /// (parent classes first), `.class::element`, then both with each of
    /// the widget's states.
    #[must_use]
    pub fn resolve_element(&self, widget: &dyn Widget, element: &str) -> Rc<Style> {
        match &self.hooks {
            Some(hooks) => hooks.resolve_element(self, widget, element),
            None => self.default_resolve_element(widget, element),
        }
    }

    /// `StyleSheet::resolveElement()` itself, for a subclass's hook to call
    /// as `parent::resolveElement()`.
    #[must_use]
    pub fn default_resolve_element(&self, widget: &dyn Widget, element: &str) -> Rc<Style> {
        let css_classes = self.get_css_classes(widget);
        let class_hierarchy = widget.base().get_class_hierarchy();
        let mut applicable_styles = Vec::new();
        let mut apply = |selector: String| {
            if let Some(style) = self.rules.get(&selector) {
                applicable_styles.push(Rc::clone(style));
            }
        };

        for class in class_hierarchy {
            apply(format!("{class}::{element}"));
        }

        for class in &css_classes {
            apply(format!(".{class}::{element}"));
        }

        for state in widget.get_state_flags() {
            for class in class_hierarchy {
                apply(format!("{class}::{element}:{state}"));
            }

            for class in &css_classes {
                apply(format!(".{class}::{element}:{state}"));
            }
        }

        self.merge_styles(applicable_styles)
    }

    /// `StyleSheet::mergeStyles()`: later styles override earlier ones for
    /// the properties they set; one style is returned as is.
    #[must_use]
    pub fn default_merge_styles(mut styles: Vec<Rc<Style>>) -> Rc<Style> {
        match styles.len() {
            0 => Rc::new(Style::new()),
            1 => styles.swap_remove(0),
            _ => Rc::new(Style::merge_all(styles.iter().map(|style| &**style))),
        }
    }

    fn merge_styles(&self, styles: Vec<Rc<Style>>) -> Rc<Style> {
        match &self.hooks {
            Some(hooks) => hooks.merge_styles(styles),
            None => Self::default_merge_styles(styles),
        }
    }

    fn get_css_classes(&self, widget: &dyn Widget) -> Vec<String> {
        match &self.hooks {
            Some(hooks) => hooks.get_css_classes(widget),
            None => widget.base().get_style_classes(),
        }
    }

    fn resolve_extra_styles(
        &self,
        widget: &dyn Widget,
        applicable_styles: Vec<Rc<Style>>,
    ) -> Vec<Rc<Style>> {
        match &self.hooks {
            Some(hooks) => hooks.resolve_extra_styles(widget, applicable_styles),
            None => applicable_styles,
        }
    }

    /// The breakpoint rules that apply at `columns`, narrower ones first,
    /// matched as the base rules are.
    fn resolve_breakpoints(
        &self,
        columns: i64,
        applicable_styles: &mut Vec<Rc<Style>>,
        class_hierarchy: &[&str],
        css_classes: &[String],
        state_flags: &[&str],
    ) {
        let mut thresholds: Vec<i64> = self.breakpoints.keys().copied().collect();
        thresholds.sort_unstable();

        for min_columns in thresholds {
            if columns < min_columns {
                continue;
            }

            if let Some(rules) = self.breakpoints.get(&min_columns) {
                applicable_styles.extend(match_rules(
                    rules,
                    class_hierarchy,
                    css_classes,
                    state_flags,
                ));
            }
        }
    }
}

/// The styles of the rules that match: universal, FQCN, CSS class, then
/// the state selectors (standalone, FQCN, CSS class) of each state.
fn match_rules(
    rules: &Rules,
    class_hierarchy: &[&str],
    css_classes: &[String],
    state_flags: &[&str],
) -> Vec<Rc<Style>> {
    let mut styles = Vec::new();
    let mut apply = |selector: &str| {
        if let Some(style) = rules.get(selector) {
            styles.push(Rc::clone(style));
        }
    };

    apply("*");

    for class in class_hierarchy {
        apply(class);
    }

    for class in css_classes {
        apply(&format!(".{class}"));
    }

    for state in state_flags {
        apply(&format!(":{state}"));

        for class in class_hierarchy {
            apply(&format!("{class}:{state}"));
        }

        for class in css_classes {
            apply(&format!(".{class}:{state}"));
        }
    }

    styles
}
