//! `Symfony\Component\Tui\Widget\AbstractWidget`: the base of the widgets,
//! with lifecycle hooks and dirty tracking.
//!
//! A PHP widget is an object that its parent, the focus manager, the
//! listeners and the application all hold. Here a widget is an
//! [`Rc<dyn Widget>`](WidgetRef) whose state sits in cells, so its methods
//! take `&self` as PHP's do, and a listener can change the widget that
//! dispatched to it. Each widget holds an [`AbstractWidget`], upstream's
//! base class: its id, parent, context, style classes, style, listeners
//! and render cache.
//!
//! PHP's subclassing becomes composition: a widget type names its class
//! hierarchy (parent classes first, `AbstractWidget` left out), which the
//! style sheet's FQCN selectors match.
//!
//! Upstream: symfony/tui Widget/AbstractWidget.php
#![expect(
    clippy::disallowed_types,
    reason = "a widget is shared by its parent, the focus manager and the application, as a PHP object"
)]

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use indexmap::IndexMap;
use symfony_event_dispatcher_contracts::EventObject;

use super::{
    ContainerWidget, FocusableInterface, ParentInterface, VerticallyExpandableInterface,
    WidgetContext,
};
use crate::Result;
use crate::event::EventClass;
use crate::render::{LineBufferInterface, RenderContext, SharedLineBuffer};
use crate::style::{DefaultStyleSheet, Style, StyleSheet};

/// A widget as its holders see it: PHP's object reference.
pub type WidgetRef = Rc<dyn Widget>;

/// The lines a widget renders, one per terminal row.
pub type Lines = Vec<Vec<u8>>;

/// A listener of the events `E`, shared so that it can be named again to
/// remove it.
pub type SharedListener<E> = Rc<dyn Fn(&mut E)>;

/// A listener called with any event.
type ErasedListener = Rc<dyn Fn(&mut dyn EventObject)>;

/// A listener of a widget's own events.
#[derive(Clone)]
struct Listener {
    /// The address of the shared listener, which `call` keeps alive.
    identity: usize,
    call: ErasedListener,
}

/// The identity of a shared listener.
fn listener_identity<E>(listener: &SharedListener<E>) -> usize {
    Rc::as_ptr(listener).cast::<()>().addr()
}

/// A widget: an `AbstractWidget` subclass.
///
/// `render()` is upstream's abstract method; the other methods are its
/// overridable hooks and the interfaces a widget may implement.
pub trait Widget: Any {
    /// The base class's state.
    fn base(&self) -> &AbstractWidget;

    /// Render the widget content into terminal lines.
    ///
    /// The returned lines represent the widget's visual content, one
    /// element per terminal row. The Renderer calls this with a context
    /// whose dimensions already exclude chrome (padding, border).
    ///
    /// Lines may contain ANSI escape sequences, must not exceed
    /// `context.get_columns()` in visible width (image protocol sequences
    /// are exempt) and must not contain newlines; empty lines are blank
    /// rows. The Renderer throws a `RenderException` for a line too wide.
    ///
    /// # Errors
    ///
    /// What the widget throws.
    fn render(&self, context: &RenderContext) -> Result<Lines>;

    /// Post-process the widget's finished lines, chrome included.
    ///
    /// The Renderer calls this with the fully rendered box: content,
    /// padding, border and background are already applied. Override it to
    /// rewrite the box as a whole, e.g. to paint a layer under it, dim it
    /// or mask it, something `render()` cannot do because chrome is applied
    /// after it. `None` keeps the lines as they are, without copying them.
    ///
    /// The result is cached with the render, so a widget that animates its
    /// post-processing must call `invalidate()` to produce a new frame. The
    /// width contract of `render()` applies to the returned lines too.
    ///
    /// # Errors
    ///
    /// What the widget throws.
    fn post_render(
        &self,
        _lines: &dyn LineBufferInterface,
        _context: &RenderContext,
    ) -> Result<Option<Lines>> {
        Ok(None)
    }

