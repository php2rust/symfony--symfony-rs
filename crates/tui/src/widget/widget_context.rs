//! `Symfony\Component\Tui\Widget\WidgetContext`: what an attached widget
//! reaches of its TUI: keybindings, render requests, events, styles, the
//! terminal size, scheduled ticks, its children's attachment and the
//! focus.
//!
//! Upstream: symfony/tui Widget/WidgetContext.php
#![expect(
    clippy::disallowed_types,
    reason = "the context is shared by every attached widget, as a PHP object"
)]

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use indexmap::IndexMap;
use symfony_event_dispatcher_contracts::EventObject;

use super::{Lines, Widget, WidgetRef, WidgetTree};
use crate::Result;
use crate::event::EventDispatcher;
use crate::focus::FocusManager;
use crate::input::Keybindings;
use crate::render::{RenderContext, RenderRequestorInterface, Renderer, WidgetRendererInterface};
use crate::style::Style;
use crate::terminal::TerminalInterface;
use crate::tui::Tui;

/// `WidgetContext`.
pub struct WidgetContext {
    tui: Weak<Tui>,
    keybindings: Rc<Keybindings>,
    terminal: Rc<RefCell<dyn TerminalInterface>>,
    focus_manager: Rc<FocusManager>,
    renderer: Rc<Renderer>,
    widget_tree: Weak<WidgetTree>,
    event_dispatcher: Rc<EventDispatcher>,
    tick_ids: RefCell<IndexMap<String, String>>,
}

impl WidgetContext {
    /// `new WidgetContext(...)`.
    #[must_use]
    pub fn new(
        tui: Weak<Tui>,
        keybindings: Rc<Keybindings>,
        terminal: Rc<RefCell<dyn TerminalInterface>>,
        focus_manager: Rc<FocusManager>,
        renderer: Rc<Renderer>,
        widget_tree: Weak<WidgetTree>,
        event_dispatcher: Rc<EventDispatcher>,
    ) -> Self {
        Self {
            tui,
            keybindings,
            terminal,
            focus_manager,
            renderer,
            widget_tree,
            event_dispatcher,
            tick_ids: RefCell::new(IndexMap::new()),
        }
    }

    /// `keybindings()`.
    #[must_use]
    pub fn keybindings(&self) -> Rc<Keybindings> {
        Rc::clone(&self.keybindings)
    }

    /// Stop the TUI.
    pub fn stop(&self) {
        if let Some(tui) = self.tui.upgrade() {
            tui.stop();
        }
    }

    /// Request a render; `force` repaints everything.
    pub fn request_render(&self, force: bool) {
        if let Some(tui) = self.tui.upgrade() {
            tui.request_render(force);
        }
    }

    /// Dispatch an event on the application's dispatcher and request a
    /// render, since listeners typically change the UI.
    pub fn dispatch(&self, event: &mut dyn EventObject) {
        self.event_dispatcher.dispatch(event);
        self.request_render(false);
    }

    /// `getEventDispatcher()`.
    #[must_use]
    pub fn get_event_dispatcher(&self) -> Rc<EventDispatcher> {
        Rc::clone(&self.event_dispatcher)
    }

    /// The style of a widget's sub-element, from the TUI's style sheet.
    #[must_use]
    pub fn resolve_element(&self, widget: &dyn Widget, element: &str) -> Rc<Style> {
        self.renderer
            .get_style_sheet()
            .resolve_element(widget, element)
    }

    /// `getTerminalColumns()`.
    #[must_use]
    pub fn get_terminal_columns(&self) -> i64 {
        self.terminal.borrow().get_columns()
    }

    /// `getTerminalRows()`.
    #[must_use]
    pub fn get_terminal_rows(&self) -> i64 {
        self.terminal.borrow().get_rows()
    }

    /// Render a widget with the TUI's renderer: for widgets that render
    /// other widgets inside their own content.
    ///
    /// # Errors
    ///
    /// What the render throws.
    pub fn render_widget(&self, widget: &WidgetRef, context: &RenderContext) -> Result<Lines> {
        Ok(self
            .renderer
            .render_widget_lines(widget, context)?
            .to_array())
    }

    /// Schedule a callback every `interval_seconds`, on the TUI's ticks;
    /// the id cancels it.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an interval that is not positive.
    pub fn schedule_tick(
        &self,
        callback: impl FnMut() + 'static,
        interval_seconds: f64,
    ) -> Result<String> {
        let Some(tui) = self.tui.upgrade() else {
            return Ok(String::new());
        };
        let id = tui.schedule_interval(callback, interval_seconds)?;
        self.tick_ids.borrow_mut().insert(id.clone(), id.clone());

        Ok(id)
    }

    /// Cancel a tick this context scheduled.
    pub fn cancel_tick(&self, id: &str) {
        if self.tick_ids.borrow_mut().shift_remove(id).is_none() {
            return;
        }

        if let Some(tui) = self.tui.upgrade() {
            tui.cancel_interval(id);
        }
    }

    /// Attach a child added to an attached parent.
    pub fn attach_child(&self, parent: &WidgetRef, child: &WidgetRef) {
        if let Some(tree) = self.widget_tree.upgrade() {
            tree.attach(child, Some(parent));
        }
    }

    /// Detach a child removed from an attached parent.
    pub fn detach_child(&self, child: &WidgetRef) {
        if let Some(tree) = self.widget_tree.upgrade() {
            tree.detach(child);
        }
        self.renderer.remove_widget_rect(child);
    }

    /// `getFocusManager()`.
    #[must_use]
    pub fn get_focus_manager(&self) -> Rc<FocusManager> {
        Rc::clone(&self.focus_manager)
    }

    /// The TUI as what widgets request renders from.
    #[must_use]
    pub fn render_requestor(&self) -> Option<Rc<dyn RenderRequestorInterface>> {
        self.tui
            .upgrade()
            .map(|tui| tui as Rc<dyn RenderRequestorInterface>)
    }
}
