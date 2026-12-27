//! `Symfony\Component\Tui\Widget\CancellableLoaderWidget`: a loader that
//! the user can cancel with Escape or Ctrl+C.
//!
//! Upstream: symfony/tui Widget/CancellableLoaderWidget.php
#![expect(
    clippy::disallowed_types,
    reason = "a widget is shared by its parent, the focus manager and the application, as a PHP object"
)]

use std::any::Any;
use std::cell::Cell;
use std::ops::Deref;
use std::rc::Rc;

use super::{
    AbstractWidget, FocusableInterface, FocusableTrait, InputCallback, KeybindingLabels,
    KeybindingsTrait, Lines, LoaderWidget, Widget, WidgetContext,
};
use crate::Result;
use crate::event::CancelEvent;
use crate::input::{Bindings, Keybindings, key};
use crate::render::RenderContext;

/// `CancellableLoaderWidget`: a [`LoaderWidget`], which it derefs to.
pub struct CancellableLoaderWidget {
    loader: LoaderWidget,
    focusable: FocusableTrait,
    keybindings: KeybindingsTrait,
    cancelled: Cell<bool>,
}

impl Deref for CancellableLoaderWidget {
    type Target = LoaderWidget;

    fn deref(&self) -> &LoaderWidget {
        &self.loader
    }
}

impl CancellableLoaderWidget {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Tui\\Widget\\CancellableLoaderWidget";

    /// `new CancellableLoaderWidget()`: "Loading...".
    #[must_use]
    pub fn new() -> Rc<Self> {
        Self::with_message("Loading...")
    }

    /// `new CancellableLoaderWidget($message)`.
    #[must_use]
    pub fn with_message(message: impl AsRef<[u8]>) -> Rc<Self> {
        AbstractWidget::share(Self {
            loader: LoaderWidget::with_hierarchy(
                &[Self::CLASS, LoaderWidget::CLASS],
                message,
                |widget| {
                    (widget as &dyn Any)
                        .downcast_ref::<Self>()
                        .map(|widget| &widget.loader)
                },
            ),
            focusable: FocusableTrait::default(),
            keybindings: KeybindingsTrait::default(),
            cancelled: Cell::new(false),
        })
    }

    /// `isCancelled()`.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.get()
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.cancelled.set(false);
    }

    /// `start()`: also clears the cancellation.
    ///
    /// # Errors
    ///
    /// None for the intervals the stepper holds.
    pub fn start(&self) -> Result<()> {
        self.loader.start()?;
        self.cancelled.set(false);
        Ok(())
    }

    /// `onCancel()`.
    pub fn on_cancel(&self, callback: impl Fn(&mut CancelEvent) + 'static) -> &Self {
        self.loader.base().on(callback);
        self
    }

    /// `isFocused()`.
    #[must_use]
    pub fn is_focused(&self) -> bool {
        self.focusable.is_focused()
    }

    /// `setFocused()`.
    pub fn set_focused(&self, focused: bool) -> &Self {
        self.focusable.set_focused(self.loader.base(), focused);
        self
    }

    /// `getKeybindings()`.
    #[must_use]
    pub fn get_keybindings(&self) -> Keybindings {
        self.keybindings
            .get_keybindings(self.loader.base(), Self::get_default_keybindings())
    }

    /// `setKeybindings()`.
    pub fn set_keybindings(&self, keybindings: Option<Rc<Keybindings>>) -> &Self {
        self.keybindings
            .set_keybindings(self.loader.base(), keybindings);
        self
    }

    /// `getKeybindingLabels()`.
    #[must_use]
    pub fn get_keybinding_labels(&self) -> KeybindingLabels {
        self.keybindings.get_keybinding_labels().unwrap_or_default()
    }

    /// `setKeybindingLabels()`.
    pub fn set_keybinding_labels(&self, labels: Option<KeybindingLabels>) -> &Self {
        self.keybindings
            .set_keybinding_labels(self.loader.base(), labels);
        self
    }

    /// `onInput()`.
    pub fn on_input(&self, callback: Option<InputCallback>) -> &Self {
        self.keybindings.on_input(callback);
        self
    }

    /// `handleInput()`.
    pub fn handle_input(&self, data: &[u8]) {
        if self.keybindings.input_handled(data) {
            return;
        }

        if self.get_keybindings().matches(data, "select_cancel") {
            self.cancelled.set(true);
            if let Some(this) = self.loader.base().this() {
                self.loader.base().dispatch(&mut CancelEvent::new(this));
            }
        }
    }

    /// `getDefaultKeybindings()`.
    #[must_use]
    pub fn get_default_keybindings() -> Bindings {
        Bindings::from([(
            "select_cancel".to_owned(),
            vec![key::ESCAPE.to_owned(), "ctrl+c".to_owned()],
        )])
    }
}

impl Widget for CancellableLoaderWidget {
    fn base(&self) -> &AbstractWidget {
        self.loader.base()
    }

    fn render(&self, context: &RenderContext) -> Result<Lines> {
        Ok(self.loader.render_loader(context))
    }

    fn on_attach(&self, _context: &Rc<WidgetContext>) {
        self.loader.attach_loader();
    }

    fn on_detach(&self) {
        self.loader.detach_loader();
    }

    fn as_focusable(&self) -> Option<&dyn FocusableInterface> {
        Some(self)
    }
}

impl FocusableInterface for CancellableLoaderWidget {
    fn is_focused(&self) -> bool {
        Self::is_focused(self)
    }

    fn set_focused(&self, focused: bool) {
        Self::set_focused(self, focused);
    }

    fn on_input(&self, callback: Option<InputCallback>) {
        Self::on_input(self, callback);
    }

    fn handle_input(&self, data: &[u8]) {
        Self::handle_input(self, data);
    }

    fn get_keybindings(&self) -> Keybindings {
        Self::get_keybindings(self)
    }

    fn set_keybindings(&self, keybindings: Option<Rc<Keybindings>>) {
        Self::set_keybindings(self, keybindings);
    }

    fn get_keybinding_labels(&self) -> KeybindingLabels {
        Self::get_keybinding_labels(self)
    }

    fn set_keybinding_labels(&self, labels: Option<KeybindingLabels>) {
        Self::set_keybinding_labels(self, labels);
    }
}
