//! `Symfony\Component\Tui\Focus\FocusManager`: which widget has the
//! focus, and the navigation between the focusable widgets.
//!
//! Upstream: symfony/tui Focus/FocusManager.php
#![expect(
    clippy::disallowed_types,
    reason = "the focus manager holds widgets that the tree and the application also hold, as PHP objects"
)]

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use crate::event::{EventClass, EventDispatcher, FocusEvent};
use crate::input::{Bindings, Keybindings, key};
use crate::render::RenderRequestorInterface;
use crate::widget::{WidgetRef, same_widget};

/// `FocusManager`.
pub struct FocusManager {
    render_requestor: Weak<dyn RenderRequestorInterface>,
    focused: RefCell<Option<WidgetRef>>,
    focusables: RefCell<Vec<WidgetRef>>,
    keybindings: Keybindings,
    event_dispatcher: Option<Rc<EventDispatcher>>,
}

impl FocusManager {
    /// `new FocusManager($renderRequestor, $keybindings, $eventDispatcher)`:
    /// the focus keys are F6 and Shift+F6 unless the keybindings name
    /// `focus_next` and `focus_previous`; the key parser is theirs.
    #[must_use]
    pub fn new(
        render_requestor: Weak<dyn RenderRequestorInterface>,
        keybindings: Option<&Keybindings>,
        event_dispatcher: Option<Rc<EventDispatcher>>,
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
            focusables: RefCell::new(Vec::new()),
            keybindings: Keybindings::validated(
                bindings,
                keybindings.map(|keybindings| keybindings.get_parser().clone()),
            ),
            event_dispatcher,
        }
    }

    /// `setFocus()`: the previous widget loses the focus, the new one gets
    /// it, a `FocusEvent` is dispatched and a render requested.
    pub fn set_focus(&self, widget: Option<&WidgetRef>) {
        let previous = self.focused.borrow().clone();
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
            self.set_focus(Some(widget));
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
            self.set_focus(next.as_ref());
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

    /// Move the focus to the next focusable widget, wrapping around.
    pub fn focus_next(&self) -> Option<WidgetRef> {
        let next = {
            let focusables = self.focusables.borrow();
            let count = focusables.len();
            if count == 0 {
                return None;
            }
            let next_index = self
                .focused_index(&focusables)
                .map_or(0, |index| (index + 1) % count);
            Rc::clone(&focusables[next_index])
        };
        self.set_focus(Some(&next));
        Some(next)
    }

    /// Move the focus to the previous focusable widget, wrapping around.
    pub fn focus_previous(&self) -> Option<WidgetRef> {
        let previous = {
            let focusables = self.focusables.borrow();
            let count = focusables.len();
            if count == 0 {
                return None;
            }
            let index = self.focused_index(&focusables).unwrap_or(0);
            Rc::clone(&focusables[(index + count - 1) % count])
        };
        self.set_focus(Some(&previous));
        Some(previous)
    }

    fn focused_index(&self, focusables: &[WidgetRef]) -> Option<usize> {
        let focused = self.focused.borrow();
        let focused = focused.as_ref()?;
        focusables.iter().position(|f| same_widget(f, focused))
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
