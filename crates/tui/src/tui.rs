//! `Symfony\Component\Tui\Tui`: the application. It holds the root
//! container, renders it on the terminal on ticks of the event loop, and
//! routes the input to the focused widget.
//!
//! Upstream runs registers a shutdown function that restores the terminal
//! when `exit()` skips `run()`'s `finally`; Rust has no shutdown functions
//! and `std::process::exit()` runs no destructors, so there is no such
//! safety net here: call [`Tui::stop()`] before exiting.
//!
//! Upstream: symfony/tui Tui.php
#![expect(
    clippy::disallowed_types,
    reason = "the TUI is shared by its widgets' context, its focus manager and its ticker, as a PHP object"
)]

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use php2rs_compatibility_tools::value::Value;
use revolt_event_loop::{EventLoop, Suspension};

use crate::event::{EventClass, EventDispatcher, InputEvent, TickEvent};
use crate::focus::FocusManager;
use crate::input::Keybindings;
use crate::r#loop::{AdaptativeTicker, TickRuntimeInterface, TickScheduler};
use crate::render::{RenderRequestorInterface, Renderer, ScreenWriter, WidgetRect};
use crate::style::StyleSheet;
use crate::terminal::{InputCallback, SharedTerminal, TerminalInterface};
use crate::widget::figlet::FontRegistry;
use crate::widget::{ContainerWidget, Widget, WidgetRef, WidgetTree};
use crate::{Exception, Result, php};

/// The `onTick()` callback: a `bool` is the busy hint.
pub type TickCallback = Box<dyn Fn(&mut TickEvent) -> Option<bool>>;

/// The `onTick()` callback, held while it runs.
type SharedTickCallback = Rc<dyn Fn(&mut TickEvent) -> Option<bool>>;

/// The optional arguments of `new Tui(...)`.
#[derive(Default)]
pub struct TuiOptions {
    /// `$styleSheet`.
    pub style_sheet: Option<StyleSheet>,
    /// `$keybindings`.
    pub keybindings: Option<Keybindings>,
    /// `$fontRegistry`.
    pub font_registry: Option<Rc<FontRegistry>>,
    /// `$renderer`.
    pub renderer: Option<Rc<Renderer>>,
    /// `$eventDispatcher`: the terminal must use the same instance.
    pub event_dispatcher: Option<Rc<EventDispatcher>>,
}

/// `Tui`.
pub struct Tui {
    this: Weak<Self>,
    root: Rc<ContainerWidget>,
    root_ref: WidgetRef,
    keybindings: Rc<Keybindings>,
    renderer: Rc<Renderer>,
    terminal: SharedTerminal,
    screen_writer: RefCell<ScreenWriter<SharedTerminal>>,
    widget_tree: Rc<WidgetTree>,
    focus_manager: Rc<FocusManager>,
    tick_scheduler: TickScheduler,
    adaptative_ticker: AdaptativeTicker,
    event_dispatcher: Rc<EventDispatcher>,
    on_tick: RefCell<Option<SharedTickCallback>>,
    render_requested: Cell<bool>,
    running: Cell<bool>,
    stopped: Cell<bool>,
    ticking: Cell<bool>,
    last_tick_at: Cell<Option<f64>>,
    last_tick_busy_hint: Cell<Option<bool>>,
    resize_columns: Cell<i64>,
    resize_rows: Cell<i64>,
    run_suspension: Cell<Option<Suspension>>,
    /// The exception a tick threw: upstream's propagates out of the event
    /// loop, and so out of `run()`.
    tick_error: RefCell<Option<Exception>>,
}

/// The TUI as the ticker's runtime.
struct Runtime(Weak<Tui>);

impl TickRuntimeInterface for Runtime {
    fn tick(&mut self) {
        if let Some(tui) = self.0.upgrade() {
            tui.tick();
        }
    }

    fn is_running(&self) -> bool {
        self.0.upgrade().is_some_and(|tui| tui.is_running())
    }
}

impl Tui {
    /// `new Tui(terminal: $terminal)`.
    #[must_use]
    pub fn new(terminal: SharedTerminal) -> Rc<Self> {
        let event_dispatcher = terminal.borrow().get_event_dispatcher();
        Self::build(terminal, event_dispatcher, TuiOptions::default())
    }

