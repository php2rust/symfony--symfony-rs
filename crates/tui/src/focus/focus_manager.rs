//! `Symfony\Component\Tui\Focus\FocusManager`: which widget has the
//! focus, and the navigation between the focusable widgets.
//!
//! Upstream: symfony/tui Focus/FocusManager.php
#![expect(
    clippy::disallowed_types,
    reason = "the focus manager holds widgets that the tree and the application also hold, as PHP objects"
)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use crate::event::{EventClass, EventDispatcher, FocusEvent};
use crate::input::{Bindings, Keybindings, key};
use crate::render::{RenderRequestorInterface, WidgetRendererInterface};
use crate::widget::{ParentInterface, WidgetRef, same_widget};

/// `FocusManager`.
pub struct FocusManager {
    render_requestor: Weak<dyn RenderRequestorInterface>,
    focused: RefCell<Option<WidgetRef>>,
    /// Whether the focus was asked for with `set_focus()`, until the widget
    /// is shown by a frame.
    explicit: Cell<bool>,
    focusables: RefCell<Vec<WidgetRef>>,
    keybindings: Keybindings,
    event_dispatcher: Option<Rc<EventDispatcher>>,
    renderer: Option<Rc<dyn WidgetRendererInterface>>,
}

impl FocusManager {
    /// `new FocusManager($renderRequestor, $keybindings, $eventDispatcher,
    /// $renderer)`:
    /// the focus keys are F6 and Shift+F6 unless the keybindings name
    /// `focus_next` and `focus_previous`; the key parser is theirs.
    #[must_use]
    pub fn new(
        render_requestor: Weak<dyn RenderRequestorInterface>,
        keybindings: Option<&Keybindings>,
        event_dispatcher: Option<Rc<EventDispatcher>>,
        renderer: Option<Rc<dyn WidgetRendererInterface>>,
    ) -> Self {
        let mut bindings = Bindings::new();
        bindings.insert("focus_next".to_owned(), vec![key::F6.to_owned()]);
        bindings.insert("focus_previous".to_owned(), vec!["shift+f6".to_owned()]);
        if let Some(keybindings) = keybindings {
            for (action, keys) in keybindings.all() {
                bindings.insert(action.clone(), keys.clone());
            }
        }

        Self {
            render_requestor,
            focused: RefCell::new(None),
            explicit: Cell::new(false),
            focusables: RefCell::new(Vec::new()),
            keybindings: Keybindings::validated(
                bindings,
                keybindings.map(|keybindings| keybindings.get_parser().clone()),
            ),
            event_dispatcher,
            renderer,
        }
    }

    /// `setFocus()`: the previous widget loses the focus, the new one gets
    /// it, a `FocusEvent` is dispatched and a render requested.
    ///
    /// A widget hidden by its style can be focused this way. Once shown, it
    /// loses the focus like any other when it is hidden again.
    pub fn set_focus(&self, widget: Option<&WidgetRef>) {
        self.change_focus(widget, true);
    }

    /// Move the focus on when the focused widget is hidden by its style and
    /// another one is visible; whether the focus changed (internal
    /// upstream).
    ///
    /// Called once per frame, as styles are only settled when rendering:
    /// widgets are focused when added, often before their classes or style
    /// sheet are set.
    pub fn refresh_focus(&self) -> bool {
        let focused = self.get_focus();
        if !focused.is_some_and(|focused| self.is_hidden(&focused, &mut HashMap::new())) {
            self.explicit.set(false);

            return false;
        }

        // With nothing else to focus, the widget still gets the keys, like
        // the ones to cancel
        if self.explicit.get() {
            return false;
        }
        let Some(next) = self.find_visible(self.focused_index().unwrap_or(0), 1) else {
            return false;
        };

        self.change_focus(Some(&next), false);

        true
    }

    /// Focus the first visible widget that can be among a widget and its
    /// descendants; whether there is one (internal upstream).
    pub fn focus_within(&self, widget: &WidgetRef) -> bool {
        if self.is_hidden(widget, &mut HashMap::new()) {
            return false;
        }

        if widget.as_focusable().is_some() {
            self.change_focus(Some(widget), false);

            return true;
        }

        widget
            .as_parent()
            .map_or_default(ParentInterface::all)
            .iter()
            .any(|child| self.focus_within(child))
    }

    /// `getFocus()`.
    #[must_use]
    pub fn get_focus(&self) -> Option<WidgetRef> {
        self.focused.borrow().clone()
    }

    /// Add a focusable widget; the first one gets the focus.
    pub fn add(&self, widget: &WidgetRef) -> &Self {
        let added = {
            let mut focusables = self.focusables.borrow_mut();
            if focusables.iter().any(|f| same_widget(f, widget)) {
                false
            } else {
                focusables.push(Rc::clone(widget));
                true
            }
        };
        if added && self.focused.borrow().is_none() {
            self.change_focus(Some(widget), false);
        }

        self
    }