    /// Lifecycle hook: sync state before rendering.
    ///
    /// Called before the Renderer renders this widget, including when its
    /// own render cache is valid. This is not a per-frame tick: when an
    /// ancestor's cached subtree is reused, this widget is not visited.
    fn before_render(&self) {}

    /// The escape sequence the terminal must process when this widget is
    /// removed from the tree, resetting the associated state; empty when
    /// no cleanup is needed.
    fn collect_terminal_cleanup_sequence(&self) -> Vec<u8> {
        Vec::new()
    }

    /// `onAttach()`.
    fn on_attach(&self, _context: &Rc<WidgetContext>) {}

    /// `onDetach()`.
    fn on_detach(&self) {}

    /// The widget as a `ParentInterface`, if it is one.
    fn as_parent(&self) -> Option<&dyn ParentInterface> {
        None
    }

    /// The widget as a `FocusableInterface`, if it is one.
    fn as_focusable(&self) -> Option<&dyn FocusableInterface> {
        None
    }

    /// The widget as a `VerticallyExpandableInterface`, if it is one.
    fn as_vertically_expandable(&self) -> Option<&dyn VerticallyExpandableInterface> {
        None
    }

    /// The widget as a `ContainerWidget`, if it is one (or extends it).
    fn as_container(&self) -> Option<&ContainerWidget> {
        None
    }
}

/// The type of the self and parent references of a widget not yet
/// shared or without a parent: never built, as such a reference never
/// upgrades.
struct Unbound(AbstractWidget);

impl Widget for Unbound {
    fn base(&self) -> &AbstractWidget {
        &self.0
    }

    fn render(&self, _context: &RenderContext) -> Result<Lines> {
        Ok(Vec::new())
    }
}

fn unbound() -> Weak<dyn Widget> {
    Weak::<Unbound>::new()
}

/// The render cache: the last output of
/// `Renderer::renderWidgetLines()`, keyed
/// on (render revision, columns, rows).
struct RenderCache {
    lines: Option<SharedLineBuffer>,
    revision: i64,
    columns: i64,
    rows: i64,
}

/// `AbstractWidget`: the base class's state, held by every widget.
pub struct AbstractWidget {
    class_hierarchy: &'static [&'static str],
    this: RefCell<Weak<dyn Widget>>,
    render_revision: Cell<i64>,
    id: RefCell<Option<String>>,
    label: RefCell<Option<String>>,
    parent: RefCell<Weak<dyn Widget>>,
    context: RefCell<Option<Rc<WidgetContext>>>,
    internal_style: RefCell<Option<Rc<Style>>>,
    style_classes: RefCell<Vec<String>>,
    listeners: RefCell<IndexMap<&'static str, Vec<Listener>>>,
    render_cache: RefCell<RenderCache>,
}

impl AbstractWidget {
    /// The class name of `AbstractWidget`.
    pub const CLASS: &'static str = "Symfony\\Component\\Tui\\Widget\\AbstractWidget";

