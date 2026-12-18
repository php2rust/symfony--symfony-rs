//! `Symfony\Component\Tui\Widget\WidgetTree`: attaches the widgets of a
//! TUI to its context, from the root down, and detaches them.
//!
//! Upstream: symfony/tui Widget/WidgetTree.php
#![expect(
    clippy::disallowed_types,
    reason = "the tree shares its context and terminal with the TUI, as PHP objects"
)]

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::{ParentInterface, WidgetContext, WidgetRef, same_widget};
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

        if !cleanup.is_empty() {
            self.terminal.borrow_mut().write(&cleanup);
        }
    }

    /// The context the tree attaches widgets to.
    #[must_use]
    pub fn get_context(&self) -> Rc<WidgetContext> {
        Rc::clone(&self.context)
    }
}