    /// Remove a focusable widget; when it had the focus, the first one
    /// left gets it.
    pub fn remove(&self, widget: &WidgetRef) -> &Self {
        self.focusables
            .borrow_mut()
            .retain(|f| !same_widget(f, widget));

        let had_focus = self
            .focused
            .borrow()
            .as_ref()
            .is_some_and(|focused| same_widget(focused, widget));
        if had_focus {
            let next = self.focusables.borrow().first().cloned();
            // The next frame moves the focus on if this widget is still
            // hidden then
            self.change_focus(next.as_ref(), false);
        }

        self
    }

    /// `clear()`.
    pub fn clear(&self) -> &Self {
        self.focusables.borrow_mut().clear();
        self.set_focus(None);
        self
    }

    /// `all()`.
    #[must_use]
    pub fn all(&self) -> Vec<WidgetRef> {
        self.focusables.borrow().clone()
    }

    /// A listener of focus changes, on the event dispatcher.
    pub fn on_focus_changed(&self, callback: impl Fn(&mut FocusEvent) + 'static) -> &Self {
        if let Some(dispatcher) = &self.event_dispatcher {
            dispatcher.listen(callback, 0);
        }
        self
    }

    /// Handle the focus keys; whether the input moved the focus. With one
    /// focusable widget or none, the keys are left to the widget.
    pub fn handle_input(&self, data: &[u8]) -> bool {
        if self.focusables.borrow().len() <= 1 {
            return false;
        }

        if self.keybindings.matches(data, "focus_next") {
            self.focus_next();
            return true;
        }

        if self.keybindings.matches(data, "focus_previous") {
            self.focus_previous();
            return true;
        }

        false
    }

    /// Move the focus to the next visible focusable widget, wrapping
    /// around.
    pub fn focus_next(&self) -> Option<WidgetRef> {
        let next = self.find_visible(self.focused_index().map_or(0, |index| index + 1), 1)?;
        self.change_focus(Some(&next), false);

        Some(next)
    }

    /// Move the focus to the previous visible focusable widget, wrapping
    /// around.
    pub fn focus_previous(&self) -> Option<WidgetRef> {
        let previous = self.find_visible(self.focused_index().unwrap_or(0) - 1, -1)?;
        self.change_focus(Some(&previous), false);

        Some(previous)
    }

    /// The index of the focused widget among the focusable ones.
    fn focused_index(&self) -> Option<isize> {
        let focused = self.focused.borrow();
        let focused = focused.as_ref()?;
        let index = self
            .focusables
            .borrow()
            .iter()
            .position(|f| same_widget(f, focused))?;
        isize::try_from(index).ok()
    }

    fn change_focus(&self, widget: Option<&WidgetRef>, explicit: bool) {
        self.explicit.set(explicit);

        let previous = self.get_focus();
        if same(previous.as_ref(), widget) {
            return;
        }

        if let Some(focusable) = previous.as_ref().and_then(|w| w.as_focusable()) {
            focusable.set_focused(false);
        }

        self.focused.replace(widget.cloned());

        if let Some(focusable) = widget.and_then(|w| w.as_focusable()) {
            focusable.set_focused(true);
        }

        self.notify_focus_changed(widget, previous.as_ref());
        if let Some(requestor) = self.render_requestor.upgrade() {
            requestor.request_render(false);
        }
    }

    /// Go through the focusable widgets once, from the given index, up to
    /// the first visible one.
    fn find_visible(&self, index: isize, step: isize) -> Option<WidgetRef> {
        let focusables = self.all();
        let count = isize::try_from(focusables.len()).ok()?;
        let mut hidden = HashMap::new();
        (0..count)
            .filter_map(|i| {
                let at = (index + i * step).rem_euclid(count);
                focusables.get(usize::try_from(at).ok()?)
            })
            .find(|widget| !self.is_hidden(widget, &mut hidden))
            .cloned()
    }

    /// Whether the style of a widget or of an ancestor hides it. `hidden`
    /// has the widgets already checked, by address, as focusable widgets
    /// often share their parents.
    fn is_hidden(&self, widget: &WidgetRef, hidden: &mut HashMap<usize, bool>) -> bool {
        let key = Rc::as_ptr(widget).cast::<()>().addr();
        if let Some(&is_hidden) = hidden.get(&key) {
            return is_hidden;
        }

        let is_hidden = widget
            .base()
            .get_parent()
            .is_some_and(|parent| self.is_hidden(&parent, hidden))
            || self
                .renderer
                .as_ref()
                .is_some_and(|renderer| renderer.resolve_style(widget).get_hidden() == Some(true));
        hidden.insert(key, is_hidden);

        is_hidden
    }

    fn notify_focus_changed(&self, focused: Option<&WidgetRef>, previous: Option<&WidgetRef>) {
        let Some(focused) = focused else {
            return;
        };
        if same(Some(focused), previous) || focused.as_focusable().is_none() {
            return;
        }

        if let Some(dispatcher) = &self.event_dispatcher
            && dispatcher.has_listeners(FocusEvent::CLASS)
        {
            let previous = previous.filter(|w| w.as_focusable().is_some()).cloned();
            dispatcher.dispatch(&mut FocusEvent::new(Rc::clone(focused), previous));
        }
    }
}

/// `$a === $b` for nullable widgets.
fn same(a: Option<&WidgetRef>, b: Option<&WidgetRef>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => same_widget(a, b),
        (None, None) => true,
        _ => false,
    }
}