    /// The base of a widget of the given class hierarchy: the FQCNs from
    /// the first class below `AbstractWidget` to the widget's own class.
    #[must_use]
    pub fn new(class_hierarchy: &'static [&'static str]) -> Self {
        Self {
            class_hierarchy,
            this: RefCell::new(unbound()),
            render_revision: Cell::new(0),
            id: RefCell::new(None),
            label: RefCell::new(None),
            parent: RefCell::new(unbound()),
            context: RefCell::new(None),
            internal_style: RefCell::new(None),
            style_classes: RefCell::new(Vec::new()),
            listeners: RefCell::new(IndexMap::new()),
            render_cache: RefCell::new(RenderCache {
                lines: None,
                revision: -1,
                columns: -1,
                rows: -1,
            }),
        }
    }

    /// Share a new widget: what `new` returns in PHP. The widget then
    /// knows its own reference, for its parent links and its events.
    pub fn share<W: Widget>(widget: W) -> Rc<W> {
        let widget = Rc::new(widget);
        let this: Rc<dyn Widget> = widget.clone();
        widget.base().this.replace(Rc::downgrade(&this));
        widget
    }

    /// `$widget::class`.
    #[must_use]
    pub fn class(&self) -> &'static str {
        self.class_hierarchy.last().copied().unwrap_or(Self::CLASS)
    }

    /// The class hierarchy, parent classes first, `AbstractWidget` left
    /// out: the classes FQCN selectors match.
    #[must_use]
    pub const fn get_class_hierarchy(&self) -> &'static [&'static str] {
        self.class_hierarchy
    }

    /// The widget this state belongs to, once shared.
    #[must_use]
    pub fn this(&self) -> Option<WidgetRef> {
        self.this.borrow().upgrade()
    }

    /// `setId()`.
    pub fn set_id(&self, id: impl Into<String>) -> &Self {
        self.id.replace(Some(id.into()));
        self
    }

    /// `getId()`.
    #[must_use]
    pub fn get_id(&self) -> Option<String> {
        self.id.borrow().clone()
    }

    /// Set an optional human-readable label for the widget, which parent
    /// widgets read as metadata of children added via templates.
    pub fn set_label(&self, label: impl Into<String>) -> &Self {
        self.label.replace(Some(label.into()));
        self
    }

    /// `getLabel()`.
    #[must_use]
    pub fn get_label(&self) -> Option<String> {
        self.label.borrow().clone()
    }

    /// `getParent()`.
    #[must_use]
    pub fn get_parent(&self) -> Option<WidgetRef> {
        self.parent.borrow().upgrade()
    }

    /// `getContext()`.
    #[must_use]
    pub fn get_context(&self) -> Option<Rc<WidgetContext>> {
        self.context.borrow().clone()
    }

    /// `getStyleClasses()`.
    #[must_use]
    pub fn get_style_classes(&self) -> Vec<String> {
        self.style_classes.borrow().clone()
    }

    /// `setStyleClasses()`.
    pub fn set_style_classes(&self, classes: Vec<String>) {
        if *self.style_classes.borrow() != classes {
            self.style_classes.replace(classes);
            self.invalidate();
        }
    }

    /// `addStyleClass()`.
    pub fn add_style_class(&self, class: impl Into<String>) -> &Self {
        let class = class.into();
        if !self.style_classes.borrow().contains(&class) {
            self.style_classes.borrow_mut().push(class);
            self.invalidate();
        }
        self
    }

    /// `removeStyleClass()`.
    pub fn remove_style_class(&self, class: &str) -> &Self {
        let changed = {
            let mut classes = self.style_classes.borrow_mut();
            let before = classes.len();
            classes.retain(|c| c != class);
            classes.len() != before
        };
        if changed {
            self.invalidate();
        }
        self
    }

    /// `invalidate()`: a new render revision for this widget and its
    /// ancestors, whose render caches it clears.
    pub fn invalidate(&self) {
        self.render_revision.set(self.render_revision.get() + 1);
        self.render_cache.borrow_mut().lines = None;

        if let Some(parent) = self.get_parent() {
            parent.base().invalidate();
        }
    }

    /// `getRenderRevision()`.
    #[must_use]
    pub fn get_render_revision(&self) -> i64 {
        self.render_revision.get()
    }

    /// `setStyle()`.
    pub fn set_style(&self, style: Option<Rc<Style>>) -> &Self {
        let same = match (&*self.internal_style.borrow(), &style) {
            (Some(current), Some(style)) => Rc::ptr_eq(current, style),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.internal_style.replace(style);
            self.invalidate();
        }
        self
    }

    /// `getStyle()`.
    #[must_use]
    pub fn get_style(&self) -> Option<Rc<Style>> {
        self.internal_style.borrow().clone()
    }

    /// Whether this widget has listeners of the given event class.
    #[must_use]
    pub fn has_listeners(&self, event_class: &str) -> bool {
        self.listeners
            .borrow()
            .get(event_class)
            .is_some_and(|listeners| !listeners.is_empty())
    }

    /// Register a listener for an event type on this widget.
    ///
    /// The listener is only called when this widget dispatches the event;
    /// listeners live as long as the widget: taking it out of the tree and
    /// adding it back keeps them. PHP names the event class; here the
    /// listener's argument type does.
    pub fn on<E: EventClass>(&self, listener: impl Fn(&mut E) + 'static) -> &Self {
        let listener: SharedListener<E> = Rc::new(listener);
        self.on_shared(&listener)
    }

    /// `on()` with a listener that [`Self::off_listener()`] can remove.
    pub fn on_shared<E: EventClass>(&self, listener: &SharedListener<E>) -> &Self {
        let identity = listener_identity(listener);
        let listener = Rc::clone(listener);
        self.listeners
            .borrow_mut()
            .entry(E::CLASS)
            .or_default()
            .push(Listener {
                identity,
                call: Rc::new(move |event: &mut dyn EventObject| {
                    if let Some(event) = event.downcast_mut::<E>() {
                        listener(event);
                    }
                }),
            });
        self
    }

    /// `off($eventClass)`: remove every listener of an event type.
    pub fn off<E: EventClass>(&self) -> &Self {
        self.listeners.borrow_mut().shift_remove(E::CLASS);
        self
    }

    /// `off($eventClass, $listener)`: remove every registration of a
    /// listener, compared by identity.
    pub fn off_listener<E: EventClass>(&self, listener: &SharedListener<E>) -> &Self {
        let identity = listener_identity(listener);
        let mut listeners = self.listeners.borrow_mut();
        if let Some(registered) = listeners.get_mut(E::CLASS) {
            registered.retain(|registered| registered.identity != identity);
            if registered.is_empty() {
                listeners.shift_remove(E::CLASS);
            }
        }
        drop(listeners);
        self
    }

    /// Return the cached render output if still valid: the widget has
    /// not been invalidated and the dimensions are the same.
    #[must_use]
    pub fn get_render_cache(&self, columns: i64, rows: i64) -> Option<SharedLineBuffer> {
        let cache = self.render_cache.borrow();
        if cache.revision == self.get_render_revision()
            && cache.columns == columns
            && cache.rows == rows
        {
            return cache.lines.clone();
        }

        None
    }

    /// Store the render output for future cache lookups.
    pub fn set_render_cache(&self, lines: SharedLineBuffer, columns: i64, rows: i64) {
        let revision = self.get_render_revision();
        self.render_cache.replace(RenderCache {
            lines: Some(lines),
            revision,
            columns,
            rows,
        });
    }

    /// Clear the render cache without changing the render revision.
    pub fn clear_render_cache(&self) {
        self.render_cache.borrow_mut().lines = None;
    }

    /// `setParent()` (internal upstream).
    pub fn set_parent(&self, parent: Option<&WidgetRef>) {
        self.parent
            .replace(parent.map_or_else(unbound, Rc::downgrade));
        self.invalidate();
    }

    /// `attachChild()`: make a widget a child of this one, so it takes part
    /// in the render tree.
    ///
    /// Call it from a widget that owns other widgets, once the child is
    /// stored. It is safe to call before this widget is attached itself:
    /// the child joins the context along with its parent.
    pub fn attach_child(&self, child: &WidgetRef) {
        let this = self.this();
        child.base().set_parent(this.as_ref());
        if let (Some(context), Some(this)) = (self.get_context(), this) {
            context.attach_child(&this, child);
        }
    }

    /// `detachChild()`: release a widget previously passed to
    /// [`Self::attach_child()`].
    pub fn detach_child(&self, child: &WidgetRef) {
        child.base().set_parent(None);
        if let Some(context) = self.get_context() {
            context.detach_child(child);
        }
    }

    /// `attach()` (internal upstream): the parent and context, without
    /// the hooks, which `attach()` runs.
    fn attach_state(&self, parent: Option<&WidgetRef>, context: &Rc<WidgetContext>) {
        self.parent
            .replace(parent.map_or_else(unbound, Rc::downgrade));
        self.context.replace(Some(Rc::clone(context)));
    }

    /// `dispatch()`: the widget's own listeners, then the application's
    /// event dispatcher, which requests a render.
    pub fn dispatch(&self, event: &mut dyn EventObject) {
        let listeners = self
            .listeners
            .borrow()
            .get(event.class())
            .cloned()
            .unwrap_or_default();
        for listener in listeners {
            (listener.call)(event);
        }

        if let Some(context) = self.get_context() {
            context.dispatch(event);
        }
    }
}

