//! `Symfony\Component\Tui\Widget\ContainerWidget`: a widget that lays out
//! its children, vertically or horizontally, with the Renderer's layout
//! engine.
//!
//! Upstream: symfony/tui Widget/ContainerWidget.php
#![expect(
    clippy::disallowed_types,
    reason = "a container holds its children, which the tree and the application also hold"
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::{
    AbstractWidget, Lines, ParentInterface, VerticallyExpandableInterface, Widget,
    WidgetContainerInterface, WidgetRef, same_widget,
};
use crate::render::RenderContext;
use crate::{Exception, Result};

/// `ContainerWidget`.
pub struct ContainerWidget {
    base: AbstractWidget,
    children: RefCell<Vec<WidgetRef>>,
    vertically_expanded: Cell<bool>,
    is_vertically_expanded_cache: Cell<Option<bool>>,
    is_vertically_expanded_revision: Cell<i64>,
}

impl ContainerWidget {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Tui\\Widget\\ContainerWidget";

    /// `new ContainerWidget()`.
    #[must_use]
    pub fn new() -> Rc<Self> {
        AbstractWidget::share(Self::with_hierarchy(&[Self::CLASS]))
    }

    /// The container part of a widget whose class extends
    /// `ContainerWidget`: `class_hierarchy` starts with `ContainerWidget`.
    #[must_use]
    pub fn with_hierarchy(class_hierarchy: &'static [&'static str]) -> Self {
        Self {
            base: AbstractWidget::new(class_hierarchy),
            children: RefCell::new(Vec::new()),
            vertically_expanded: Cell::new(false),
            is_vertically_expanded_cache: Cell::new(None),
            is_vertically_expanded_revision: Cell::new(-1),
        }
    }

    /// Add a child; in an attached container, the child is attached.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the container keeps the widget, as PHP's add()"
    )]
    pub fn add(&self, widget: WidgetRef) -> &Self {
        let this = self.base.this();
        widget.base().set_parent(this.as_ref());
        self.children.borrow_mut().push(Rc::clone(&widget));
        self.base.invalidate();

        if let (Some(context), Some(this)) = (self.base.get_context(), this) {
            context.attach_child(&this, &widget);
        }

        self
    }

    /// Remove a child; in an attached container, the child is detached.
    pub fn remove(&self, widget: &WidgetRef) -> &Self {
        let index = self
            .children
            .borrow()
            .iter()
            .position(|child| same_widget(child, widget));
        if let Some(index) = index {
            let child = Rc::clone(&self.children.borrow()[index]);
            child.base().set_parent(None);
            if let Some(context) = self.base.get_context() {
                context.detach_child(&child);
            }
            self.children.borrow_mut().remove(index);
            self.base.invalidate();
        }

        self
    }

    /// Remove every child.
    pub fn clear(&self) -> &Self {
        let children = self.children.borrow().clone();
        for child in &children {
            child.base().set_parent(None);
            if let Some(context) = self.base.get_context() {
                context.detach_child(child);
            }
        }

        if !children.is_empty() {
            self.children.borrow_mut().clear();
            self.base.invalidate();
        }

        self
    }

    /// `all()`.
    #[must_use]
    pub fn all(&self) -> Vec<WidgetRef> {
        self.children.borrow().clone()
    }

    /// `expandVertically()`.
    pub fn expand_vertically(&self, expand: bool) -> &Self {
        if self.vertically_expanded.get() != expand {
            self.vertically_expanded.set(expand);
            self.base.invalidate();
        }
        self
    }

    /// `isVerticallyExpanded()`: expanded itself, or a child is; cached
    /// per render revision.
    #[must_use]
    pub fn is_vertically_expanded(&self) -> bool {
        let revision = self.base.get_render_revision();
        if self.is_vertically_expanded_revision.get() == revision
            && let Some(cached) = self.is_vertically_expanded_cache.get()
        {
            return cached;
        }
        self.is_vertically_expanded_revision.set(revision);

        let expanded = self.vertically_expanded.get()
            || self.all().iter().any(|child| {
                child
                    .as_vertically_expandable()
                    .is_some_and(VerticallyExpandableInterface::is_vertically_expanded)
            });
        self.is_vertically_expanded_cache.set(Some(expanded));

        expanded
    }
}

impl Widget for ContainerWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        Err(Exception::Logic(format!(
            "\"{}\" rendering is handled by the Renderer via \"renderContainer()\"; this method should never be called directly.",
            self.base.class()
        )))
    }

    fn as_parent(&self) -> Option<&dyn ParentInterface> {
        Some(self)
    }

    fn as_vertically_expandable(&self) -> Option<&dyn VerticallyExpandableInterface> {
        Some(self)
    }

    fn as_container(&self) -> Option<&ContainerWidget> {
        Some(self)
    }
}

impl ParentInterface for ContainerWidget {
    fn all(&self) -> Vec<WidgetRef> {
        Self::all(self)
    }
}

impl WidgetContainerInterface for ContainerWidget {
    fn add(&self, widget: WidgetRef) {
        Self::add(self, widget);
    }

    fn remove(&self, widget: &WidgetRef) {
        Self::remove(self, widget);
    }

    fn clear(&self) {
        Self::clear(self);
    }
}

impl VerticallyExpandableInterface for ContainerWidget {
    fn expand_vertically(&self, expand: bool) {
        Self::expand_vertically(self, expand);
    }

    fn is_vertically_expanded(&self) -> bool {
        Self::is_vertically_expanded(self)
    }
}
