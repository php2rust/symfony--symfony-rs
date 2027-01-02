//! `Symfony\Component\Tui\Widget\WidgetTree`: attaches the widgets of a
//! TUI to its context, from the root down, and detaches them.
//!
//! Upstream: symfony/tui Widget/WidgetTree.php
#![expect(
    clippy::disallowed_types,
    reason = "the tree shares its context and terminal with the TUI, as PHP objects"
)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use super::{ParentInterface, Widget, WidgetContext, WidgetRef, same_widget};
use crate::event::EventDispatcher;
use crate::focus::FocusManager;
use crate::input::Keybindings;
use crate::render::Renderer;
use crate::terminal::TerminalInterface;
use crate::tui::Tui;

/// `WidgetTree`.
pub struct WidgetTree {
    context: Rc<WidgetContext>,
    terminal: Rc<RefCell<dyn TerminalInterface>>,
    root: RefCell<Option<WidgetRef>>,
    styles_revision: Cell<u64>,
    /// `$detached`, a `\WeakMap`: the styles revision each widget was last
    /// attached with, by the widget's address, which the weak reference
    /// keeps from being reused.
    detached: RefCell<DetachedWidgets>,
}

/// The styles revision of the detached widgets, by their address.
type DetachedWidgets = HashMap<usize, (Weak<dyn Widget>, u64)>;

/// A widget's address: the key of the detached widgets.
fn key(widget: &WidgetRef) -> usize {
    Rc::as_ptr(widget).cast::<()>().addr()
}

impl WidgetTree {
    /// `new WidgetTree(...)`, shared, as its context holds it.
    #[must_use]
    pub fn new(
        tui: Weak<Tui>,
        keybindings: Rc<Keybindings>,
        focus_manager: Rc<FocusManager>,
        renderer: Rc<Renderer>,
        terminal: Rc<RefCell<dyn TerminalInterface>>,
        event_dispatcher: Rc<EventDispatcher>,
    ) -> Rc<Self> {
        Rc::new_cyclic(|tree| Self {
            context: Rc::new(WidgetContext::new(
                tui,
                keybindings,
                Rc::clone(&terminal),
                focus_manager,
                renderer,
                Weak::clone(tree),
                event_dispatcher,
            )),
            terminal,
            root: RefCell::new(None),
            styles_revision: Cell::new(0),
            detached: RefCell::new(HashMap::new()),
        })
    }

    /// Set the root widget: the previous one is detached, the new one
    /// attached.
    pub fn set_root(&self, root: &WidgetRef) {
        let previous = self.root.borrow().clone();
        if previous
            .as_ref()
            .is_some_and(|previous| same_widget(previous, root))
        {
            return;
        }

        if let Some(previous) = previous {
            self.detach(&previous);
        }

        self.root.replace(Some(Rc::clone(root)));
        self.attach(root, None);
    }

    /// Attach a widget and its descendants.
    pub fn attach(&self, widget: &WidgetRef, parent: Option<&WidgetRef>) {
        let attached_with = self
            .detached
            .borrow()
            .get(&key(widget))
            .map(|&(_, revision)| revision);
        if attached_with != Some(self.styles_revision.get()) {
            // The styles have changed since the widget was taken out of the tree
            widget.base().clear_render_cache();
        }

        widget.attach(parent, &self.context);

        if let Some(children) = widget.as_parent().map(ParentInterface::all) {
            for child in &children {
                self.attach(child, Some(widget));
            }
        }
    }

    /// Detach a widget and its descendants, writing the escape sequence
    /// that frees what they hold in the terminal.
    pub fn detach(&self, widget: &WidgetRef) {
        if let Some(children) = widget.as_parent().map(ParentInterface::all) {
            for child in &children {
                self.detach(child);
            }
        }

        let cleanup = widget.collect_terminal_cleanup_sequence();
        widget.detach();
        {
            let mut detached = self.detached.borrow_mut();
            if detached.len() == detached.capacity() {
                detached.retain(|_, (widget, _)| widget.strong_count() > 0);
            }
            detached.insert(
                key(widget),
                (Rc::downgrade(widget), self.styles_revision.get()),
            );
        }

        if !cleanup.is_empty() {
            self.terminal.borrow_mut().write(&cleanup);
        }
    }

    /// Drop the render cache of all the widgets, as they do not track the
    /// changes of the style sheet.
    pub fn refresh_styles(&self) {
        self.styles_revision.set(self.styles_revision.get() + 1);

        let root = self.root.borrow().clone();
        if let Some(root) = root {
            clear_render_cache(&root);
        }
    }

    /// The context the tree attaches widgets to.
    #[must_use]
    pub fn get_context(&self) -> Rc<WidgetContext> {
        Rc::clone(&self.context)
    }
}

fn clear_render_cache(widget: &WidgetRef) {
    widget.base().clear_render_cache();

    for child in widget.as_parent().map_or_default(ParentInterface::all) {
        clear_render_cache(&child);
    }
}
