//! `Symfony\Component\Tui\Widget\CollapsibleWidget`: a collapsible panel
//! with a summary header and expandable content.
//!
//! It mirrors the HTML `<details>`/`<summary>` pattern: the summary is
//! always visible; the content is shown only when expanded. Listen to the
//! `ExpandEvent` and the `CollapseEvent` with [`AbstractWidget::on()`].
//!
//! Default keybindings: Enter/Space to toggle, Right to expand, Left to
//! collapse. The header parts are styleable via the style sheet, with an
//! optional `:focus` state: `::symbol`, `::summary` and `::description`.
//!
//! Upstream: symfony/tui Widget/CollapsibleWidget.php
#![expect(
    clippy::disallowed_types,
    reason = "a widget is shared by its parent, the focus manager and the application, as a PHP object"
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::focusable_interface::forward_focusable;
use super::keybindings_trait::{KeybindingLabels, bindings};
use super::{
    AbstractWidget, FocusableInterface, FocusableTrait, KeybindingsTrait, Lines, ParentInterface,
    Widget, WidgetRef, same_widget,
};
use crate::Result;
use crate::ansi::AnsiUtils;
use crate::event::{CollapseEvent, ExpandEvent};
use crate::input::{Bindings, key};
use crate::php::to_single_line;
use crate::render::RenderContext;

/// The optional arguments of `new CollapsibleWidget(...)`.
#[derive(Debug, Clone)]
pub struct CollapsibleOptions {
    /// `$expanded`.
    pub expanded: bool,
    /// `$description`: right-aligned in the header.
    pub description: Option<Vec<u8>>,
    /// `$collapsedSymbol`.
    pub collapsed_symbol: Vec<u8>,
    /// `$expandedSymbol`.
    pub expanded_symbol: Vec<u8>,
}

impl Default for CollapsibleOptions {
    fn default() -> Self {
        Self {
            expanded: false,
            description: None,
            collapsed_symbol: "▶".into(),
            expanded_symbol: "▼".into(),
        }
    }
}

/// `CollapsibleWidget`.
pub struct CollapsibleWidget {
    base: AbstractWidget,
    focusable: FocusableTrait,
    keybindings: KeybindingsTrait,
    summary: RefCell<Vec<u8>>,
    content: RefCell<WidgetRef>,
    expanded: Cell<bool>,
    description: RefCell<Option<Vec<u8>>>,
    collapsed_symbol: Vec<u8>,
    expanded_symbol: Vec<u8>,
}

impl CollapsibleWidget {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Tui\\Widget\\CollapsibleWidget";

    /// `new CollapsibleWidget($summary, $content)`: collapsed.
    #[must_use]
    pub fn new(summary: impl Into<Vec<u8>>, content: WidgetRef) -> Rc<Self> {
        Self::with(summary, content, CollapsibleOptions::default())
    }

    /// `new CollapsibleWidget($summary, $content, $expanded, $description,
    /// $collapsedSymbol, $expandedSymbol)`.
    #[must_use]
    pub fn with(
        summary: impl Into<Vec<u8>>,
        content: WidgetRef,
        options: CollapsibleOptions,
    ) -> Rc<Self> {
        let widget = AbstractWidget::share(Self {
            base: AbstractWidget::new(&[Self::CLASS]),
            focusable: FocusableTrait::default(),
            keybindings: KeybindingsTrait::default(),
            summary: RefCell::new(summary.into()),
            content: RefCell::new(content),
            expanded: Cell::new(options.expanded),
            description: RefCell::new(options.description),
            collapsed_symbol: options.collapsed_symbol,
            expanded_symbol: options.expanded_symbol,
        });
        if options.expanded {
            widget.base.attach_child(&widget.get_content());
        }

        widget
    }

    /// `getSummary()`.
    #[must_use]
    pub fn get_summary(&self) -> Vec<u8> {
        self.summary.borrow().clone()
    }

    /// `setSummary()`.
    pub fn set_summary(&self, summary: impl Into<Vec<u8>>) -> &Self {
        let summary = summary.into();
        if *self.summary.borrow() != summary {
            self.summary.replace(summary);
            self.base.invalidate();
        }
        self
    }

    /// `getDescription()`.
    #[must_use]
    pub fn get_description(&self) -> Option<Vec<u8>> {
        self.description.borrow().clone()
    }

    /// `setDescription()`.
    pub fn set_description(&self, description: Option<Vec<u8>>) -> &Self {
        if *self.description.borrow() != description {
            self.description.replace(description);
            self.base.invalidate();
        }
        self
    }

    /// `getContent()`.
    #[must_use]
    pub fn get_content(&self) -> WidgetRef {
        Rc::clone(&self.content.borrow())
    }