    /// `new Tui()`: the TUI on the real terminal, upstream's default
    /// `$terminal`.
    #[cfg(unix)]
    #[must_use]
    pub fn on_terminal(mut options: TuiOptions) -> Rc<Self> {
        let event_dispatcher = options.event_dispatcher.take().unwrap_or_default();
        let terminal =
            crate::terminal::Terminal::with_event_dispatcher(Rc::clone(&event_dispatcher));
        Self::build(Rc::new(RefCell::new(terminal)), event_dispatcher, options)
    }

    /// `new Tui($styleSheet, $terminal, $keybindings, $fontRegistry,
    /// $renderer, $eventDispatcher)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when the terminal has another event
    /// dispatcher than the given one.
    pub fn with(terminal: SharedTerminal, mut options: TuiOptions) -> Result<Rc<Self>> {
        let terminal_dispatcher = terminal.borrow().get_event_dispatcher();
        let event_dispatcher = options
            .event_dispatcher
            .take()
            .unwrap_or_else(|| Rc::clone(&terminal_dispatcher));
        if !Rc::ptr_eq(&event_dispatcher, &terminal_dispatcher) {
            return Err(Exception::InvalidArgument(
                "The terminal must use the TUI event dispatcher.".to_owned(),
            ));
        }

        Ok(Self::build(terminal, event_dispatcher, options))
    }

    fn build(
        terminal: SharedTerminal,
        event_dispatcher: Rc<EventDispatcher>,
        options: TuiOptions,
    ) -> Rc<Self> {
        let keybindings = Rc::new(options.keybindings.unwrap_or_default());
        let root = ContainerWidget::new();
        root.expand_vertically(true);
        let root_ref: WidgetRef = root.clone();
        let renderer = options
            .renderer
            .unwrap_or_else(|| Renderer::with(options.style_sheet.as_ref(), options.font_registry));
        let screen_writer = ScreenWriter::new(Rc::clone(&terminal));

        Rc::new_cyclic(|this: &Weak<Self>| {
            // The key parser is shared, so the Kitty protocol state is.
            let focus_manager = Rc::new(FocusManager::new(
                this.clone(),
                Some(&keybindings),
                Some(Rc::clone(&event_dispatcher)),
                Some(renderer.clone()),
            ));
            let widget_tree = WidgetTree::new(
                this.clone(),
                Rc::clone(&keybindings),
                Rc::clone(&focus_manager),
                Rc::clone(&renderer),
                Rc::clone(&terminal),
                Rc::clone(&event_dispatcher),
            );
            widget_tree.set_root(&root_ref);
            let runtime: Rc<RefCell<dyn TickRuntimeInterface>> =
                Rc::new(RefCell::new(Runtime(this.clone())));

            Self {
                this: this.clone(),
                root,
                root_ref,
                keybindings,
                renderer,
                terminal,
                screen_writer: RefCell::new(screen_writer),
                widget_tree,
                focus_manager,
                tick_scheduler: TickScheduler::new(),
                adaptative_ticker: AdaptativeTicker::new(runtime),
                event_dispatcher,
                on_tick: RefCell::new(None),
                render_requested: Cell::new(false),
                running: Cell::new(false),
                stopped: Cell::new(false),
                ticking: Cell::new(false),
                last_tick_at: Cell::new(None),
                last_tick_busy_hint: Cell::new(None),
                resize_columns: Cell::new(0),
                resize_rows: Cell::new(0),
                run_suspension: Cell::new(None),
                tick_error: RefCell::new(None),
            }
        })
    }

    /// Add a widget to the root container.
    pub fn add(&self, widget: WidgetRef) -> &Self {
        self.root.add(widget);
        self
    }

    /// Remove a widget from the root container.
    pub fn remove(&self, widget: &WidgetRef) -> &Self {
        self.root.remove(widget);
        self
    }

    /// Remove every widget from the root container.
    pub fn clear(&self) -> &Self {
        self.root.clear();
        self
    }

    /// The widget of the given id.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when no widget has the id.
    pub fn get_by_id(&self, id: &str) -> Result<WidgetRef> {
        self.root_ref
            .find_by_id(id)
            .ok_or_else(|| Exception::InvalidArgument(format!("No widget found with id \"{id}\".")))
    }

    /// Add a style sheet: its rules override the current ones.
    pub fn add_style_sheet(&self, style_sheet: &StyleSheet) -> &Self {
        self.renderer.add_style_sheet(style_sheet);
        self.widget_tree.refresh_styles();
        self.request_render(false);
        self
    }