impl dyn Widget {
    /// `getStateFlags()`: `root` without a parent, `focus` when focused.
    #[must_use]
    pub fn get_state_flags(&self) -> Vec<&'static str> {
        let mut flags = Vec::new();

        if self.base().get_parent().is_none() {
            flags.push("root");
        }

        if self
            .as_focusable()
            .is_some_and(FocusableInterface::is_focused)
        {
            flags.push("focus");
        }

        flags
    }

    /// Find a descendant widget by id, depth first, this widget included.
    #[must_use]
    pub fn find_by_id(&self, id: &str) -> Option<WidgetRef> {
        if self.base().get_id().as_deref() == Some(id) {
            return self.base().this();
        }

        let children = self.as_parent().map(ParentInterface::all)?;
        children.iter().find_map(|child| child.find_by_id(id))
    }

    /// `attach()` (internal upstream).
    pub fn attach(&self, parent: Option<&WidgetRef>, context: &Rc<WidgetContext>) {
        self.base().attach_state(parent, context);

        if self.as_parent().is_some() {
            // detach() unlinked the descendants from their parents, so their
            // changes since then did not invalidate this widget
            let revision = &self.base().render_revision;
            revision.set(revision.get() + 1);
        }

        if self.as_focusable().is_some()
            && let Some(this) = self.base().this()
        {
            context.get_focus_manager().add(&this);
        }

        self.on_attach(context);
    }

    /// `detach()` (internal upstream).
    pub fn detach(&self) {
        let base = self.base();
        if let Some(context) = base.get_context()
            && self.as_focusable().is_some()
            && let Some(this) = base.this()
        {
            context.get_focus_manager().remove(&this);
        }

        // The listeners stay: they live on this widget and are dispatched
        // from it, so the callbacks registered on a widget its holder adds
        // back still work. Releasing one is the holder's call, through off().
        self.on_detach();
        base.parent.replace(unbound());
        base.context.replace(None);
    }

    /// Resolve a sub-element style from the style sheet: `FQCN::element`,
    /// `.class::element`, then the same with the widget's state flags.
    #[must_use]
    pub fn resolve_element(&self, element: &str) -> Rc<Style> {
        match self.base().get_context() {
            Some(context) => context.resolve_element(self, element),
            None => DEFAULT_STYLE_SHEET.with(|sheet| sheet.resolve_element(self, element)),
        }
    }

    /// Apply a sub-element style to text: `resolveElement($element)
    /// ->apply($text)`, nothing for an empty text.
    #[must_use]
    pub fn apply_element(&self, element: &str, text: &[u8]) -> Vec<u8> {
        if text.is_empty() {
            return Vec::new();
        }

        self.resolve_element(element).apply(text)
    }

    /// Whether `self` and `other` are the same widget (`===`).
    #[must_use]
    pub fn is(&self, other: &dyn Widget) -> bool {
        std::ptr::addr_eq(self, other)
    }
}

thread_local! {
    /// `AbstractWidget::$defaultStyleSheet`: the style sheet of widgets
    /// outside a TUI.
    static DEFAULT_STYLE_SHEET: StyleSheet = DefaultStyleSheet::create();
}

/// Whether two widget references name the same widget (`===`).
#[must_use]
pub fn same_widget(a: &WidgetRef, b: &WidgetRef) -> bool {
    std::ptr::addr_eq(Rc::as_ptr(a), Rc::as_ptr(b))
}

/// The widget as its concrete type, if it is one.
#[must_use]
pub fn downcast<W: Widget>(widget: &WidgetRef) -> Option<Rc<W>> {
    let widget: WidgetRef = Rc::clone(widget);
    let any: Rc<dyn Any> = widget;
    any.downcast().ok()
}