    /// Replace the content widget. When expanded, the old content leaves
    /// the widget tree and the new one takes its place.
    pub fn set_content(&self, content: &WidgetRef) -> &Self {
        let previous = self.get_content();
        if same_widget(content, &previous) {
            return self;
        }

        if self.expanded.get() {
            self.base.detach_child(&previous);
        }
        self.content.replace(Rc::clone(content));
        if self.expanded.get() {
            self.base.attach_child(content);
        }
        self.base.invalidate();

        self
    }

    /// `isExpanded()`.
    #[must_use]
    pub fn is_expanded(&self) -> bool {
        self.expanded.get()
    }

    /// `toggle()`: an `ExpandEvent` or a `CollapseEvent` is dispatched.
    pub fn toggle(&self) {
        let expanded = !self.expanded.get();
        self.expanded.set(expanded);
        let content = self.get_content();
        if expanded {
            self.base.attach_child(&content);
        } else {
            self.base.detach_child(&content);
        }
        if let Some(this) = self.base.this() {
            if expanded {
                self.base.dispatch(&mut ExpandEvent::new(this));
            } else {
                self.base.dispatch(&mut CollapseEvent::new(this));
            }
        }
        self.base.invalidate();
    }

    /// `expand()`.
    pub fn expand(&self) {
        if !self.expanded.get() {
            self.toggle();
        }
    }

    /// `collapse()`.
    pub fn collapse(&self) {
        if self.expanded.get() {
            self.toggle();
        }
    }

    /// `all()`: the content when expanded.
    #[must_use]
    pub fn all(&self) -> Vec<WidgetRef> {
        if self.expanded.get() {
            vec![self.get_content()]
        } else {
            Vec::new()
        }
    }

    /// `handleInput()`.
    pub fn handle_input(&self, data: &[u8]) {
        if self.keybindings.input_handled(data) {
            return;
        }

        let kb = self.get_keybindings();
        if kb.matches(data, "expand") {
            self.expand();
        } else if kb.matches(data, "collapse") {
            self.collapse();
        } else if kb.matches(data, "toggle") {
            self.toggle();
        }
    }

    /// `getDefaultKeybindings()`.
    #[must_use]
    pub fn get_default_keybindings() -> Bindings {
        bindings(&[
            ("toggle", &[key::ENTER, key::SPACE]),
            ("expand", &[key::RIGHT]),
            ("collapse", &[key::LEFT]),
        ])
    }

    /// `getKeybindingLabels()`.
    #[must_use]
    pub fn get_keybinding_labels(&self) -> KeybindingLabels {
        self.keybindings.get_keybinding_labels().unwrap_or_default()
    }

    fn this(&self) -> &dyn Widget {
        self
    }
}

forward_focusable!(CollapsibleWidget);

impl Widget for CollapsibleWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, context: &RenderContext) -> Result<Lines> {
        let columns = context.get_columns();
        let symbol = if self.expanded.get() {
            &self.expanded_symbol
        } else {
            &self.collapsed_symbol
        };
        let mut header = self.this().apply_element("symbol", symbol);
        header.push(b' ');
        header.extend(
            self.this()
                .apply_element("summary", &to_single_line(&self.summary.borrow())),
        );
        let description = self.description.borrow().as_ref().map(|description| {
            self.this()
                .apply_element("description", &to_single_line(description))
        });

        let mut lines = Vec::new();
        let width =
            |bytes: &[u8]| i64::try_from(AnsiUtils::visible_width(bytes)).unwrap_or(i64::MAX);
        let spacing = description
            .as_ref()
            .map(|description| columns - width(&header) - width(description))
            .and_then(|spacing| usize::try_from(spacing).ok())
            .filter(|&spacing| spacing >= 1);

        if let (Some(description), Some(spacing)) = (&description, spacing) {
            header.extend(std::iter::repeat_n(b' ', spacing));
            header.extend_from_slice(description);
            lines.push(header);
        } else {
            lines.push(AnsiUtils::truncate_to_width(
                &header, columns, b"...", false,
            ));
            if let Some(description) = &description {
                let mut line = vec![b' '; AnsiUtils::visible_width(symbol) + 1];
                line.extend_from_slice(description);
                lines.push(AnsiUtils::truncate_to_width(&line, columns, b"...", false));
            }
        }

        if self.expanded.get()
            && let Some(widget_context) = self.base.get_context()
        {
            let header_rows = i64::try_from(lines.len()).unwrap_or(i64::MAX);
            let content_context = context.with_rows((context.get_rows() - header_rows).max(0));
            lines.extend(widget_context.render_widget(&self.get_content(), &content_context)?);
        }

        Ok(lines)
    }

    fn as_parent(&self) -> Option<&dyn ParentInterface> {
        Some(self)
    }

    fn as_focusable(&self) -> Option<&dyn FocusableInterface> {
        Some(self)
    }
}

impl ParentInterface for CollapsibleWidget {
    fn all(&self) -> Vec<WidgetRef> {
        Self::all(self)
    }
}