    /// Run the TUI until [`Tui::stop()`] is called, on the event loop.
    ///
    /// # Errors
    ///
    /// What a tick threw; an error of the event loop, as a
    /// `RuntimeException` with its message.
    pub fn run(&self) -> Result<()> {
        self.start();
        let result = {
            let suspension = EventLoop::get_suspension();
            self.run_suspension.set(Some(suspension));
            self.refresh_loop_driver();

            // Block until stop() is called.
            suspension
                .suspend()
                .map(drop)
                .map_err(|thrown| Exception::Runtime(thrown.to_string()))
        };

        self.run_suspension.set(None);
        // The terminal is restored.
        self.stop();

        let tick_error = self.tick_error.take();
        result.and_then(|()| tick_error.map_or(Ok(()), Err))
    }

    /// Start the TUI: the terminal reads input, the cursor is hidden, and
    /// a render is requested.
    pub fn start(&self) {
        if self.stopped.get() {
            // The terminal was handed back, so what it shows is unknown.
            self.screen_writer.borrow_mut().restart();
        }

        self.running.set(true);
        self.stopped.set(false);
        self.last_tick_at.set(None);
        self.last_tick_busy_hint.set(None);

        let on_input = self.weak_handler(|tui, data: &[u8]| tui.handle_input(data));
        let on_resize = {
            let this = self.this();
            Box::new(move || {
                if let Some(tui) = this.upgrade() {
                    tui.handle_resize();
                }
            })
        };
        let keybindings = Rc::downgrade(&self.keybindings);
        let on_kitty = Box::new(move || {
            if let Some(keybindings) = keybindings.upgrade() {
                keybindings.set_kitty_protocol_active(true);
            }
        });
        self.terminal
            .borrow_mut()
            .start(on_input, on_resize, on_kitty);

        self.resize_columns
            .set(self.terminal.borrow().get_columns());
        self.resize_rows.set(self.terminal.borrow().get_rows());
        self.terminal.borrow_mut().hide_cursor();
        self.request_render(false);
    }

    /// One tick: the due intervals, a pending render, then the tick
    /// listeners and callback.
    pub fn tick(&self) {
        // No re-entrant ticks: a tick callback that suspends lets the loop
        // fire the next tick while this one is still running.
        if self.ticking.get() {
            return;
        }

        self.ticking.set(true);

        let now = php::hrtime();
        let delta_time = self
            .last_tick_at
            .get()
            .map_or(0.0, |last_tick_at| crate::php::max(0.0, now - last_tick_at));
        self.last_tick_at.set(Some(now));
        let revision_before_tick = self.root.base().get_render_revision();

        if !self.stopped.get() {
            self.tick_scheduler.run_due(None);
        }

        match self.process_render() {
            Ok(()) => {
                self.last_tick_busy_hint
                    .set(self.invoke_tick_callback(delta_time));
                if self.root.base().get_render_revision() != revision_before_tick {
                    self.request_render(false);
                }
            }
            Err(error) => {
                // Upstream's exception leaves the loop, and so run().
                self.tick_error.borrow_mut().get_or_insert(error);
                self.resume_run_suspension();
            }
        }

        self.ticking.set(false);
        self.refresh_loop_driver();
    }

    /// Stop the TUI and restore the terminal: the cursor moves below the
    /// content, takes its default shape and shows.
    pub fn stop(&self) {
        self.running.set(false);
        self.adaptative_ticker.stop();
        self.last_tick_at.set(None);
        self.last_tick_busy_hint.set(None);
        self.resume_run_suspension();

        if self.stopped.get() {
            return;
        }

        self.stopped.set(true);

        // The cursor moves to the end of the content.
        let state = self.screen_writer.borrow().get_state();
        let mut terminal = self.terminal.borrow_mut();
        if state.line_count > 0 {
            // cursor_row is a zero-based index, line_count a count.
            let line_diff = state.line_count - 1 - state.cursor_row;
            if line_diff > 0 {
                terminal.write(format!("\x1b[{line_diff}B").as_bytes());
            } else if line_diff < 0 {
                terminal.write(format!("\x1b[{}A", -line_diff).as_bytes());
            }
            terminal.write(b"\r\n");
        }

        // The default cursor shape (DECSCUSR 0), and the cursor shows.
        terminal.write(b"\x1b[0 q");
        terminal.show_cursor();
        drop(terminal);

        // Through the shared handle, which is released before the terminal
        // tells its listeners that an open paste is completed.
        Rc::clone(&self.terminal).stop();
    }

    /// `isRunning()`.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.running.get()
    }

    /// Set the callback of each tick, or none: it returns the busy hint,
    /// or sets it on the event.
    pub fn on_tick(&self, on_tick: Option<TickCallback>) -> &Self {
        self.on_tick.replace(on_tick.map(Rc::from));
        self.last_tick_at.set(None);
        self.last_tick_busy_hint.set(None);
        self.refresh_loop_driver();
        self
    }

    /// Add a listener of the event class its argument names.
    pub fn add_listener<E: EventClass>(
        &self,
        listener: impl Fn(&mut E) + 'static,
        priority: i64,
    ) -> &Self {
        self.event_dispatcher.listen(listener, priority);
        self
    }

    /// `getEventDispatcher()`.
    #[must_use]
    pub fn get_event_dispatcher(&self) -> Rc<EventDispatcher> {
        Rc::clone(&self.event_dispatcher)
    }

    /// `getTerminal()`.
    #[must_use]
    pub fn get_terminal(&self) -> SharedTerminal {
        Rc::clone(&self.terminal)
    }

    /// `setFocus()`.
    pub fn set_focus(&self, widget: Option<&WidgetRef>) -> &Self {
        self.focus_manager.set_focus(widget);
        self
    }

    /// Where a widget was drawn during the last render, `None` if it was
    /// not drawn.
    ///
    /// A widget's own `render()` gives the height of its content, not the
    /// row the layout gave it, so it cannot place a pointer event.
    #[must_use]
    pub fn get_widget_rect(&self, widget: &WidgetRef) -> Option<WidgetRect> {
        self.renderer.get_widget_rect(widget)
    }

    /// `getFocus()`.
    #[must_use]
    pub fn get_focus(&self) -> Option<WidgetRef> {
        self.focus_manager.get_focus()
    }

    /// `getFocusManager()`.
    #[must_use]
    pub fn get_focus_manager(&self) -> Rc<FocusManager> {
        Rc::clone(&self.focus_manager)
    }

    /// The root container. Rust only: upstream's tests read the private
    /// `$root` by reflection.
    #[must_use]
    pub fn get_root(&self) -> Rc<ContainerWidget> {
        Rc::clone(&self.root)
    }

    /// The renderer. Rust only: upstream's tests read the private
    /// `$renderer` by reflection.
    #[must_use]
    pub fn get_renderer(&self) -> Rc<Renderer> {
        Rc::clone(&self.renderer)
    }

    /// The widget tree. Rust only, as [`Tui::get_renderer()`].
    #[must_use]
    pub fn get_widget_tree(&self) -> Rc<WidgetTree> {
        Rc::clone(&self.widget_tree)
    }

    /// The ticker. Rust only, as [`Tui::get_renderer()`].
    #[must_use]
    pub const fn get_adaptative_ticker(&self) -> &AdaptativeTicker {
        &self.adaptative_ticker
    }

    /// The keybindings. Rust only, as [`Tui::get_renderer()`].
    #[must_use]
    pub fn get_keybindings(&self) -> Rc<Keybindings> {
        Rc::clone(&self.keybindings)
    }

    /// `setScrollOffset()`.
    pub fn set_scroll_offset(&self, offset: i64) {
        self.screen_writer.borrow_mut().set_scroll_offset(offset);
    }

    /// Run a callback every `interval_seconds`, from the ticks.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an interval that is not positive.
    pub fn schedule_interval(
        &self,
        callback: impl FnMut() + 'static,
        interval_seconds: f64,
    ) -> Result<String> {
        let id = self.tick_scheduler.schedule(callback, interval_seconds)?;
        self.refresh_loop_driver();
        Ok(id)
    }

    /// `cancelInterval()`.
    pub fn cancel_interval(&self, id: &str) {
        self.tick_scheduler.cancel(id);
        self.refresh_loop_driver();
    }

    /// Render, if a render was requested and the TUI is not stopped.
    ///
    /// # Errors
    ///
    /// What the render throws.
    pub fn process_render(&self) -> Result<()> {
        // stop() has handed the terminal back, maybe since this tick began.
        if self.stopped.get() || !self.render_requested.get() {
            return Ok(());
        }

        self.render_requested.set(false);
        let columns = self.terminal.borrow().get_columns();
        let rows = self.terminal.borrow().get_rows();
        let frame = self.renderer.render_frame(&self.root_ref, columns, rows)?;
        let frame = if self.focus_manager.refresh_focus() {
            // Render again at once, so that no frame shows the previous focus
            self.render_requested.set(false);
            self.renderer.render_frame(&self.root_ref, columns, rows)?
        } else {
            frame
        };

        // A widget can call stop() while it renders.
        if !self.stopped.get() {
            self.screen_writer.borrow_mut().write_frame(&frame)?;
        }

        Ok(())
    }

    /// Handle raw input: the input listeners, the focus keys, then the
    /// focused widget.
    pub fn handle_input(&self, data: &[u8]) {
        let mut event = InputEvent::new(data);
        self.event_dispatcher.dispatch(&mut event);
        if event.is_propagation_stopped() {
            return;
        }

        if self.focus_manager.handle_input(data) {
            return;
        }

        // The focused widget gets the input.
        let Some(focused) = self.focus_manager.get_focus() else {
            return;
        };
        if let Some(focusable) = focused.as_focusable() {
            let revision_before_input = self.root.base().get_render_revision();
            focusable.handle_input(data);
            if self.root.base().get_render_revision() != revision_before_input {
                self.request_render(false);
            }
        }
    }

    fn this(&self) -> Weak<Self> {
        self.this.clone()
    }

    fn weak_handler(&self, handler: impl Fn(&Self, &[u8]) + 'static) -> InputCallback {
        let this = self.this();
        Box::new(move |data: &[u8]| {
            if let Some(tui) = this.upgrade() {
                handler(&tui, data);
            }
        })
    }

    fn invoke_tick_callback(&self, delta_time: f64) -> Option<bool> {
        let mut event = TickEvent::new(delta_time);
        self.event_dispatcher.dispatch(&mut event);

        let on_tick = self.on_tick.borrow().clone();
        let Some(on_tick) = on_tick else {
            return event.has_busy_hint().then(|| event.is_busy());
        };

        if let Some(result) = on_tick(&mut event) {
            return Some(result);
        }

        event.has_busy_hint().then(|| event.is_busy())
    }

    fn refresh_loop_driver(&self) {
        // The intervals the ticker computes are valid: it does not throw.
        drop(self.adaptative_ticker.refresh(
            self.running.get(),
            self.render_requested.get(),
            self.tick_scheduler.get_next_delay(None),
            self.on_tick.borrow().is_some(),
            self.last_tick_busy_hint.get(),
        ));
    }

    fn resume_run_suspension(&self) {
        if let Some(suspension) = self.run_suspension.take() {
            drop(suspension.resume(Value::Null));
        }
    }

    fn handle_resize(&self) {
        let columns = self.terminal.borrow().get_columns();
        let rows = self.terminal.borrow().get_rows();
        let height_only = columns == self.resize_columns.get() && rows != self.resize_rows.get();
        let previous_rows = self.resize_rows.get();
        self.resize_columns.set(columns);
        self.resize_rows.set(rows);

        // Termux changes the height whenever its software keyboard shows or
        // hides, and a full repaint each time would replay all the content.
        // Multiplexers inherit TERMUX_VERSION but move rows their own way on
        // shrink (tmux deletes the rows below the cursor): they are excluded.
        let env = |name: &str| crate::terminal::env::getenv(name).is_some();
        if height_only && env("TERMUX_VERSION") && !env("TMUX") && !env("STY") && !env("ZELLIJ") {
            self.screen_writer
                .borrow_mut()
                .follow_termux_height_change(previous_rows, rows);
            self.request_render(false);
            return;
        }

        // A resize repaints everything: multiplexers (dtach, tmux) send
        // SIGWINCH on reattach, when the previous screen cannot be trusted,
        // even at an unchanged size.
        self.request_render(true);
    }
}

impl RenderRequestorInterface for Tui {
    fn request_render(&self, force: bool) {
        if force {
            self.screen_writer.borrow_mut().reset();
        }

        self.render_requested.set(true);
        self.refresh_loop_driver();
    }

    fn process_render(&self) -> Result<()> {
        Self::process_render(self)
    }
}

impl Tui {
    /// Request a render; `force` repaints everything.
    pub fn request_render(&self, force: bool) {
        RenderRequestorInterface::request_render(self, force);
    }
}
